//! Sistema de diseño nativo de Jack45 sobre Iced.
//!
//! Este crate no hace peticiones de red ni conoce credenciales: solo
//! dibuja. La identidad visual viene de la skill `jack45-brand`.

pub mod copy;
pub mod icons;
pub mod loader;
pub mod svg_path;
pub mod theme;
pub mod widgets;

/// Besley Medium (OFL 1.1), empaquetada para no descargar fuentes al abrir.
pub const BESLEY_MEDIUM_TTF: &[u8] = include_bytes!("../../../assets/fonts/Besley-Medium.ttf");
