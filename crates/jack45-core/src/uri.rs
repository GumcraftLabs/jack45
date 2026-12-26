//! URIs de Spotify (`spotify:<tipo>:<id>`).

use std::fmt;

use serde::{Deserialize, Serialize};

/// Tipo de contenido referenciado por una URI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Track,
    Album,
    Artist,
    Playlist,
    Show,
    Episode,
    Audiobook,
}

impl ItemKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Track => "track",
            Self::Album => "album",
            Self::Artist => "artist",
            Self::Playlist => "playlist",
            Self::Show => "show",
            Self::Episode => "episode",
            Self::Audiobook => "audiobook",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "track" => Self::Track,
            "album" => Self::Album,
            "artist" => Self::Artist,
            "playlist" => Self::Playlist,
            "show" => Self::Show,
            "episode" => Self::Episode,
            "audiobook" => Self::Audiobook,
            _ => return None,
        })
    }
}

/// URI validada de Spotify.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SpotifyUri {
    kind: ItemKind,
    id: String,
}

/// La cadena no es una URI de Spotify reconocida.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("URI de Spotify no válida")]
pub struct InvalidUri;

impl SpotifyUri {
    pub fn new(kind: ItemKind, id: impl Into<String>) -> Result<Self, InvalidUri> {
        let id = id.into();
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(InvalidUri);
        }
        Ok(Self { kind, id })
    }

    pub fn parse(s: &str) -> Result<Self, InvalidUri> {
        let mut parts = s.split(':');
        match (parts.next(), parts.next(), parts.next(), parts.next()) {
            (Some("spotify"), Some(kind), Some(id), None) => {
                Self::new(ItemKind::parse(kind).ok_or(InvalidUri)?, id)
            }
            _ => Err(InvalidUri),
        }
    }

    pub fn kind(&self) -> ItemKind {
        self.kind
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// Enlace público para «Abrir en Spotify».
    pub fn open_url(&self) -> String {
        format!(
            "https://open.spotify.com/{}/{}",
            self.kind.as_str(),
            self.id
        )
    }
}

impl fmt::Display for SpotifyUri {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "spotify:{}:{}", self.kind.as_str(), self.id)
    }
}

impl TryFrom<String> for SpotifyUri {
    type Error = InvalidUri;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<SpotifyUri> for String {
    fn from(value: SpotifyUri) -> Self {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats_round_trip() {
        let uri = SpotifyUri::parse("spotify:track:2fFlmlePz9hrVMv4LvdQxN").unwrap();
        assert_eq!(uri.kind(), ItemKind::Track);
        assert_eq!(uri.id(), "2fFlmlePz9hrVMv4LvdQxN");
        assert_eq!(uri.to_string(), "spotify:track:2fFlmlePz9hrVMv4LvdQxN");
        assert_eq!(
            uri.open_url(),
            "https://open.spotify.com/track/2fFlmlePz9hrVMv4LvdQxN"
        );
    }

    #[test]
    fn rejects_malformed_uris() {
        for bad in [
            "",
            "spotify:track:",
            "spotify:song:abc",
            "spotify:track:a/b",
            "https://open.spotify.com/track/abc",
            "spotify:track:abc:extra",
        ] {
            assert_eq!(SpotifyUri::parse(bad), Err(InvalidUri), "{bad}");
        }
    }

    #[test]
    fn converts_to_and_from_string() {
        let uri = SpotifyUri::new(ItemKind::Album, "abc123").unwrap();
        let s = String::from(uri.clone());
        assert_eq!(s, "spotify:album:abc123");
        assert_eq!(SpotifyUri::try_from(s).unwrap(), uri);
    }
}
