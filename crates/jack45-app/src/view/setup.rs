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
        .map(|(n, total)| format!("Paso {n} de {total}"));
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
        nav = nav.push(secondary_button("Atrás", Some(msg)));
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
    let steps = [
        "Crea tu app de Spotify.",
        "Pega su Client ID.",
        "Conecta tu cuenta.",
        "Elige dónde suena la música.",
        "Crea el acceso directo.",
    ];
    let mut list = column![].spacing(space::XS);
    for (i, s) in steps.into_iter().enumerate() {
        list = list.push(item(i + 1, para(s)));
    }
    Page {
        title: "Hola. Dejemos Jack45 listo.",
        body: column![
            para(
                "Son cinco pasos y toman unos minutos. Al final tendrás Jack45 en tu \
                 Escritorio, con tu cuenta conectada."
            ),
            list,
            caption("Para reproducir necesitas Spotify Premium."),
        ]
        .spacing(space::L)
        .into(),
        primary: next("Empezar"),
        back: None,
        secondary: None,
    }
}

fn spotify_app(app: &App) -> Page<'_> {
    let uri = redirect_uri(app.cfg.spotify.callback_port);
    Page {
        title: "Crea tu app de Spotify",
        body: column![
            para("Jack45 se conecta con una app de Spotify que creas tú. Es gratis y se hace una sola vez."),
            item(
                1,
                column![
                    para("Abre el panel de Spotify for Developers e inicia sesión."),
                    link("Abrir el panel", DASHBOARD),
                ]
                .spacing(space::XS)
                .into()
            ),
            item(2, para("Crea una app Personal.")),
            item(
                3,
                column![
                    para("En tu app, agrega esta Redirect URI:"),
                    row![
                        value_box(uri),
                        secondary_button("Copiar", Some(Message::Setup(SetupMsg::CopyRedirect))),
                    ]
                    .spacing(space::S)
                    .align_y(Alignment::Center),
                ]
                .spacing(space::S)
                .into()
            ),
            item(4, para("Guarda los cambios.")),
            caption("Jack45 no usa Client Secret: no lo copies ni lo compartas."),
        ]
        .spacing(space::L)
        .into(),
        primary: next("Siguiente"),
        back: Some(BACK),
        secondary: None,
    }
}

fn client_id(app: &App) -> Page<'_> {
    let s = app.setup.as_ref();
    let mut body = column![
        para("Está en la página de tu app, en el panel de Spotify for Developers."),
        field_with(
            "Client ID",
            "32 letras y números",
            &app.form.client_id,
            SettingField::ClientId,
            false,
            Some(Message::Setup(SetupMsg::Next)),
        ),
    ]
    .spacing(space::L);
    if s.is_some_and(|s| s.client_id_error) {
        body = body.push(warning(
            "Un Client ID tiene 32 letras y números. Revisa que esté completo.",
        ));
    }
    Page {
        title: "Pega tu Client ID",
        body: body.into(),
        primary: next("Siguiente"),
        back: Some(BACK),
        secondary: None,
    }
}

fn connect(app: &App) -> Page<'_> {
    let Some(s) = &app.setup else {
        return welcome();
    };
    let title = "Conecta tu cuenta";
    let reconnect = || {
        secondary_button(
            "Conectar otra cuenta",
            Some(Message::Setup(SetupMsg::Reconnect)),
        )
    };

    // Sin llavero, la sesión se perdería al cerrar el asistente.
    if app.keyring_problem.is_some() {
        return Page {
            title,
            body: column![
                para(copy::SESSION_ONLY),
                para("Podrás conectar tu cuenta al abrir Jack45. Sigue con el próximo paso."),
            ]
            .spacing(space::M)
            .into(),
            primary: next("Siguiente"),
            back: Some(BACK),
            secondary: None,
        };
    }
    if s.connected || s.existing_session {
        let who = match &app.profile {
            Some(p) if s.connected => format!(
                "Conectado como {}.",
                p.display_name.clone().unwrap_or_else(|| p.id.clone())
            ),
            _ if s.connected => "Cuenta conectada.".into(),
            _ => "Ya hay una cuenta conectada en este equipo.".into(),
        };
        return Page {
            title,
            body: column![
                para(who),
                caption("Tu sesión quedó guardada en el llavero del sistema."),
                reconnect(),
            ]
            .spacing(space::M)
            .into(),
            primary: next("Siguiente"),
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
            para("Termina de conectar en tu navegador. Te esperamos aquí."),
        ]
        .spacing(space::L)
        .align_x(Alignment::Center);
        if !wait.url.is_empty() {
            body = body.push(
                row![
                    secondary_button("Copiar enlace", Some(Message::CopyLoginUrl)),
                    secondary_button("Cancelar", Some(Message::CancelLogin)),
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
            para(
                "Se abrirá tu navegador para que autorices a Jack45 en Spotify. \
                 Jack45 nunca ve tu contraseña."
            ),
            row![
                play_button("Conectar con Spotify", Some(Message::Connect)),
                secondary_button("Hacerlo después", Some(Message::Setup(SetupMsg::Next))),
            ]
            .spacing(space::S)
            .align_y(Alignment::Center),
            caption("Para reproducir necesitas Spotify Premium."),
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
            "En mis otros dispositivos",
            engine == EngineKind::Remote,
            Message::SetEngineKind(EngineKind::Remote)
        ),
        chip(
            "En este equipo, con Soloist",
            engine == EngineKind::Soloist,
            Message::SetEngineKind(EngineKind::Soloist)
        ),
    ]
    .spacing(space::S);
    let mut body = column![choice].spacing(space::L);

    if engine == EngineKind::Remote {
        body = body
            .push(para(
                "Jack45 controlará lo que suena en tus otros dispositivos con Spotify, \
                 como tu teléfono o un parlante.",
            ))
            .push(caption("Puedes cambiarlo después en Ajustes."));
    } else {
        let s = app.setup.as_ref();
        let mut binary = column![
            para("Indica dónde quedó el programa."),
            row![
                container(field_with(
                    "Programa de Soloist",
                    "Ruta del ejecutable",
                    &app.form.soloist_binary,
                    SettingField::SoloistBinary,
                    false,
                    None,
                ))
                .width(Length::Fill),
                secondary_button(
                    "Elegir archivo",
                    Some(Message::Setup(SetupMsg::PickSoloist))
                ),
            ]
            .spacing(space::S)
            .align_y(Alignment::End),
        ]
        .spacing(space::S);
        if s.is_some_and(|s| s.soloist_missing) {
            binary = binary.push(warning("No encuentro ese archivo. Revisa la ruta."));
        }

        let key: Element<'_, Message> = if app.keyring_problem.is_some() {
            // Sin llavero, la key se perdería al cerrar el asistente.
            para(
                "Genera tu API key personal en la misma página. Guárdala en Ajustes al abrir Jack45.",
            )
        } else {
            api_key(app)
        };

        body = body
            .push(para(
                "Soloist es el reproductor de Spotify para apps personales. Jack45 no lo \
                 incluye: lo descargas tú.",
            ))
            .push(item(
                1,
                column![
                    para("Descarga Soloist desde su página oficial."),
                    link("Abrir la página de Soloist", SOLOIST_PAGE),
                ]
                .spacing(space::XS)
                .into(),
            ))
            .push(item(2, binary.into()))
            .push(item(3, key))
            .push(item(
                4,
                field_with(
                    "Nombre de este equipo en Spotify",
                    "Jack45",
                    &app.form.device_name,
                    SettingField::DeviceName,
                    false,
                    None,
                ),
            ))
            .push(caption(
                "Al abrir Jack45, elige este equipo en la lista de dispositivos de una app \
                 oficial de Spotify en la misma red. Solo hace falta una vez.",
            ));
    }
    Page {
        title: "¿Dónde suena la música?",
        body: body.into(),
        primary: next("Siguiente"),
        back: Some(BACK),
        secondary: None,
    }
}

fn api_key(app: &App) -> Element<'_, Message> {
    let mut key = column![
        para("Genera tu API key personal en la misma página y guárdala aquí."),
        row![
            container(field_with(
                "API key",
                "API key de Soloist",
                &app.form.api_key,
                SettingField::ApiKey,
                true,
                Some(Message::SaveApiKey),
            ))
            .width(Length::Fill),
            secondary_button("Guardar en el llavero", Some(Message::SaveApiKey)),
        ]
        .spacing(space::S)
        .align_y(Alignment::End),
    ]
    .spacing(space::S);
    if app.has_api_key {
        key = key.push(caption("La API key ya está en el llavero."));
    }
    key.into()
}

fn shortcut(app: &App) -> Page<'_> {
    let title = "Crea el acceso directo";
    let Some(s) = &app.setup else {
        return welcome();
    };
    let plan = match &s.plan {
        Ok(plan) => plan,
        Err(e) => {
            return Page {
                title,
                body: column![
                    para(e.as_str()),
                    para("Tu configuración ya quedó guardada.")
                ]
                .spacing(space::M)
                .into(),
                primary: next("Terminar"),
                back: Some(BACK),
                secondary: None,
            };
        }
    };
    let menu_label = if cfg!(windows) {
        "Agregar al menú Inicio"
    } else {
        "Agregar al menú de aplicaciones"
    };
    let mut body = column![
        para("Jack45 se instala solo para tu usuario. No necesitas permisos de administrador."),
        caption(format!("Programa: {}", plan.exe.display())),
    ]
    .spacing(space::M);
    if plan.desktop.is_some() {
        body = body.push(
            toggler(s.desktop)
                .label("Acceso directo en el Escritorio")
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
            row![loader(Some(p), 32.0), caption("Un momento. Ya casi.")]
                .spacing(space::M)
                .align_y(Alignment::Center),
        );
    }
    Page {
        title,
        body: body.into(),
        primary: Some(primary_button(
            "Instalar",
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
            body = body.push(para("Jack45 quedó instalado."));
            for path in &r.shortcuts {
                body = body.push(caption(format!("Acceso directo: {}", path.display())));
            }
            body = body.push(caption(format!("Programa: {}", r.exe.display())));
            if let Some(note) = r.note {
                body = body.push(warning(note));
            }
        }
        None => body = body.push(para("Tu configuración quedó guardada.")),
    }
    if let Some(path) = app.config_file() {
        body = body.push(caption(format!("Configuración: {}", path.display())));
    }
    if app.keyring_problem.is_none() {
        body = body.push(caption(
            "Tu sesión y tu API key están en el llavero del sistema, no en el programa.",
        ));
    }
    Page {
        title: "Listo. Pon algo bueno.",
        body: body.into(),
        secondary: Some(secondary_button(
            "Cerrar",
            Some(Message::Setup(SetupMsg::Close)),
        )),
        primary: s
            .report
            .as_ref()
            .map(|_| primary_button("Abrir Jack45", Some(Message::Setup(SetupMsg::Launch)))),
        back: None,
    }
}
