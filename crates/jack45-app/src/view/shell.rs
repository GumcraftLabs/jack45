//! Marco de la app: navegación, contenido, cola y barra de reproducción.

use iced::widget::{
    Space, button, column, container, mouse_area, progress_bar, row, rule, scrollable, slider, svg,
    text,
};
use iced::{Alignment, Element, Length, Theme};
use jack45_core::model::format_duration;
use jack45_core::playback::{PlaybackStatus, QueueSource, RepeatMode};
use jack45_ui::copy;
use jack45_ui::icons::{self, Icon};
use jack45_ui::theme::{self, role, size, space, type_scale};
use jack45_ui::widgets::{brand_title, caption, cover, icon, icon_button, spotify_icon};

use super::parts::{line, notice_button, side_panel};
use super::{legal, screens, settings};
use crate::app::App;
use crate::images::CoverSize;
use crate::message::{LibraryTab, Load, MenuItem, Message, Screen};

pub fn shell(app: &App) -> Element<'_, Message> {
    let mut main = row![sidebar(app), content(app)].height(Length::Fill);
    if app.cfg.appearance.show_queue {
        main = main.push(queue_panel(app));
    }
    column![main, player_bar(app)].into()
}

fn nav_item<'a>(i: Icon, label: &'a str, target: Screen, selected: bool) -> Element<'a, Message> {
    let tint = if selected {
        role::text()
    } else {
        role::text_soft()
    };
    button(
        container(
            row![
                icon(i, size::ICON, tint),
                text(label).size(type_scale::LABEL)
            ]
            .spacing(space::M)
            .align_y(Alignment::Center),
        )
        .center_y(Length::Fill),
    )
    .width(Length::Fill)
    .height(size::HIT)
    .padding([0.0, space::M])
    .style(theme::nav_button(selected))
    .on_press(Message::Navigate(target))
    .into()
}

fn sidebar(app: &App) -> Element<'_, Message> {
    let s = &app.screen;
    let nav = column![
        nav_item(
            Icon::Home,
            copy::t().library.home,
            Screen::Home,
            *s == Screen::Home
        ),
        nav_item(
            Icon::Search,
            copy::t().common.search,
            Screen::Search,
            *s == Screen::Search
        ),
        nav_item(
            Icon::Library,
            copy::t().library.library,
            Screen::Library(LibraryTab::Playlists),
            matches!(s, Screen::Library(t) if *t != LibraryTab::Tracks)
        ),
        nav_item(
            Icon::Liked,
            copy::t().library.liked,
            Screen::Library(LibraryTab::Tracks),
            *s == Screen::Library(LibraryTab::Tracks)
        ),
        nav_item(
            Icon::Play,
            copy::t().library.now_playing,
            Screen::NowPlaying,
            *s == Screen::NowPlaying
        ),
        nav_item(Icon::Disc, "DJ Jack", Screen::Dj, *s == Screen::Dj),
        nav_item(
            Icon::Device,
            copy::t().devices.title,
            Screen::Devices,
            *s == Screen::Devices
        ),
    ]
    .spacing(space::XS);

    let playlists: Element<'_, Message> = match app.home.as_ref().and_then(Load::ready) {
        Some(h) => match &h.playlists {
            Ok(list) => scrollable(
                column(list.iter().map(|p| {
                    let selected = *s == Screen::Playlist(p.uri.clone());
                    button(line(
                        p.name.as_str(),
                        type_scale::CAPTION + 1.0,
                        if selected {
                            role::text()
                        } else {
                            role::text_soft()
                        },
                    ))
                    .width(Length::Fill)
                    .padding([space::S, space::M])
                    .style(theme::nav_button(selected))
                    .on_press(Message::Navigate(Screen::Playlist(p.uri.clone())))
                    .into()
                }))
                .spacing(2),
            )
            .height(Length::Fill)
            .style(theme::scroll)
            .into(),
            Err(_) => Space::new().height(Length::Fill).into(),
        },
        None => Space::new().height(Length::Fill).into(),
    };

    container(
        column![
            container(svg(icons::logo()).width(120)).padding([space::S, space::M]),
            nav,
            rule::horizontal(1).style(|_: &Theme| rule::Style {
                color: role::line(),
                radius: 0.0.into(),
                fill_mode: rule::FillMode::Full,
                snap: true,
            }),
            container(caption(copy::t().library.your_playlists)).padding([0.0, space::M]),
            playlists,
            nav_item(
                Icon::Settings,
                copy::t().common.settings,
                Screen::Settings,
                *s == Screen::Settings
            ),
        ]
        .spacing(space::M),
    )
    .width(size::SIDEBAR)
    .height(Length::Fill)
    .padding(space::M)
    .style(side_panel)
    .into()
}

fn content(app: &App) -> Element<'_, Message> {
    let mut col = column![].spacing(space::M).height(Length::Fill);
    if let Some(n) = &app.notice {
        let mut bar = row![
            text(n.text.as_str())
                .size(type_scale::BODY)
                .width(Length::Fill)
        ]
        .spacing(space::M)
        .align_y(Alignment::Center);
        if let Some((label, msg)) = &n.action {
            bar = bar.push(
                button(text(*label).size(type_scale::LABEL))
                    .padding([space::S, space::M])
                    .style(notice_button(n.warning))
                    .on_press(msg.clone()),
            );
        }
        bar = bar.push(
            button(text(copy::t().common.close).size(type_scale::LABEL))
                .padding([space::S, space::M])
                .style(notice_button(n.warning))
                .on_press(Message::DismissNotice),
        );
        col = col.push(
            container(bar)
                .padding([space::S, space::L])
                .width(Length::Fill)
                .style(if n.warning {
                    theme::warning_notice
                } else {
                    theme::info_notice
                }),
        );
    }
    let screen = match &app.screen {
        Screen::Home => screens::home(app),
        Screen::Search => screens::search(app),
        Screen::Library(tab) => screens::library(app, *tab),
        Screen::Album(_) | Screen::Playlist(_) | Screen::Artist(_) => screens::detail(app),
        Screen::NowPlaying => screens::now_playing(app),
        Screen::Devices => screens::devices(app),
        Screen::Dj => screens::dj(app),
        Screen::Settings => settings::settings(app),
        Screen::Legal(doc) => legal::screen(*doc),
    };
    let back: Element<'_, Message> = if matches!(
        app.screen,
        Screen::Album(_) | Screen::Playlist(_) | Screen::Artist(_) | Screen::Legal(_)
    ) {
        icon_button(
            Icon::Back,
            copy::t().library.go_back,
            Some(Message::Back),
            false,
        )
    } else {
        Space::new().into()
    };
    col = col.push(back).push(screen);
    container(col)
        .padding([space::L, space::XL])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::app_background)
        .into()
}

fn queue_panel(app: &App) -> Element<'_, Message> {
    let q = app.queue();
    let list: Element<'_, Message> = if q.upcoming.is_empty() {
        container(
            text(copy::t().player.empty_queue)
                .size(type_scale::BODY)
                .color(role::text_soft()),
        )
        .padding([space::S, 0.0])
        .into()
    } else {
        scrollable(column(q.upcoming.iter().take(50).map(|e| {
            let source = match e.source {
                QueueSource::Queue => copy::t().player.from_queue,
                QueueSource::Context => "",
                QueueSource::Autoplay => copy::t().player.suggested,
                QueueSource::Unspecified => "",
            };
            let artists = e.item.artists.join(", ");
            let sub = if source.is_empty() {
                artists
            } else {
                format!("{source} · {artists}")
            };
            let menu = MenuItem::simple(&e.item.uri, &e.item.name, e.item.artists.join(", "));
            mouse_area(
                row![
                    cover(
                        app.images.get_for(&e.item.artwork, CoverSize::Row),
                        size::ROW_COVER
                    ),
                    column![
                        line(e.item.name.as_str(), type_scale::BODY, role::text()),
                        line(sub, type_scale::CAPTION, role::text_muted()),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                ]
                .spacing(space::M)
                .height(size::ROW)
                .align_y(Alignment::Center),
            )
            .on_right_press(Message::OpenMenu(Box::new(menu)))
            .into()
        })))
        .height(Length::Fill)
        .style(theme::scroll)
        .into()
    };
    let caps = app.playback_caps();
    let note: Element<'_, Message> = if caps.queue_read && !caps.queue_reorder {
        caption(copy::t().player.queue_note).into()
    } else {
        Space::new().into()
    };
    container(
        column![
            row![
                brand_title(copy::t().player.up_next, type_scale::SUBTITLE),
                Space::new().width(Length::Fill),
                icon_button(
                    Icon::Close,
                    copy::t().player.hide_queue,
                    Some(Message::SetShowQueue(false)),
                    false
                ),
            ]
            .align_y(Alignment::Center),
            list,
            note,
        ]
        .spacing(space::M),
    )
    .width(size::QUEUE)
    .height(Length::Fill)
    .padding(space::L)
    .style(side_panel)
    .into()
}

pub(super) fn progress_style(_: &Theme) -> progress_bar::Style {
    progress_bar::Style {
        background: role::track().into(),
        bar: role::accent().into(),
        border: iced::border::rounded(2.0),
    }
}

fn player_bar(app: &App) -> Element<'_, Message> {
    let state = app.playback();
    let item = state.and_then(|s| s.item.as_ref());
    let caps = app.playback_caps();
    let actions = state.map(|s| s.actions).unwrap_or_default();

    let left: Element<'_, Message> = match item {
        Some(i) => button(
            row![
                cover(app.images.get_for(&i.artwork, CoverSize::Row), 56.0),
                column![
                    line(i.name.as_str(), type_scale::BODY, role::text()),
                    line(
                        i.artists.join(", "),
                        type_scale::CAPTION,
                        role::text_muted()
                    ),
                ]
                .spacing(2)
                .width(Length::Fill),
                spotify_icon(crate::images::spotify_icon()),
            ]
            .spacing(space::M)
            .align_y(Alignment::Center),
        )
        .padding(space::XS)
        .style(theme::ghost_button)
        .on_press(Message::Navigate(Screen::NowPlaying))
        .into(),
        None => container(caption(copy::t().player.nothing))
            .center_y(Length::Fill)
            .into(),
    };

    let playing = state.is_some_and(|s| s.status == PlaybackStatus::Playing);
    let can_toggle = item.is_some()
        && caps.pause_resume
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
    let play: Element<'_, Message> = iced::widget::tooltip(
        play,
        container(
            text(if playing {
                copy::t().player.pause
            } else {
                copy::t().common.play
            })
            .size(type_scale::CAPTION),
        )
        .padding([space::XS, space::S])
        .style(theme::panel),
        iced::widget::tooltip::Position::Top,
    )
    .into();

    let mut controls = row![].spacing(space::S).align_y(Alignment::Center);
    if caps.shuffle {
        controls = controls.push(icon_button(
            Icon::Shuffle,
            copy::t().common.shuffle,
            (item.is_some() && actions.shuffle).then_some(Message::ToggleShuffle),
            state.is_some_and(|s| s.shuffle),
        ));
    }
    if caps.skip {
        controls = controls.push(icon_button(
            Icon::Previous,
            copy::t().player.previous,
            (item.is_some() && app.can_go_back()).then_some(Message::Transport(
                jack45_core::playback::PlaybackCommand::Previous,
            )),
            false,
        ));
    }
    controls = controls.push(play);
    if caps.skip {
        controls = controls.push(icon_button(
            Icon::Next,
            copy::t().player.next,
            (item.is_some() && actions.skip_next).then_some(Message::Transport(
                jack45_core::playback::PlaybackCommand::Next,
            )),
            false,
        ));
    }
    if caps.repeat {
        let mode = state.map(|s| s.repeat).unwrap_or_default();
        let (i, label) = match mode {
            RepeatMode::Off => (Icon::Repeat, copy::t().player.repeat),
            RepeatMode::Context => (Icon::Repeat, copy::t().player.repeat_all),
            RepeatMode::Track => (Icon::RepeatOne, copy::t().player.repeat_one),
        };
        controls = controls.push(icon_button(
            i,
            label,
            (item.is_some() && actions.repeat).then_some(Message::CycleRepeat),
            mode != RepeatMode::Off,
        ));
    }

    let duration = item.map(|i| i.duration).unwrap_or_default();
    let dur_ms = duration.as_millis() as f32;
    let pos_ms = app
        .seek_preview
        .unwrap_or_else(|| app.position().as_millis() as f32)
        .min(dur_ms.max(0.0));
    let bar: Element<'_, Message> = if item.is_some() && caps.seek && actions.seek && dur_ms > 0.0 {
        slider(0.0..=dur_ms, pos_ms, Message::SeekChanged)
            .on_release(Message::SeekReleased)
            .step(1000.0_f32)
            .style(theme::slider)
            .into()
    } else {
        progress_bar(0.0..=dur_ms.max(1.0), pos_ms)
            .girth(4)
            .style(progress_style)
            .into()
    };
    let progress = row![
        container(caption(format_duration(std::time::Duration::from_millis(
            pos_ms as u64
        ))))
        .width(52)
        .align_x(Alignment::End),
        bar,
        container(caption(format_duration(duration))).width(52),
    ]
    .spacing(space::S)
    .align_y(Alignment::Center);
    let center = column![container(controls).center_x(Length::Fill), progress,]
        .spacing(space::XS)
        .width(Length::FillPortion(2))
        .max_width(640);

    let device = button(
        container(
            row![
                icon(Icon::Device, 18.0, role::text_soft()),
                line(
                    app.device_label()
                        .unwrap_or_else(|| copy::t().player.no_device.into()),
                    type_scale::CAPTION,
                    role::text_soft()
                ),
            ]
            .spacing(space::S)
            .align_y(Alignment::Center),
        )
        .center_y(Length::Fill),
    )
    .width(Length::Fill)
    .height(size::HIT)
    .padding([0.0, space::S])
    .style(theme::ghost_button)
    .on_press(Message::Navigate(Screen::Devices));
    let mut right = row![device].spacing(space::XS).align_y(Alignment::Center);
    right = right.push(icon_button(
        Icon::Mini,
        copy::t().player.mini,
        Some(Message::ToggleMini),
        false,
    ));
    right = right.push(icon_button(
        Icon::Queue,
        copy::t().player.queue,
        Some(Message::SetShowQueue(!app.cfg.appearance.show_queue)),
        app.cfg.appearance.show_queue,
    ));
    if caps.volume && state.is_some() {
        let vol = app
            .volume_preview
            .unwrap_or_else(|| f32::from(state.and_then(|s| s.volume).unwrap_or(0)));
        right = right.push(icon(
            if vol <= 0.0 {
                Icon::VolumeMuted
            } else {
                Icon::Volume
            },
            size::ICON,
            role::text_soft(),
        ));
        right = right.push(
            slider(0.0..=100.0, vol, Message::VolumeChanged)
                .on_release(Message::VolumeReleased)
                .width(96)
                .style(theme::slider),
        );
    }

    container(
        row![
            container(left)
                .width(Length::FillPortion(1))
                .height(Length::Fill),
            center,
            container(right)
                .width(Length::FillPortion(1))
                .align_x(Alignment::End)
                .center_y(Length::Fill),
        ]
        .spacing(space::L)
        .align_y(Alignment::Center),
    )
    .height(size::PLAYER_BAR)
    .width(Length::Fill)
    .padding([space::M, space::L])
    .style(side_panel)
    .into()
}
