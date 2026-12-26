//! Piezas compartidas por las pantallas: filas, tarjetas, encabezados y
//! menú contextual.

use iced::widget::{Space, button, column, container, mouse_area, row, scrollable, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Theme, border};
use jack45_core::model::{Artwork, Track, format_duration};
use jack45_core::uri::{ItemKind, SpotifyUri};
use jack45_ui::copy;
use jack45_ui::icons::Icon;
use jack45_ui::theme::{self, radius, role, size, space, type_scale};
use jack45_ui::widgets::{
    brand_title, caption, cover, explicit_badge, icon, icon_button, loader, message_state,
    spotify_attribution, spotify_logo,
};

use crate::app::{App, ROW};
use crate::images::CoverSize;
use crate::message::{Load, MenuAction, MenuItem, MenuState, Message};

/// Panel lateral a toda altura: Telón sin esquinas.
pub fn side_panel(_: &Theme) -> container::Style {
    container::Style {
        background: Some(role::surface().into()),
        text_color: Some(role::text()),
        ..container::Style::default()
    }
}

/// Tarjeta con esquinas de 12 px.
pub fn card(theme: &Theme) -> container::Style {
    theme::panel(theme)
}

/// Fondo del menú contextual: Noche translúcida, sin sombra.
fn scrim(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(role::scrim())),
        ..container::Style::default()
    }
}

/// Botón de texto sobre un aviso (Ámbar o Telón).
pub fn notice_button(warning: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let fg = if warning {
            role::on_warning()
        } else {
            role::text()
        };
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: hovered.then_some(Background::Color(Color { a: 0.12, ..fg })),
            text_color: fg,
            border: Border {
                color: fg,
                width: 1.0,
                radius: radius::CONTROL.into(),
            },
            ..button::Style::default()
        }
    }
}

/// Elemento de menú: fila de 44 px, texto a la izquierda.
fn menu_entry<'a>(label: &'a str, msg: Option<Message>) -> Element<'a, Message> {
    button(
        container(text(label).size(type_scale::LABEL))
            .center_y(Length::Fill)
            .padding([0.0, space::M]),
    )
    .width(Length::Fill)
    .height(size::HIT)
    .padding(0)
    .style(theme::ghost_button)
    .on_press_maybe(msg)
    .into()
}

pub fn clipped<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content).clip(true).width(Length::Fill).into()
}

pub fn line<'a>(s: impl text::IntoFragment<'a>, px: f32, c: Color) -> Element<'a, Message> {
    clipped(text(s).size(px).color(c).wrapping(text::Wrapping::None))
}

pub fn album_art(t: &Track) -> &[Artwork] {
    t.album
        .as_ref()
        .map(|a| a.artwork.as_slice())
        .unwrap_or(&[])
}

pub enum Lead {
    Index(usize),
    Cover,
}

/// Fila de canción de alto fijo. Clic: reproducir. Clic derecho o
/// botón «Más acciones»: menú contextual.
pub fn track_row<'a>(
    app: &'a App,
    lead: Lead,
    t: &'a Track,
    on_play: Message,
    menu: MenuItem,
    show_album: bool,
) -> Element<'a, Message> {
    let current = app
        .playback()
        .and_then(|s| s.item.as_ref())
        .is_some_and(|i| i.uri == t.uri);
    let playable = t.playable != Some(false);
    let title_color = match (current, playable) {
        (true, _) => role::accent(),
        (false, true) => role::text(),
        (false, false) => role::text_muted(),
    };
    let lead: Element<'a, Message> = match lead {
        Lead::Index(i) => container(caption((i + 1).to_string()))
            .width(40)
            .align_x(Alignment::End)
            .padding([0.0, space::S])
            .into(),
        Lead::Cover => cover(
            app.images.get_for(album_art(t), CoverSize::Row),
            size::ROW_COVER,
        ),
    };
    let mut title = row![line(t.name.as_str(), type_scale::BODY, title_color)]
        .spacing(space::S)
        .align_y(Alignment::Center);
    if t.explicit {
        title = title.push(explicit_badge());
    }
    let mut body = row![
        lead,
        column![
            title,
            line(t.artist_line(), type_scale::CAPTION, role::text_muted())
        ]
        .spacing(2)
        .width(Length::FillPortion(3)),
    ]
    .spacing(space::M)
    .align_y(Alignment::Center);
    if show_album {
        body = body.push(
            container(line(
                t.album
                    .as_ref()
                    .map(|a| a.name.as_str())
                    .unwrap_or_default(),
                type_scale::CAPTION,
                role::text_muted(),
            ))
            .width(Length::FillPortion(2)),
        );
    }
    body = body.push(
        container(caption(format_duration(t.duration)))
            .width(56)
            .align_x(Alignment::End),
    );
    let more = icon_button(
        Icon::More,
        copy::t().menu.more,
        Some(Message::OpenMenu(Box::new(menu.clone()))),
        false,
    );
    // Con alto propio, para que quede al centro del recuadro.
    let main = button(body.height(Length::Fill))
        .width(Length::Fill)
        .height(ROW - 4.0)
        .padding([0.0, space::S])
        .style(theme::row_button(current))
        .on_press_maybe(playable.then_some(on_play));
    mouse_area(
        row![main, more]
            .spacing(space::XS)
            .align_y(Alignment::Center),
    )
    .on_right_press(Message::OpenMenu(Box::new(menu)))
    .into()
}

/// Fila genérica con carátula, título y subtítulo.
pub fn item_row<'a>(
    app: &'a App,
    artwork: &'a [Artwork],
    title: &'a str,
    subtitle: String,
    on_press: Message,
    menu: Option<MenuItem>,
) -> Element<'a, Message> {
    let body = row![
        cover(app.images.get_for(artwork, CoverSize::Row), size::ROW_COVER),
        column![
            line(title, type_scale::BODY, role::text()),
            line(subtitle, type_scale::CAPTION, role::text_muted()),
        ]
        .spacing(2)
        .width(Length::Fill),
    ]
    .spacing(space::M)
    .align_y(Alignment::Center);
    // Con alto propio, para que quede al centro del recuadro.
    let main = button(body.height(Length::Fill))
        .width(Length::Fill)
        .height(ROW - 4.0)
        .padding([0.0, space::S])
        .style(theme::row_button(false))
        .on_press(on_press);
    match menu {
        Some(m) => mouse_area(
            row![
                main,
                icon_button(
                    Icon::More,
                    copy::t().menu.more,
                    Some(Message::OpenMenu(Box::new(m.clone()))),
                    false
                )
            ]
            .spacing(space::XS)
            .align_y(Alignment::Center),
        )
        .on_right_press(Message::OpenMenu(Box::new(m)))
        .into(),
        None => main.into(),
    }
}

/// Tarjeta de álbum, playlist, artista o podcast.
pub fn card_item<'a>(
    app: &'a App,
    artwork: &'a [Artwork],
    title: &'a str,
    subtitle: String,
    on_press: Message,
    menu: MenuItem,
) -> Element<'a, Message> {
    let w = size::CARD_COVER;
    let body = column![
        cover(app.images.get_for(artwork, CoverSize::Card), w),
        container(line(title, type_scale::BODY, role::text())).width(w),
        container(line(subtitle, type_scale::CAPTION, role::text_muted())).width(w),
    ]
    .spacing(space::XS);
    mouse_area(
        button(body)
            .padding(space::S)
            .style(theme::ghost_button)
            .on_press(on_press),
    )
    .on_right_press(Message::OpenMenu(Box::new(menu)))
    .into()
}

pub fn cards<'a>(items: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    row(items).spacing(space::S).wrap().into()
}

/// Título de una pantalla con contenido de Spotify: su logo va a la derecha.
pub fn content_title<'a>(title: &'a str) -> Element<'a, Message> {
    row![
        brand_title(title, type_scale::TITLE),
        Space::new().width(Length::Fill),
        spotify_logo(crate::images::spotify_logo()),
    ]
    .align_y(Alignment::Center)
    .into()
}

/// Encabezado de álbum, playlist o artista: carátula grande, datos,
/// acciones y atribución de Spotify.
pub fn header<'a>(
    app: &'a App,
    artwork: &'a [Artwork],
    kind: &'a str,
    title: &'a str,
    lines: Vec<String>,
    actions: Vec<Element<'a, Message>>,
    uri: &SpotifyUri,
) -> Element<'a, Message> {
    let mut info = column![
        caption(kind),
        text(title)
            .size(type_scale::TITLE)
            .font(theme::SYSTEM_SEMIBOLD)
            .color(role::text()),
    ]
    .spacing(space::XS)
    .width(Length::Fill);
    for l in lines.into_iter().filter(|l| !l.is_empty()) {
        info = info.push(text(l).size(type_scale::BODY).color(role::text_soft()));
    }
    info = info.push(Space::new().height(space::S));
    info = info.push(row(actions).spacing(space::S).align_y(Alignment::Center));
    info = info.push(spotify_attribution(
        crate::images::spotify_logo(),
        Some(Message::OpenUrl(uri.open_url())),
    ));
    row![
        cover(app.images.get_for(artwork, CoverSize::Large), 200.0),
        info
    ]
    .spacing(space::XL)
    .align_y(Alignment::End)
    .into()
}

/// Botón principal de reproducir: Luna, ícono Noche, esquinas de 18 px.
pub fn play_button<'a>(label: &'a str, msg: Option<Message>) -> Element<'a, Message> {
    button(
        container(
            row![
                icon(Icon::Play, 20.0, role::play_icon()),
                text(label)
                    .size(type_scale::LABEL)
                    .font(theme::SYSTEM_SEMIBOLD),
            ]
            .spacing(space::S)
            .align_y(Alignment::Center),
        )
        .center_y(Length::Fill),
    )
    .height(size::HIT)
    .padding([0.0, space::L])
    .style(theme::play_button)
    .on_press_maybe(msg)
    .into()
}

/// «Jack45 es independiente…», centrado bajo el contenido.
///
/// Va sobre su propio fondo (del mismo color que la app) a todo el ancho: el
/// renderer de software de Iced 0.14 calcula el área a repintar de un texto
/// con su caja exacta, y la «J» inicial sobresale un píxel a la izquierda;
/// al moverse dejaba restos. Un fondo propio hace que se repinte entero.
pub fn disclaimer<'a>() -> Element<'a, Message> {
    container(caption(copy::t().common.disclaimer))
        .width(Length::Fill)
        .center_x(Length::Fill)
        .style(theme::app_background)
        .into()
}

/// Acción principal de una pantalla (una por pantalla), sin ícono.
pub fn primary_button<'a>(label: &'a str, msg: Option<Message>) -> Element<'a, Message> {
    button(
        container(
            text(label)
                .size(type_scale::LABEL)
                .font(theme::SYSTEM_SEMIBOLD),
        )
        .center_y(Length::Fill),
    )
    .height(size::HIT)
    .padding([0.0, space::XL])
    .style(theme::primary_button)
    .on_press_maybe(msg)
    .into()
}

pub fn secondary_button<'a>(label: &'a str, msg: Option<Message>) -> Element<'a, Message> {
    button(container(text(label).size(type_scale::LABEL)).center_y(Length::Fill))
        .height(size::HIT)
        .padding([0.0, space::L])
        .style(|t: &Theme, s| {
            let mut st = theme::ghost_button(t, s);
            st.border = Border {
                color: role::line(),
                width: 1.0,
                radius: radius::CONTROL.into(),
            };
            st
        })
        .on_press_maybe(msg)
        .into()
}

/// Contenido de una carga: loader (después de 400 ms), error o datos.
pub fn loaded<'a, T>(
    app: &'a App,
    load: Option<&'a Load<T>>,
    ready: impl FnOnce(&'a T) -> Element<'a, Message>,
) -> Element<'a, Message> {
    match load {
        None => Space::new().into(),
        Some(Load::Loading(_)) => match app.loader_pose() {
            Some(p) => jack45_ui::widgets::loading_state(Some(p)),
            None => Space::new().into(),
        },
        Some(Load::Failed(e)) => message_state(copy::error_message(e), None),
        Some(Load::Ready(v)) => ready(v),
    }
}

pub fn small_loader<'a>(app: &'a App) -> Element<'a, Message> {
    match app.loader_pose() {
        Some(p) => loader(Some(p), 32.0),
        None => Space::new().width(32).height(32).into(),
    }
}

/// Menú contextual como hoja centrada: accesible con teclado (Esc cierra)
/// y sin depender de la posición del cursor.
pub fn menu_overlay<'a>(app: &'a App, menu: &'a MenuState) -> Element<'a, Message> {
    let item = &menu.item;
    let caps = app.playback_caps();
    let lib = app.library_caps;
    let kind = item.uri.kind();
    let mut entries = column![].spacing(2);

    if let Some(picking) = &menu.picking {
        entries = entries.push(caption(copy::t().menu.pick_playlist));
        let list: Element<'a, Message> = match picking {
            Load::Loading(_) => small_loader(app),
            Load::Failed(e) => caption(copy::error_message(e)).into(),
            Load::Ready(v) if v.is_empty() => caption(copy::t().menu.no_playlists).into(),
            Load::Ready(v) => scrollable(
                column(v.iter().map(|p| {
                    menu_entry(
                        p.name.as_str(),
                        Some(Message::MenuAction(MenuAction::AddTo(p.uri.clone()))),
                    )
                }))
                .spacing(2),
            )
            .height(Length::Shrink)
            .style(theme::scroll)
            .into(),
        };
        entries = entries.push(container(list).max_height(320));
    } else {
        entries = entries.push(menu_entry(
            copy::t().common.play,
            Some(Message::MenuAction(MenuAction::Play)),
        ));
        if caps.queue_add && kind == ItemKind::Track {
            entries = entries.push(menu_entry(
                copy::t().menu.add_to_queue,
                Some(Message::MenuAction(MenuAction::AddToQueue)),
            ));
        }
        if lib.modify_saved {
            match menu.saved {
                Some(true) => {
                    entries = entries.push(menu_entry(
                        copy::t().library.remove,
                        Some(Message::MenuAction(MenuAction::Save(false))),
                    ))
                }
                Some(false) => {
                    entries = entries.push(menu_entry(
                        copy::t().library.save,
                        Some(Message::MenuAction(MenuAction::Save(true))),
                    ))
                }
                None => {}
            }
        }
        if lib.modify_playlists && matches!(kind, ItemKind::Track | ItemKind::Episode) {
            entries = entries.push(menu_entry(
                copy::t().menu.add_to_playlist,
                Some(Message::MenuAction(MenuAction::PickPlaylist)),
            ));
        }
        if item.in_own_playlist.is_some() && lib.modify_playlists {
            entries = entries.push(menu_entry(
                copy::t().menu.remove_from_playlist,
                Some(Message::MenuAction(MenuAction::RemoveFromPlaylist)),
            ));
        }
        if item.album.is_some() {
            entries = entries.push(menu_entry(
                copy::t().menu.go_to_album,
                Some(Message::MenuAction(MenuAction::GoAlbum)),
            ));
        }
        for a in item.artists.iter().take(3) {
            entries = entries.push(menu_entry(
                a.name.as_str(),
                Some(Message::MenuAction(MenuAction::GoArtist(a.uri.clone()))),
            ));
        }
        entries = entries.push(menu_entry(
            copy::t().common.open_in_spotify,
            Some(Message::MenuAction(MenuAction::OpenInSpotify)),
        ));
        entries = entries.push(menu_entry(
            copy::t().common.copy_link,
            Some(Message::MenuAction(MenuAction::CopyLink)),
        ));
    }

    let head = row![
        column![
            line(item.title.as_str(), type_scale::SUBTITLE, role::text()),
            line(
                item.subtitle.as_str(),
                type_scale::CAPTION,
                role::text_muted()
            ),
        ]
        .spacing(2)
        .width(Length::Fill),
        icon_button(
            Icon::Close,
            copy::t().common.close,
            Some(Message::CloseMenu),
            false
        ),
    ]
    .spacing(space::S)
    .align_y(Alignment::Center);

    let sheet = container(column![head, entries].spacing(space::M))
        .width(360)
        .padding(space::L)
        .style(|_: &Theme| container::Style {
            background: Some(role::surface().into()),
            border: border::rounded(radius::CARD).color(role::line()).width(1.0),
            text_color: Some(role::text()),
            ..container::Style::default()
        });
    mouse_area(
        container(mouse_area(sheet).on_press(Message::LoaderTick))
            .center(Length::Fill)
            .style(scrim),
    )
    .on_press(Message::CloseMenu)
    .into()
}
