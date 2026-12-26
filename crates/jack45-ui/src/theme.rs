//! Tokens de diseño de Jack45 y estilos de widgets.
//!
//! Única fuente de colores, espaciados, radios y tamaños tipográficos de la
//! interfaz. Ningún widget define colores por su cuenta.
//! Fuente de verdad visual: skill `jack45-brand`. Ver docs/design.md.

use iced::widget::{button, checkbox, container, scrollable, text_input};
use iced::{Background, Border, Color, Font, Theme, border, font};

/// Paleta oficial.
pub mod color {
    use iced::Color;

    pub const NOCHE: Color = Color::from_rgb8(0x0B, 0x1B, 0x1A);
    pub const TELON: Color = Color::from_rgb8(0x14, 0x30, 0x2D);
    pub const PINO: Color = Color::from_rgb8(0x1F, 0x5F, 0x57);
    pub const NIEBLA: Color = Color::from_rgb8(0x7F, 0xA8, 0xA1);
    pub const LUNA: Color = Color::from_rgb8(0x6F, 0xDC, 0xC6);
    pub const BRUMA: Color = Color::from_rgb8(0xD5, 0xE6, 0xE1);
    pub const ESCARCHA: Color = Color::from_rgb8(0xF4, 0xF8, 0xF6);
    pub const AMBAR: Color = Color::from_rgb8(0xE9, 0xA0, 0x5B);
}

/// Tema de la interfaz: oscuro (el de la app) o claro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Dark,
    Light,
}

/// Modo activo. Es una preferencia de pantalla de todo el proceso: la app
/// lo fija al iniciar y al cambiarlo en Ajustes, y las vistas lo leen al
/// redibujar. Así `role::text()` sirve igual dentro y fuera de un estilo.
static MODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_mode(mode: Mode) {
    MODE.store(mode == Mode::Light, std::sync::atomic::Ordering::Relaxed);
}

pub fn mode() -> Mode {
    if MODE.load(std::sync::atomic::Ordering::Relaxed) {
        Mode::Light
    } else {
        Mode::Dark
    }
}

/// Roles semánticos. Cada función devuelve el color del modo activo.
///
/// - Oscuro: Noche de fondo, Telón en paneles, Escarcha en texto y Luna de
///   acento.
/// - Claro (skill `jack45-brand`): Escarcha de fondo, Bruma en paneles,
///   Noche en texto y Pino en texto secundario, enlaces, botones y progreso.
///   Luna no contrasta sobre claro, así que solo aparece como ícono sobre
///   Noche: el botón de reproducir es Noche con ícono Luna. Niebla nunca es
///   texto sobre claro.
pub mod role {
    use super::color::*;
    use super::{Mode, mode};
    use iced::Color;

    struct Roles {
        background: Color,
        surface: Color,
        text: Color,
        text_soft: Color,
        text_muted: Color,
        accent: Color,
        on_accent: Color,
        accent_hover: Color,
        disabled: Color,
        warning: Color,
        on_warning: Color,
        line: Color,
        selection: Color,
        hover: Color,
        scroller: Color,
        scroller_hover: Color,
        nav_selected: Color,
        track: Color,
        play: Color,
        on_play: Color,
        play_icon: Color,
        play_hover: Color,
        placeholder: Color,
        loader: Color,
        scrim: Color,
    }

    const DARK: Roles = Roles {
        background: NOCHE,
        surface: TELON,
        text: ESCARCHA,
        text_soft: BRUMA,
        text_muted: NIEBLA,
        accent: LUNA,
        on_accent: NOCHE,
        accent_hover: BRUMA,
        disabled: PINO,
        warning: AMBAR,
        on_warning: NOCHE,
        line: PINO,
        selection: PINO,
        hover: PINO,
        scroller: PINO,
        scroller_hover: NIEBLA,
        nav_selected: PINO,
        track: PINO,
        play: LUNA,
        on_play: NOCHE,
        play_icon: NOCHE,
        play_hover: BRUMA,
        placeholder: PINO,
        loader: LUNA,
        scrim: Color { a: 0.72, ..NOCHE },
    };

    const LIGHT: Roles = Roles {
        background: ESCARCHA,
        surface: BRUMA,
        text: NOCHE,
        text_soft: PINO,
        text_muted: PINO,
        accent: PINO,
        on_accent: ESCARCHA,
        accent_hover: NOCHE,
        disabled: NIEBLA,
        warning: AMBAR,
        on_warning: NOCHE,
        line: PINO,
        selection: NIEBLA,
        hover: NIEBLA,
        scroller: NIEBLA,
        scroller_hover: PINO,
        nav_selected: ESCARCHA,
        track: NIEBLA,
        play: NOCHE,
        on_play: ESCARCHA,
        play_icon: LUNA,
        play_hover: TELON,
        placeholder: NIEBLA,
        loader: NOCHE,
        scrim: Color { a: 0.32, ..NOCHE },
    };

    fn get() -> &'static Roles {
        match mode() {
            Mode::Dark => &DARK,
            Mode::Light => &LIGHT,
        }
    }

    /// Fondo de la app.
    pub fn background() -> Color {
        get().background
    }
    /// Paneles y tarjetas.
    pub fn surface() -> Color {
        get().surface
    }
    pub fn text() -> Color {
        get().text
    }
    pub fn text_soft() -> Color {
        get().text_soft
    }
    /// Texto secundario: subtítulos, duraciones, notas.
    pub fn text_muted() -> Color {
        get().text_muted
    }
    /// Selección, foco, progreso y botones principales.
    pub fn accent() -> Color {
        get().accent
    }
    pub fn on_accent() -> Color {
        get().on_accent
    }
    pub fn accent_hover() -> Color {
        get().accent_hover
    }
    pub fn disabled() -> Color {
        get().disabled
    }
    pub fn warning() -> Color {
        get().warning
    }
    pub fn on_warning() -> Color {
        get().on_warning
    }
    /// Bordes y separadores.
    pub fn line() -> Color {
        get().line
    }
    pub fn selection() -> Color {
        get().selection
    }
    /// Fondo de un chip bajo el cursor.
    pub fn hover() -> Color {
        get().hover
    }
    pub fn scroller() -> Color {
        get().scroller
    }
    pub fn scroller_hover() -> Color {
        get().scroller_hover
    }
    /// Fondo del elemento de navegación seleccionado.
    pub fn nav_selected() -> Color {
        get().nav_selected
    }
    /// Riel vacío de barras de progreso y deslizadores.
    pub fn track() -> Color {
        get().track
    }
    /// Botón de reproducir: fondo, texto e ícono.
    pub fn play() -> Color {
        get().play
    }
    pub fn on_play() -> Color {
        get().on_play
    }
    pub fn play_icon() -> Color {
        get().play_icon
    }
    pub fn play_hover() -> Color {
        get().play_hover
    }
    /// Carátula que todavía no llega.
    pub fn placeholder() -> Color {
        get().placeholder
    }
    pub fn loader() -> Color {
        get().loader
    }
    /// Velo detrás del menú contextual.
    pub fn scrim() -> Color {
        get().scrim
    }
}

/// Espaciado en múltiplos de 4 px.
pub mod space {
    pub const XS: f32 = 4.0;
    pub const S: f32 = 8.0;
    pub const M: f32 = 12.0;
    pub const L: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const XXL: f32 = 32.0;
}

/// Radios de esquina de la marca.
pub mod radius {
    pub const CONTROL: f32 = 8.0;
    pub const CARD: f32 = 12.0;
    pub const PLAY: f32 = 18.0;
    pub const COVER_SMALL: f32 = 4.0;
    pub const COVER_LARGE: f32 = 8.0;
}

/// Tamaños tipográficos (px) e interlíneas.
pub mod type_scale {
    pub const DISPLAY: f32 = 56.0;
    pub const TITLE: f32 = 28.0;
    pub const SUBTITLE: f32 = 20.0;
    pub const BODY: f32 = 15.0;
    pub const LABEL: f32 = 15.0;
    pub const CAPTION: f32 = 13.0;
}

/// Medidas de interacción y de componentes.
pub mod size {
    /// Zona de clic mínima.
    pub const HIT: f32 = 44.0;
    pub const ROW: f32 = 56.0;
    pub const ROW_COVER: f32 = 40.0;
    pub const SIDEBAR: f32 = 232.0;
    pub const QUEUE: f32 = 320.0;
    pub const PLAYER_BAR: f32 = 88.0;
    pub const ICON: f32 = 20.0;
    pub const CARD_COVER: f32 = 152.0;
    pub const NOW_PLAYING_COVER: f32 = 320.0;
}

/// Besley solo para títulos propios de Jack45, nunca para contenido musical.
pub const BESLEY: Font = Font {
    family: font::Family::Name("Besley"),
    weight: font::Weight::Medium,
    ..Font::DEFAULT
};

/// Énfasis con la fuente del sistema. Se usa negrita: muchas fuentes de
/// sistema no traen peso 600 y la búsqueda caía en Besley.
pub const SYSTEM_SEMIBOLD: Font = Font {
    family: font::Family::SansSerif,
    weight: font::Weight::Bold,
    ..Font::DEFAULT
};

static DARK_THEME: std::sync::LazyLock<Theme> =
    std::sync::LazyLock::new(|| build_theme(Mode::Dark));
static LIGHT_THEME: std::sync::LazyLock<Theme> =
    std::sync::LazyLock::new(|| build_theme(Mode::Light));

fn build_theme(mode: Mode) -> Theme {
    let (name, background, text, primary) = match mode {
        Mode::Dark => ("Jack45 oscuro", color::NOCHE, color::ESCARCHA, color::LUNA),
        Mode::Light => ("Jack45 claro", color::ESCARCHA, color::NOCHE, color::PINO),
    };
    Theme::custom(
        name.to_string(),
        iced::theme::Palette {
            background,
            text,
            primary,
            success: primary,
            warning: color::AMBAR,
            danger: color::AMBAR,
        },
    )
}

/// Tema de Iced del modo activo (para los widgets sin estilo propio).
pub fn theme() -> Theme {
    match mode() {
        Mode::Dark => DARK_THEME.clone(),
        Mode::Light => LIGHT_THEME.clone(),
    }
}

// ---- Contenedores ----

pub fn app_background(_: &Theme) -> container::Style {
    container::Style {
        background: Some(role::background().into()),
        text_color: Some(role::text()),
        ..container::Style::default()
    }
}

/// Panel lateral o tarjeta: Telón sobre Noche, sin sombra.
pub fn panel(_: &Theme) -> container::Style {
    container::Style {
        background: Some(role::surface().into()),
        border: border::rounded(radius::CARD),
        text_color: Some(role::text()),
        ..container::Style::default()
    }
}

pub fn cover_placeholder(_: &Theme) -> container::Style {
    container::Style {
        background: Some(role::placeholder().into()),
        border: border::rounded(radius::COVER_SMALL),
        ..container::Style::default()
    }
}

/// Aviso que pide atención: Ámbar con texto Noche. Uno por pantalla.
pub fn warning_notice(_: &Theme) -> container::Style {
    container::Style {
        background: Some(role::warning().into()),
        border: border::rounded(radius::CONTROL),
        text_color: Some(role::on_warning()),
        ..container::Style::default()
    }
}

pub fn info_notice(_: &Theme) -> container::Style {
    container::Style {
        background: Some(role::surface().into()),
        border: Border {
            color: role::line(),
            width: 1.0,
            radius: radius::CONTROL.into(),
        },
        text_color: Some(role::text()),
        ..container::Style::default()
    }
}

/// Insignia de contenido explícito: forma y letra, no solo color.
pub fn explicit_badge(_: &Theme) -> container::Style {
    container::Style {
        background: Some(role::text_muted().into()),
        border: border::rounded(2.0),
        text_color: Some(role::background()),
        ..container::Style::default()
    }
}

// ---- Botones ----

fn focus_border(status: button::Status) -> Border {
    // Iced no expone un estado de foco para botones: el estado presionado
    // y el de hover llevan un borde visible para no depender del color.
    match status {
        button::Status::Pressed => Border {
            color: role::accent(),
            width: 2.0,
            radius: radius::CONTROL.into(),
        },
        _ => border::rounded(radius::CONTROL),
    }
}

/// Botón de reproducir, esquinas de 18 px: Luna con ícono Noche en oscuro;
/// Noche con ícono Luna en claro.
pub fn play_button(_: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => role::play_hover(),
        button::Status::Disabled => role::disabled(),
        button::Status::Active => role::play(),
    };
    button::Style {
        background: Some(bg.into()),
        text_color: role::on_play(),
        border: border::rounded(radius::PLAY),
        ..button::Style::default()
    }
}

pub fn primary_button(_: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => role::accent_hover(),
        button::Status::Disabled => role::disabled(),
        button::Status::Active => role::accent(),
    };
    button::Style {
        background: Some(bg.into()),
        text_color: role::on_accent(),
        border: border::rounded(radius::CONTROL),
        ..button::Style::default()
    }
}

/// Botón sin fondo para íconos y texto secundario.
pub fn ghost_button(_: &Theme, status: button::Status) -> button::Style {
    let (bg, fg) = match status {
        button::Status::Hovered | button::Status::Pressed => (Some(role::surface()), role::text()),
        button::Status::Disabled => (None, role::disabled()),
        button::Status::Active => (None, role::text_soft()),
    };
    button::Style {
        background: bg.map(Background::Color),
        text_color: fg,
        border: focus_border(status),
        ..button::Style::default()
    }
}

/// Botón de navegación; `selected` agrega borde Luna además del fondo.
pub fn nav_button(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: (selected || hovered).then_some(Background::Color(if selected {
                role::nav_selected()
            } else {
                role::background()
            })),
            text_color: if selected {
                role::text()
            } else {
                role::text_soft()
            },
            border: Border {
                color: if selected {
                    role::accent()
                } else {
                    Color::TRANSPARENT
                },
                width: if selected { 1.0 } else { 0.0 },
                radius: radius::CONTROL.into(),
            },
            ..button::Style::default()
        }
    }
}

/// Fila de canción: resalta al pasar el cursor y marca la actual.
pub fn row_button(current: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: (hovered || current).then_some(Background::Color(role::surface())),
            text_color: role::text(),
            border: Border {
                color: if current {
                    role::accent()
                } else {
                    Color::TRANSPARENT
                },
                width: if current { 1.0 } else { 0.0 },
                radius: radius::CONTROL.into(),
            },
            ..button::Style::default()
        }
    }
}

/// Chip de filtro con estado seleccionado (borde y fondo).
pub fn chip(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if selected {
                role::accent()
            } else if hovered {
                role::hover()
            } else {
                role::surface()
            })),
            text_color: if selected {
                role::on_accent()
            } else {
                role::text()
            },
            border: border::rounded(radius::CONTROL),
            ..button::Style::default()
        }
    }
}

// ---- Entradas ----

pub fn input(_: &Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused { .. } => role::accent(),
        text_input::Status::Hovered => role::text_muted(),
        _ => role::line(),
    };
    text_input::Style {
        background: role::surface().into(),
        border: Border {
            color: border_color,
            width: if matches!(status, text_input::Status::Focused { .. }) {
                2.0
            } else {
                1.0
            },
            radius: radius::CONTROL.into(),
        },
        icon: role::text_muted(),
        placeholder: role::text_muted(),
        value: role::text(),
        selection: role::selection(),
    }
}

/// Casilla de aceptación. Vacía conserva un borde que se distingue del panel.
pub fn check(_: &Theme, status: checkbox::Status) -> checkbox::Style {
    let (checked, hovered) = match status {
        checkbox::Status::Active { is_checked } | checkbox::Status::Disabled { is_checked } => {
            (is_checked, false)
        }
        checkbox::Status::Hovered { is_checked } => (is_checked, true),
    };
    checkbox::Style {
        background: if checked {
            role::accent()
        } else {
            role::background()
        }
        .into(),
        icon_color: role::on_accent(),
        border: Border {
            color: if checked || hovered {
                role::accent()
            } else {
                role::text_muted()
            },
            width: 1.0,
            radius: radius::COVER_SMALL.into(),
        },
        text_color: Some(role::text()),
    }
}

// ---- Controles deslizantes ----

pub fn slider(_: &Theme, status: iced::widget::slider::Status) -> iced::widget::slider::Style {
    use iced::widget::slider;
    let handle = match status {
        slider::Status::Hovered | slider::Status::Dragged => role::text(),
        slider::Status::Active => role::accent(),
    };
    slider::Style {
        rail: slider::Rail {
            backgrounds: (role::accent().into(), role::track().into()),
            width: 4.0,
            border: border::rounded(2.0),
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: 7.0 },
            background: handle.into(),
            border_width: 0.0,
            border_color: Color::TRANSPARENT,
        },
    }
}

// ---- Desplazamiento ----

pub fn scroll(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let mut style = scrollable::default(theme, status);
    let scroller = match status {
        scrollable::Status::Dragged { .. } | scrollable::Status::Hovered { .. } => {
            role::scroller_hover()
        }
        scrollable::Status::Active { .. } => role::scroller(),
    };
    for rail in [&mut style.vertical_rail, &mut style.horizontal_rail] {
        rail.background = None;
        rail.border = border::rounded(4.0);
        rail.scroller.border = border::rounded(4.0);
        rail.scroller.background = scroller.into();
    }
    style.container = container::Style::default();
    style
}
