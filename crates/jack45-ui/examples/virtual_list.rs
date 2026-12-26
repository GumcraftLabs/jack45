//! Banco de pruebas de la lista virtualizada de Jack45.
//!
//! Muestra N filas genéricas («Fila 1», «Fila 2», …) con el mismo
//! componente y la misma altura de fila que la app, para medir memoria y
//! CPU con 100, 1000 y 10 000 elementos. No contiene datos de Spotify.
//!
//! Uso: `JACK45_ROWS=10000 cargo run --release -p jack45-ui --example virtual_list`

use iced::widget::{column, container, row, text};
use iced::{Element, Length, Task};
use jack45_ui::theme::{self, role, space, type_scale};
use jack45_ui::widgets::{ListViewport, caption, virtual_list};

const ROW: f32 = 56.0;

struct Bench {
    rows: usize,
    viewport: ListViewport,
}

#[derive(Debug, Clone)]
enum Message {
    Scrolled(ListViewport),
}

fn update(b: &mut Bench, m: Message) -> Task<Message> {
    match m {
        Message::Scrolled(v) => b.viewport = v,
    }
    Task::none()
}

fn view(b: &Bench) -> Element<'_, Message> {
    let list = virtual_list(
        "bench",
        b.rows,
        ROW,
        b.viewport,
        |i| {
            row![
                container(caption((i + 1).to_string())).width(56),
                column![
                    text(format!("Fila {}", i + 1))
                        .size(type_scale::BODY)
                        .color(role::text()),
                    caption("Elemento de prueba"),
                ]
                .width(Length::Fill),
                caption("3:30"),
            ]
            .spacing(space::M)
            .align_y(iced::Alignment::Center)
            .into()
        },
        |v| Message::Scrolled(v.into()),
    );
    container(list)
        .style(theme::app_background)
        .padding(space::L)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn main() -> iced::Result {
    let rows = std::env::var("JACK45_ROWS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10_000);
    iced::application(
        move || {
            (
                Bench {
                    rows,
                    viewport: ListViewport::default(),
                },
                Task::none(),
            )
        },
        update,
        view,
    )
    .title(|_: &Bench| "jack45-bench-lista".to_string())
    .theme(|_: &Bench| theme::theme())
    .window_size((1280.0, 800.0))
    .run()
}
