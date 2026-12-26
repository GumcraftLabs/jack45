//! Bienvenida (conexión con Spotify) y Ajustes.

use iced::widget::{
    Space, button, center, column, container, row, scrollable, svg, text, text_input, toggler,
};
use iced::{Alignment, Element, Length};
use jack45_ui::copy::{self, Lang};
use jack45_ui::icons;
use jack45_ui::theme::{self, role, space, type_scale};
use jack45_ui::widgets::{brand_title, caption, loader};

use super::parts::{card, disclaimer, play_button, secondary_button};
use crate::app::{App, MAIN_SCROLL};
use crate::config::{EngineKind, SoloistModeKind, ThemeKind};
use crate::legal::LegalDoc;
use crate::message::{Message, Screen, SettingField, UninstallMsg};

/// Página oficial de Soloist: descarga, API key y condiciones. Spotify
/// pide enlazar aquí en vez de redistribuir el ejecutable.
pub const SOLOIST_PAGE: &str = "https://developer.spotify.com/personal/documentation/soloist";
/// Ayuda de Spotify para quitarle el acceso a una app (vista el 2026-12-25).
const REVOKE_HELP: &str = "https://support.spotify.com/article/spotify-on-other-apps/";
pub const DASHBOARD: &str = "https://developer.spotify.com/dashboard";

fn field<'a>(
    label: &'a str,
    placeholder: &'a str,
    value: &'a str,
    f: SettingField,
    secure: bool,
) -> Element<'a, Message> {
    let submit = match f {
        SettingField::ClientId => Some(Message::Connect),
        SettingField::ApiKey => Some(Message::SaveApiKey),
        _ => None,
    };
    field_with(label, placeholder, value, f, secure, submit)
}

/// Campo de texto con etiqueta; `submit` es lo que hace Enter.
pub(super) fn field_with<'a>(
    label: &'a str,
    placeholder: &'a str,
    value: &'a str,
    f: SettingField,
    secure: bool,
    submit: Option<Message>,
) -> Element<'a, Message> {
    column![
        text(label)
            .size(type_scale::LABEL)
            .font(theme::SYSTEM_SEMIBOLD),
        text_input(placeholder, value)
            .on_input(move |v| Message::Setting(f, v))
            .on_submit_maybe(submit)
            .secure(secure)
            .padding([space::M, space::M])
            .size(type_scale::BODY)
            .style(theme::input),
    ]
    .spacing(space::XS)
    .into()
}

pub(super) fn para<'a>(s: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    text(s)
        .size(type_scale::BODY)
        .color(role::text_soft())
        .into()
}

pub(super) fn link<'a>(label: &'a str, url: &str) -> Element<'a, Message> {
    button(
        row![
            text(label).size(type_scale::LABEL),
            jack45_ui::widgets::icon(jack45_ui::icons::Icon::External, 16.0, role::text_soft())
        ]
        .spacing(space::XS)
        .align_y(Alignment::Center),
    )
    .padding([space::S, space::M])
    .style(theme::ghost_button)
    .on_press(Message::OpenUrl(url.to_owned()))
    .into()
}

pub(super) fn chip<'a>(label: &'a str, selected: bool, msg: Message) -> Element<'a, Message> {
    button(text(label).size(type_scale::LABEL))
        .padding([space::S, space::M])
        .style(theme::chip(selected))
        .on_press(msg)
        .into()
}

/// Botón de texto, sin borde.
fn text_button<'a>(label: &'a str, msg: Message) -> Element<'a, Message> {
    button(text(label).size(type_scale::LABEL))
        .padding([space::S, space::M])
        .style(theme::ghost_button)
        .on_press(msg)
        .into()
}

fn block<'a>(title: &'a str, content: Element<'a, Message>) -> Element<'a, Message> {
    container(column![brand_title(title, type_scale::SUBTITLE), content].spacing(space::M))
        .padding(space::XL)
        .width(Length::Fill)
        .style(card)
        .into()
}

// ---- Bienvenida ----

pub fn onboarding(app: &App) -> Element<'_, Message> {
    let redirect = format!(
        "http://127.0.0.1:{}/callback",
        app.cfg.spotify.callback_port
    );
    let body: Element<'_, Message> = match &app.login {
        Some(wait) => {
            let pose = app.loader_pose();
            let mut col = column![
                match pose {
                    Some(p) => loader(Some(p), 64.0),
                    None => Space::new().height(64).into(),
                },
                para(copy::t().common.connecting),
            ]
            .spacing(space::L)
            .align_x(Alignment::Center);
            if !wait.url.is_empty() {
                col = col.push(
                    row![
                        secondary_button(copy::t().common.copy_link, Some(Message::CopyLoginUrl)),
                        secondary_button(copy::t().common.cancel, Some(Message::CancelLogin)),
                    ]
                    .spacing(space::S),
                );
            }
            col.into()
        }
        None => column![
            para(copy::t().settings.first_time),
            column![
                caption(copy::t().settings.first_app),
                caption((copy::t().settings.first_redirect)(&redirect)),
                caption(copy::t().settings.first_id),
            ]
            .spacing(space::XS),
            link(copy::t().settings.first_link, DASHBOARD),
            field(
                "Client ID",
                copy::t().settings.client_id_hint,
                &app.form.client_id,
                SettingField::ClientId,
                false
            ),
            row![play_button(
                copy::t().common.connect,
                Some(Message::Connect)
            ),],
            caption(copy::t().common.needs_premium),
        ]
        .spacing(space::L)
        .into(),
    };
    let mut notice: Element<'_, Message> = Space::new().into();
    if let Some(n) = &app.notice {
        notice = container(text(n.text.as_str()).size(type_scale::BODY))
            .padding([space::S, space::L])
            .style(if n.warning {
                theme::warning_notice
            } else {
                theme::info_notice
            })
            .into();
    }
    center(
        column![
            svg(icons::symbol()).width(96).height(96),
            brand_title("Jack45", type_scale::DISPLAY),
            text(copy::t().common.tagline)
                .size(type_scale::SUBTITLE)
                .color(role::text_soft()),
            caption(copy::t().common.descriptor),
            Space::new().height(space::L),
            notice,
            container(body)
                .padding(space::XL)
                .max_width(520)
                .style(card),
            disclaimer(),
        ]
        .spacing(space::M)
        .align_x(Alignment::Center)
        .max_width(560),
    )
    .into()
}

// ---- Ajustes ----

pub fn settings(app: &App) -> Element<'_, Message> {
    let pb = &app.cfg.playback;

    let account = {
        let who = app
            .profile
            .as_ref()
            .map(|p| p.display_name.clone().unwrap_or_else(|| p.id.clone()))
            .unwrap_or_default();
        let mut col = column![para((copy::t().common.connected_as)(&who))].spacing(space::M);
        if app.keyring_problem.is_some() {
            col = col.push(para(copy::t().common.session_only));
        }
        col = col.push(secondary_button(
            copy::t().settings.sign_out,
            Some(Message::SignOut),
        ));
        col = col.push(caption(copy::t().settings.sign_out_note));
        col = col.push(link(copy::t().settings.revoke, REVOKE_HELP));
        block(copy::t().settings.account, col.into())
    };

    let playback = {
        let mut col = column![
            row![
                chip(
                    copy::t().settings.here,
                    pb.engine == EngineKind::Soloist,
                    Message::SetEngineKind(EngineKind::Soloist)
                ),
                chip(
                    copy::t().settings.remote,
                    pb.engine == EngineKind::Remote,
                    Message::SetEngineKind(EngineKind::Remote)
                ),
            ]
            .spacing(space::S),
        ]
        .spacing(space::L);
        if pb.engine == EngineKind::Remote {
            col = col.push(para(copy::t().settings.remote_body));
        } else {
            col = col.push(para(copy::t().settings.soloist_body));
            col = col.push(link(copy::t().settings.soloist_page, SOLOIST_PAGE));
            col = col.push(
                row![
                    chip(
                        copy::t().settings.managed,
                        pb.mode == SoloistModeKind::Managed,
                        Message::SetSoloistMode(SoloistModeKind::Managed)
                    ),
                    chip(
                        copy::t().settings.external,
                        pb.mode == SoloistModeKind::External,
                        Message::SetSoloistMode(SoloistModeKind::External)
                    ),
                ]
                .spacing(space::S),
            );
            match pb.mode {
                SoloistModeKind::Managed => {
                    col = col.push(field(
                        copy::t().settings.binary,
                        copy::t().settings.binary_hint,
                        &app.form.soloist_binary,
                        SettingField::SoloistBinary,
                        false,
                    ));
                    col = col.push(field(
                        copy::t().settings.device_name,
                        "Jack45",
                        &app.form.device_name,
                        SettingField::DeviceName,
                        false,
                    ));
                    col = col.push(
                        row![
                            container(field(
                                if app.has_api_key {
                                    copy::t().settings.key_saved
                                } else {
                                    copy::t().settings.key
                                },
                                copy::t().settings.key_hint,
                                &app.form.api_key,
                                SettingField::ApiKey,
                                true,
                            ))
                            .width(Length::Fill),
                            secondary_button(
                                copy::t().common.save_key,
                                (!app.form.api_key.trim().is_empty())
                                    .then_some(Message::SaveApiKey)
                            ),
                        ]
                        .spacing(space::S)
                        .align_y(Alignment::End),
                    );
                    col = col.push(caption(copy::t().settings.key_note));
                }
                SoloistModeKind::External => {
                    col = col.push(field(
                        copy::t().settings.ws,
                        copy::t().settings.ws_hint,
                        &app.form.external_ws,
                        SettingField::ExternalWs,
                        false,
                    ));
                    col = col.push(caption(copy::t().settings.ws_note));
                }
            }
            col = col.push(caption(copy::t().settings.soloist_expires));
            col = col.push(secondary_button(
                copy::t().settings.save,
                Some(Message::SaveEngineSettings),
            ));
        }
        block(copy::t().settings.playback, col.into())
    };

    let appearance = block(
        copy::t().settings.appearance,
        column![
            row![
                text(copy::t().settings.language)
                    .size(type_scale::BODY)
                    .width(Length::Fill),
                row(Lang::ALL.map(|l| chip(l.name(), copy::lang() == l, Message::SetLanguage(l))))
                    .spacing(space::S),
            ]
            .align_y(Alignment::Center),
            toggler(app.cfg.appearance.theme == ThemeKind::Light)
                .label(copy::t().settings.light_theme)
                .on_toggle(Message::SetLightTheme)
                .text_size(type_scale::BODY),
            toggler(app.cfg.appearance.show_queue)
                .label(copy::t().settings.show_queue)
                .on_toggle(Message::SetShowQueue)
                .text_size(type_scale::BODY),
            toggler(app.cfg.appearance.reduce_motion)
                .label(copy::t().settings.reduce_motion)
                .on_toggle(Message::SetReduceMotion)
                .text_size(type_scale::BODY),
            caption((copy::t().settings.covers)(
                &format_args!("{:.1}", app.images.used_bytes() as f64 / (1024.0 * 1024.0)),
                &app.cfg.cache.images_mb.max(8)
            )),
        ]
        .spacing(space::M)
        .into(),
    );

    // Fuera de la ventana llegan por MPRIS (Linux) o SMTC (Windows).
    let media_keys = if cfg!(any(target_os = "linux", windows)) {
        copy::t().settings.media_keys_anywhere
    } else {
        copy::t().settings.media_keys_focused
    };
    let shortcuts = block(
        copy::t().settings.shortcuts,
        column(
            copy::t()
                .settings
                .shortcut_list
                .into_iter()
                .chain([(copy::t().settings.media_keys, media_keys)])
                .map(|(k, v)| {
                    row![
                        text(k)
                            .size(type_scale::LABEL)
                            .font(theme::SYSTEM_SEMIBOLD)
                            .width(220),
                        para(v)
                    ]
                    .into()
                }),
        )
        .spacing(space::S)
        .into(),
    );

    let about = block(
        copy::t().settings.about,
        column![
            row![
                svg(icons::symbol()).width(48).height(48),
                column![
                    text(format!("Jack45 {}", env!("CARGO_PKG_VERSION")))
                        .size(type_scale::BODY)
                        .font(theme::SYSTEM_SEMIBOLD),
                    caption(copy::t().common.descriptor),
                ]
                .spacing(2),
            ]
            .spacing(space::M)
            .align_y(Alignment::Center),
            para(copy::t().common.tagline),
            para(copy::t().common.disclaimer),
            para(copy::t().settings.no_telemetry),
            para(copy::t().settings.made_with_ai),
            caption(copy::t().settings.license),
            row![
                text_button(
                    copy::t().legal.terms,
                    Message::Navigate(Screen::Legal(LegalDoc::Terms))
                ),
                text_button(
                    copy::t().legal.privacy,
                    Message::Navigate(Screen::Legal(LegalDoc::Privacy))
                ),
                text_button(copy::t().settings.licenses, Message::OpenLicenses),
            ]
            .spacing(space::S),
        ]
        .spacing(space::M)
        .into(),
    );

    let mut blocks = column![
        brand_title(copy::t().common.settings, type_scale::TITLE),
        account,
        playback,
        appearance,
        shortcuts,
        about
    ];
    if app.installed {
        blocks = blocks.push(block(
            copy::t().settings.uninstall,
            column![
                para(copy::t().settings.uninstall_body),
                secondary_button(
                    copy::t().uninstall.title,
                    Some(Message::Uninstall(UninstallMsg::Open))
                ),
            ]
            .spacing(space::M)
            .into(),
        ));
    }

    scrollable(blocks.spacing(space::L).padding(iced::Padding {
        top: 0.0,
        right: space::L,
        bottom: space::XL,
        left: 0.0,
    }))
    .id(iced::widget::Id::new(MAIN_SCROLL))
    .height(Length::Fill)
    .style(theme::scroll)
    .into()
}
