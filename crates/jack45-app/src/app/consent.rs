//! Aceptación del acuerdo de uso y la política de privacidad.
//!
//! El asistente la pide antes de crear la app de Spotify. Si Jack45 se abre sin
//! asistente, o si los textos cambiaron, la pide al arrancar, antes de conectar
//! nada. Queda anotada en la configuración (`legal.accepted`).

use iced::Task;
use iced::widget::{Id, operation, scrollable};

use super::{App, LEGAL_SCROLL};
use crate::legal::{self, LegalDoc};
use crate::message::{Message, Secret};

#[derive(Debug)]
pub struct ConsentState {
    /// El texto que se está mostrando.
    pub doc: LegalDoc,
    pub terms: bool,
    pub privacy: bool,
    /// La sesión guardada, que espera a que se acepten.
    pub(super) session: Option<Secret>,
}

impl ConsentState {
    pub(super) fn new(accepted: bool) -> Self {
        Self {
            doc: LegalDoc::Terms,
            terms: accepted,
            privacy: accepted,
            session: None,
        }
    }

    pub(super) fn check(&mut self, doc: LegalDoc, on: bool) {
        match doc {
            LegalDoc::Terms => self.terms = on,
            LegalDoc::Privacy => self.privacy = on,
        }
    }

    pub fn complete(&self) -> bool {
        self.terms && self.privacy
    }
}

impl App {
    pub(super) fn show_legal(&mut self, doc: LegalDoc) -> Task<Message> {
        self.consent.doc = doc;
        operation::snap_to(Id::new(LEGAL_SCROLL), scrollable::RelativeOffset::START)
    }

    pub(super) fn accept_legal(&mut self) -> Task<Message> {
        if !self.consent.complete() {
            return Task::none();
        }
        if !self.cfg.legal.is_current() {
            self.cfg.legal.accepted = legal::VERSION.into();
            self.save_config();
        }
        if self.setup.is_some() {
            return self.setup_next();
        }
        let session = self.consent.session.take();
        self.resume(session)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use jack45_auth::SessionOnlyStore;

    use super::super::tests::http;
    use super::super::{Mode, Phase};
    use super::*;
    use crate::config::Config;
    use crate::message::{Boot, SetupMsg, SetupStep, Store};

    fn booted(mode: Mode, cfg: Config) -> App {
        let (mut app, _) = App::new(cfg, None, http(), mode);
        let _ = app.update(Message::Booted(Boot {
            store: Store(Arc::new(SessionOnlyStore::default())),
            keyring_problem: None,
            refresh_token: Some(Secret("guardado".into())),
            has_api_key: false,
        }));
        app
    }

    fn with_client_id() -> Config {
        let mut cfg = Config::default();
        cfg.spotify.client_id = "0123456789abcdef0123456789abcdef".into();
        cfg
    }

    /// Una sesión guardada (por ejemplo, al actualizar) no se usa hasta que
    /// se acepten los dos textos.
    #[test]
    fn nothing_connects_until_both_are_accepted() {
        let mut app = booted(Mode::App, with_client_id());
        assert_eq!(app.phase, Phase::Consent);
        assert!(app.api.is_none());

        let _ = app.update(Message::Connect);
        assert!(app.login.is_none());

        let _ = app.update(Message::CheckLegal(LegalDoc::Terms, true));
        let _ = app.update(Message::AcceptLegal);
        assert_eq!(app.phase, Phase::Consent, "falta la política");

        let _ = app.update(Message::CheckLegal(LegalDoc::Privacy, true));
        let _ = app.update(Message::AcceptLegal);
        assert!(app.cfg.legal.is_current());
        assert_eq!(app.phase, Phase::Ready);
        assert!(app.api.is_some());
    }

    #[test]
    fn accepted_texts_are_not_asked_again() {
        let mut cfg = with_client_id();
        cfg.legal.accepted = legal::VERSION.into();
        assert_eq!(booted(Mode::App, cfg).phase, Phase::Ready);
    }

    #[test]
    fn setup_does_not_advance_without_accepting() {
        let mut app = booted(Mode::Setup, Config::default());
        let step = |app: &App| app.setup.as_ref().map(|s| s.step);
        let _ = app.update(Message::Setup(SetupMsg::Next));
        assert_eq!(step(&app), Some(SetupStep::Terms));
        let _ = app.update(Message::Setup(SetupMsg::Next));
        let _ = app.update(Message::AcceptLegal);
        assert_eq!(step(&app), Some(SetupStep::Terms));
        for doc in [LegalDoc::Terms, LegalDoc::Privacy] {
            let _ = app.update(Message::CheckLegal(doc, true));
        }
        let _ = app.update(Message::AcceptLegal);
        assert_eq!(step(&app), Some(SetupStep::SpotifyApp));
    }
}
