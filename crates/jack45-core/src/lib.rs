//! Dominio de Jack45.
//!
//! Este crate no conoce la interfaz gráfica, HTTP ni el motor de audio
//! concreto. Define los modelos musicales, los errores tipados, el sistema
//! de capacidades y el contrato [`playback::PlaybackEngine`].

pub mod capabilities;
pub mod error;
pub mod model;
pub mod playback;
pub mod uri;

pub use error::{Error, Result};
