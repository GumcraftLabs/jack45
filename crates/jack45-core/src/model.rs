//! Modelos musicales propios de Jack45.
//!
//! Son independientes de los DTO de Spotify Web API y de los mensajes de
//! Spotify Soloist: cada integración los traduce a estos tipos.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::uri::SpotifyUri;

/// Imagen remota (carátula, foto de artista o portada de playlist).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artwork {
    pub url: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

/// Elige la imagen más pequeña que cubra `min_px` de ancho, para no
/// descargar ni decodificar resolución que no se va a mostrar.
pub fn best_artwork(images: &[Artwork], min_px: u32) -> Option<&Artwork> {
    let sized = images
        .iter()
        .filter(|i| i.width.is_some_and(|w| w >= min_px))
        .min_by_key(|i| i.width.unwrap_or(u32::MAX));
    sized
        .or_else(|| images.iter().max_by_key(|i| i.width.unwrap_or(0)))
        .or_else(|| images.first())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtistRef {
    pub uri: SpotifyUri,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlbumRef {
    pub uri: SpotifyUri,
    pub name: String,
    pub artwork: Vec<Artwork>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub uri: SpotifyUri,
    pub name: String,
    pub artists: Vec<ArtistRef>,
    pub album: Option<AlbumRef>,
    pub duration: Duration,
    pub explicit: bool,
    /// `None` cuando la API no informa disponibilidad.
    pub playable: Option<bool>,
}

impl Track {
    pub fn artist_line(&self) -> String {
        join_names(self.artists.iter().map(|a| a.name.as_str()))
    }
}

pub fn join_names<'a>(names: impl Iterator<Item = &'a str>) -> String {
    names.collect::<Vec<_>>().join(", ")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlbumType {
    Album,
    Single,
    Compilation,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Album {
    pub uri: SpotifyUri,
    pub name: String,
    pub artists: Vec<ArtistRef>,
    pub artwork: Vec<Artwork>,
    pub album_type: AlbumType,
    pub release_date: Option<String>,
    pub total_tracks: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artist {
    pub uri: SpotifyUri,
    pub name: String,
    pub artwork: Vec<Artwork>,
    pub genres: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playlist {
    pub uri: SpotifyUri,
    pub name: String,
    pub description: Option<String>,
    pub owner_id: String,
    pub owner_name: Option<String>,
    pub artwork: Vec<Artwork>,
    pub collaborative: bool,
    pub public: Option<bool>,
    pub total_items: Option<u32>,
    pub snapshot_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Show {
    pub uri: SpotifyUri,
    pub name: String,
    pub artwork: Vec<Artwork>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Episode {
    pub uri: SpotifyUri,
    pub name: String,
    pub show_name: Option<String>,
    pub artwork: Vec<Artwork>,
    pub duration: Duration,
    pub explicit: bool,
    pub release_date: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserProfile {
    pub id: String,
    pub display_name: Option<String>,
}

/// Una página de resultados paginados.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub offset: u32,
    pub total: u32,
    pub has_more: bool,
}

impl<T> Page<T> {
    pub fn next_offset(&self) -> Option<u32> {
        self.has_more
            .then(|| self.offset + u32::try_from(self.items.len()).unwrap_or(u32::MAX))
    }
}

/// Resultados de búsqueda agrupados por tipo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchResults {
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
    pub playlists: Vec<Playlist>,
    pub shows: Vec<Show>,
    pub episodes: Vec<Episode>,
}

impl SearchResults {
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
            && self.albums.is_empty()
            && self.artists.is_empty()
            && self.playlists.is_empty()
            && self.shows.is_empty()
            && self.episodes.is_empty()
    }
}

/// Reproducción reciente con su marca temporal ISO 8601.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentlyPlayed {
    pub track: Track,
    pub played_at: String,
    pub context: Option<SpotifyUri>,
}

/// Dispositivo de Spotify Connect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub id: Option<String>,
    pub name: String,
    pub kind: String,
    pub is_active: bool,
    pub is_restricted: bool,
    pub volume_percent: Option<u8>,
    pub supports_volume: bool,
}

/// Formatea una duración como `m:ss` o `h:mm:ss`.
pub fn format_duration(d: Duration) -> String {
    let secs = d.as_secs();
    let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn art(w: Option<u32>) -> Artwork {
        Artwork {
            url: format!("u{w:?}"),
            width: w,
            height: w,
        }
    }

    #[test]
    fn picks_smallest_artwork_that_covers_target() {
        let imgs = [art(Some(640)), art(Some(300)), art(Some(64))];
        assert_eq!(best_artwork(&imgs, 56).unwrap().width, Some(64));
        assert_eq!(best_artwork(&imgs, 120).unwrap().width, Some(300));
        assert_eq!(best_artwork(&imgs, 1000).unwrap().width, Some(640));
        assert_eq!(best_artwork(&[art(None)], 64).unwrap().width, None);
        assert!(best_artwork(&[], 64).is_none());
    }

    #[test]
    fn formats_durations() {
        assert_eq!(format_duration(Duration::from_secs(0)), "0:00");
        assert_eq!(format_duration(Duration::from_secs(195)), "3:15");
        assert_eq!(format_duration(Duration::from_secs(3725)), "1:02:05");
    }

    #[test]
    fn page_next_offset() {
        let p = Page {
            items: vec![1, 2, 3],
            offset: 50,
            total: 100,
            has_more: true,
        };
        assert_eq!(p.next_offset(), Some(53));
        let last = Page {
            has_more: false,
            ..p
        };
        assert_eq!(last.next_offset(), None);
    }
}
