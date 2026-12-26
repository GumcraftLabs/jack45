//! Objetos de Spotify Web API y su traducción al dominio de Jack45.
//!
//! Los campos retirados para apps en modo Personal (febrero de 2026), como
//! `popularity`, `followers` o `available_markets`, no se leen.

use std::time::Duration;

use jack45_core::model::{
    Album, AlbumRef, AlbumType, Artist, ArtistRef, Artwork, Device, Episode, Page, Playlist,
    RecentlyPlayed, Show, Track, UserProfile,
};
use jack45_core::playback::{
    AvailableActions, NowPlaying, PlaybackState, PlaybackStatus, PositionSync, RepeatMode,
};
use jack45_core::uri::SpotifyUri;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct ImageDto {
    pub url: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

fn artwork(images: Vec<ImageDto>) -> Vec<Artwork> {
    images
        .into_iter()
        .map(|i| Artwork {
            url: i.url,
            width: i.width,
            height: i.height,
        })
        .collect()
}

fn uri(s: &str) -> Option<SpotifyUri> {
    SpotifyUri::parse(s).ok()
}

#[derive(Debug, Deserialize)]
pub struct PagingDto<T> {
    #[serde(default = "Vec::new")]
    pub items: Vec<Option<T>>,
    #[serde(default)]
    pub offset: u32,
    #[serde(default)]
    pub total: u32,
    pub next: Option<String>,
}

impl<T> PagingDto<T> {
    pub fn into_page<U>(self, f: impl FnMut(T) -> Option<U>) -> Page<U> {
        Page {
            items: self.items.into_iter().flatten().filter_map(f).collect(),
            offset: self.offset,
            total: self.total,
            has_more: self.next.is_some(),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CursorPagingDto<T> {
    #[serde(default = "Vec::new")]
    pub items: Vec<T>,
    pub next: Option<String>,
    pub cursors: Option<CursorsDto>,
    #[serde(default)]
    pub total: u32,
}

#[derive(Debug, Deserialize)]
pub struct CursorsDto {
    pub after: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ArtistRefDto {
    pub uri: String,
    pub name: String,
}

impl ArtistRefDto {
    fn into_domain(self) -> Option<ArtistRef> {
        Some(ArtistRef {
            uri: uri(&self.uri)?,
            name: self.name,
        })
    }
}

fn artists(list: Vec<ArtistRefDto>) -> Vec<ArtistRef> {
    list.into_iter()
        .filter_map(ArtistRefDto::into_domain)
        .collect()
}

#[derive(Debug, Deserialize)]
pub struct SimplifiedAlbumDto {
    pub uri: String,
    pub name: String,
    #[serde(default)]
    pub images: Vec<ImageDto>,
    #[serde(default)]
    pub artists: Vec<ArtistRefDto>,
    #[serde(default)]
    pub album_type: Option<String>,
    #[serde(default)]
    pub release_date: Option<String>,
    #[serde(default)]
    pub total_tracks: Option<u32>,
}

impl SimplifiedAlbumDto {
    pub fn into_domain(self) -> Option<Album> {
        Some(Album {
            uri: uri(&self.uri)?,
            name: self.name,
            artists: artists(self.artists),
            artwork: artwork(self.images),
            album_type: match self.album_type.as_deref() {
                Some("album") => AlbumType::Album,
                Some("single") => AlbumType::Single,
                Some("compilation") => AlbumType::Compilation,
                _ => AlbumType::Other,
            },
            release_date: self.release_date,
            total_tracks: self.total_tracks,
        })
    }

    fn into_ref(self) -> Option<AlbumRef> {
        Some(AlbumRef {
            uri: uri(&self.uri)?,
            name: self.name,
            artwork: artwork(self.images),
        })
    }
}

#[derive(Debug, Deserialize)]
pub struct TrackDto {
    pub uri: String,
    pub name: String,
    #[serde(default)]
    pub artists: Vec<ArtistRefDto>,
    pub album: Option<SimplifiedAlbumDto>,
    pub duration_ms: u64,
    #[serde(default)]
    pub explicit: bool,
    pub is_playable: Option<bool>,
    /// `true` en archivos locales, que la Web API no puede reproducir.
    #[serde(default)]
    pub is_local: bool,
}

impl TrackDto {
    pub fn into_domain(self) -> Option<Track> {
        if self.is_local {
            return None;
        }
        Some(Track {
            uri: uri(&self.uri)?,
            name: self.name,
            artists: artists(self.artists),
            album: self.album.and_then(SimplifiedAlbumDto::into_ref),
            duration: Duration::from_millis(self.duration_ms),
            explicit: self.explicit,
            playable: self.is_playable,
        })
    }

    /// Pistas de un álbum: no traen el álbum, se completa con el contexto.
    pub fn into_domain_with_album(self, album: &AlbumRef) -> Option<Track> {
        let mut t = self.into_domain()?;
        t.album.get_or_insert_with(|| album.clone());
        Some(t)
    }
}

#[derive(Debug, Deserialize)]
pub struct SavedTrackDto {
    pub track: Option<TrackDto>,
}

#[derive(Debug, Deserialize)]
pub struct SavedAlbumDto {
    pub album: SimplifiedAlbumDto,
}

#[derive(Debug, Deserialize)]
pub struct ArtistDto {
    pub uri: String,
    pub name: String,
    #[serde(default)]
    pub images: Vec<ImageDto>,
    #[serde(default)]
    pub genres: Vec<String>,
}

impl ArtistDto {
    pub fn into_domain(self) -> Option<Artist> {
        Some(Artist {
            uri: uri(&self.uri)?,
            name: self.name,
            artwork: artwork(self.images),
            genres: self.genres,
        })
    }
}

#[derive(Debug, Deserialize)]
pub struct OwnerDto {
    pub id: String,
    pub display_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PlaylistItemsRefDto {
    pub total: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct PlaylistDto {
    pub uri: String,
    pub name: String,
    pub description: Option<String>,
    pub owner: OwnerDto,
    #[serde(default)]
    pub images: Option<Vec<ImageDto>>,
    #[serde(default)]
    pub collaborative: bool,
    pub public: Option<bool>,
    pub snapshot_id: Option<String>,
    /// Desde febrero de 2026 el campo se llama `items`; se acepta `tracks`
    /// por compatibilidad con apps que conservan el formato anterior.
    #[serde(alias = "tracks")]
    pub items: Option<PlaylistItemsRefDto>,
}

impl PlaylistDto {
    pub fn into_domain(self) -> Option<Playlist> {
        Some(Playlist {
            uri: uri(&self.uri)?,
            name: self.name,
            description: self.description.filter(|d| !d.is_empty()),
            owner_id: self.owner.id,
            owner_name: self.owner.display_name,
            artwork: artwork(self.images.unwrap_or_default()),
            collaborative: self.collaborative,
            public: self.public,
            total_items: self.items.and_then(|i| i.total),
            snapshot_id: self.snapshot_id,
        })
    }
}

/// Elemento de playlist: `item` (formato 2026) o `track` (anterior).
#[derive(Debug, Deserialize)]
pub struct PlaylistItemDto {
    #[serde(alias = "track")]
    pub item: Option<PlayableDto>,
}

/// Canción o episodio dentro de una playlist o cola.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum PlayableDto {
    Track(TrackDto),
    Episode(EpisodeDto),
}

impl PlayableDto {
    pub fn into_track(self) -> Option<Track> {
        match self {
            Self::Track(t) => t.into_domain(),
            Self::Episode(_) => None,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct ShowRefDto {
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct EpisodeDto {
    pub uri: String,
    pub name: String,
    #[serde(default)]
    pub images: Vec<ImageDto>,
    pub duration_ms: u64,
    #[serde(default)]
    pub explicit: bool,
    pub release_date: Option<String>,
    pub show: Option<ShowRefDto>,
}

impl EpisodeDto {
    pub fn into_domain(self) -> Option<Episode> {
        Some(Episode {
            uri: uri(&self.uri)?,
            name: self.name,
            show_name: self.show.map(|s| s.name),
            artwork: artwork(self.images),
            duration: Duration::from_millis(self.duration_ms),
            explicit: self.explicit,
            release_date: self.release_date,
        })
    }
}

#[derive(Debug, Deserialize)]
pub struct ShowDto {
    pub uri: String,
    pub name: String,
    #[serde(default)]
    pub images: Vec<ImageDto>,
}

impl ShowDto {
    pub fn into_domain(self) -> Option<Show> {
        Some(Show {
            uri: uri(&self.uri)?,
            name: self.name,
            artwork: artwork(self.images),
        })
    }
}

#[derive(Debug, Deserialize)]
pub struct SavedShowDto {
    pub show: ShowDto,
}

#[derive(Debug, Deserialize)]
pub struct SavedEpisodeDto {
    pub episode: EpisodeDto,
}

#[derive(Debug, Deserialize)]
pub struct SearchDto {
    pub tracks: Option<PagingDto<TrackDto>>,
    pub albums: Option<PagingDto<SimplifiedAlbumDto>>,
    pub artists: Option<PagingDto<ArtistDto>>,
    pub playlists: Option<PagingDto<PlaylistDto>>,
    pub shows: Option<PagingDto<ShowDto>>,
    pub episodes: Option<PagingDto<EpisodeDto>>,
}

#[derive(Debug, Deserialize)]
pub struct FollowedArtistsDto {
    pub artists: CursorPagingDto<ArtistDto>,
}

#[derive(Debug, Deserialize)]
pub struct UserDto {
    pub id: String,
    pub display_name: Option<String>,
}

impl From<UserDto> for UserProfile {
    fn from(u: UserDto) -> Self {
        Self {
            id: u.id,
            display_name: u.display_name,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct ContextDto {
    pub uri: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PlayHistoryDto {
    pub track: TrackDto,
    pub played_at: String,
    pub context: Option<ContextDto>,
}

impl PlayHistoryDto {
    pub fn into_domain(self) -> Option<RecentlyPlayed> {
        Some(RecentlyPlayed {
            track: self.track.into_domain()?,
            played_at: self.played_at,
            context: self.context.and_then(|c| c.uri).and_then(|u| uri(&u)),
        })
    }
}

#[derive(Debug, Deserialize)]
pub struct DeviceDto {
    pub id: Option<String>,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub is_active: bool,
    #[serde(default)]
    pub is_restricted: bool,
    pub volume_percent: Option<u8>,
    #[serde(default)]
    pub supports_volume: bool,
}

impl From<DeviceDto> for Device {
    fn from(d: DeviceDto) -> Self {
        Self {
            id: d.id,
            name: d.name,
            kind: d.kind,
            is_active: d.is_active,
            is_restricted: d.is_restricted,
            volume_percent: d.volume_percent,
            supports_volume: d.supports_volume,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct DevicesDto {
    pub devices: Vec<DeviceDto>,
}

#[derive(Debug, Deserialize)]
pub struct ErrorEnvelope {
    pub error: ErrorBody,
}

#[derive(Debug, Deserialize)]
pub struct ErrorBody {
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct QuotaBody {
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SnapshotDto {
    pub snapshot_id: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playlist_items_accept_2026_and_legacy_shapes() {
        let new = r#"{"items":[{"added_at":"x","item":{"type":"track","uri":"spotify:track:a1","name":"A","duration_ms":1000,"artists":[{"uri":"spotify:artist:b2","name":"B"}]}},{"item":null},{"item":{"type":"episode","uri":"spotify:episode:e1","name":"E","duration_ms":5}}],"offset":0,"total":3,"next":null}"#;
        let page: PagingDto<PlaylistItemDto> = serde_json::from_str(new).unwrap();
        let page = page.into_page(|i| i.item.and_then(PlayableDto::into_track));
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].name, "A");
        assert_eq!(page.items[0].artist_line(), "B");
        assert!(!page.has_more);

        let legacy = r#"{"items":[{"track":{"type":"track","uri":"spotify:track:a1","name":"A","duration_ms":1000}}],"offset":0,"total":1,"next":"n"}"#;
        let page: PagingDto<PlaylistItemDto> = serde_json::from_str(legacy).unwrap();
        let page = page.into_page(|i| i.item.and_then(PlayableDto::into_track));
        assert_eq!(page.items.len(), 1);
        assert!(page.has_more);
    }

    #[test]
    fn local_files_and_bad_uris_are_skipped() {
        let local = r#"{"uri":"spotify:local:x:y:z:1","name":"L","duration_ms":1,"is_local":true}"#;
        let t: TrackDto = serde_json::from_str(local).unwrap();
        assert!(t.into_domain().is_none());
    }

    #[test]
    fn playlist_total_reads_items_or_tracks() {
        for key in ["items", "tracks"] {
            let json = format!(
                r#"{{"uri":"spotify:playlist:p1","name":"P","description":"","owner":{{"id":"me"}},"images":null,"public":true,"{key}":{{"total":42}}}}"#
            );
            let p: PlaylistDto = serde_json::from_str(&json).unwrap();
            let p = p.into_domain().unwrap();
            assert_eq!(p.total_items, Some(42));
            assert_eq!(p.description, None);
            assert!(p.artwork.is_empty());
        }
    }
}

/// `GET /me/player`: estado del dispositivo Spotify Connect activo.
#[derive(Debug, Deserialize)]
pub struct PlayerDto {
    pub device: Option<DeviceDto>,
    #[serde(default)]
    pub repeat_state: Option<String>,
    #[serde(default)]
    pub shuffle_state: bool,
    pub context: Option<ContextDto>,
    pub progress_ms: Option<u64>,
    #[serde(default)]
    pub is_playing: bool,
    pub item: Option<PlayableDto>,
    #[serde(default)]
    pub actions: ActionsDto,
}

/// La referencia describe `actions` como un objeto de prohibiciones; las
/// respuestas reales lo anidan en `disallows`. Se aceptan ambas formas.
#[derive(Debug, Default, Deserialize)]
pub struct ActionsDto {
    #[serde(default)]
    pub disallows: DisallowsDto,
    #[serde(flatten)]
    pub flat: DisallowsDto,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct DisallowsDto {
    pub pausing: bool,
    pub resuming: bool,
    pub seeking: bool,
    pub skipping_next: bool,
    pub skipping_prev: bool,
    pub toggling_repeat_context: bool,
    pub toggling_repeat_track: bool,
    pub toggling_shuffle: bool,
}

impl PlayableDto {
    pub fn into_now_playing(self) -> Option<NowPlaying> {
        match self {
            Self::Track(t) => {
                let t = t.into_domain()?;
                Some(NowPlaying {
                    artists: t.artists.iter().map(|a| a.name.clone()).collect(),
                    album: t.album.as_ref().map(|a| a.name.clone()),
                    artwork: t.album.map(|a| a.artwork).unwrap_or_default(),
                    uri: t.uri,
                    name: t.name,
                    duration: t.duration,
                    explicit: t.explicit,
                })
            }
            Self::Episode(e) => {
                let e = e.into_domain()?;
                Some(NowPlaying {
                    uri: e.uri,
                    name: e.name,
                    artists: e.show_name.into_iter().collect(),
                    album: None,
                    artwork: e.artwork,
                    duration: e.duration,
                    explicit: e.explicit,
                })
            }
        }
    }
}

impl PlayerDto {
    /// `sampled_at_unix_ms` es la hora local de la respuesta: el campo
    /// `timestamp` de la API marca el último cambio de estado, no la muestra
    /// de `progress_ms`.
    pub fn into_domain(self, sampled_at_unix_ms: i64) -> (Option<Device>, PlaybackState) {
        let d = &self.actions;
        let no = |f: fn(&DisallowsDto) -> bool| !(f(&d.disallows) || f(&d.flat));
        let actions = AvailableActions {
            pause: no(|x| x.pausing),
            resume: no(|x| x.resuming),
            seek: no(|x| x.seeking),
            skip_next: no(|x| x.skipping_next),
            skip_prev: no(|x| x.skipping_prev),
            add_to_queue: true,
            shuffle: no(|x| x.toggling_shuffle),
            repeat: no(|x| x.toggling_repeat_context) || no(|x| x.toggling_repeat_track),
        };
        let item = self.item.and_then(PlayableDto::into_now_playing);
        let status = match (&item, self.is_playing) {
            (None, _) => PlaybackStatus::Idle,
            (Some(_), true) => PlaybackStatus::Playing,
            (Some(_), false) => PlaybackStatus::Paused,
        };
        let position = self.progress_ms.map(|ms| PositionSync {
            position: Duration::from_millis(ms),
            at_unix_ms: sampled_at_unix_ms,
            speed: if self.is_playing { 1.0 } else { 0.0 },
        });
        let device: Option<Device> = self.device.map(Into::into);
        let state = PlaybackState {
            status,
            item,
            context: self.context.and_then(|c| c.uri).and_then(|u| uri(&u)),
            position,
            volume: device.as_ref().and_then(|d| d.volume_percent),
            shuffle: self.shuffle_state,
            repeat: match self.repeat_state.as_deref() {
                Some("track") => RepeatMode::Track,
                Some("context") => RepeatMode::Context,
                _ => RepeatMode::Off,
            },
            is_active: device.as_ref().is_some_and(|d| d.is_active),
            actions,
        };
        (device, state)
    }
}

/// `GET /me/player/queue`. Los elementos de tipo desconocido se omiten.
#[derive(Debug, Deserialize)]
pub struct QueueDto {
    pub currently_playing: Option<serde_json::Value>,
    #[serde(default)]
    pub queue: Vec<serde_json::Value>,
}

impl QueueDto {
    pub fn upcoming(self) -> Vec<NowPlaying> {
        self.queue
            .into_iter()
            .filter_map(|v| serde_json::from_value::<PlayableDto>(v).ok())
            .filter_map(PlayableDto::into_now_playing)
            .collect()
    }
}
