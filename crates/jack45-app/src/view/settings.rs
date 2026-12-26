//! Bienvenida (conexión con Spotify) y Ajustes.

use iced::widget::{
    Space, button, center, column, container, row, scrollable, svg, text, text_input, toggler,
};
use iced::{Alignment, Element, Length};
use jack45_ui::theme::{self, role, space, type_scale};
use jack45_ui::widgets::{brand_title, caption, loader};
use jack45_ui::{copy, icons};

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
                para("Termina de conectar en tu navegador. Te esperamos aquí."),
            ]
            .spacing(space::L)
            .align_x(Alignment::Center);
            if !wait.url.is_empty() {
                col = col.push(
                    row![
                        secondary_button("Copiar enlace", Some(Message::CopyLoginUrl)),
                        secondary_button("Cancelar", Some(Message::CancelLogin)),
                    ]
                    .spacing(space::S),
                );
            }
            col.into()
        }
        None => column![
            para("Para empezar, conecta Jack45 con tu cuenta de Spotify. Solo hace falta una vez."),
            column![
                caption("1. Crea una app en el panel de Spotify for Developers."),
                caption(format!("2. Agrega esta Redirect URI: {redirect}")),
                caption("3. Pega aquí el Client ID de tu app. No se usa Client Secret."),
            ]
            .spacing(space::XS),
            link("Abrir el panel de Spotify for Developers", DASHBOARD),
            field(
                "Client ID",
                "Client ID de tu app de Spotify",
                &app.form.client_id,
                SettingField::ClientId,
                false
            ),
            row![play_button("Conectar con Spotify", Some(Message::Connect)),],
            caption("Para reproducir necesitas Spotify Premium."),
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
            text(copy::TAGLINE)
                .size(type_scale::SUBTITLE)
                .color(role::text_soft()),
            caption(copy::DESCRIPTOR),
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
        let mut col = column![para(format!("Conectado como {who}."))].spacing(space::M);
        if app.keyring_problem.is_some() {
            col = col.push(para(copy::SESSION_ONLY));
        }
        col = col.push(secondary_button("Cerrar sesión", Some(Message::SignOut)));
        col = col.push(caption(
            "Al cerrar sesión se borran de este equipo tu sesión, la caché de audio y la última cola de DJ Jack. \
             El permiso de Jack45 se quita en el sitio de Spotify, en la página de aplicaciones de tu cuenta.",
        ));
        col = col.push(link("Cómo quitar el permiso", REVOKE_HELP));
        block("Cuenta", col.into())
    };

    let playback = {
        let mut col = column![
            row![
                chip(
                    "En este equipo",
                    pb.engine == EngineKind::Soloist,
                    Message::SetEngineKind(EngineKind::Soloist)
                ),
                chip(
                    "Solo control remoto",
                    pb.engine == EngineKind::Remote,
                    Message::SetEngineKind(EngineKind::Remote)
                ),
            ]
            .spacing(space::S),
        ]
        .spacing(space::L);
        if pb.engine == EngineKind::Remote {
            col = col.push(para(copy::REMOTE_ONLY));
        } else {
            col = col.push(para(copy::ENGINE_SETUP));
            col = col.push(link("Página oficial de Spotify Soloist", SOLOIST_PAGE));
            col = col.push(
                row![
                    chip(
                        "Jack45 lo inicia",
                        pb.mode == SoloistModeKind::Managed,
                        Message::SetSoloistMode(SoloistModeKind::Managed)
                    ),
                    chip(
                        "Ya está abierto",
                        pb.mode == SoloistModeKind::External,
                        Message::SetSoloistMode(SoloistModeKind::External)
                    ),
                ]
                .spacing(space::S),
            );
            match pb.mode {
                SoloistModeKind::Managed => {
                    col = col.push(field(
                        "Ejecutable de Soloist",
                        "/ruta/a/soloist",
                        &app.form.soloist_binary,
                        SettingField::SoloistBinary,
                        false,
                    ));
                    col = col.push(field(
                        "Nombre del dispositivo",
                        "Jack45",
                        &app.form.device_name,
                        SettingField::DeviceName,
                        false,
                    ));
                    col = col.push(
                        row![
                            container(field(
                                if app.has_api_key {
                                    "API key de Soloist (guardada)"
                                } else {
                                    "API key de Soloist"
                                },
                                "Pega tu API key personal",
                                &app.form.api_key,
                                SettingField::ApiKey,
                                true,
                            ))
                            .width(Length::Fill),
                            secondary_button(
                                "Guardar en el llavero",
                                (!app.form.api_key.trim().is_empty())
                                    .then_some(Message::SaveApiKey)
                            ),
                        ]
                        .spacing(space::S)
                        .align_y(Alignment::End),
                    );
                    col = col.push(caption(
                        "La API key es personal: no la compartas. Soloist la recibe como \
                         argumento del proceso, así que otros programas de tu usuario pueden verla.",
                    ));
                }
                SoloistModeKind::External => {
                    col = col.push(field(
                        "Dirección del WebSocket",
                        "127.0.0.1:puerto",
                        &app.form.external_ws,
                        SettingField::ExternalWs,
                        false,
                    ));
                    col = col.push(caption(
                        "Inicia Soloist con --ws 127.0.0.1:puerto. Solo se aceptan direcciones locales.",
                    ));
                }
            }
            col = col.push(caption(
                "Cada versión de Soloist dura 90 días. Cuando caduque, descarga la nueva desde la misma página.",
            ));
            col = col.push(secondary_button(
                "Guardar y reiniciar el reproductor",
                Some(Message::SaveEngineSettings),
            ));
        }
        block("Reproducción", col.into())
    };

    let appearance = block(
        "Apariencia",
        column![
            toggler(app.cfg.appearance.theme == ThemeKind::Light)
                .label("Tema claro")
                .on_toggle(Message::SetLightTheme)
                .text_size(type_scale::BODY),
            toggler(app.cfg.appearance.show_queue)
                .label("Mostrar la cola")
                .on_toggle(Message::SetShowQueue)
                .text_size(type_scale::BODY),
            toggler(app.cfg.appearance.reduce_motion)
                .label("Reducir movimiento")
                .on_toggle(Message::SetReduceMotion)
                .text_size(type_scale::BODY),
            caption(format!(
                "Carátulas en memoria: {:.1} de {} MB. No se guardan en disco.",
                app.images.used_bytes() as f64 / (1024.0 * 1024.0),
                app.cfg.cache.images_mb.max(8)
            )),
        ]
        .spacing(space::M)
        .into(),
    );

    // Fuera de la ventana llegan por MPRIS (Linux) o SMTC (Windows).
    const MEDIA_KEYS: &str = if cfg!(any(target_os = "linux", windows)) {
        "Reproducir, pausar, siguiente y anterior, también con Fn y aunque Jack45 no esté al frente"
    } else {
        "Reproducir, pausar, siguiente y anterior, con Jack45 al frente"
    };
    let shortcuts = block(
        "Atajos de teclado",
        column(
            [
                ("Espacio", "Reproducir o pausar"),
                ("Ctrl + →  /  Ctrl + ←", "Siguiente o anterior"),
                ("Alt + →  /  Alt + ←", "Adelantar o retroceder 10 s"),
                ("Ctrl + ↑  /  Ctrl + ↓", "Subir o bajar el volumen"),
                ("Ctrl + K", "Buscar"),
                ("Ctrl + 1, 2, 3, 4", "Inicio, Buscar, Biblioteca, Sonando"),
                ("Ctrl + J", "Mostrar u ocultar la cola"),
                ("Ctrl + M", "Mini reproductor"),
                ("Ctrl + ,", "Ajustes"),
                ("Esc", "Cerrar el menú o volver"),
                ("Teclas multimedia", MEDIA_KEYS),
            ]
            .into_iter()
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
        "Acerca de Jack45",
        column![
            row![
                svg(icons::symbol()).width(48).height(48),
                column![
                    text(format!("Jack45 {}", env!("CARGO_PKG_VERSION")))
                        .size(type_scale::BODY)
                        .font(theme::SYSTEM_SEMIBOLD),
                    caption(copy::DESCRIPTOR),
                ]
                .spacing(2),
            ]
            .spacing(space::M)
            .align_y(Alignment::Center),
            para(copy::TAGLINE),
            para(copy::DISCLAIMER),
            para("Sin telemetría: Jack45 solo habla con Spotify."),
            para("Desarrollado 100 % con inteligencia artificial."),
            caption(
                "Código bajo licencia MIT o Apache-2.0. El nombre y el logo de Jack45 no se incluyen en ella. \
                 Spotify Soloist es software de Spotify y no viene con Jack45."
            ),
            row![
                text_button("Acuerdo de uso", Message::Navigate(Screen::Legal(LegalDoc::Terms))),
                text_button(
                    "Política de privacidad",
                    Message::Navigate(Screen::Legal(LegalDoc::Privacy))
                ),
                text_button("Ver licencias", Message::OpenLicenses),
            ]
            .spacing(space::S),
        ]
        .spacing(space::M)
        .into(),
    );

    let mut blocks = column![
        brand_title("Ajustes", type_scale::TITLE),
        account,
        playback,
        appearance,
        shortcuts,
        about
    ];
    if app.installed {
        blocks = blocks.push(block(
            "Desinstalar",
            column![
                para("Quita Jack45 de este equipo. Podrás elegir si borras también tus datos."),
                secondary_button(
                    "Desinstalar Jack45",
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
