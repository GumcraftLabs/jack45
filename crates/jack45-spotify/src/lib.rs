//! Cliente de Spotify Web API (tier Personal, estado de diciembre de 2026).
//!
//! Toda la comunicación con la Web API pasa por [`SpotifyClient`]. La
//! interfaz nunca hace peticiones HTTP directamente.

pub mod dto;
mod http;

use std::sync::Arc;
use std::time::Duration;

use jack45_auth::TokenSource;
use jack45_core::Error;
use jack45_core::model::{
    Album, AlbumRef, Artist, Device, Episode, Page, Playlist, RecentlyPlayed, SearchResults, Show,
    Track, UserProfile,
};
use jack45_core::playback::{
    PlaybackState, QueueEntry, QueueSnapshot, QueueSource, RepeatMode, now_unix_ms,
};
use jack45_core::uri::{ItemKind, SpotifyUri};
use reqwest::Method;
use serde_json::json;

use dto::*;
pub use http::API_BASE;
use http::{Request, Transport};

/// Máximo de resultados por tipo en búsqueda (tier Personal: 10).
pub const SEARCH_LIMIT: u32 = 10;
const PAGE_LIMIT: u32 = 50;
const PLAYLIST_ITEMS_LIMIT: u32 = 100;
const LIBRARY_BATCH: usize = 40;

/// Tipos de contenido para la búsqueda.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchType {
    Track,
    Album,
    Artist,
    Playlist,
    Show,
    Episode,
}

impl SearchType {
    pub const ALL: [Self; 6] = [
        Self::Track,
        Self::Album,
        Self::Artist,
        Self::Playlist,
        Self::Show,
        Self::Episode,
    ];

    fn as_str(self) -> &'static str {
        match self {
            Self::Track => "track",
            Self::Album => "album",
            Self::Artist => "artist",
            Self::Playlist => "playlist",
            Self::Show => "show",
            Self::Episode => "episode",
        }
    }
}

/// Qué reproducir con `PUT /me/player/play`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayTarget {
    /// Un álbum o playlist, opcionalmente desde una pista concreta.
    Context {
        context: SpotifyUri,
        start_at: Option<SpotifyUri>,
    },
    /// Las canciones que le gustan a la persona, como un contexto, opcionalmente
    /// desde una canción. La URI (`spotify:user:<id>:collection`) es la que
    /// la propia API informa como contexto al sonar «Me gusta»; la referencia
    /// solo documenta álbumes, artistas y playlists, así que quien la use
    /// debe tener un plan B si Spotify la rechaza.
    Liked {
        user_id: String,
        start_at: Option<SpotifyUri>,
    },
    /// Una lista explícita de pistas.
    Tracks(Vec<SpotifyUri>),
    /// Una lista explícita de pistas, desde la que está en `start` (base
    /// cero) y en el punto `position` de esa pista: las anteriores quedan
    /// detrás y «anterior» llega a ellas. La referencia documenta `offset`
    /// solo para álbumes y playlists (revisada el 2026-12-25), así que quien
    /// lo use con `start` distinto de cero debe tener un plan B si Spotify
    /// lo rechaza.
    TracksAt {
        uris: Vec<SpotifyUri>,
        start: usize,
        position: Duration,
    },
    /// Reanudar lo que había.
    Resume,
}

#[derive(Debug, Clone)]
pub struct SpotifyClient {
    t: Transport,
}

fn id_path(prefix: &str, uri: &SpotifyUri, suffix: &str) -> String {
    format!("{prefix}/{}{suffix}", uri.id())
}

impl SpotifyClient {
    pub fn new(http: reqwest::Client, tokens: Arc<dyn TokenSource>) -> Self {
        Self::with_base(http, API_BASE, tokens)
    }

    pub fn with_base(
        http: reqwest::Client,
        base: impl Into<String>,
        tokens: Arc<dyn TokenSource>,
    ) -> Self {
        Self {
            t: Transport::new(http, base, tokens),
        }
    }

    // ---- Perfil ----

    pub async fn me(&self) -> Result<UserProfile, Error> {
        self.t
            .json::<UserDto>(Request::get("/me"))
            .await
            .map(Into::into)
    }

    // ---- Búsqueda ----

    pub async fn search(
        &self,
        query: &str,
        types: &[SearchType],
        offset: u32,
    ) -> Result<SearchResults, Error> {
        let types = if types.is_empty() {
            &SearchType::ALL[..]
        } else {
            types
        };
        let kinds: Vec<_> = types.iter().map(|t| t.as_str()).collect();
        let dto: SearchDto = self
            .t
            .json(
                Request::get("/search")
                    .query("q", query)
                    .query("type", kinds.join(","))
                    .query("limit", SEARCH_LIMIT)
                    .query("offset", offset.min(1000 - SEARCH_LIMIT)),
            )
            .await?;
        Ok(SearchResults {
            tracks: page_items(dto.tracks, TrackDto::into_domain),
            albums: page_items(dto.albums, SimplifiedAlbumDto::into_domain),
            artists: page_items(dto.artists, ArtistDto::into_domain),
            playlists: page_items(dto.playlists, PlaylistDto::into_domain),
            shows: page_items(dto.shows, ShowDto::into_domain),
            episodes: page_items(dto.episodes, EpisodeDto::into_domain),
        })
    }

    // ---- Biblioteca ----

    pub async fn saved_tracks(&self, offset: u32) -> Result<Page<Track>, Error> {
        let p: PagingDto<SavedTrackDto> =
            self.t.json(paged("/me/tracks", offset, PAGE_LIMIT)).await?;
        Ok(p.into_page(|s| s.track.and_then(TrackDto::into_domain)))
    }

    pub async fn saved_albums(&self, offset: u32) -> Result<Page<Album>, Error> {
        let p: PagingDto<SavedAlbumDto> =
            self.t.json(paged("/me/albums", offset, PAGE_LIMIT)).await?;
        Ok(p.into_page(|s| s.album.into_domain()))
    }

    pub async fn saved_shows(&self, offset: u32) -> Result<Page<Show>, Error> {
        let p: PagingDto<SavedShowDto> =
            self.t.json(paged("/me/shows", offset, PAGE_LIMIT)).await?;
        Ok(p.into_page(|s| s.show.into_domain()))
    }

    pub async fn saved_episodes(&self, offset: u32) -> Result<Page<Episode>, Error> {
        let p: PagingDto<SavedEpisodeDto> = self
            .t
            .json(paged("/me/episodes", offset, PAGE_LIMIT))
            .await?;
        Ok(p.into_page(|s| s.episode.into_domain()))
    }

    /// Artistas seguidos (paginación por cursor). Devuelve el siguiente cursor.
    pub async fn followed_artists(
        &self,
        after: Option<&str>,
    ) -> Result<(Vec<Artist>, Option<String>), Error> {
        let mut req = Request::get("/me/following")
            .query("type", "artist")
            .query("limit", PAGE_LIMIT);
        if let Some(a) = after {
            req = req.query("after", a);
        }
        let dto: FollowedArtistsDto = self.t.json(req).await?;
        let next = dto
            .artists
            .next
            .and(dto.artists.cursors.and_then(|c| c.after));
        Ok((
            dto.artists
                .items
                .into_iter()
                .filter_map(ArtistDto::into_domain)
                .collect(),
            next,
        ))
    }

    pub async fn my_playlists(&self, offset: u32) -> Result<Page<Playlist>, Error> {
        let p: PagingDto<PlaylistDto> = self
            .t
            .json(paged("/me/playlists", offset, PAGE_LIMIT))
            .await?;
        Ok(p.into_page(PlaylistDto::into_domain))
    }

    /// Guarda o sigue elementos (canciones, álbumes, artistas, playlists…).
    pub async fn library_save(&self, uris: &[SpotifyUri]) -> Result<(), Error> {
        self.library_write(Method::PUT, uris).await
    }

    pub async fn library_remove(&self, uris: &[SpotifyUri]) -> Result<(), Error> {
        self.library_write(Method::DELETE, uris).await
    }

    async fn library_write(&self, method: Method, uris: &[SpotifyUri]) -> Result<(), Error> {
        for chunk in uris.chunks(LIBRARY_BATCH) {
            self.t
                .empty(Request::new(method.clone(), "/me/library").query("uris", join_uris(chunk)))
                .await?;
        }
        Ok(())
    }

    pub async fn library_contains(&self, uris: &[SpotifyUri]) -> Result<Vec<bool>, Error> {
        let mut out = Vec::with_capacity(uris.len());
        for chunk in uris.chunks(LIBRARY_BATCH) {
            let flags: Vec<bool> = self
                .t
                .json(Request::get("/me/library/contains").query("uris", join_uris(chunk)))
                .await?;
            if flags.len() != chunk.len() {
                return Err(Error::InvalidData("respuesta incompleta".into()));
            }
            out.extend(flags);
        }
        Ok(out)
    }

    // ---- Catálogo ----

    pub async fn album(&self, album: &SpotifyUri) -> Result<Album, Error> {
        let dto: SimplifiedAlbumDto = self
            .t
            .json(Request::get(&id_path("/albums", album, "")))
            .await?;
        dto.into_domain()
            .ok_or_else(|| Error::InvalidData("álbum".into()))
    }

    pub async fn album_tracks(&self, album: &Album, offset: u32) -> Result<Page<Track>, Error> {
        let path = id_path("/albums", &album.uri, "/tracks");
        let p: PagingDto<TrackDto> = self.t.json(paged(&path, offset, PAGE_LIMIT)).await?;
        let r = AlbumRef {
            uri: album.uri.clone(),
            name: album.name.clone(),
            artwork: album.artwork.clone(),
        };
        Ok(p.into_page(|t| t.into_domain_with_album(&r)))
    }

    pub async fn artist(&self, artist: &SpotifyUri) -> Result<Artist, Error> {
        let dto: ArtistDto = self
            .t
            .json(Request::get(&id_path("/artists", artist, "")))
            .await?;
        dto.into_domain()
            .ok_or_else(|| Error::InvalidData("artista".into()))
    }

    /// Discografía. `groups`: `album`, `single`, `appears_on`, `compilation`.
    pub async fn artist_albums(
        &self,
        artist: &SpotifyUri,
        groups: &str,
        offset: u32,
    ) -> Result<Page<Album>, Error> {
        let path = id_path("/artists", artist, "/albums");
        let p: PagingDto<SimplifiedAlbumDto> = self
            .t
            .json(paged(&path, offset, 10).query("include_groups", groups))
            .await?;
        Ok(p.into_page(SimplifiedAlbumDto::into_domain))
    }

    pub async fn playlist(&self, playlist: &SpotifyUri) -> Result<Playlist, Error> {
        let dto: PlaylistDto = self
            .t
            .json(
                Request::get(&id_path("/playlists", playlist, ""))
                    .query("fields", "uri,name,description,owner(id,display_name),images,collaborative,public,snapshot_id,items(total),tracks(total)"),
            )
            .await?;
        dto.into_domain()
            .ok_or_else(|| Error::InvalidData("playlist".into()))
    }

    pub async fn playlist_tracks(
        &self,
        playlist: &SpotifyUri,
        offset: u32,
    ) -> Result<Page<Track>, Error> {
        let path = id_path("/playlists", playlist, "/items");
        let p: PagingDto<PlaylistItemDto> = self
            .t
            .json(paged(&path, offset, PLAYLIST_ITEMS_LIMIT).query("additional_types", "track"))
            .await?;
        Ok(p.into_page(|i| i.item.and_then(PlayableDto::into_track)))
    }

    // ---- Gestión de playlists ----

    pub async fn create_playlist(
        &self,
        name: &str,
        description: Option<&str>,
        public: bool,
    ) -> Result<Playlist, Error> {
        let mut body = json!({ "name": name, "public": public });
        if let Some(d) = description {
            body["description"] = json!(d);
        }
        let dto: PlaylistDto = self
            .t
            .json(Request::new(Method::POST, "/me/playlists").json(body))
            .await?;
        dto.into_domain()
            .ok_or_else(|| Error::InvalidData("playlist".into()))
    }

    pub async fn update_playlist_details(
        &self,
        playlist: &SpotifyUri,
        name: Option<&str>,
        description: Option<&str>,
    ) -> Result<(), Error> {
        let mut body = json!({});
        if let Some(n) = name {
            body["name"] = json!(n);
        }
        if let Some(d) = description {
            body["description"] = json!(d);
        }
        self.t
            .empty(Request::new(Method::PUT, &id_path("/playlists", playlist, "")).json(body))
            .await
    }

    /// Agrega canciones al final (o en `position`). Devuelve el snapshot.
    pub async fn add_to_playlist(
        &self,
        playlist: &SpotifyUri,
        uris: &[SpotifyUri],
        position: Option<u32>,
    ) -> Result<String, Error> {
        let path = id_path("/playlists", playlist, "/items");
        let mut snapshot = String::new();
        let mut pos = position;
        for chunk in uris.chunks(100) {
            let mut body =
                json!({ "uris": chunk.iter().map(ToString::to_string).collect::<Vec<_>>() });
            if let Some(p) = pos {
                body["position"] = json!(p);
                pos = Some(p + chunk.len() as u32);
            }
            let r: SnapshotDto = self
                .t
                .json(Request::new(Method::POST, &path).json(body))
                .await?;
            snapshot = r.snapshot_id;
        }
        Ok(snapshot)
    }

    pub async fn remove_from_playlist(
        &self,
        playlist: &SpotifyUri,
        uris: &[SpotifyUri],
        snapshot_id: Option<&str>,
    ) -> Result<String, Error> {
        let path = id_path("/playlists", playlist, "/items");
        let mut snapshot = snapshot_id.map(str::to_owned);
        for chunk in uris.chunks(100) {
            let items: Vec<_> = chunk
                .iter()
                .map(|u| json!({ "uri": u.to_string() }))
                .collect();
            let mut body = json!({ "items": items });
            if let Some(s) = &snapshot {
                body["snapshot_id"] = json!(s);
            }
            let r: SnapshotDto = self
                .t
                .json(Request::new(Method::DELETE, &path).json(body))
                .await?;
            snapshot = Some(r.snapshot_id);
        }
        Ok(snapshot.unwrap_or_default())
    }

    pub async fn reorder_playlist(
        &self,
        playlist: &SpotifyUri,
        range_start: u32,
        insert_before: u32,
        snapshot_id: Option<&str>,
    ) -> Result<String, Error> {
        let mut body = json!({
            "range_start": range_start,
            "insert_before": insert_before,
            "range_length": 1,
        });
        if let Some(s) = snapshot_id {
            body["snapshot_id"] = json!(s);
        }
        let r: SnapshotDto = self
            .t
            .json(Request::new(Method::PUT, &id_path("/playlists", playlist, "/items")).json(body))
            .await?;
        Ok(r.snapshot_id)
    }

    // ---- Historial ----

    pub async fn recently_played(&self) -> Result<Vec<RecentlyPlayed>, Error> {
        let p: CursorPagingDto<PlayHistoryDto> = self
            .t
            .json(Request::get("/me/player/recently-played").query("limit", PAGE_LIMIT))
            .await?;
        Ok(p.items
            .into_iter()
            .filter_map(PlayHistoryDto::into_domain)
            .collect())
    }

    pub async fn top_tracks(&self) -> Result<Vec<Track>, Error> {
        let p: PagingDto<TrackDto> = self
            .t
            .json(Request::get("/me/top/tracks").query("limit", 20))
            .await?;
        Ok(p.into_page(TrackDto::into_domain).items)
    }

    // ---- Reproductor y Spotify Connect ----

    /// Estado del dispositivo activo; `None` si no hay reproducción en
    /// ninguno (la API responde 204).
    pub async fn player(&self) -> Result<Option<(Option<Device>, PlaybackState)>, Error> {
        let p: Option<PlayerDto> = self
            .t
            .json_opt(Request::get("/me/player").query("additional_types", "track,episode"))
            .await?;
        Ok(p.map(|p| p.into_domain(now_unix_ms())))
    }

    /// Próximos elementos del dispositivo activo.
    pub async fn queue(&self) -> Result<QueueSnapshot, Error> {
        let q: QueueDto = self.t.json(Request::get("/me/player/queue")).await?;
        let upcoming = q
            .upcoming()
            .into_iter()
            .enumerate()
            .map(|(i, item)| QueueEntry {
                uid: format!("remote-{i}"),
                source: QueueSource::Unspecified,
                item,
            })
            .collect();
        Ok(QueueSnapshot {
            previous: Vec::new(),
            upcoming,
        })
    }

    pub async fn set_shuffle(&self, enabled: bool) -> Result<(), Error> {
        self.t
            .empty(
                Request::new(Method::PUT, "/me/player/shuffle").query("state", enabled.to_string()),
            )
            .await
    }

    pub async fn set_repeat(&self, mode: RepeatMode) -> Result<(), Error> {
        let state = match mode {
            RepeatMode::Off => "off",
            RepeatMode::Context => "context",
            RepeatMode::Track => "track",
        };
        self.t
            .empty(Request::new(Method::PUT, "/me/player/repeat").query("state", state))
            .await
    }

    pub async fn devices(&self) -> Result<Vec<Device>, Error> {
        let d: DevicesDto = self.t.json(Request::get("/me/player/devices")).await?;
        Ok(d.devices.into_iter().map(Into::into).collect())
    }

    pub async fn play(&self, device_id: Option<&str>, target: &PlayTarget) -> Result<(), Error> {
        let body = match target {
            PlayTarget::Context { context, start_at } => {
                let mut b = json!({ "context_uri": context.to_string() });
                let offset_allowed = matches!(context.kind(), ItemKind::Album | ItemKind::Playlist);
                if let (Some(s), true) = (start_at, offset_allowed) {
                    b["offset"] = json!({ "uri": s.to_string() });
                }
                Some(b)
            }
            PlayTarget::Liked { user_id, start_at } => {
                let mut b = json!({ "context_uri": format!("spotify:user:{user_id}:collection") });
                if let Some(s) = start_at {
                    b["offset"] = json!({ "uri": s.to_string() });
                }
                Some(b)
            }
            PlayTarget::Tracks(uris) => {
                Some(json!({ "uris": uris.iter().map(ToString::to_string).collect::<Vec<_>>() }))
            }
            PlayTarget::TracksAt {
                uris,
                start,
                position,
            } => {
                let mut b =
                    json!({ "uris": uris.iter().map(ToString::to_string).collect::<Vec<_>>() });
                if *start > 0 {
                    b["offset"] = json!({ "position": start });
                }
                if !position.is_zero() {
                    b["position_ms"] =
                        json!(u64::try_from(position.as_millis()).unwrap_or(u64::MAX));
                }
                Some(b)
            }
            PlayTarget::Resume => None,
        };
        let mut req = Request::new(Method::PUT, "/me/player/play");
        if let Some(id) = device_id {
            req = req.query("device_id", id);
        }
        if let Some(b) = body {
            req = req.json(b);
        }
        self.t.empty(req).await
    }

    pub async fn transfer(&self, device_id: &str, play: bool) -> Result<(), Error> {
        self.t
            .empty(
                Request::new(Method::PUT, "/me/player")
                    .json(json!({ "device_ids": [device_id], "play": play })),
            )
            .await
    }

    pub async fn pause(&self) -> Result<(), Error> {
        self.t
            .empty(Request::new(Method::PUT, "/me/player/pause"))
            .await
    }

    pub async fn next(&self) -> Result<(), Error> {
        self.t
            .empty(Request::new(Method::POST, "/me/player/next"))
            .await
    }

    pub async fn previous(&self) -> Result<(), Error> {
        self.t
            .empty(Request::new(Method::POST, "/me/player/previous"))
            .await
    }

    pub async fn seek(&self, position: Duration) -> Result<(), Error> {
        self.t
            .empty(
                Request::new(Method::PUT, "/me/player/seek")
                    .query("position_ms", position.as_millis()),
            )
            .await
    }

    pub async fn set_volume(&self, percent: u8) -> Result<(), Error> {
        self.t
            .empty(
                Request::new(Method::PUT, "/me/player/volume")
                    .query("volume_percent", percent.min(100)),
            )
            .await
    }

    pub async fn add_to_queue(
        &self,
        uri: &SpotifyUri,
        device_id: Option<&str>,
    ) -> Result<(), Error> {
        let mut req = Request::new(Method::POST, "/me/player/queue").query("uri", uri);
        if let Some(id) = device_id {
            req = req.query("device_id", id);
        }
        self.t.empty(req).await
    }
}

fn paged(path: &str, offset: u32, limit: u32) -> Request<'_> {
    Request::get(path)
        .query("limit", limit)
        .query("offset", offset)
}

fn join_uris(uris: &[SpotifyUri]) -> String {
    uris.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

fn page_items<T, U>(p: Option<PagingDto<T>>, f: impl FnMut(T) -> Option<U>) -> Vec<U> {
    p.map(|p| p.into_page(f).items).unwrap_or_default()
}

#[cfg(test)]
mod tests;
