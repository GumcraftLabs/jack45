//! Ícono de la app rasterizado desde el SVG oficial (`assets/brand`).

use resvg::tiny_skia::{Pixmap, Transform};

const SVG: &[u8] = include_bytes!("../../../assets/brand/icono-app.svg");

fn render(px: u32) -> Option<Pixmap> {
    let tree = resvg::usvg::Tree::from_data(SVG, &resvg::usvg::Options::default()).ok()?;
    let mut pixmap = Pixmap::new(px, px)?;
    let size = tree.size();
    let scale = px as f32 / size.width().max(size.height());
    resvg::render(
        &tree,
        Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Some(pixmap)
}

/// Píxeles RGBA sin premultiplicar, para el ícono de la ventana.
pub fn rgba(px: u32) -> Option<Vec<u8>> {
    let pixmap = render(px)?;
    Some(
        pixmap
            .pixels()
            .iter()
            .flat_map(|p| {
                let c = p.demultiply();
                [c.red(), c.green(), c.blue(), c.alpha()]
            })
            .collect(),
    )
}

/// PNG para el acceso directo de Linux.
#[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
pub fn png(px: u32) -> Option<Vec<u8>> {
    render(px)?.encode_png().ok()
}
