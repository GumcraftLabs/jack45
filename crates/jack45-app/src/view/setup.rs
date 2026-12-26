//! Pantallas del asistente de instalación: un paso por pantalla, con la
//! misma marca que la app. Los textos siguen «Primeros pasos» del README.

use iced::widget::{Space, column, container, row, scrollable, svg, text, toggler};
use iced::{Alignment, Border, Element, Length, Theme};
use jack45_ui::theme::{self, radius, role, space, type_scale};
use jack45_ui::widgets::{brand_title, caption, loader};
use jack45_ui::{copy, icons};

use super::parts::{card, disclaimer, play_button, primary_button, secondary_button};
use super::settings::{DASHBOARD, SOLOIST_PAGE, chip, field_with, link, para};
use crate::app::{App, redirect_uri};
use crate::config::EngineKind;
use crate::message::{Message, SettingField, SetupMsg, SetupStep};

const BACK: Message = Message::Setup(SetupMsg::Back);

/// Lo que muestra un paso: título, contenido y acción principal.
pub(super) struct Page<'a> {
    pub title: &'a str,
    pub body: Element<'a, Message>,
    pub primary: Option<Element<'a, Message>>,
    /// Qué hace «Atrás», si se puede volver.
    pub back: Option<Message>,
    /// Acción secundaria a la izquierda, en lugar de «Atrás».
    pub secondary: Option<Element<'a, Message>>,
}

pub fn setup(app: &App) -> Element<'_, Message> {
    let Some(s) = &app.setup else {
        return Space::new().into();
    };
    let page = match s.step {
        SetupStep::Welcome => welcome(),
        SetupStep::Terms => super::legal::page(app, true),
        SetupStep::SpotifyApp => spotify_app(app),
        SetupStep::ClientId => client_id(app),
        SetupStep::Connect => connect(app),
        SetupStep::Playback => playback(app),
        SetupStep::Shortcut => shortcut(app),
        SetupStep::Done => done(app),
    };
    let step = s
        .step
        .number()
        .map(|(n, total)| (copy::t().setup.step)(&n, &total));
    layout(app, step, page)
}

/// Distribución común del asistente, la aceptación y el desinstalador: una
/// tarjeta al centro, con sus acciones debajo.
pub(super) fn layout<'a>(
    app: &'a App,
    step: Option<String>,
    page: Page<'a>,
) -> Element<'a, Message> {
    let mut col = column![svg(icons::symbol()).width(56).height(56)]
        .spacing(space::L)
        .align_x(Alignment::Center);
    if let Some(s) = step {
        col = col.push(caption(s));
    }
    if let Some(n) = &app.notice {
        col = col.push(
            container(text(n.text.as_str()).size(type_scale::BODY))
                .padding([space::S, space::L])
                .width(Length::Fill)
                .style(if n.warning {
                    theme::warning_notice
                } else {
                    theme::info_notice
                }),
        );
    }
    col = col.push(
        container(column![brand_title(page.title, type_scale::TITLE), page.body].spacing(space::L))
            .padding(space::XL)
            .width(Length::Fill)
            .style(card),
    );

    let mut nav = row![].spacing(space::S).align_y(Alignment::Center);
    if let Some(msg) = page.back {
        nav = nav.push(secondary_button(copy::t().setup.back, Some(msg)));
    } else if let Some(s) = page.secondary {
        nav = nav.push(s);
    }
    nav = nav.push(Space::new().width(Length::Fill));
    if let Some(p) = page.primary {
        nav = nav.push(p);
    }
    col = col.push(nav).push(disclaimer());

    scrollable(container(col.max_width(640).padding(space::XL)).center_x(Length::Fill))
        .height(Length::Fill)
        .style(theme::scroll)
        .into()
}

fn next(label: &str) -> Option<Element<'_, Message>> {
    Some(primary_button(label, Some(Message::Setup(SetupMsg::Next))))
}

/// Paso numerado dentro de una pantalla.
fn item<'a>(n: usize, content: Element<'a, Message>) -> Element<'a, Message> {
    row![
        text(format!("{n}."))
            .size(type_scale::BODY)
            .color(role::text_muted())
            .width(20),
        content,
    ]
    .spacing(space::S)
    .into()
}

pub(super) fn warning<'a>(s: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    text(s)
        .size(type_scale::CAPTION)
        .color(role::warning())
        .into()
}

fn value_box(s: String) -> Element<'static, Message> {
    boxed(text(s).size(type_scale::BODY).color(role::text()))
}

/// Recuadro para un valor o un texto que se lee dentro de la tarjeta.
pub(super) fn boxed<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .padding([space::S, space::M])
        .style(|_: &Theme| container::Style {
            background: Some(role::background().into()),
            border: Border {
                color: role::line(),
                width: 1.0,
                radius: radius::CONTROL.into(),
            },
            ..container::Style::default()
        })
        .into()
}

fn welcome<'a>() -> Page<'a> {
    let mut list = column![].spacing(space::XS);
    for (i, s) in copy::t().setup.welcome_steps.into_iter().enumerate() {
        list = list.push(item(i + 1, para(s)));
    }
    Page {
        title: copy::t().setup.welcome,
        body: column![
            para(copy::t().setup.welcome_body),
            list,
            caption(copy::t().common.needs_premium),
        ]
        .spacing(space::L)
        .into(),
        primary: next(copy::t().setup.start),
        back: None,
        secondary: None,
    }
}

fn spotify_app(app: &App) -> Page<'_> {
    let uri = redirect_uri(app.cfg.spotify.callback_port);
    Page {
        title: copy::t().setup.app,
        body: column![
            para(copy::t().setup.app_body),
            item(
                1,
                column![
                    para(copy::t().setup.app_open),
                    link(copy::t().setup.app_open_link, DASHBOARD),
                ]
                .spacing(space::XS)
                .into()
            ),
            item(2, para(copy::t().setup.app_create)),
            item(
                3,
                column![
                    para(copy::t().setup.app_redirect),
                    row![
                        value_box(uri),
                        secondary_button(
                            copy::t().setup.app_copy,
                            Some(Message::Setup(SetupMsg::CopyRedirect))
                        ),
                    ]
                    .spacing(space::S)
                    .align_y(Alignment::Center),
                ]
                .spacing(space::S)
                .into()
            ),
            item(4, para(copy::t().setup.app_save)),
            caption(copy::t().setup.app_no_secret),
        ]
        .spacing(space::L)
        .into(),
        primary: next(copy::t().setup.next),
        back: Some(BACK),
        secondary: None,
    }
}

fn client_id(app: &App) -> Page<'_> {
    let s = app.setup.as_ref();
    let mut body = column![
        para(copy::t().setup.id_where),
        field_with(
            "Client ID",
            copy::t().setup.id_hint,
            &app.form.client_id,
            SettingField::ClientId,
            false,
            Some(Message::Setup(SetupMsg::Next)),
        ),
    ]
    .spacing(space::L);
    if s.is_some_and(|s| s.client_id_error) {
        body = body.push(warning(copy::t().setup.id_invalid));
    }
    Page {
        title: copy::t().setup.id,
        body: body.into(),
        primary: next(copy::t().setup.next),
        back: Some(BACK),
        secondary: None,
    }
}

fn connect(app: &App) -> Page<'_> {
    let Some(s) = &app.setup else {
        return welcome();
    };
    let title = copy::t().setup.connect;
    let reconnect = || {
        secondary_button(
            copy::t().setup.connect_other,
            Some(Message::Setup(SetupMsg::Reconnect)),
        )
    };

    // Sin llavero, la sesión se perdería al cerrar el asistente.
    if app.keyring_problem.is_some() {
        return Page {
            title,
            body: column![
                para(copy::t().common.session_only),
                para(copy::t().setup.connect_later_body),
            ]
            .spacing(space::M)
            .into(),
            primary: next(copy::t().setup.next),
            back: Some(BACK),
            secondary: None,
        };
    }
    if s.connected || s.existing_session {
        let who = match &app.profile {
            Some(p) if s.connected => {
                (copy::t().common.connected_as)(p.display_name.as_ref().unwrap_or(&p.id))
            }
            _ if s.connected => copy::t().setup.connected.into(),
            _ => copy::t().setup.connected_before.into(),
        };
        return Page {
            title,
            body: column![
                para(who),
                caption(copy::t().setup.session_saved),
                reconnect(),
            ]
            .spacing(space::M)
            .into(),
            primary: next(copy::t().setup.next),
            back: Some(BACK),
            secondary: None,
        };
    }
    if let Some(wait) = &app.login {
        let mut body = column![
            match app.loader_pose() {
                Some(p) => loader(Some(p), 64.0),
                None => Space::new().height(64).into(),
            },
            para(copy::t().common.connecting),
        ]
        .spacing(space::L)
        .align_x(Alignment::Center);
        if !wait.url.is_empty() {
            body = body.push(
                row![
                    secondary_button(copy::t().common.copy_link, Some(Message::CopyLoginUrl)),
                    secondary_button(copy::t().common.cancel, Some(Message::CancelLogin)),
                ]
                .spacing(space::S),
            );
        }
        return Page {
            title,
            body: body.width(Length::Fill).into(),
            primary: None,
            back: None,
            secondary: None,
        };
    }
    Page {
        title,
        body: column![
            para(copy::t().setup.connect_body),
            row![
                play_button(copy::t().common.connect, Some(Message::Connect)),
                secondary_button(
                    copy::t().setup.connect_later,
                    Some(Message::Setup(SetupMsg::Next))
                ),
            ]
            .spacing(space::S)
            .align_y(Alignment::Center),
            caption(copy::t().common.needs_premium),
        ]
        .spacing(space::L)
        .into(),
        primary: None,
        back: Some(BACK),
        secondary: None,
    }
}

fn playback(app: &App) -> Page<'_> {
    let engine = app.cfg.playback.engine;
    let choice = row![
        chip(
            copy::t().setup.remote,
            engine == EngineKind::Remote,
            Message::SetEngineKind(EngineKind::Remote)
        ),
        chip(
            copy::t().setup.here,
            engine == EngineKind::Soloist,
            Message::SetEngineKind(EngineKind::Soloist)
        ),
    ]
    .spacing(space::S);
    let mut body = column![choice].spacing(space::L);

    if engine == EngineKind::Remote {
        body = body
            .push(para(copy::t().setup.remote_body))
            .push(caption(copy::t().setup.change_later));
    } else {
        let s = app.setup.as_ref();
        let mut binary = column![
            para(copy::t().setup.soloist_where),
            row![
                container(field_with(
                    copy::t().setup.soloist_program,
                    copy::t().setup.soloist_path,
                    &app.form.soloist_binary,
                    SettingField::SoloistBinary,
                    false,
                    None,
                ))
                .width(Length::Fill),
                secondary_button(
                    copy::t().setup.soloist_pick,
                    Some(Message::Setup(SetupMsg::PickSoloist))
                ),
            ]
            .spacing(space::S)
            .align_y(Alignment::End),
        ]
        .spacing(space::S);
        if s.is_some_and(|s| s.soloist_missing) {
            binary = binary.push(warning(copy::t().setup.soloist_missing));
        }

        let key: Element<'_, Message> = if app.keyring_problem.is_some() {
            // Sin llavero, la key se perdería al cerrar el asistente.
            para(copy::t().setup.key_later)
        } else {
            api_key(app)
        };

        body = body
            .push(para(copy::t().setup.soloist_body))
            .push(item(
                1,
                column![
                    para(copy::t().setup.soloist_download),
                    link(copy::t().setup.soloist_link, SOLOIST_PAGE),
                ]
                .spacing(space::XS)
                .into(),
            ))
            .push(item(2, binary.into()))
            .push(item(3, key))
            .push(item(
                4,
                field_with(
                    copy::t().setup.device_name,
                    "Jack45",
                    &app.form.device_name,
                    SettingField::DeviceName,
                    false,
                    None,
                ),
            ))
            .push(caption(copy::t().setup.pairing));
    }
    Page {
        title: copy::t().setup.playback,
        body: body.into(),
        primary: next(copy::t().setup.next),
        back: Some(BACK),
        secondary: None,
    }
}

fn api_key(app: &App) -> Element<'_, Message> {
    let mut key = column![
        para(copy::t().setup.key_body),
        row![
            container(field_with(
                copy::t().setup.key_label,
                copy::t().setup.key_hint,
                &app.form.api_key,
                SettingField::ApiKey,
                true,
                Some(Message::SaveApiKey),
            ))
            .width(Length::Fill),
            secondary_button(copy::t().common.save_key, Some(Message::SaveApiKey)),
        ]
        .spacing(space::S)
        .align_y(Alignment::End),
    ]
    .spacing(space::S);
    if app.has_api_key {
        key = key.push(caption(copy::t().setup.key_saved));
    }
    key.into()
}

fn shortcut(app: &App) -> Page<'_> {
    let title = copy::t().setup.shortcut;
    let Some(s) = &app.setup else {
        return welcome();
    };
    let plan = match &s.plan {
        Ok(plan) => plan,
        Err(e) => {
            return Page {
                title,
                body: column![para(e.as_str()), para(copy::t().setup.config_already_saved)]
                    .spacing(space::M)
                    .into(),
                primary: next(copy::t().setup.finish),
                back: Some(BACK),
                secondary: None,
            };
        }
    };
    let menu_label = if cfg!(windows) {
        copy::t().setup.shortcut_start_menu
    } else {
        copy::t().setup.shortcut_app_menu
    };
    let mut body = column![
        para(copy::t().setup.shortcut_body),
        caption((copy::t().setup.done_program)(&plan.exe.display())),
    ]
    .spacing(space::M);
    if plan.desktop.is_some() {
        body = body.push(
            toggler(s.desktop)
                .label(copy::t().setup.shortcut_desktop)
                .on_toggle(|on| Message::Setup(SetupMsg::ToggleDesktop(on)))
                .text_size(type_scale::BODY),
        );
    }
    if plan.menu.is_some() {
        body = body.push(
            toggler(s.menu)
                .label(menu_label)
                .on_toggle(|on| Message::Setup(SetupMsg::ToggleMenu(on)))
                .text_size(type_scale::BODY),
        );
    }
    let installing = s.installing.is_some();
    if installing && let Some(p) = app.loader_pose() {
        body = body.push(
            row![loader(Some(p), 32.0), caption(copy::t().setup.installing)]
                .spacing(space::M)
                .align_y(Alignment::Center),
        );
    }
    Page {
        title,
        body: body.into(),
        primary: Some(primary_button(
            copy::t().setup.install,
            (!installing).then_some(Message::Setup(SetupMsg::Install)),
        )),
        back: (!installing).then_some(BACK),
        secondary: None,
    }
}

fn done(app: &App) -> Page<'_> {
    let Some(s) = &app.setup else {
        return welcome();
    };
    let mut body = column![].spacing(space::M);
    match &s.report {
        Some(r) => {
            body = body.push(para(copy::t().setup.done_body));
            for path in &r.shortcuts {
                body = body.push(caption((copy::t().setup.done_shortcut)(&path.display())));
            }
            body = body.push(caption((copy::t().setup.done_program)(&r.exe.display())));
            if let Some(note) = r.note {
                body = body.push(warning(note));
            }
        }
        None => body = body.push(para(copy::t().setup.config_saved)),
    }
    if let Some(path) = app.config_file() {
        body = body.push(caption((copy::t().setup.done_config)(&path.display())));
    }
    if app.keyring_problem.is_none() {
        body = body.push(caption(copy::t().setup.done_keyring));
    }
    Page {
        title: copy::t().setup.done,
        body: body.into(),
        secondary: Some(secondary_button(
            copy::t().common.close,
            Some(Message::Setup(SetupMsg::Close)),
        )),
        primary: s.report.as_ref().map(|_| {
            primary_button(
                copy::t().setup.launch,
                Some(Message::Setup(SetupMsg::Launch)),
            )
        }),
        back: None,
    }
}
