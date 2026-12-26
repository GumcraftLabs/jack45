//! Vistas de Jack45. Distribución propia en tres zonas más la barra de
//! reproducción: navegación a la izquierda, contenido al centro y cola a
//! la derecha.

mod legal;
mod mini;
mod parts;
mod screens;
mod settings;
mod setup;
mod shell;
mod uninstall;

pub use parts::album_art;

use iced::widget::{center, column, container, opaque, stack, svg};
use iced::{Alignment, Element, Length};
use jack45_ui::theme::{self, space, type_scale};
use jack45_ui::widgets::{brand_title, caption, loading_state};
use jack45_ui::{copy, icons};

use crate::app::{App, Phase};
use crate::message::Message;

pub fn view(app: &App) -> Element<'_, Message> {
    let base: Element<'_, Message> = match app.phase {
        Phase::Booting => booting(app),
        Phase::Setup => setup::setup(app),
        Phase::Uninstall => uninstall::uninstall(app),
        Phase::Consent => legal::consent(app),
        Phase::SignedOut => settings::onboarding(app),
        Phase::Ready if app.mini.is_some() => mini::mini(app),
        Phase::Ready => shell::shell(app),
    };
    let base = container(base)
        .style(theme::app_background)
        .width(Length::Fill)
        .height(Length::Fill);
    match &app.menu {
        Some(menu) => stack![base, opaque(parts::menu_overlay(app, menu))].into(),
        None => base.into(),
    }
}

fn booting(app: &App) -> Element<'_, Message> {
    match app.loader_pose() {
        Some(pose) => loading_state(Some(pose)),
        None => center(
            column![
                svg(icons::symbol()).width(96).height(96),
                brand_title("Jack45", type_scale::TITLE),
                caption(copy::t().common.tagline),
            ]
            .spacing(space::M)
            .align_x(Alignment::Center),
        )
        .into(),
    }
}
