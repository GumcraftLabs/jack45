//! Asistente de instalación. Guía los pasos de «Primeros pasos» del README,
//! guarda la configuración y crea el acceso directo con el ícono de Jack45.
//!
//! Se abre con `jack45 --setup` o con un ejecutable cuyo nombre contiene
//! «setup» (así se distribuye: `Jack45-Setup.exe` y `jack45-setup`). Al
//! terminar copia este mismo ejecutable a la carpeta de programas; desde
//! ahí se abre como la app normal, con lo configurado aquí.
//!
//! Qué queda guardado y dónde:
//! - Client ID, motor, ruta de Soloist y nombre del dispositivo: en el
//!   archivo de configuración (`config.toml`).
//! - Refresh token de Spotify y API key de Soloist: en el llavero.
//!   Nada secreto va al ejecutable ni al acceso directo.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use iced::Task;
use jack45_auth::Session;
use jack45_spotify::SpotifyClient;

use super::{App, Notice};
use crate::config::{EngineKind, SoloistModeKind};
use crate::install::{self, Plan, Report};
use crate::message::{Message, SetupMsg, SetupStep};

#[derive(Debug)]
pub struct SetupState {
    pub step: SetupStep,
    /// El Client ID escrito no tiene el formato de Spotify.
    pub client_id_error: bool,
    /// Había una cuenta conectada al abrir el asistente.
    pub existing_session: bool,
    /// Se conectó una cuenta durante el asistente.
    pub connected: bool,
    /// La ruta de Soloist escrita no existe.
    pub soloist_missing: bool,
    pub desktop: bool,
    pub menu: bool,
    pub plan: Result<Plan, String>,
    pub installing: Option<Instant>,
    pub report: Option<Report>,
}

impl SetupState {
    pub fn new() -> Self {
        Self {
            step: SetupStep::Welcome,
            client_id_error: false,
            existing_session: false,
            connected: false,
            soloist_missing: false,
            desktop: true,
            menu: true,
            plan: install::plan(),
            installing: None,
            report: None,
        }
    }
}

/// Los Client ID de Spotify tienen 32 caracteres hexadecimales.
pub fn valid_client_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn redirect_uri(port: u16) -> String {
    format!("http://127.0.0.1:{port}/callback")
}

impl App {
    pub(super) fn setup_update(&mut self, msg: SetupMsg) -> Task<Message> {
        let Some(setup) = self.setup.as_mut() else {
            return Task::none();
        };
        match msg {
            SetupMsg::Next => self.setup_next(),
            SetupMsg::Back => {
                setup.step = setup.step.previous();
                self.notice = None;
                Task::none()
            }
            SetupMsg::CopyRedirect => {
                iced::clipboard::write(redirect_uri(self.cfg.spotify.callback_port))
            }
            SetupMsg::Reconnect => {
                setup.existing_session = false;
                setup.connected = false;
                self.profile = None;
                Task::none()
            }
            SetupMsg::PickSoloist => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .set_title("Elige el programa de Soloist")
                        .pick_file()
                        .await
                        .map(|f| f.path().to_path_buf())
                },
                |p| Message::Setup(SetupMsg::SoloistPicked(p)),
            ),
            SetupMsg::SoloistPicked(path) => {
                if let Some(path) = path {
                    self.form.soloist_binary = path.display().to_string();
                    setup.soloist_missing = false;
                }
                Task::none()
            }
            SetupMsg::ToggleDesktop(on) => {
                setup.desktop = on;
                Task::none()
            }
            SetupMsg::ToggleMenu(on) => {
                setup.menu = on;
                Task::none()
            }
            SetupMsg::Install => {
                let Ok(plan) = setup.plan.clone() else {
                    return Task::none();
                };
                if setup.installing.is_some() {
                    return Task::none();
                }
                setup.installing = Some(Instant::now());
                let (desktop, menu) = (setup.desktop, setup.menu);
                self.notice = None;
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || install::install(&plan, desktop, menu))
                            .await
                            // Una falla inesperada (por ejemplo, de mslnk) no
                            // cierra el asistente: se informa y se puede reintentar.
                            .map_err(|e| {
                                tracing::warn!("la instalación se interrumpió: {e}");
                                "se interrumpió; vuelve a intentarlo".to_string()
                            })?
                    },
                    |r| Message::Setup(SetupMsg::Installed(r)),
                )
            }
            SetupMsg::Installed(r) => {
                setup.installing = None;
                match r {
                    Ok(report) => {
                        setup.report = Some(report);
                        setup.step = SetupStep::Done;
                    }
                    Err(e) => self.warn(format!("No pude terminar la instalación: {e}.")),
                }
                Task::none()
            }
            SetupMsg::Launch => {
                let Some(exe) = setup.report.as_ref().map(|r| r.exe.clone()) else {
                    return Task::none();
                };
                match install::launch(&exe, &[]) {
                    Ok(()) => self.update(Message::CloseRequested),
                    Err(e) => {
                        self.warn(format!("No pude abrir Jack45: {e}."));
                        Task::none()
                    }
                }
            }
            SetupMsg::Close => self.update(Message::CloseRequested),
        }
    }

    /// Una cuenta quedó conectada: el refresh token ya está en el llavero.
    /// Se pide el perfil solo para mostrar con qué cuenta se conectó.
    pub(super) fn setup_connected(&mut self, session: Arc<Session>) -> Task<Message> {
        if let Some(s) = &mut self.setup {
            s.connected = true;
            s.existing_session = false;
        }
        let api = SpotifyClient::with_base(self.http.clone(), crate::dev::api_base(), session);
        Task::perform(async move { api.me().await }, Message::ProfileLoaded)
    }

    pub(super) fn setup_next(&mut self) -> Task<Message> {
        let Some(step) = self.setup.as_ref().map(|s| s.step) else {
            return Task::none();
        };
        self.notice = None;
        match step {
            SetupStep::Terms if !self.cfg.legal.is_current() => return Task::none(),
            SetupStep::ClientId => {
                let id = self.form.client_id.trim().to_owned();
                let valid = valid_client_id(&id);
                let changed = valid && self.cfg.spotify.client_id != id;
                if let Some(s) = &mut self.setup {
                    s.client_id_error = !valid;
                    if changed {
                        // Una sesión guardada pertenece a la app anterior.
                        s.existing_session = false;
                        s.connected = false;
                    }
                }
                if !valid {
                    return Task::none();
                }
                if changed {
                    self.profile = None;
                    self.cfg.spotify.client_id = id;
                    self.save_config();
                }
            }
            SetupStep::Connect => {
                if let Some(h) = self.login_abort.take() {
                    h.abort();
                }
                self.login = None;
            }
            SetupStep::Playback => {
                if self.cfg.playback.engine == EngineKind::Soloist {
                    let binary = self.form.soloist_binary.trim().to_owned();
                    let missing = !binary.is_empty() && !Path::new(&binary).is_file();
                    if let Some(s) = &mut self.setup {
                        s.soloist_missing = missing;
                    }
                    if missing {
                        return Task::none();
                    }
                    let pb = &mut self.cfg.playback;
                    pb.soloist_binary = (!binary.is_empty()).then(|| binary.into());
                    pb.mode = SoloistModeKind::Managed;
                    let name = self.form.device_name.trim();
                    if !name.is_empty() {
                        pb.device_name = name.to_owned();
                    }
                }
                self.save_config();
            }
            _ => {}
        }
        if let Some(s) = &mut self.setup {
            s.step = s.step.next();
        }
        Task::none()
    }

    fn warn(&mut self, text: String) {
        self.notice = Some(Notice {
            text,
            warning: true,
            action: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_id_must_be_32_hex_characters() {
        assert!(valid_client_id("0123456789abcdef0123456789ABCDEF"));
        assert!(!valid_client_id(""));
        assert!(!valid_client_id("0123456789abcdef0123456789abcde"));
        assert!(!valid_client_id("0123456789abcdef0123456789abcdeg"));
        assert!(!valid_client_id(" 0123456789abcdef0123456789abcdef"));
    }

    #[test]
    fn steps_advance_in_order_and_count_five() {
        let mut s = SetupStep::Welcome;
        let mut seen = vec![s];
        while s != SetupStep::Done {
            s = s.next();
            seen.push(s);
        }
        assert_eq!(seen.len(), 8);
        assert_eq!(seen[1], SetupStep::Terms, "antes de conectar o instalar");
        assert_eq!(SetupStep::Welcome.number(), None);
        assert_eq!(SetupStep::Terms.number(), None);
        assert_eq!(SetupStep::SpotifyApp.number(), Some((1, 5)));
        assert_eq!(SetupStep::Shortcut.number(), Some((5, 5)));
        assert_eq!(SetupStep::Done.next(), SetupStep::Done);
        assert_eq!(SetupStep::Welcome.previous(), SetupStep::Welcome);
    }
}
