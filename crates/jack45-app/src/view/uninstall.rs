//! Pantalla del desinstalador.

use iced::Element;
use iced::widget::{column, toggler};
use jack45_ui::theme::{space, type_scale};
use jack45_ui::widgets::caption;

use super::parts::{primary_button, secondary_button};
use super::settings::para;
use super::setup::{Page, layout, warning};
use crate::app::App;
use crate::message::{Message, UninstallMsg};

pub fn uninstall(app: &App) -> Element<'_, Message> {
    layout(app, None, page(app))
}

fn page(app: &App) -> Page<'_> {
    let close = |label| secondary_button(label, Some(Message::CloseRequested));
    let mut out = Page {
        title: "Desinstalar Jack45",
        body: column![].into(),
        primary: None,
        back: None,
        secondary: None,
    };
    let Some(u) = &app.uninstall else {
        return out;
    };
    if let Err(e) = &u.plan {
        out.body = para(e.as_str());
        out.secondary = Some(close("Cerrar"));
        return out;
    }
    if let Some(r) = &u.removed {
        out.title = if r.problems.is_empty() {
            "Listo. Jack45 ya no está."
        } else {
            "Casi listo"
        };
        let mut body = column![].spacing(space::M);
        for p in &r.problems {
            body = body.push(warning(p.as_str()));
        }
        body = body.push(para(if u.data {
            "Para quitarle también el permiso en Spotify, entra a tu cuenta en el sitio de Spotify y abre la página de aplicaciones."
        } else {
            "Tu sesión y tu configuración siguen en este equipo, por si vuelves a instalarlo."
        }));
        if r.on_close.is_some() {
            body = body.push(caption("El programa se borra al cerrar esta ventana."));
        }
        out.body = body.into();
        out.primary = Some(primary_button("Cerrar", Some(Message::CloseRequested)));
        return out;
    }
    out.body = column![
        para("Se borrarán el programa y sus accesos directos. Si Jack45 está abierto, ciérralo antes."),
        toggler(u.data)
            .label("Borrar también mi sesión y mi configuración")
            .on_toggle_maybe(
                (!u.working).then_some(|on| Message::Uninstall(UninstallMsg::ToggleData(on)))
            )
            .text_size(type_scale::BODY),
        caption(
            "Incluye la API key, la última cola de DJ Jack y los datos que Soloist guarda para Jack45. \
             El programa de Soloist que descargaste no se toca."
        ),
    ]
    .spacing(space::L)
    .into();
    out.secondary = (!u.working).then(|| close("Cancelar"));
    out.primary = Some(primary_button(
        "Desinstalar",
        (!u.working).then_some(Message::Uninstall(UninstallMsg::Start)),
    ));
    out
}
