//! Incrusta el ícono oficial de Jack45 en el ejecutable de Windows.
//!
//! El `.ico` se genera aquí a partir de `assets/brand/icono-app.svg`, así que
//! el SVG sigue siendo la única fuente. Bajo 32 px la marca pide el símbolo
//! chico (sin cortes internos y con el bigote más grueso): se usa
//! `simbolo-chico-noche.svg` sobre el mismo cuadrado redondeado del ícono,
//! con la misma posición. No se dibuja nada nuevo.
//!
//! En Linux y macOS este script no hace nada: allí el ícono lo pone el
//! asistente de instalación (`src/install.rs`).

use std::path::{Path, PathBuf};
use std::{env, fs};

const ICON: &str = "../../assets/brand/icono-app.svg";
const SMALL_SYMBOL: &str = "../../assets/brand/simbolo-chico-noche.svg";
const SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];

fn main() -> Result<(), String> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ICON}");
    println!("cargo:rerun-if-changed={SMALL_SYMBOL}");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return Ok(());
    }
    let out = PathBuf::from(env::var("OUT_DIR").map_err(|e| e.to_string())?);
    let icon = read(ICON)?;
    let small = small_icon(&icon, &read(SMALL_SYMBOL)?)?;

    let mut images = Vec::new();
    for px in SIZES {
        let svg = if px < 32 { &small } else { &icon };
        images.push((px, render_png(svg, px)?));
    }
    let ico_path = out.join("jack45.ico");
    fs::write(&ico_path, ico(&images)).map_err(|e| e.to_string())?;

    let version = env::var("CARGO_PKG_VERSION").map_err(|e| e.to_string())?;
    let rc_path = out.join("jack45.rc");
    fs::write(&rc_path, resource_script(&ico_path, &version)).map_err(|e| e.to_string())?;
    embed_resource::compile(&rc_path, embed_resource::NONE)
        .manifest_optional()
        .map_err(|e| format!("no se pudo incrustar el ícono: {e}"))
}

fn read(path: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))
}

/// Ícono chico: el cuadrado y la posición de `icono-app.svg` con los trazos
/// del símbolo chico.
fn small_icon(icon: &str, small_symbol: &str) -> Result<String, String> {
    const GROUP: &str = "<g fill=\"#0B1B1A\">";
    let start = icon
        .find(GROUP)
        .ok_or("icono-app.svg cambió: falta el grupo del símbolo")?;
    let end = icon
        .rfind("</g></svg>")
        .ok_or("icono-app.svg cambió: falta el cierre del grupo")?;
    let s_start = small_symbol
        .find(GROUP)
        .ok_or("simbolo-chico-noche.svg cambió: falta el grupo del símbolo")?;
    let s_end = small_symbol
        .rfind("</svg>")
        .ok_or("simbolo-chico-noche.svg cambió: falta el cierre")?;
    Ok(format!(
        "{}{}{}",
        &icon[..start],
        &small_symbol[s_start..s_end],
        &icon[end..]
    ))
}

fn render_png(svg: &str, px: u32) -> Result<Vec<u8>, String> {
    let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default())
        .map_err(|e| e.to_string())?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(px, px).ok_or("tamaño de ícono inválido")?;
    let size = tree.size();
    let scale = px as f32 / size.width().max(size.height());
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    pixmap.encode_png().map_err(|e| e.to_string())
}

/// Archivo `.ico` con imágenes PNG (admitido desde Windows Vista).
fn ico(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(0u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend((images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len();
    for (px, png) in images {
        // 0 significa 256 en el directorio del .ico.
        let side = if *px >= 256 { 0 } else { *px as u8 };
        out.extend([side, side, 0, 0]);
        out.extend(1u16.to_le_bytes());
        out.extend(32u16.to_le_bytes());
        out.extend((png.len() as u32).to_le_bytes());
        out.extend((offset as u32).to_le_bytes());
        offset += png.len();
    }
    for (_, png) in images {
        out.extend(png);
    }
    out
}

fn resource_script(ico: &Path, version: &str) -> String {
    let ico = ico.display().to_string().replace('\\', "/");
    let mut parts = version
        .split('.')
        .map(|p| p.parse::<u16>().unwrap_or(0))
        .chain(std::iter::repeat(0));
    let (a, b, c) = (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    );
    // Solo ASCII: windres no garantiza la codificación de otros caracteres.
    format!(
        r#"1 ICON "{ico}"
1 VERSIONINFO
FILEVERSION {a},{b},{c},0
PRODUCTVERSION {a},{b},{c},0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "Jack45"
      VALUE "ProductName", "Jack45"
      VALUE "OriginalFilename", "jack45.exe"
      VALUE "FileVersion", "{version}"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    )
}
