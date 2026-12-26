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

use jack45_ui::copy::{self, Lang};

const MIT: &str = include_str!("../../../LICENSE-MIT");
const APACHE: &str = include_str!("../../../LICENSE-APACHE");
const THIRD_PARTY: &str = include_str!("../../../assets/legal/avisos-de-terceros.txt");

/// Versión del acuerdo y de la política. Si cambia lo que dicen, se cambia
/// junto con la fecha de ambos textos, y Jack45 vuelve a pedir que se acepten.
pub const VERSION: &str = "2026-12-26";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegalDoc {
    Terms,
    Privacy,
}

impl LegalDoc {
    pub fn title(self) -> &'static str {
        match self {
            Self::Terms => copy::t().legal.terms,
            Self::Privacy => copy::t().legal.privacy,
        }
    }

    /// Markdown con un párrafo por línea: título, secciones y listas, sin
    /// formato dentro del texto. Es lo que sabe mostrar `view/legal.rs`.
    pub fn text(self) -> &'static str {
        self.text_in(copy::lang())
    }

    pub fn text_in(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::Terms, Lang::Es) => include_str!("../../../ACUERDO.md"),
            (Self::Terms, Lang::En) => include_str!("../../../ACUERDO.en.md"),
            (Self::Privacy, Lang::Es) => include_str!("../../../PRIVACIDAD.md"),
            (Self::Privacy, Lang::En) => include_str!("../../../PRIVACIDAD.en.md"),
        }
    }
}

/// Dónde queda la copia de las licencias: junto al programa en Windows y en la carpeta de
/// documentación del usuario en el resto.
pub fn path() -> Result<PathBuf, String> {
    let base = directories::BaseDirs::new().ok_or(copy::t().install.no_home)?;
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
        fs::create_dir_all(dir).map_err(|e| (copy::t().install.create)(&dir.display(), &e))?;
    }
    fs::write(path, text(copy::lang())).map_err(|e| (copy::t().install.write)(&path.display(), &e))
}

/// Deja la copia al día y la abre. Bloqueante.
pub fn open() -> Result<(), String> {
    let path = path()?;
    write(&path)?;
    open::that_detached(&path).map_err(|e| (copy::t().install.open)(&path.display(), &e))
}

fn text(lang: Lang) -> String {
    let intro = (lang.texts().legal.licenses)(&env!("CARGO_PKG_VERSION"));
    let brand = match lang {
        Lang::Es => include_str!("../../../MARCA.md"),
        Lang::En => include_str!("../../../MARCA.en.md"),
    };
    format!("{intro}\n\n\n{MIT}\n\n{APACHE}\n\n{brand}\n\n{THIRD_PARTY}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La fecha de los dos textos es la versión que se acepta.
    #[test]
    fn agreement_and_policy_carry_the_accepted_version() {
        const MONTHS: [(&str, &str); 12] = [
            ("enero", "January"),
            ("febrero", "February"),
            ("marzo", "March"),
            ("abril", "April"),
            ("mayo", "May"),
            ("junio", "June"),
            ("julio", "July"),
            ("agosto", "August"),
            ("septiembre", "September"),
            ("octubre", "October"),
            ("noviembre", "November"),
            ("diciembre", "December"),
        ];
        let mut parts = VERSION.split('-').map(|n| n.parse::<usize>().unwrap());
        let (y, m, d) = (
            parts.next().unwrap(),
            parts.next().unwrap(),
            parts.next().unwrap(),
        );
        let (es, en) = MONTHS[m - 1];
        let dates = [
            (
                Lang::Es,
                format!("Vigente desde el {d} de {es} de {y}."),
                "vale el texto en español",
            ),
            (
                Lang::En,
                format!("In effect from {en} {d}, {y}."),
                "the Spanish text prevails",
            ),
        ];
        for doc in [LegalDoc::Terms, LegalDoc::Privacy] {
            for (lang, date, prevails) in &dates {
                let text = doc.text_in(*lang);
                assert!(text.contains(date), "{doc:?}: falta «{date}»");
                assert!(text.contains(prevails), "{doc:?}: falta «{prevails}»");
            }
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
            let text = LegalDoc::Terms.text_in(Lang::Es);
            assert!(text.contains(part), "falta «{part}»");
        }
        for part in [
            "your own Client ID",
            "derivative works",
            "reverse engineer",
            "merchantability",
            "on behalf of Spotify",
            "not responsible for the program",
            "third-party beneficiary",
        ] {
            let text = LegalDoc::Terms.text_in(Lang::En);
            assert!(text.contains(part), "falta «{part}»");
        }
        for part in [
            "## Qué datos usa",
            "## Con quién los comparte",
            "## Cookies",
            "## Cómo desconectar tu cuenta y borrar tus datos",
            "gumcraftlabs@gmail.com",
        ] {
            let text = LegalDoc::Privacy.text_in(Lang::Es);
            assert!(text.contains(part), "falta «{part}»");
        }
        for part in [
            "## What data it uses",
            "## Who it's shared with",
            "## Cookies",
            "## How to disconnect your account and delete your data",
            "gumcraftlabs@gmail.com",
        ] {
            let text = LegalDoc::Privacy.text_in(Lang::En);
            assert!(text.contains(part), "falta «{part}»");
        }
    }

    /// Las dos versiones tienen las mismas secciones y los mismos puntos.
    #[test]
    fn both_languages_have_the_same_shape() {
        let shape = |doc: LegalDoc, lang| -> Vec<&str> {
            doc.text_in(lang)
                .lines()
                .map(|l| match l {
                    "" => "",
                    l if l.starts_with("## ") => "sección",
                    l if l.starts_with("- ") => "punto",
                    _ => "texto",
                })
                .collect()
        };
        for doc in [LegalDoc::Terms, LegalDoc::Privacy] {
            assert_eq!(shape(doc, Lang::Es), shape(doc, Lang::En), "{doc:?}");
        }
    }

    #[test]
    fn covers_jack45_and_what_it_ships() {
        for (lang, brand) in [
            (Lang::Es, "Nombre y logo de Jack45"),
            (Lang::En, "Jack45 name and logo"),
        ] {
            let text = text(lang);
            for part in [
                "MIT License",
                "Apache License",
                brand,
                "SIL OPEN FONT LICENSE",
                "Mozilla Public License",
                "mingw-w64",
            ] {
                assert!(text.contains(part), "falta «{part}»");
            }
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
