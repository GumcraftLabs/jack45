//! Sistema de capacidades.
//!
//! La interfaz solo muestra controles que la combinación actual de motor,
//! permisos OAuth y estado del dispositivo permite de verdad.

use std::collections::BTreeSet;

/// Scopes OAuth concedidos por el usuario.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scopes(BTreeSet<String>);

impl Scopes {
    pub fn parse(space_separated: &str) -> Self {
        Self(
            space_separated
                .split_whitespace()
                .map(str::to_owned)
                .collect(),
        )
    }

    pub fn has(&self, scope: &str) -> bool {
        self.0.contains(scope)
    }

    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }
}

/// Scopes que Jack45 solicita. Cada uno corresponde a una función visible.
pub const REQUESTED_SCOPES: &[&str] = &[
    "user-read-playback-state",
    "user-modify-playback-state",
    "user-read-currently-playing",
    "user-read-recently-played",
    "user-top-read",
    "user-library-read",
    "user-library-modify",
    "user-follow-read",
    "playlist-read-private",
    "playlist-read-collaborative",
    "playlist-modify-private",
    "playlist-modify-public",
];

/// Lo que el motor de reproducción activo sabe hacer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlaybackCapabilities {
    pub play_uri: bool,
    pub pause_resume: bool,
    pub seek: bool,
    pub skip: bool,
    pub volume: bool,
    pub shuffle: bool,
    pub repeat: bool,
    pub queue_read: bool,
    pub queue_add: bool,
    pub queue_reorder: bool,
    pub queue_remove: bool,
    pub crossfade: bool,
    pub normalization: bool,
    pub quality_select: bool,
}

/// Lo que los permisos OAuth habilitan en biblioteca y playlists.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LibraryCapabilities {
    pub read_saved: bool,
    pub modify_saved: bool,
    pub read_followed_artists: bool,
    pub read_playlists: bool,
    pub modify_playlists: bool,
    pub recently_played: bool,
    pub top_items: bool,
    pub remote_control: bool,
    pub read_playback: bool,
}

impl LibraryCapabilities {
    pub fn from_scopes(s: &Scopes) -> Self {
        Self {
            read_saved: s.has("user-library-read"),
            modify_saved: s.has("user-library-modify"),
            read_followed_artists: s.has("user-follow-read"),
            read_playlists: s.has("playlist-read-private"),
            modify_playlists: s.has("playlist-modify-private") && s.has("playlist-modify-public"),
            recently_played: s.has("user-read-recently-played"),
            top_items: s.has("user-top-read"),
            remote_control: s.has("user-modify-playback-state"),
            read_playback: s.has("user-read-playback-state"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_library_capabilities_from_scopes() {
        let all = Scopes::parse(&REQUESTED_SCOPES.join(" "));
        let caps = LibraryCapabilities::from_scopes(&all);
        assert!(caps.read_saved && caps.modify_saved && caps.modify_playlists);
        assert!(caps.remote_control && caps.read_playback);

        let partial = Scopes::parse("user-library-read playlist-modify-private");
        let caps = LibraryCapabilities::from_scopes(&partial);
        assert!(caps.read_saved);
        assert!(!caps.modify_saved);
        assert!(
            !caps.modify_playlists,
            "needs both public and private modify"
        );
        assert!(!caps.remote_control);
    }
}
