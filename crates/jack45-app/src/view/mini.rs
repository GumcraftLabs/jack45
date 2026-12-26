//! Mini reproductor: carátula, canción, progreso y controles apilados en una
//! ventana cuadrada que queda sobre las demás. Esc o el botón de expandir
//! vuelven a la ventana completa.

use iced::widget::{Space, button, column, container, progress_bar, row, svg, text, tooltip};
use iced::{Alignment, Color, Element, Length};
use jack45_core::playback::{NowPlaying, PlaybackCommand, PlaybackStatus};
use jack45_ui::copy;
use jack45_ui::icons::{self, Icon};
use jack45_ui::theme::{self, role, size, space, type_scale};
use jack45_ui::widgets::{caption, cover, icon, icon_button, spotify_logo};

use super::parts::side_panel;
use super::shell::progress_style;
use crate::app::App;
use crate::images::{self, CoverSize};
use crate::message::Message;

pub fn mini(app: &App) -> Element<'_, Message> {
    let item = app.playback().and_then(|s| s.item.as_ref());
    let expand = icon_button(
        Icon::Expand,
        copy::t().player.leave_mini,
        Some(Message::ToggleMini),
        false,
    );
    let (mark, body) = match item {
        Some(i) => (spotify_link(i), playing(app, i)),
        None => (Space::new().into(), nothing()),
    };
    container(column![
        row![mark, Space::new().width(Length::Fill), expand].align_y(Alignment::Center),
        body,
    ])
    .padding(iced::Padding {
        top: space::XS,
        right: space::S,
        bottom: space::M,
        left: space::S,
    })
    .width(Length::Fill)
    .height(Length::Fill)
    .style(side_panel)
    .into()
}

/// El logo de Spotify, que abre ahí lo que suena.
fn spotify_link<'a>(i: &NowPlaying) -> Element<'a, Message> {
    tooltip(
        button(spotify_logo(images::spotify_logo()))
            .padding([0.0, space::S])
            .style(theme::ghost_button)
            .on_press(Message::OpenUrl(i.uri.open_url())),
        container(caption(copy::t().common.open_in_spotify))
            .padding([space::XS, space::S])
            .style(theme::panel),
        tooltip::Position::Bottom,
    )
    .into()
}

fn nothing<'a>() -> Element<'a, Message> {
    container(
        column![
            svg(icons::symbol()).width(72).height(72),
            caption(copy::t().player.nothing),
        ]
        .spacing(space::M)
        .align_x(Alignment::Center),
    )
    .center(Length::Fill)
    // El espacio del botón de expandir, para que quede al centro de la ventana.
    .padding(iced::Padding::ZERO.bottom(size::HIT))
    .into()
}

fn playing<'a>(app: &'a App, i: &'a NowPlaying) -> Element<'a, Message> {
    let duration = i.duration.as_millis() as f32;
    let position = (app.position().as_millis() as f32).min(duration.max(0.0));
    let song = column![
        centered(i.name.as_str(), type_scale::BODY, role::text()),
        centered(
            i.artists.join(", "),
            type_scale::CAPTION,
            role::text_muted()
        ),
    ]
    .spacing(2);
    column![
        cover(
            app.images.get_for(&i.artwork, CoverSize::Card),
            size::CARD_COVER
        ),
        song,
        progress_bar(0.0..=duration.max(1.0), position)
            .girth(3)
            .style(progress_style),
        controls(app),
    ]
    .spacing(space::M)
    .padding([0.0, space::S])
    .width(Length::Fill)
    .align_x(Alignment::Center)
    .into()
}

/// Una línea al centro. Si no cabe, se ve desde el comienzo.
fn centered<'a>(s: impl text::IntoFragment<'a>, px: f32, c: Color) -> Element<'a, Message> {
    container(text(s).size(px).color(c).wrapping(text::Wrapping::None))
        .center_x(Length::Fill)
        .clip(true)
        .into()
}

fn controls(app: &App) -> Element<'_, Message> {
    let state = app.playback();
    let caps = app.playback_caps();
    let actions = state.map(|s| s.actions).unwrap_or_default();
    let playing = state.is_some_and(|s| s.status == PlaybackStatus::Playing);
    let can_toggle = caps.pause_resume
        && if playing {
            actions.pause
        } else {
            actions.resume
        };
    let play = button(
        container(icon(
            if playing { Icon::Pause } else { Icon::Play },
            22.0,
            role::play_icon(),
        ))
        .center(Length::Fill),
    )
    .width(size::HIT)
    .height(size::HIT)
    .padding(0)
    .style(theme::play_button)
    .on_press_maybe(can_toggle.then_some(Message::PlayPause));

    let mut controls = row![].spacing(space::L).align_y(Alignment::Center);
    if caps.skip {
        controls = controls.push(icon_button(
            Icon::Previous,
            copy::t().player.previous,
            app.can_go_back()
                .then_some(Message::Transport(PlaybackCommand::Previous)),
            false,
        ));
    }
    controls = controls.push(play);
    if caps.skip {
        controls = controls.push(icon_button(
            Icon::Next,
            copy::t().player.next,
            actions
                .skip_next
                .then_some(Message::Transport(PlaybackCommand::Next)),
            false,
        ));
    }
    controls.into()
}
