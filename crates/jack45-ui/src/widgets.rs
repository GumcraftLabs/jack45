//! Componentes reutilizables: un solo lugar para cada patrón visual.

use std::ops::Range;

use iced::widget::{
    Space, button, canvas, column, container, image, row, scrollable, svg, text, tooltip,
};
use iced::{Alignment, Color, Element, Length, Theme};

use crate::icons::{self, Icon};
use crate::loader::{LoaderCanvas, Pose};
use crate::theme::{self, radius, role, size, space, type_scale};

/// Rango de filas a construir para una lista virtualizada: solo las
/// visibles más un margen. Con 10 000 filas se crean unas 25.
pub fn visible_range(
    len: usize,
    row_height: f32,
    offset_y: f32,
    viewport_height: f32,
    overscan: usize,
) -> Range<usize> {
    if len == 0 || row_height <= 0.0 {
        return 0..0;
    }
    let first = (offset_y.max(0.0) / row_height).floor() as usize;
    let count = (viewport_height.max(0.0) / row_height).ceil() as usize + 1;
    let start = first.saturating_sub(overscan).min(len);
    let end = (first + count + overscan).min(len);
    start..end
}

/// Desplazamiento de una lista virtualizada.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListViewport {
    pub offset_y: f32,
    pub height: f32,
}

impl Default for ListViewport {
    fn default() -> Self {
        Self {
            offset_y: 0.0,
            height: 800.0,
        }
    }
}

impl From<scrollable::Viewport> for ListViewport {
    fn from(v: scrollable::Viewport) -> Self {
        Self {
            offset_y: v.absolute_offset().y,
            height: v.bounds().height,
        }
    }
}

pub const OVERSCAN: usize = 6;

/// Lista virtualizada de filas de alto fijo: construye solo las filas
/// visibles y reserva el espacio del resto, así el costo no crece con el
/// largo de la lista.
pub fn virtual_list<'a, M: 'a>(
    id: &'static str,
    len: usize,
    row_height: f32,
    viewport: ListViewport,
    row: impl Fn(usize) -> Element<'a, M>,
    on_scroll: impl Fn(scrollable::Viewport) -> M + 'a,
) -> Element<'a, M> {
    let range = visible_range(
        len,
        row_height,
        viewport.offset_y,
        viewport.height,
        OVERSCAN,
    );
    let before = range.start as f32 * row_height;
    let after = (len - range.end) as f32 * row_height;
    let mut col = column![Space::new().height(before)];
    for i in range {
        col = col.push(container(row(i)).height(row_height));
    }
    col = col.push(Space::new().height(after));
    scrollable(col.padding([0.0, space::S]))
        .id(iced::widget::Id::new(id))
        .height(Length::Fill)
        .on_scroll(on_scroll)
        .style(theme::scroll)
        .into()
}

pub fn icon<'a>(i: Icon, px: f32, tint: Color) -> svg::Svg<'a, Theme> {
    svg(icons::handle(i))
        .width(px)
        .height(px)
        .style(move |_, _| svg::Style { color: Some(tint) })
}

/// Botón de ícono con zona de clic de 44 px y etiqueta visible al pasar
/// el cursor. Sin mensaje, queda deshabilitado (no oculto) para no mover
/// el resto de los controles.
pub fn icon_button<'a, M: Clone + 'a>(
    i: Icon,
    label: &'a str,
    on_press: Option<M>,
    active: bool,
) -> Element<'a, M> {
    let tint = match (&on_press, active) {
        (None, _) => role::disabled(),
        (Some(_), true) => role::accent(),
        (Some(_), false) => role::text_soft(),
    };
    let b = button(
        container(icon(i, size::ICON, tint))
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(size::HIT)
    .height(size::HIT)
    .padding(0)
    .style(theme::ghost_button)
    .on_press_maybe(on_press);
    tooltip(b, label_chip(label), tooltip::Position::Top)
        .gap(space::XS)
        .into()
}

fn label_chip<'a, M: 'a>(label: &'a str) -> Element<'a, M> {
    container(text(label).size(type_scale::CAPTION).color(role::text()))
        .padding([space::XS, space::S])
        .style(theme::panel)
        .into()
}

/// Carátula o su lugar vacío mientras se descarga. Si no es cuadrada se ve
/// entera y al centro: las normas de diseño de Spotify no permiten recortarla.
pub fn cover<'a, M: 'a>(handle: Option<&image::Handle>, px: f32) -> Element<'a, M> {
    let r = if px >= 120.0 {
        radius::COVER_LARGE
    } else {
        radius::COVER_SMALL
    };
    match handle {
        Some(h) => image(h.clone())
            .width(px)
            .height(px)
            .border_radius(r)
            .content_fit(iced::ContentFit::Contain)
            .into(),
        None => container(Space::new())
            .width(px)
            .height(px)
            .style(theme::cover_placeholder)
            .into(),
    }
}

pub fn explicit_badge<'a, M: 'a>() -> Element<'a, M> {
    container(text("E").size(10).font(theme::SYSTEM_SEMIBOLD))
        .padding([0, 4])
        .style(theme::explicit_badge)
        .into()
}

/// Título propio de Jack45 en Besley.
pub fn brand_title<'a, M: 'a>(s: impl text::IntoFragment<'a>, px: f32) -> Element<'a, M> {
    text(s)
        .font(theme::BESLEY)
        .size(px)
        .color(role::text())
        .into()
}

pub fn caption<'a>(s: impl text::IntoFragment<'a>) -> text::Text<'a, Theme> {
    text(s).size(type_scale::CAPTION).color(role::text_muted())
}

pub fn body<'a>(s: impl text::IntoFragment<'a>) -> text::Text<'a, Theme> {
    text(s).size(type_scale::BODY).color(role::text())
}

/// Loader de la marca. Con `pose = None` se muestra quieto (movimiento
/// reducido).
pub fn loader<'a, M: 'a>(pose: Option<Pose>, px: f32) -> Element<'a, M> {
    canvas(LoaderCanvas {
        pose: pose.unwrap_or(Pose::REST),
        color: role::loader(),
        background: role::background(),
    })
    .width(px)
    .height(px)
    .into()
}

/// Estado de carga: loader y frase de marca, centrados.
pub fn loading_state<'a, M: 'a>(pose: Option<Pose>) -> Element<'a, M> {
    container(
        column![loader(pose, 64.0), caption(crate::copy::t().common.loading)]
            .spacing(space::M)
            .align_x(Alignment::Center),
    )
    .center(Length::Fill)
    .into()
}

/// Estado vacío o de error: frase y una acción opcional.
pub fn message_state<'a, M: Clone + 'a>(
    message: &'a str,
    action: Option<(&'a str, M)>,
) -> Element<'a, M> {
    let mut col = column![
        text(message)
            .size(type_scale::BODY)
            .color(role::text_soft())
            .align_x(Alignment::Center)
    ]
    .spacing(space::L)
    .align_x(Alignment::Center)
    .max_width(420);
    if let Some((label, msg)) = action {
        col = col.push(
            button(
                text(label)
                    .size(type_scale::LABEL)
                    .font(theme::SYSTEM_SEMIBOLD),
            )
            .padding([space::M, space::XL])
            .style(theme::primary_button)
            .on_press(msg),
        );
    }
    container(col)
        .center(Length::Fill)
        .padding(space::XXL)
        .into()
}

/// Encabezado de sección (título propio de Jack45).
pub fn section<'a, M: 'a>(title: &'a str, content: Element<'a, M>) -> Element<'a, M> {
    column![brand_title(title, type_scale::SUBTITLE), content]
        .spacing(space::M)
        .into()
}

/// Ancho mínimo del logo completo según las normas de Spotify.
const SPOTIFY_LOGO_WIDTH: f32 = 70.0;
/// Espacio libre exigido: la mitad de la altura del ícono (19 px a este ancho).
const SPOTIFY_LOGO_CLEAR: f32 = 10.0;
/// Ícono solo, para cuando el logo completo no cabe. El mínimo es 21 px.
const SPOTIFY_ICON: f32 = 24.0;

/// Logo completo de Spotify. `logo` es el archivo oficial para el tema activo
/// (`assets/spotify/LEEME.md`).
pub fn spotify_logo<'a, M: 'a>(logo: Option<image::Handle>) -> Element<'a, M> {
    match logo {
        Some(h) => container(image(h).width(SPOTIFY_LOGO_WIDTH))
            .padding([SPOTIFY_LOGO_CLEAR, 0.0])
            .into(),
        None => Space::new().into(),
    }
}

/// Ícono de Spotify. Quien lo use deja 12 px libres alrededor: la mitad de su
/// altura.
pub fn spotify_icon<'a, M: 'a>(icon: Option<image::Handle>) -> Element<'a, M> {
    match icon {
        Some(h) => image(h).width(SPOTIFY_ICON).height(SPOTIFY_ICON).into(),
        None => Space::new().into(),
    }
}

/// Atribución requerida junto al contenido de Spotify.
pub fn spotify_attribution<'a, M: Clone + 'a>(
    logo: Option<image::Handle>,
    open: Option<M>,
) -> Element<'a, M> {
    let mark = spotify_logo(logo);
    let link = button(
        row![
            icon(Icon::External, 16.0, role::text_soft()),
            text(crate::copy::t().common.open_in_spotify).size(type_scale::CAPTION),
        ]
        .spacing(space::XS)
        .align_y(Alignment::Center),
    )
    .padding([space::XS, space::S])
    .style(theme::ghost_button)
    .on_press_maybe(open);
    row![mark, link]
        .spacing(space::M)
        .align_y(Alignment::Center)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtual_range_builds_only_visible_rows() {
        assert_eq!(visible_range(0, 56.0, 0.0, 800.0, 4), 0..0);
        assert_eq!(visible_range(10_000, 56.0, 0.0, 560.0, 4), 0..15);
        let r = visible_range(10_000, 56.0, 56.0 * 5000.0, 560.0, 4);
        assert_eq!(r, 4996..5015);
        assert!(r.len() < 30);
        assert_eq!(visible_range(20, 56.0, 56.0 * 18.0, 560.0, 4), 14..20);
        assert_eq!(visible_range(10, 56.0, -30.0, 560.0, 4), 0..10);
    }
}
