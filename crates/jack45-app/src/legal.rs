//! Acuerdo de uso, política de privacidad y licencias.
//!
//! El acuerdo y la política se muestran dentro de la app, y hay que
//! aceptarlos antes de conectar una cuenta: lo exigen los términos de Spotify
//! para desarrolladores, V.11 y V.12 (revisados el 2026-12-25).
//!
//! Las licencias de Jack45 y de todo lo ajeno que va dentro del ejecutable
//! van incrustadas para que acompañen siempre al programa. El asistente deja
//! una copia al instalar y Ajustes la abre con el editor de texto del sistema.
//! Los avisos de terceros los genera `scripts/avisos.py`.

use std::fs;
use std::path::{Path, PathBuf};

const MIT: &str = include_str!("../../../LICENSE-MIT");
const APACHE: &str = include_str!("../../../LICENSE-APACHE");
const BRAND: &str = include_str!("../../../MARCA.md");
const THIRD_PARTY: &str = include_str!("../../../assets/legal/avisos-de-terceros.txt");

/// Versión del acuerdo y de la política. Si cambia lo que dicen, se cambia
/// junto con la fecha de ambos textos, y Jack45 vuelve a pedir que se acepten.
pub const VERSION: &str = "2026-12-25";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegalDoc {
    Terms,
    Privacy,
}

impl LegalDoc {
    pub fn title(self) -> &'static str {
        match self {
            Self::Terms => "Acuerdo de uso",
            Self::Privacy => "Política de privacidad",
        }
    }

    /// Markdown con un párrafo por línea: título, secciones y listas, sin
    /// formato dentro del texto. Es lo que sabe mostrar `view/legal.rs`.
    pub fn text(self) -> &'static str {
        match self {
            Self::Terms => include_str!("../../../ACUERDO.md"),
            Self::Privacy => include_str!("../../../PRIVACIDAD.md"),
        }
    }
}

/// Dónde queda la copia de las licencias: junto al programa en Windows y en la carpeta de
/// documentación del usuario en el resto.
pub fn path() -> Result<PathBuf, String> {
    let base = directories::BaseDirs::new().ok_or("no encuentro tu carpeta personal")?;
    let dir = if cfg!(windows) {
        base.data_local_dir().join("Programs").join("Jack45")
    } else {
        base.data_dir().join("doc").join("jack45")
    };
    Ok(dir.join("LICENCIAS.txt"))
}

/// Escribe las licencias en `path`. Bloqueante.
pub fn write(path: &Path) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("no pude crear {} ({e})", dir.display()))?;
    }
    fs::write(path, text()).map_err(|e| format!("no pude escribir {} ({e})", path.display()))
}

/// Deja la copia al día y la abre. Bloqueante.
pub fn open() -> Result<(), String> {
    let path = path()?;
    write(&path)?;
    open::that_detached(&path).map_err(|e| format!("no pude abrir {} ({e})", path.display()))
}

fn text() -> String {
    format!(
        "LICENCIAS DE JACK45 {}\n\n\
         Puedes usar el código de Jack45 bajo la licencia MIT o la Apache-2.0, la que prefieras.\n\
         Después vienen las condiciones del nombre y el logo, y los avisos de terceros.\n\n\n\
         {MIT}\n\n{APACHE}\n\n{BRAND}\n\n{THIRD_PARTY}",
        env!("CARGO_PKG_VERSION"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La fecha de los dos textos es la versión que se acepta.
    #[test]
    fn agreement_and_policy_carry_the_accepted_version() {
        const MONTHS: [&str; 12] = [
            "enero",
            "febrero",
            "marzo",
            "abril",
            "mayo",
            "junio",
            "julio",
            "agosto",
            "septiembre",
            "octubre",
            "noviembre",
            "diciembre",
        ];
        let mut parts = VERSION.split('-').map(|n| n.parse::<usize>().unwrap());
        let (y, m, d) = (
            parts.next().unwrap(),
            parts.next().unwrap(),
            parts.next().unwrap(),
        );
        let date = format!("Vigente desde el {d} de {} de {y}.", MONTHS[m - 1]);
        for doc in [LegalDoc::Terms, LegalDoc::Privacy] {
            assert!(
                doc.text().contains(&date),
                "{}: falta «{date}»",
                doc.title()
            );
        }
    }

    /// Lo mínimo que exigen los términos de Spotify, V.11 y V.12.
    #[test]
    fn agreement_and_policy_cover_what_spotify_requires() {
        for part in [
            "tu propio Client ID",
            "obras derivadas",
            "ingeniería inversa",
            "comerciabilidad",
            "en nombre de Spotify",
            "no responden por el programa",
            "tercero beneficiario",
        ] {
            assert!(LegalDoc::Terms.text().contains(part), "falta «{part}»");
        }
        for part in [
            "## Qué datos usa",
            "## Con quién los comparte",
            "## Cookies",
            "## Cómo desconectar tu cuenta y borrar tus datos",
            "gumcraftlabs@gmail.com",
        ] {
            assert!(LegalDoc::Privacy.text().contains(part), "falta «{part}»");
        }
    }

    #[test]
    fn covers_jack45_and_what_it_ships() {
        let text = text();
        for part in [
            "MIT License",
            "Apache License",
            "Nombre y logo de Jack45",
            "SIL OPEN FONT LICENSE",
            "Mozilla Public License",
            "mingw-w64",
        ] {
            assert!(text.contains(part), "falta «{part}»");
        }
    }

    /// Cada dependencia directa de la app tiene que estar acreditada. El
    /// control completo es `scripts/avisos.py --check`.
    #[test]
    fn credits_every_direct_dependency() {
        let manifest = include_str!("../Cargo.toml");
        let mut shipped = false;
        for line in manifest.lines() {
            if line.starts_with('[') {
                shipped = line.ends_with("dependencies]")
                    && !line.contains("dev-")
                    && !line.contains("build-")
                    && !line.contains("macos");
                continue;
            }
            let Some((key, _)) = line.split_once('=') else {
                continue;
            };
            let name = key.trim().trim_end_matches(".workspace");
            if !shipped || name.starts_with('#') || name.starts_with("jack45-") {
                continue;
            }
            assert!(
                THIRD_PARTY.contains(&format!("\n{name} ")),
                "falta acreditar {name}: corre scripts/avisos.py"
            );
        }
    }
}
