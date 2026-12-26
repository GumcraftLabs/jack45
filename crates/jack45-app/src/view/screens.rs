//! Pantallas de contenido.

use iced::widget::{Space, button, column, container, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};
use jack45_core::model::{Track, format_duration, join_names};
use jack45_core::uri::{ItemKind, SpotifyUri};
use jack45_spotify::SearchType;
use jack45_ui::copy;
use jack45_ui::icons::Icon;
use jack45_ui::theme::{self, role, size, space, type_scale};
use jack45_ui::widgets::{
    brand_title, caption, cover, icon, message_state, section, spotify_attribution, virtual_list,
};

use super::parts::{
    Lead, card, card_item, cards, content_title, header, item_row, line, loaded, play_button,
    secondary_button, small_loader, track_row,
};
use crate::app::{App, EngineState, MAIN_SCROLL, ROW, SEARCH_INPUT};
use crate::dj::{DjMemory, DjState};
use crate::images::CoverSize;
use crate::message::{Detail, LibraryItems, LibraryTab, MenuItem, Message, Screen};

/// Pantalla con el título fijo: al bajar, el logo de Spotify sigue junto a su
/// contenido.
fn titled_page<'a>(
    title: &'a str,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    column![content_title(title), page(content)]
        .spacing(space::L)
        .height(Length::Fill)
        .into()
}

fn page<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    scrollable(container(content).padding(iced::Padding {
        top: 0.0,
        // Deja libre la barra de desplazamiento, de 10 px.
        right: space::L,
        bottom: space::XL,
        left: 0.0,
    }))
    .id(iced::widget::Id::new(MAIN_SCROLL))
    .height(Length::Fill)
    .style(theme::scroll)
    .into()
}

/// Reproduce desde la pista `i` de una lista suelta (no un contexto).
fn play_from(tracks: &[Track], i: usize) -> Message {
    Message::PlayTracks(tracks.iter().skip(i).map(|t| t.uri.clone()).collect())
}

fn track_list<'a>(app: &'a App, tracks: &'a [Track], limit: usize) -> Element<'a, Message> {
    column(tracks.iter().take(limit).enumerate().map(|(i, t)| {
        track_row(
            app,
            Lead::Cover,
            t,
            play_from(tracks, i),
            MenuItem::for_track(t, None),
            true,
        )
    }))
    .into()
}

// ---- Inicio ----

pub fn home(app: &App) -> Element<'_, Message> {
    loaded(app, app.home.as_ref(), |h| {
        let mut col = column![].spacing(space::XXL);
        let mut any = false;
        if let Ok(recent) = &h.recent
            && !recent.is_empty()
        {
            any = true;
            let rows = column(recent.iter().take(8).map(|r| {
                let t = &r.track;
                let play = match &r.context {
                    Some(c) if matches!(c.kind(), ItemKind::Album | ItemKind::Playlist) => {
                        Message::PlayContext(c.clone(), Some(t.uri.clone()))
                    }
                    _ => Message::PlayTracks(vec![t.uri.clone()]),
                };
                track_row(
                    app,
                    Lead::Cover,
                    t,
                    play,
                    MenuItem::for_track(t, r.context.as_ref()),
                    true,
                )
            }));
            col = col.push(section(copy::t().library.recent, rows.into()));
        }
        if let Ok(top) = &h.top
            && !top.is_empty()
        {
            any = true;
            col = col.push(section(copy::t().library.top, track_list(app, top, 10)));
        }
        if let Ok(pl) = &h.playlists
            && !pl.is_empty()
        {
            any = true;
            let items = pl
                .iter()
                .take(12)
                .map(|p| {
                    card_item(
                        app,
                        &p.artwork,
                        &p.name,
                        p.owner_name.clone().unwrap_or_default(),
                        Message::Navigate(Screen::Playlist(p.uri.clone())),
                        MenuItem::simple(&p.uri, &p.name, copy::t().library.playlist.into()),
                    )
                })
                .collect();
            col = col.push(section(copy::t().library.your_playlists, cards(items)));
        }
        if !any {
            col = col.push(message_state(
                copy::t().common.empty_list,
                Some((copy::t().common.search, Message::Navigate(Screen::Search))),
            ));
        }
        titled_page(copy::t().library.welcome, col)
    })
}

// ---- Búsqueda ----

pub fn search(app: &App) -> Element<'_, Message> {
    let input = text_input(copy::t().library.search_hint, &app.search.query)
        .id(iced::widget::Id::new(SEARCH_INPUT))
        .on_input(Message::SearchChanged)
        .padding([space::M, space::L])
        .size(17)
        .style(theme::input);
    let filters: [(Option<SearchType>, &str); 7] = [
        (None, copy::t().library.all),
        (Some(SearchType::Track), copy::t().library.songs),
        (Some(SearchType::Album), copy::t().library.albums),
        (Some(SearchType::Artist), copy::t().library.artists),
        (Some(SearchType::Playlist), copy::t().library.playlists),
        (Some(SearchType::Show), copy::t().library.podcasts),
        (Some(SearchType::Episode), copy::t().library.episodes),
    ];
    let chips = row(filters.into_iter().map(|(f, label)| {
        button(text(label).size(type_scale::LABEL))
            .padding([space::S, space::M])
            .style(theme::chip(app.search.filter == f))
            .on_press(Message::SearchFilter(f))
            .into()
    }))
    .spacing(space::S)
    .wrap();

    let results: Element<'_, Message> = match &app.search.results {
        None => message_state(copy::t().common.empty_list, None),
        some => loaded(app, some.as_ref(), |r| {
            if r.is_empty() {
                return message_state(copy::t().library.no_results, None);
            }
            let mut col = column![].spacing(space::XXL);
            if !r.tracks.is_empty() {
                col = col.push(section(
                    copy::t().library.songs,
                    track_list(app, &r.tracks, 10),
                ));
            }
            let groups: [(&str, Vec<Element<'_, Message>>); 5] = [
                (
                    copy::t().library.artists,
                    r.artists
                        .iter()
                        .map(|a| {
                            card_item(
                                app,
                                &a.artwork,
                                &a.name,
                                copy::t().library.artist.into(),
                                Message::Navigate(Screen::Artist(a.uri.clone())),
                                MenuItem::simple(&a.uri, &a.name, copy::t().library.artist.into()),
                            )
                        })
                        .collect(),
                ),
                (
                    copy::t().library.albums,
                    r.albums
                        .iter()
                        .map(|a| {
                            let artists = join_names(a.artists.iter().map(|x| x.name.as_str()));
                            card_item(
                                app,
                                &a.artwork,
                                &a.name,
                                artists.clone(),
                                Message::Navigate(Screen::Album(a.uri.clone())),
                                MenuItem::simple(&a.uri, &a.name, artists),
                            )
                        })
                        .collect(),
                ),
                (
                    copy::t().library.playlists,
                    r.playlists
                        .iter()
                        .map(|p| {
                            card_item(
                                app,
                                &p.artwork,
                                &p.name,
                                p.owner_name.clone().unwrap_or_default(),
                                Message::Navigate(Screen::Playlist(p.uri.clone())),
                                MenuItem::simple(
                                    &p.uri,
                                    &p.name,
                                    copy::t().library.playlist.into(),
                                ),
                            )
                        })
                        .collect(),
                ),
                (
                    copy::t().library.podcasts,
                    r.shows
                        .iter()
                        .map(|s| {
                            card_item(
                                app,
                                &s.artwork,
                                &s.name,
                                copy::t().library.podcast.into(),
                                Message::PlayContext(s.uri.clone(), None),
                                MenuItem::simple(&s.uri, &s.name, copy::t().library.podcast.into()),
                            )
                        })
                        .collect(),
                ),
                (
                    copy::t().library.episodes,
                    r.episodes
                        .iter()
                        .map(|e| {
                            let sub = e.show_name.clone().unwrap_or_default();
                            card_item(
                                app,
                                &e.artwork,
                                &e.name,
                                sub.clone(),
                                Message::PlayTracks(vec![e.uri.clone()]),
                                MenuItem::simple(&e.uri, &e.name, sub),
                            )
                        })
                        .collect(),
                ),
            ];
            for (title, items) in groups {
                if !items.is_empty() {
                    col = col.push(section(title, cards(items)));
                }
            }
            page(col)
        }),
    };
    column![
        content_title(copy::t().common.search),
        input,
        chips,
        results
    ]
    .spacing(space::L)
    .height(Length::Fill)
    .into()
}

// ---- Biblioteca ----

pub fn library(app: &App, tab: LibraryTab) -> Element<'_, Message> {
    let tabs = row(LibraryTab::ALL.into_iter().map(|t| {
        button(text(t.label()).size(type_scale::LABEL))
            .padding([space::S, space::M])
            .style(theme::chip(t == tab))
            .on_press(Message::Navigate(Screen::Library(t)))
            .into()
    }))
    .spacing(space::S)
    .wrap();
    let body = loaded(app, app.library.get(&tab), |d| {
        if d.items.is_empty() {
            return message_state(
                copy::t().common.empty_list,
                Some((copy::t().common.search, Message::Navigate(Screen::Search))),
            );
        }
        let list = virtual_list(
            MAIN_SCROLL,
            d.items.len(),
            ROW,
            app.viewport,
            |i| library_row(app, &d.items, i),
            |v| Message::Scrolled(v.into()),
        );
        let mut col = column![].spacing(space::L).height(Length::Fill);
        if tab == LibraryTab::Tracks {
            col = col.push(liked_header(d.total));
        }
        let mut col = col.push(list);
        if d.loading_more {
            col = col.push(container(small_loader(app)).center_x(Length::Fill));
        }
        col.into()
    });
    column![content_title(copy::t().library.your_library), tabs, body]
        .spacing(space::L)
        .height(Length::Fill)
        .into()
}

/// Acciones de «Me gusta»: suenan como una lista continua, no solo lo cargado.
fn liked_header<'a>(total: Option<u32>) -> Element<'a, Message> {
    let mut r = row![
        play_button(
            copy::t().common.play,
            Some(Message::PlayLiked {
                start: None,
                shuffle: false
            })
        ),
        secondary_button(
            copy::t().common.shuffle,
            Some(Message::PlayLiked {
                start: None,
                shuffle: true
            })
        ),
    ]
    .spacing(space::S)
    .align_y(Alignment::Center);
    if let Some(n) = total {
        r = r.push(caption(songs(n as usize)));
    }
    r.into()
}

fn library_row<'a>(app: &'a App, items: &'a LibraryItems, i: usize) -> Element<'a, Message> {
    match items {
        LibraryItems::Tracks(v) => match v.get(i) {
            Some(t) => track_row(
                app,
                Lead::Cover,
                t,
                Message::PlayLiked {
                    start: Some(i),
                    shuffle: false,
                },
                MenuItem::for_track(t, None),
                true,
            ),
            None => Space::new().into(),
        },
        LibraryItems::Playlists(v) => match v.get(i) {
            Some(p) => item_row(
                app,
                &p.artwork,
                &p.name,
                match (&p.owner_name, p.total_items) {
                    (Some(o), Some(n)) => format!("{o} · {}", item_count(n)),
                    (Some(o), None) => o.clone(),
                    (None, Some(n)) => item_count(n),
                    (None, None) => String::new(),
                },
                Message::Navigate(Screen::Playlist(p.uri.clone())),
                Some(MenuItem::simple(
                    &p.uri,
                    &p.name,
                    copy::t().library.playlist.into(),
                )),
            ),
            None => Space::new().into(),
        },
        LibraryItems::Albums(v) => match v.get(i) {
            Some(a) => {
                let artists = join_names(a.artists.iter().map(|x| x.name.as_str()));
                item_row(
                    app,
                    &a.artwork,
                    &a.name,
                    artists.clone(),
                    Message::Navigate(Screen::Album(a.uri.clone())),
                    Some(MenuItem::simple(&a.uri, &a.name, artists)),
                )
            }
            None => Space::new().into(),
        },
        LibraryItems::Artists(v) => match v.get(i) {
            Some(a) => item_row(
                app,
                &a.artwork,
                &a.name,
                copy::t().library.artist.into(),
                Message::Navigate(Screen::Artist(a.uri.clone())),
                None,
            ),
            None => Space::new().into(),
        },
        LibraryItems::Shows(v) => match v.get(i) {
            Some(s) => item_row(
                app,
                &s.artwork,
                &s.name,
                copy::t().library.podcast.into(),
                Message::PlayContext(s.uri.clone(), None),
                Some(MenuItem::simple(
                    &s.uri,
                    &s.name,
                    copy::t().library.podcast.into(),
                )),
            ),
            None => Space::new().into(),
        },
        LibraryItems::Episodes(v) => match v.get(i) {
            Some(e) => {
                let sub = match &e.show_name {
                    Some(s) => format!("{s} · {}", format_duration(e.duration)),
                    None => format_duration(e.duration),
                };
                item_row(
                    app,
                    &e.artwork,
                    &e.name,
                    sub.clone(),
                    Message::PlayTracks(vec![e.uri.clone()]),
                    Some(MenuItem::simple(&e.uri, &e.name, sub)),
                )
            }
            None => Space::new().into(),
        },
    }
}

// ---- Álbum, playlist y artista ----

fn save_toggle<'a>(
    app: &'a App,
    uri: &SpotifyUri,
    saved: Option<bool>,
) -> Option<Element<'a, Message>> {
    if !app.library_caps.modify_saved {
        return None;
    }
    let saved = saved?;
    let (label, msg) = if saved {
        (
            copy::t().library.remove,
            Message::ToggleSaved(uri.clone(), false),
        )
    } else {
        (
            copy::t().library.save,
            Message::ToggleSaved(uri.clone(), true),
        )
    };
    Some(secondary_button(label, Some(msg)))
}

pub fn detail(app: &App) -> Element<'_, Message> {
    let load = app.detail.as_ref().map(|(_, l)| l);
    loaded(app, load, |d| match d {
        Detail::Album(a) => {
            let al = &a.album;
            let artists = join_names(al.artists.iter().map(|x| x.name.as_str()));
            let year = al
                .release_date
                .as_deref()
                .and_then(|d| d.get(..4))
                .unwrap_or_default();
            let meta = match (year.is_empty(), a.tracks.len()) {
                (true, n) => songs(n),
                (false, n) => format!("{year} · {}", songs(n)),
            };
            let mut actions = vec![play_button(
                copy::t().common.play,
                Some(Message::PlayContext(al.uri.clone(), None)),
            )];
            if let Some(t) = save_toggle(app, &al.uri, a.saved) {
                actions.push(t);
            }
            let list = virtual_list(
                MAIN_SCROLL,
                a.tracks.len(),
                ROW,
                app.viewport,
                |i| match a.tracks.get(i) {
                    Some(t) => track_row(
                        app,
                        Lead::Index(i),
                        t,
                        Message::PlayContext(al.uri.clone(), Some(t.uri.clone())),
                        MenuItem::for_track(t, Some(&al.uri)),
                        false,
                    ),
                    None => Space::new().into(),
                },
                |v| Message::Scrolled(v.into()),
            );
            column![
                header(
                    app,
                    &al.artwork,
                    copy::t().library.album,
                    &al.name,
                    vec![artists, meta],
                    actions,
                    &al.uri
                ),
                list
            ]
            .spacing(space::XL)
            .height(Length::Fill)
            .into()
        }
        Detail::Playlist(p) => {
            let pl = &p.playlist;
            let mine = app.profile.as_ref().is_some_and(|me| me.id == pl.owner_id);
            let owner = pl.owner_name.clone().unwrap_or_default();
            let total = pl.total_items.map(item_count).unwrap_or_default();
            let meta = [owner, total]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
            let lines = vec![pl.description.clone().unwrap_or_default(), meta];
            let actions = vec![play_button(
                copy::t().common.play,
                Some(Message::PlayContext(pl.uri.clone(), None)),
            )];
            let body: Element<'_, Message> = if p.tracks.is_empty() {
                message_state(copy::t().common.empty_list, None)
            } else {
                let list = virtual_list(
                    MAIN_SCROLL,
                    p.tracks.len(),
                    ROW,
                    app.viewport,
                    |i| match p.tracks.get(i) {
                        Some(t) => {
                            let mut menu = MenuItem::for_track(t, Some(&pl.uri));
                            if mine {
                                menu.in_own_playlist =
                                    Some((pl.uri.clone(), pl.snapshot_id.clone()));
                            }
                            track_row(
                                app,
                                Lead::Cover,
                                t,
                                Message::PlayContext(pl.uri.clone(), Some(t.uri.clone())),
                                menu,
                                true,
                            )
                        }
                        None => Space::new().into(),
                    },
                    |v| Message::Scrolled(v.into()),
                );
                let mut col = column![list].height(Length::Fill);
                if p.loading_more {
                    col = col.push(container(small_loader(app)).center_x(Length::Fill));
                }
                col.into()
            };
            column![
                header(
                    app,
                    &pl.artwork,
                    copy::t().library.playlist,
                    &pl.name,
                    lines,
                    actions,
                    &pl.uri
                ),
                body
            ]
            .spacing(space::XL)
            .height(Length::Fill)
            .into()
        }
        Detail::Artist(a) => {
            let ar = &a.artist;
            let genres = ar
                .genres
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            let actions = vec![play_button(
                copy::t().common.play,
                Some(Message::PlayContext(ar.uri.clone(), None)),
            )];
            let mut col = column![header(
                app,
                &ar.artwork,
                copy::t().library.artist,
                &ar.name,
                vec![genres],
                actions,
                &ar.uri
            )]
            .spacing(space::XXL);
            if !a.albums.is_empty() {
                col = col.push(section(
                    copy::t().library.albums,
                    cards(album_cards(app, &a.albums, &ar.name)),
                ));
            }
            if !a.singles.is_empty() {
                col = col.push(section(
                    copy::t().library.singles,
                    cards(album_cards(app, &a.singles, &ar.name)),
                ));
            }
            page(col)
        }
    })
}

fn album_cards<'a>(
    app: &'a App,
    list: &'a [jack45_core::model::Album],
    artist: &'a str,
) -> Vec<Element<'a, Message>> {
    list.iter()
        .map(|al| {
            let year = al
                .release_date
                .as_deref()
                .and_then(|d| d.get(..4))
                .unwrap_or_default()
                .to_owned();
            card_item(
                app,
                &al.artwork,
                &al.name,
                year,
                Message::Navigate(Screen::Album(al.uri.clone())),
                MenuItem::simple(&al.uri, &al.name, artist.to_owned()),
            )
        })
        .collect()
}

// ---- Sonando ----

pub fn now_playing(app: &App) -> Element<'_, Message> {
    let Some(item) = app.playback().and_then(|s| s.item.as_ref()) else {
        return message_state(
            copy::t().player.nothing,
            Some((copy::t().common.search, Message::Navigate(Screen::Search))),
        );
    };
    let mut info = column![
        text(item.name.as_str())
            .size(type_scale::TITLE)
            .font(theme::SYSTEM_SEMIBOLD)
            .color(role::text()),
        text(item.artists.join(", "))
            .size(type_scale::SUBTITLE)
            .color(role::text_soft()),
    ]
    .spacing(space::S)
    .align_x(Alignment::Center);
    if let Some(album) = &item.album {
        info = info.push(caption(album.as_str()));
    }
    if let Some(d) = app.device_label() {
        info = info.push(
            row![icon(Icon::Device, 16.0, role::text_muted()), caption(d)]
                .spacing(space::XS)
                .align_y(Alignment::Center),
        );
    }
    info = info.push(spotify_attribution(
        crate::images::spotify_logo(),
        Some(Message::OpenUrl(item.uri.open_url())),
    ));
    page(
        container(
            column![
                cover(
                    app.images.get_for(&item.artwork, CoverSize::Large),
                    size::NOW_PLAYING_COVER
                ),
                info
            ]
            .spacing(space::XL)
            .align_x(Alignment::Center),
        )
        .center_x(Length::Fill)
        .padding([space::XL, 0.0]),
    )
}

// ---- Dispositivos ----

pub fn devices(app: &App) -> Element<'_, Message> {
    let local: Element<'_, Message> = {
        let (text_main, action): (String, Option<(&str, Message)>) = match &app.engine_state {
            EngineState::Off => (
                copy::t().settings.remote_body.into(),
                Some((
                    copy::t().common.settings,
                    Message::Navigate(Screen::Settings),
                )),
            ),
            EngineState::NotConfigured(missing) => (
                format!("{} {}", copy::t().settings.soloist_body, missing.text()),
                Some((
                    copy::t().common.settings,
                    Message::Navigate(Screen::Settings),
                )),
            ),
            EngineState::Starting(_) => (copy::t().devices.starting.into(), None),
            EngineState::Failed(e) => (
                copy::error_message(&jack45_core::Error::Playback(e.clone())).into(),
                Some((copy::t().common.retry, Message::StartEngine)),
            ),
            EngineState::Running if !app.local.link.logged_in => {
                (copy::t().devices.pairing.into(), None)
            }
            EngineState::Running if app.local.state.is_active => {
                (copy::t().devices.playing.into(), None)
            }
            EngineState::Running => (
                copy::t().devices.ready.into(),
                Some((copy::t().devices.listen_here, Message::ActivateLocal)),
            ),
        };
        let mut col = column![
            row![
                icon(Icon::Device, size::ICON, role::accent()),
                text((copy::t().devices.this_device)(
                    &app.cfg.playback.device_name
                ))
                .size(type_scale::BODY)
                .font(theme::SYSTEM_SEMIBOLD),
            ]
            .spacing(space::S)
            .align_y(Alignment::Center),
            text(text_main)
                .size(type_scale::BODY)
                .color(role::text_soft()),
        ]
        .spacing(space::S);
        if let Some((label, msg)) = action {
            col = col.push(secondary_button(label, Some(msg)));
        }
        if matches!(app.engine_state, EngineState::Starting(_)) {
            col = col.push(small_loader(app));
        }
        container(col)
            .padding(space::L)
            .width(Length::Fill)
            .style(card)
            .into()
    };
    let list = loaded(app, app.devices.as_ref(), |devices| {
        let local_name = &app.cfg.playback.device_name;
        let others: Vec<_> = devices
            .iter()
            .filter(|d| &d.name != local_name || app.engine.is_none())
            .collect();
        if others.is_empty() {
            return caption(copy::t().devices.none).into();
        }
        column(others.into_iter().map(|d| {
            let mut sub = d.kind.clone();
            if d.is_active {
                sub = (copy::t().devices.active)(&sub);
            }
            let target =
                d.id.clone()
                    .filter(|_| !d.is_restricted && !d.is_active)
                    .map(Message::Transfer);
            button(
                row![
                    icon(
                        Icon::Device,
                        size::ICON,
                        if d.is_active {
                            role::accent()
                        } else {
                            role::text_soft()
                        }
                    ),
                    column![
                        line(d.name.as_str(), type_scale::BODY, role::text()),
                        line(sub, type_scale::CAPTION, role::text_muted())
                    ]
                    .spacing(2)
                ]
                .spacing(space::M)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .height(ROW)
            .padding([0.0, space::M])
            .style(theme::row_button(d.is_active))
            .on_press_maybe(target)
            .into()
        }))
        .spacing(space::XS)
        .into()
    });
    page(
        column![
            brand_title(copy::t().devices.title, type_scale::TITLE),
            local,
            row![
                text(copy::t().devices.others)
                    .size(type_scale::SUBTITLE)
                    .font(theme::BESLEY),
                Space::new().width(Length::Fill),
                secondary_button(copy::t().devices.refresh, Some(Message::LoadDevices)),
            ]
            .align_y(Alignment::Center),
            list,
        ]
        .spacing(space::L),
    )
}

/// «1 canción», «8 canciones».
fn songs(n: usize) -> String {
    (copy::t().library.song_count)(n)
}

/// «12 elementos», para las playlists.
fn item_count(n: u32) -> String {
    (copy::t().library.item_count)(n as usize)
}

/// DJ Jack: sets armados con tu música, uno tras otro.
pub fn dj(app: &App) -> Element<'_, Message> {
    let about = text(copy::t().dj.about)
        .size(type_scale::BODY)
        .color(role::text_soft());
    let caps = app.playback_caps();
    let can_play = caps.play_uri;
    let body: Element<'_, Message> = match &app.dj {
        DjState::Off => {
            let mut col = column![play_button(
                copy::t().dj.start,
                can_play.then_some(Message::DjStart)
            )]
            .spacing(space::M);
            if let Some(n) = app
                .dj_last
                .as_ref()
                .map(DjMemory::track_count)
                .filter(|n| *n > 0)
            {
                col = col.push(caption((copy::t().dj.saved_session)(&songs(n))));
            }
            col.into()
        }
        DjState::Loading(_) => small_loader(app),
        DjState::Failed(jack45_core::Error::NotFound) => message_state(
            copy::t().dj.not_enough,
            Some((copy::t().common.retry, Message::DjStart)),
        ),
        DjState::Failed(e) => message_state(
            copy::error_message(e),
            Some((copy::t().common.retry, Message::DjStart)),
        ),
        DjState::On(run) => {
            let (label, intro, tracks) = run.now().map_or(("", "", &[][..]), |s| {
                (s.kind.label(), s.intro.as_str(), &s.tracks[..])
            });
            let saying = container(
                column![
                    caption(label),
                    text(intro)
                        .size(type_scale::SUBTITLE)
                        .font(theme::BESLEY)
                        .color(role::text()),
                ]
                .spacing(space::XS),
            )
            .padding(space::L)
            .width(Length::Fill)
            .style(card);
            let actions = row![
                secondary_button(
                    copy::t().dj.another,
                    run.next().map(|_| Message::DjAnotherSet)
                ),
                secondary_button(copy::t().dj.stop, Some(Message::DjStop)),
            ]
            .spacing(space::S);
            // Al elegir una canción, lo anterior queda detrás (ver
            // `DjRun::order`).
            let start = run.now_start();
            let rows = column(tracks.iter().enumerate().map(|(i, t)| {
                track_row(
                    app,
                    Lead::Index(i),
                    t,
                    Message::DjPlayAt(start + i),
                    MenuItem::for_track(t, None),
                    true,
                )
            }))
            .spacing(space::XS);
            let mut col = column![saying, actions, rows].spacing(space::L);
            col = col.push(caption(match run.next() {
                Some(next) => {
                    (copy::t().dj.next_set)(&next.kind.label(), &songs(next.tracks.len()))
                }
                None => copy::t().dj.ran_out.into(),
            }));
            col = col.push(caption(copy::t().dj.stop_note));
            if !run.past.is_empty() {
                let mut list = column![caption(copy::t().dj.last_session_note)].spacing(space::M);
                let mut i = 0;
                for past in &run.past {
                    let mut group = column![caption(past.kind.label())].spacing(space::XS);
                    for t in &past.tracks {
                        group = group.push(track_row(
                            app,
                            Lead::Index(i),
                            t,
                            Message::DjPlayAt(i),
                            MenuItem::for_track(t, None),
                            true,
                        ));
                        i += 1;
                    }
                    list = list.push(group);
                }
                col = col.push(section(copy::t().dj.last_session, list.into()));
            }
            col.into()
        }
    };
    titled_page("DJ Jack", column![about, body].spacing(space::L))
}
