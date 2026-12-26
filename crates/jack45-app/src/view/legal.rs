//! Acuerdo de uso y política de privacidad: la pantalla que pide aceptarlos y
//! la que los muestra desde Ajustes.

use iced::widget::{checkbox, column, container, row, scrollable, text};
use iced::{Element, Length};
use jack45_ui::copy;
use jack45_ui::theme::{self, role, space, type_scale};
use jack45_ui::widgets::brand_title;

use super::parts::{primary_button, secondary_button};
use super::settings::{chip, para};
use super::setup::{Page, boxed, layout};
use crate::app::{App, LEGAL_SCROLL, MAIN_SCROLL};
use crate::legal::LegalDoc;
use crate::message::{Message, SetupMsg};

/// Al abrir Jack45, si falta aceptar los textos.
pub fn consent(app: &App) -> Element<'_, Message> {
    layout(app, None, page(app, false))
}

/// La misma pantalla dentro del asistente, donde se puede volver atrás.
pub fn page(app: &App, setup: bool) -> Page<'_> {
    let c = &app.consent;
    let tab = |doc: LegalDoc| chip(doc.title(), c.doc == doc, Message::ShowLegal(doc));
    let check = |label: &'static str, doc: LegalDoc, on: bool| {
        checkbox(on)
            .label(label)
            .on_toggle(move |v| Message::CheckLegal(doc, v))
            .size(20)
            .spacing(space::M)
            .text_size(type_scale::BODY)
            .style(theme::check)
    };
    Page {
        title: copy::t().legal.title,
        body: column![
            para(copy::t().legal.body),
            row![tab(LegalDoc::Terms), tab(LegalDoc::Privacy)].spacing(space::S),
            boxed(
                scrollable(container(document(c.doc)).padding(iced::Padding {
                    right: space::L,
                    ..iced::Padding::ZERO
                }))
                .id(iced::widget::Id::new(LEGAL_SCROLL))
                .height(260)
                .style(theme::scroll)
            ),
            check(copy::t().legal.accept_terms, LegalDoc::Terms, c.terms),
            check(copy::t().legal.accept_privacy, LegalDoc::Privacy, c.privacy),
        ]
        .spacing(space::L)
        .into(),
        primary: Some(primary_button(
            copy::t().legal.accept,
            c.complete().then_some(Message::AcceptLegal),
        )),
        back: setup.then_some(Message::Setup(SetupMsg::Back)),
        secondary: (!setup)
            .then(|| secondary_button(copy::t().legal.close, Some(Message::CloseRequested))),
    }
}

/// Uno de los textos, desde Ajustes. «Volver» lo pone `shell.rs`.
pub fn screen(doc: LegalDoc) -> Element<'static, Message> {
    scrollable(
        column![brand_title(doc.title(), type_scale::TITLE), document(doc),]
            .spacing(space::L)
            .max_width(720)
            .padding(iced::Padding {
                right: space::L,
                bottom: space::XL,
                ..iced::Padding::ZERO
            }),
    )
    .id(iced::widget::Id::new(MAIN_SCROLL))
    .height(Length::Fill)
    .style(theme::scroll)
    .into()
}

#[derive(Debug, PartialEq)]
enum Line<'a> {
    Section(&'a str),
    Item(&'a str),
    Text(&'a str),
}

/// El Markdown sencillo de `LegalDoc::text`, sin su título.
fn lines(source: &str) -> impl Iterator<Item = Line<'_>> {
    source.lines().filter_map(|l| {
        if l.is_empty() || l.starts_with("# ") {
            None
        } else if let Some(s) = l.strip_prefix("## ") {
            Some(Line::Section(s))
        } else if let Some(s) = l.strip_prefix("- ") {
            Some(Line::Item(s))
        } else {
            Some(Line::Text(l))
        }
    })
}

fn document(doc: LegalDoc) -> Element<'static, Message> {
    column(lines(doc.text()).map(|l| {
        match l {
            Line::Section(s) => container(
                text(s)
                    .size(type_scale::BODY)
                    .font(theme::SYSTEM_SEMIBOLD)
                    .color(role::text()),
            )
            .padding(iced::Padding {
                top: space::M,
                ..iced::Padding::ZERO
            })
            .into(),
            Line::Item(s) => row![
                text("•").size(type_scale::BODY).color(role::text_muted()),
                container(para(s)).width(Length::Fill),
            ]
            .spacing(space::S)
            .into(),
            Line::Text(s) => para(s),
        }
    }))
    .spacing(space::S)
    .into()
}

#[cfg(test)]
mod tests {
    use jack45_ui::copy::Lang;

    use super::*;

    /// Los textos usan solo lo que esta pantalla sabe mostrar.
    #[test]
    fn texts_use_only_the_supported_markdown() {
        let docs = [LegalDoc::Terms, LegalDoc::Privacy];
        for (doc, lang) in docs.iter().flat_map(|d| Lang::ALL.map(|l| (d, l))) {
            let source = doc.text_in(lang);
            assert!(lines(source).count() > 20);
            for l in lines(source) {
                let (Line::Section(s) | Line::Item(s) | Line::Text(s)) = l;
                for mark in ["**", "](", "`", "|"] {
                    assert!(!s.contains(mark), "{doc:?}: «{s}»");
                }
                assert!(!s.starts_with(['#', ' ', '>', '*']), "«{s}»");
            }
        }
        assert_eq!(
            lines("# T\n\n## S\n- a\nb").collect::<Vec<_>>(),
            [Line::Section("S"), Line::Item("a"), Line::Text("b")]
        );
    }
}
