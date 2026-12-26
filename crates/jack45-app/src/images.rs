//! Carátulas: descarga acotada, decodificación fuera del hilo de interfaz
//! y caché en memoria con presupuesto de bytes (LRU).
//!
//! Solo se guardan en memoria y mientras Jack45 está abierto: la política
//! de Spotify permite caché temporal y estrictamente necesaria.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use iced::widget::image::Handle;
use jack45_core::model::{Artwork, best_artwork};
use tokio::sync::Semaphore;

/// Descargas simultáneas como máximo.
const PARALLEL: usize = 4;
/// Ninguna carátula de Spotify pesa tanto; se corta para acotar memoria.
const MAX_BYTES: usize = 4 * 1024 * 1024;

/// Tamaños de uso: se pide la imagen más chica que cubra el doble del
/// tamaño en pantalla (pantallas de alta densidad) y se reduce a eso.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CoverSize {
    Row,
    Card,
    Large,
}

impl CoverSize {
    pub fn decode_px(self) -> u32 {
        match self {
            Self::Row => 96,
            Self::Card => 304,
            Self::Large => 640,
        }
    }

    fn request_px(self) -> u32 {
        match self {
            Self::Row => 64,
            Self::Card => 300,
            Self::Large => 640,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Key {
    pub url: String,
    pub size: CoverSize,
}

impl Key {
    pub fn for_artwork(images: &[Artwork], size: CoverSize) -> Option<Self> {
        best_artwork(images, size.request_px()).map(|a| Self {
            url: a.url.clone(),
            size,
        })
    }
}

#[derive(Debug, Clone)]
pub struct Decoded {
    pub handle: Handle,
    pub bytes: usize,
}

#[derive(Debug)]
struct Entry {
    handle: Handle,
    bytes: usize,
    used: u64,
}

#[derive(Debug)]
pub struct ImageCache {
    budget: usize,
    used_bytes: usize,
    clock: u64,
    entries: HashMap<Key, Entry>,
    pending: HashSet<Key>,
    failed: HashSet<Key>,
    permits: Arc<Semaphore>,
}

impl ImageCache {
    pub fn new(budget_mb: u32) -> Self {
        Self {
            budget: (budget_mb.max(8) as usize) * 1024 * 1024,
            used_bytes: 0,
            clock: 0,
            entries: HashMap::new(),
            pending: HashSet::new(),
            failed: HashSet::new(),
            permits: Arc::new(Semaphore::new(PARALLEL)),
        }
    }

    pub fn get(&self, key: &Key) -> Option<&Handle> {
        self.entries.get(key).map(|e| &e.handle)
    }

    pub fn get_for(&self, images: &[Artwork], size: CoverSize) -> Option<&Handle> {
        Key::for_artwork(images, size).and_then(|k| self.get(&k))
    }

    /// Marca como recientes las claves visibles y devuelve las que hay
    /// que descargar.
    pub fn want(&mut self, keys: impl IntoIterator<Item = Key>) -> Vec<Key> {
        let mut fetch = Vec::new();
        for k in keys {
            self.clock += 1;
            if let Some(e) = self.entries.get_mut(&k) {
                e.used = self.clock;
            } else if !self.pending.contains(&k) && !self.failed.contains(&k) {
                self.pending.insert(k.clone());
                fetch.push(k);
            }
        }
        fetch
    }

    pub fn insert(&mut self, key: Key, decoded: Decoded) {
        self.pending.remove(&key);
        self.clock += 1;
        self.used_bytes += decoded.bytes;
        if let Some(old) = self.entries.insert(
            key,
            Entry {
                handle: decoded.handle,
                bytes: decoded.bytes,
                used: self.clock,
            },
        ) {
            self.used_bytes -= old.bytes;
        }
        self.evict();
    }

    pub fn fail(&mut self, key: Key) {
        self.pending.remove(&key);
        self.failed.insert(key);
    }

    pub fn used_bytes(&self) -> usize {
        self.used_bytes
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.pending.clear();
        self.failed.clear();
        self.used_bytes = 0;
    }

    fn evict(&mut self) {
        while self.used_bytes > self.budget {
            let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, e)| e.used)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            if let Some(e) = self.entries.remove(&oldest) {
                self.used_bytes -= e.bytes;
            }
        }
    }

    pub fn permits(&self) -> Arc<Semaphore> {
        self.permits.clone()
    }
}

/// Descarga y decodifica una carátula. La decodificación corre en un hilo
/// de bloqueo, nunca en el de la interfaz.
pub async fn fetch(
    http: reqwest::Client,
    permits: Arc<Semaphore>,
    key: Key,
) -> Result<Decoded, String> {
    let _permit = permits.acquire_owned().await.map_err(|e| e.to_string())?;
    let resp = http
        .get(&key.url)
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    if bytes.len() > MAX_BYTES {
        return Err("imagen demasiado grande".into());
    }
    let px = key.size.decode_px();
    tokio::task::spawn_blocking(move || decode(&bytes, px))
        .await
        .map_err(|e| e.to_string())?
}

pub fn decode(bytes: &[u8], px: u32) -> Result<Decoded, String> {
    let img = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
    let img = if img.width() > px || img.height() > px {
        img.thumbnail(px, px)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let raw = rgba.into_raw();
    let bytes = raw.len();
    Ok(Decoded {
        handle: Handle::from_rgba(w, h, raw),
        bytes,
    })
}

/// Una marca de Spotify en sus dos colores: negro y blanco.
type Mark = LazyLock<[Option<Handle>; 2]>;

static SPOTIFY_LOGO: Mark = LazyLock::new(|| {
    [
        mark(include_bytes!("../../../assets/spotify/logo-negro.png")),
        mark(include_bytes!("../../../assets/spotify/logo-blanco.png")),
    ]
});
static SPOTIFY_ICON: Mark = LazyLock::new(|| {
    [
        mark(include_bytes!("../../../assets/spotify/icono-negro.png")),
        mark(include_bytes!("../../../assets/spotify/icono-blanco.png")),
    ]
});

fn mark(png: &[u8]) -> Option<Handle> {
    decode(png, u32::MAX).ok().map(|d| d.handle)
}

/// La versión para el tema activo: blanca sobre oscuro, negra sobre claro.
/// Las normas de Spotify no admiten el verde sobre los fondos de Jack45.
fn for_theme([black, white]: &[Option<Handle>; 2]) -> Option<Handle> {
    match jack45_ui::theme::mode() {
        jack45_ui::theme::Mode::Dark => white.clone(),
        jack45_ui::theme::Mode::Light => black.clone(),
    }
}

/// Logo oficial de Spotify, completo.
pub fn spotify_logo() -> Option<Handle> {
    for_theme(&SPOTIFY_LOGO)
}

/// Ícono oficial de Spotify, para donde el logo completo no cabe.
pub fn spotify_icon() -> Option<Handle> {
    for_theme(&SPOTIFY_ICON)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spotify_marks_are_embedded_at_twice_their_size() {
        for (marks, size) in [(&*SPOTIFY_LOGO, (140, 38)), (&*SPOTIFY_ICON, (48, 48))] {
            for m in marks {
                let Some(Handle::Rgba { width, height, .. }) = m else {
                    panic!("marca ilegible");
                };
                assert_eq!((*width, *height), size);
            }
        }
    }

    fn key(n: u32) -> Key {
        Key {
            url: format!("https://i.scdn.co/image/{n}"),
            size: CoverSize::Row,
        }
    }

    fn decoded(bytes: usize) -> Decoded {
        Decoded {
            handle: Handle::from_rgba(1, 1, vec![0u8; 4]),
            bytes,
        }
    }

    #[test]
    fn evicts_least_recently_used_within_budget() {
        let mut c = ImageCache::new(8);
        let mb = 1024 * 1024;
        for n in 0..8 {
            assert_eq!(c.want([key(n)]).len(), 1);
            c.insert(key(n), decoded(mb));
        }
        assert_eq!(c.used_bytes(), 8 * mb);
        // Se usa la 0 de nuevo: la siguiente en salir es la 1.
        assert!(c.want([key(0)]).is_empty());
        c.want([key(8)]);
        c.insert(key(8), decoded(mb));
        assert!(c.used_bytes() <= 8 * mb);
        assert!(c.get(&key(0)).is_some());
        assert!(c.get(&key(1)).is_none());
    }

    #[test]
    fn pending_and_failed_are_not_requested_twice() {
        let mut c = ImageCache::new(8);
        assert_eq!(c.want([key(1), key(1)]).len(), 1);
        c.fail(key(1));
        assert!(c.want([key(1)]).is_empty());
    }

    #[test]
    fn decodes_and_downscales_png() {
        let mut png = Vec::new();
        let img = image::RgbaImage::from_pixel(300, 300, image::Rgba([1, 2, 3, 255]));
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let d = decode(&png, 96).unwrap();
        assert_eq!(d.bytes, 96 * 96 * 4);
    }
}
