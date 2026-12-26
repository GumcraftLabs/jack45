//! Jack45: cliente de escritorio nativo para Spotify.
//!
//! Interfaz nativa con Iced (sin navegador ni WebView). El navegador del
//! sistema solo se abre para autorizar con Spotify o para enlaces que pida
//! el usuario.
//!
//! Con `--setup`, o si el ejecutable se llama `*setup*` (`Jack45-Setup.exe`),
//! abre el asistente de instalación en vez de la app. Con `--uninstall`, abre
//! el desinstalador.

// En Windows, sin ventana de consola detrás de la app (solo en release, para
// conservar los registros al depurar).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod config;
mod dev;
mod dj;
mod icon;
mod images;
mod install;
mod legal;
mod media;
mod message;
mod rng;
mod view;

use iced::{Size, window};
use tracing_subscriber::EnvFilter;

use crate::app::{App, Mode};
use crate::config::{Config, Paths};

fn main() -> iced::Result {
    // Los registros nunca incluyen tokens ni la API key: los tipos que
    // los contienen ocultan su valor en `Debug`.
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_env("JACK45_LOG").unwrap_or_else(|_| EnvFilter::new("warn")),
        )
        .with_writer(std::io::stderr)
        .init();

    let paths = Paths::detect();
    let cfg = match paths.as_ref().map(|p| Config::load(&p.config_file)) {
        Some(Ok(c)) => c,
        Some(Err(e)) => {
            tracing::warn!("configuración no válida, se usan valores de fábrica: {e}");
            Config::default()
        }
        None => Config::default(),
    };
    // Antes de abrir la ventana, que ya necesita textos.
    jack45_ui::copy::set_lang(cfg.appearance.lang());
    let http = match jack45_auth::http_client() {
        Ok(h) => h,
        Err(e) => {
            eprintln!("Jack45 no pudo iniciar su cliente de red: {e}");
            std::process::exit(1);
        }
    };

    let mode = mode();
    let size = Size::new(cfg.window.width.max(960.0), cfg.window.height.max(600.0));
    #[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(unused_mut))]
    let mut settings = window::Settings {
        size,
        min_size: Some(app::WINDOW_MIN),
        icon: app_icon(),
        ..window::Settings::default()
    };
    // Debe coincidir con StartupWMClass del acceso directo (install.rs).
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        settings.platform_specific.application_id = "jack45".into();
    }

    iced::application(
        move || App::new(cfg.clone(), paths.clone(), http.clone(), mode),
        App::update,
        view::view,
    )
    .title(App::title)
    .subscription(App::subscription)
    .theme(|_: &App| jack45_ui::theme::theme())
    .font(jack45_ui::BESLEY_MEDIUM_TTF)
    .window(settings)
    .exit_on_close_request(false)
    .antialiasing(true)
    .run()
}

/// Ícono de ventana rasterizado del SVG oficial de la app.
fn app_icon() -> Option<window::Icon> {
    const PX: u32 = 128;
    window::icon::from_rgba(icon::rgba(PX)?, PX, PX).ok()
}

/// El desinstalador se abre con `--uninstall`; el asistente, con `--setup` o si
/// el ejecutable se llama `*setup*`.
fn mode() -> Mode {
    let asked = |flag: &str| std::env::args().skip(1).any(|a| a == flag);
    let named_setup = || {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase()))
            .is_some_and(|s| s.contains("setup"))
    };
    if asked("--uninstall") {
        Mode::Uninstall
    } else if asked("--setup") || named_setup() {
        Mode::Setup
    } else {
        Mode::App
    }
}
