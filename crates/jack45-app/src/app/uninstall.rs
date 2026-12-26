//! Desinstalador: deshace lo que hizo el asistente y, salvo que se pida
//! conservarlos, borra también los datos de la persona.
//!
//! Se abre con `jack45 --uninstall`: desde Ajustes, desde «Aplicaciones
//! instaladas» en Windows y desde el menú del lanzador en Linux.

use std::time::Duration;

use iced::Task;
use jack45_auth::store::{KEY_SOLOIST_API, KEY_SPOTIFY_REFRESH};
use jack45_auth::{KeyringStore, SecretStore, StoreError};

use super::{App, Notice};
use crate::config::Paths;
use crate::install::{self, Plan, Removed};
use crate::message::{Message, UninstallMsg};

const KEYRING_FAILED: &str = "No pude borrar tu sesión del llavero. Bórrala en el administrador de contraseñas del sistema: aparece como «jack45».";

#[derive(Debug)]
pub struct UninstallState {
    pub plan: Result<Plan, String>,
    /// Borrar también la sesión, la API key y la configuración.
    pub data: bool,
    pub working: bool,
    pub removed: Option<Removed>,
}

impl UninstallState {
    pub(super) fn new() -> Self {
        Self {
            plan: install::plan(),
            data: true,
            working: false,
            removed: None,
        }
    }

    /// Cierra la ventana. En Windows un programa abierto no se puede borrar:
    /// se encarga al sistema justo antes de salir.
    pub(super) fn close(&self) -> Task<Message> {
        if self.working {
            return Task::none();
        }
        if let Some(exe) = self.removed.as_ref().and_then(|r| r.on_close.as_deref())
            && let Err(e) = install::delete_after_exit(exe)
        {
            tracing::warn!("{e}");
        }
        Task::done(Message::Exit)
    }
}

impl App {
    pub(super) fn uninstall_update(&mut self, msg: UninstallMsg) -> Task<Message> {
        if let UninstallMsg::Open = msg {
            return self.open_uninstaller();
        }
        let paths = self.paths.clone();
        let Some(u) = &mut self.uninstall else {
            return Task::none();
        };
        match msg {
            UninstallMsg::Open => {}
            UninstallMsg::ToggleData(on) => u.data = on,
            UninstallMsg::Start => {
                if u.working || u.removed.is_some() {
                    return Task::none();
                }
                if let Ok(plan) = u.plan.clone() {
                    u.working = true;
                    let data = paths.filter(|_| u.data);
                    let secrets = u.data;
                    return Task::perform(remove(plan, data, secrets), |r| {
                        Message::Uninstall(UninstallMsg::Done(r))
                    });
                }
            }
            UninstallMsg::Done(r) => {
                u.working = false;
                u.removed = Some(r);
            }
        }
        Task::none()
    }

    fn open_uninstaller(&mut self) -> Task<Message> {
        let opened = std::env::current_exe()
            .map_err(|e| e.to_string())
            .and_then(|exe| install::launch(&exe, &["--uninstall"]));
        match opened {
            Ok(()) => self.update(Message::CloseRequested),
            Err(e) => {
                tracing::warn!("desinstalador: {e}");
                self.notice = Some(Notice {
                    text: "No pude abrir el desinstalador. Vuelve a intentarlo.".into(),
                    warning: true,
                    action: None,
                });
                Task::none()
            }
        }
    }
}

async fn remove(plan: Plan, data: Option<Paths>, secrets: bool) -> Removed {
    let files = tokio::task::spawn_blocking(move || install::uninstall(&plan, data.as_ref())).await;
    let mut removed = files.unwrap_or_else(|e| Removed {
        problems: vec![format!("La desinstalación se interrumpió: {e}.")],
        on_close: None,
    });
    if secrets {
        let keyring = tokio::task::spawn_blocking(|| forget_secrets(&KeyringStore));
        // Un llavero bloqueado puede no responder nunca.
        let r = tokio::time::timeout(Duration::from_secs(10), keyring).await;
        if !matches!(r, Ok(Ok(Ok(())))) {
            removed.problems.push(KEYRING_FAILED.into());
        }
    }
    removed
}

/// Borra la sesión de Spotify y la API key de Soloist. Intenta las dos aunque
/// falle la primera.
fn forget_secrets(store: &dyn SecretStore) -> Result<(), StoreError> {
    let session = store.delete(KEY_SPOTIFY_REFRESH);
    let api_key = store.delete(KEY_SOLOIST_API);
    session.and(api_key)
}

#[cfg(test)]
mod tests {
    use jack45_auth::SessionOnlyStore;

    use super::super::tests::http;
    use super::super::{Mode, Phase};
    use super::*;
    use crate::config::Config;

    #[test]
    fn forgets_the_session_and_the_api_key() {
        let store = SessionOnlyStore::default();
        for key in [KEY_SPOTIFY_REFRESH, KEY_SOLOIST_API] {
            store.save(key, "secreto").expect("guarda");
        }
        forget_secrets(&store).expect("borra");
        for key in [KEY_SPOTIFY_REFRESH, KEY_SOLOIST_API] {
            assert_eq!(store.load(key).expect("lee"), None);
        }
    }

    /// Cerrar el desinstalador no puede volver a escribir la configuración
    /// que acaba de borrar.
    #[test]
    fn closing_the_uninstaller_does_not_recreate_the_config() {
        let dir = std::env::temp_dir().join(format!("jack45-cierre-{}", std::process::id()));
        let paths = Paths::under(&dir);
        let (mut app, _) = App::new(
            Config::default(),
            Some(paths.clone()),
            http(),
            Mode::Uninstall,
        );
        assert_eq!(app.phase, Phase::Uninstall);
        let _ = app.update(Message::Uninstall(UninstallMsg::Done(Removed::default())));
        let _ = app.update(Message::CloseRequested);
        assert!(!paths.config_file.exists());
    }
}
