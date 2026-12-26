//! Íconos de línea de Jack45: trazo de 1,8 px con puntas y uniones
//! redondas, dibujados para Jack45 sobre una grilla de 24 px. El color se
//! aplica al mostrarlos; aquí el trazo es negro.

use std::sync::LazyLock;

use iced::widget::svg;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Play,
    Pause,
    Next,
    Previous,
    Shuffle,
    Repeat,
    RepeatOne,
    Volume,
    VolumeMuted,
    Queue,
    Search,
    Home,
    Library,
    External,
    Back,
    Settings,
    Device,
    Close,
    More,
    /// Me gusta.
    Liked,
    /// Pasar al mini reproductor.
    Mini,
    /// Volver de la ventana mini.
    Expand,
    /// Disco: DJ Jack.
    Disc,
}

const fn body(icon: Icon) -> &'static str {
    match icon {
        Icon::Play => r#"<path d="M8 5.5v13l10.5-6.5z"/>"#,
        Icon::Pause => r#"<path d="M9 6v12M15 6v12"/>"#,
        Icon::Next => r#"<path d="M6.5 6.5l8 5.5-8 5.5zM17.5 6v12"/>"#,
        Icon::Previous => r#"<path d="M17.5 6.5l-8 5.5 8 5.5zM6.5 6v12"/>"#,
        Icon::Shuffle => {
            r#"<path d="M4 7h3c4 0 6 10 10 10h3M4 17h3c1.5 0 2.7-1.4 3.8-3.2M13.2 10.2C14.3 8.4 15.5 7 17 7h3M17 4l3 3-3 3M17 14l3 3-3 3"/>"#
        }
        Icon::Repeat => {
            r#"<path d="M5 11V9a3 3 0 0 1 3-3h11M16 3l3 3-3 3M19 13v2a3 3 0 0 1-3 3H5M8 21l-3-3 3-3"/>"#
        }
        Icon::RepeatOne => {
            r#"<path d="M5 11V9a3 3 0 0 1 3-3h11M16 3l3 3-3 3M19 13v2a3 3 0 0 1-3 3H5M8 21l-3-3 3-3M11.2 10.8l1.3-.9v4.6"/>"#
        }
        Icon::Volume => {
            r#"<path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5zM15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11"/>"#
        }
        Icon::VolumeMuted => {
            r#"<path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5zM16 9.5l5 5M21 9.5l-5 5"/>"#
        }
        Icon::Queue => r#"<path d="M4 6h16M4 11h16M4 16h9M16.5 14.5l3.5 2.25-3.5 2.25z"/>"#,
        Icon::Search => r#"<circle cx="11" cy="11" r="6"/><path d="M15.5 15.5L20 20"/>"#,
        Icon::Home => r#"<path d="M4 11l8-6.5 8 6.5M6.5 9.5V19h11V9.5"/>"#,
        Icon::Library => r#"<path d="M5.5 4.5v15M10 4.5v15M14 5l4.5 14"/>"#,
        Icon::External => r#"<path d="M14 5h5v5M19 5l-8 8M17 14v5H5V7h5"/>"#,
        Icon::Back => r#"<path d="M15 5l-7 7 7 7"/>"#,
        Icon::Settings => r#"<path d="M4 7h9M17 7h3M15 5v4M4 17h3M11 17h9M9 15v4"/>"#,
        Icon::Device => {
            r#"<rect x="6" y="3.5" width="12" height="17" rx="2"/><circle cx="12" cy="14" r="3"/><path d="M12 7.5h.01"/>"#
        }
        Icon::Close => r#"<path d="M6 6l12 12M18 6L6 18"/>"#,
        Icon::More => {
            r#"<circle cx="5.5" cy="12" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="18.5" cy="12" r="1"/>"#
        }
        Icon::Liked => {
            r#"<path d="M12 19.5s-7.5-4.6-7.5-9.7A4 4 0 0 1 12 7.6a4 4 0 0 1 7.5 2.2c0 5.1-7.5 9.7-7.5 9.7z"/>"#
        }
        Icon::Mini => {
            r#"<rect x="3.5" y="5" width="17" height="14" rx="2"/><rect x="11.5" y="11.5" width="6" height="4.5" rx="1"/>"#
        }
        Icon::Expand => {
            r#"<path d="M14 4.5h5.5V10M19.5 4.5l-6.5 6.5M10 19.5H4.5V14M4.5 19.5l6.5-6.5"/>"#
        }
        Icon::Disc => r#"<circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="2.2"/>"#,
    }
}

const ALL: [Icon; 23] = [
    Icon::Play,
    Icon::Pause,
    Icon::Next,
    Icon::Previous,
    Icon::Shuffle,
    Icon::Repeat,
    Icon::RepeatOne,
    Icon::Volume,
    Icon::VolumeMuted,
    Icon::Queue,
    Icon::Search,
    Icon::Home,
    Icon::Library,
    Icon::External,
    Icon::Back,
    Icon::Settings,
    Icon::Device,
    Icon::Close,
    Icon::More,
    Icon::Liked,
    Icon::Mini,
    Icon::Expand,
    Icon::Disc,
];

/// Handles creados una vez: Iced rasteriza y guarda cada ícono por tamaño.
static HANDLES: LazyLock<Vec<(Icon, svg::Handle)>> = LazyLock::new(|| {
    ALL.iter()
        .map(|&i| {
            let doc = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{}</svg>"##,
                body(i)
            );
            (i, svg::Handle::from_memory(doc.into_bytes()))
        })
        .collect()
});

pub fn handle(icon: Icon) -> svg::Handle {
    HANDLES
        .iter()
        .find(|(i, _)| *i == icon)
        .map(|(_, h)| h.clone())
        .unwrap_or_else(|| {
            svg::Handle::from_memory(&b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>"[..])
        })
}

/// Símbolo de Jack45 (sombrero y bigote), sin modificar.
pub static SYMBOL_ESCARCHA: LazyLock<svg::Handle> = LazyLock::new(|| {
    svg::Handle::from_memory(&include_bytes!("../../../assets/brand/simbolo-escarcha.svg")[..])
});
pub static LOGO_ESCARCHA: LazyLock<svg::Handle> = LazyLock::new(|| {
    svg::Handle::from_memory(&include_bytes!("../../../assets/brand/logo-escarcha.svg")[..])
});
pub static SYMBOL_NOCHE: LazyLock<svg::Handle> = LazyLock::new(|| {
    svg::Handle::from_memory(&include_bytes!("../../../assets/brand/simbolo-noche.svg")[..])
});
pub static LOGO_NOCHE: LazyLock<svg::Handle> = LazyLock::new(|| {
    svg::Handle::from_memory(&include_bytes!("../../../assets/brand/logo-noche.svg")[..])
});

/// Símbolo para el modo activo: Escarcha sobre oscuro, Noche sobre claro.
pub fn symbol() -> svg::Handle {
    match crate::theme::mode() {
        crate::theme::Mode::Dark => SYMBOL_ESCARCHA.clone(),
        crate::theme::Mode::Light => SYMBOL_NOCHE.clone(),
    }
}

/// Logo (símbolo y nombre) para el modo activo.
pub fn logo() -> svg::Handle {
    match crate::theme::mode() {
        crate::theme::Mode::Dark => LOGO_ESCARCHA.clone(),
        crate::theme::Mode::Light => LOGO_NOCHE.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_has_a_handle() {
        assert_eq!(HANDLES.len(), ALL.len());
        for i in ALL {
            assert!(HANDLES.iter().any(|(x, _)| *x == i));
            assert!(body(i).contains('<'));
        }
    }
}
