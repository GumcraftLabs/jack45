//! Pantalla del desinstalador.

use iced::Element;
use iced::widget::{column, toggler};
use jack45_ui::copy;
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
        title: copy::t().uninstall.title,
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
        out.secondary = Some(close(copy::t().common.close));
        return out;
    }
    if let Some(r) = &u.removed {
        out.title = if r.problems.is_empty() {
            copy::t().uninstall.done
        } else {
            copy::t().uninstall.almost
        };
        let mut body = column![].spacing(space::M);
        for p in &r.problems {
            body = body.push(warning(p.as_str()));
        }
        body = body.push(para(if u.data {
            copy::t().uninstall.revoke
        } else {
            copy::t().uninstall.data_kept
        }));
        if r.on_close.is_some() {
            body = body.push(caption(copy::t().uninstall.on_close));
        }
        out.body = body.into();
        out.primary = Some(primary_button(
            copy::t().common.close,
            Some(Message::CloseRequested),
        ));
        return out;
    }
    out.body = column![
        para(copy::t().uninstall.body),
        toggler(u.data)
            .label(copy::t().uninstall.data)
            .on_toggle_maybe(
                (!u.working).then_some(|on| Message::Uninstall(UninstallMsg::ToggleData(on)))
            )
            .text_size(type_scale::BODY),
        caption(copy::t().uninstall.data_note),
    ]
    .spacing(space::L)
    .into();
    out.secondary = (!u.working).then(|| close(copy::t().common.cancel));
    out.primary = Some(primary_button(
        copy::t().uninstall.action,
        (!u.working).then_some(Message::Uninstall(UninstallMsg::Start)),
    ));
    out
}
