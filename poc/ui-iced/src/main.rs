//! Iced proof of concept for ADR 0001. Not part of the product.
#[path = "../../common/motion.rs"]
mod motion;

use std::time::Instant;

use iced::widget::{button, column, container, pin, row, scrollable, space, stack, svg, text};
use iced::{Border, Color, Element, Font, Length, Subscription, Theme, font};

const NOCHE: Color = Color::from_rgb8(0x0B, 0x1B, 0x1A);
const TELON: Color = Color::from_rgb8(0x14, 0x30, 0x2D);
const NIEBLA: Color = Color::from_rgb8(0x7F, 0xA8, 0xA1);
const LUNA: Color = Color::from_rgb8(0x6F, 0xDC, 0xC6);
const ESCARCHA: Color = Color::from_rgb8(0xF4, 0xF8, 0xF6);

const BESLEY: Font = Font {
    family: font::Family::Name("Besley"),
    weight: font::Weight::Medium,
    ..Font::DEFAULT
};

const ROW_H: f32 = 56.0;
const ROWS: usize = 10_000;
const LOADER: f32 = 64.0;

struct Track {
    title: String,
    artist: String,
    duration: String,
}

struct Poc {
    tracks: Vec<Track>,
    offset: f32,
    viewport_h: f32,
    loader_on: bool,
    started: Instant,
    now: Instant,
    logo: svg::Handle,
    hat: svg::Handle,
    moustache: svg::Handle,
}

#[derive(Debug, Clone)]
enum Msg {
    Scrolled(scrollable::Viewport),
    Tick(Instant),
    ToggleLoader,
}

fn boot() -> Poc {
    let tracks = (0..ROWS)
        .map(|i| Track {
            title: format!("Canción de prueba número {i}"),
            artist: format!("Artista {}", i % 97),
            duration: format!("{}:{:02}", 2 + i % 4, i % 60),
        })
        .collect();
    Poc {
        tracks,
        offset: 0.0,
        viewport_h: 800.0,
        loader_on: std::env::var_os("POC_LOADER").is_some(),
        started: Instant::now(),
        now: Instant::now(),
        logo: svg::Handle::from_memory(include_bytes!("../../../assets/brand/logo-escarcha.svg")),
        hat: svg::Handle::from_memory(include_bytes!("../../common/loader-hat.svg")),
        moustache: svg::Handle::from_memory(include_bytes!("../../common/loader-moustache.svg")),
    }
}

fn update(s: &mut Poc, m: Msg) {
    match m {
        Msg::Scrolled(v) => {
            s.offset = v.absolute_offset().y;
            s.viewport_h = v.bounds().height;
        }
        Msg::Tick(now) => s.now = now,
        Msg::ToggleLoader => {
            s.loader_on = !s.loader_on;
            s.started = Instant::now();
            s.now = s.started;
        }
    }
}

fn panel<'a>(content: impl Into<Element<'a, Msg>>, bg: Color, w: Length) -> Element<'a, Msg> {
    container(content)
        .padding(16)
        .width(w)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(bg.into()),
            border: Border { radius: 12.0.into(), ..Border::default() },
            ..container::Style::default()
        })
        .into()
}

fn track_list(s: &Poc) -> Element<'_, Msg> {
    let first = ((s.offset / ROW_H).floor() as usize).saturating_sub(4);
    let visible = (s.viewport_h / ROW_H).ceil() as usize + 8;
    let last = (first + visible).min(s.tracks.len());
    let mut col = column![space().height(first as f32 * ROW_H)];
    for t in &s.tracks[first..last] {
        col = col.push(
            container(
                row![
                    column![
                        text(&t.title).size(15).color(ESCARCHA),
                        text(&t.artist).size(13).color(NIEBLA)
                    ]
                    .width(Length::Fill),
                    text(&t.duration).size(13).color(NIEBLA),
                ]
                .align_y(iced::Alignment::Center),
            )
            .height(ROW_H)
            .align_y(iced::alignment::Vertical::Center),
        );
    }
    col = col.push(space().height((s.tracks.len() - last) as f32 * ROW_H));
    scrollable(col.padding([0, 12])).on_scroll(Msg::Scrolled).height(Length::Fill).into()
}

fn loader(s: &Poc) -> Element<'_, Msg> {
    let k = LOADER / 128.0;
    let pose = motion::pose((s.now - s.started).as_secs_f32());
    let hat = pin(
        svg(s.hat.clone())
            .width(204.0 * k)
            .height(204.0 * k)
            .rotation(iced::Radians(pose.hat_deg.to_radians())),
    )
    .x(10.0 * k)
    .y((-35.0 + pose.hat_ty) * k);
    let moustache = pin(
        svg(s.moustache.clone())
            .width(96.0 * k)
            .height(96.0 * k)
            .rotation(iced::Radians(pose.moustache_deg.to_radians())),
    )
    .x(16.0 * k)
    .y(50.0 * k);
    container(stack![hat, moustache]).width(LOADER).height(LOADER).into()
}

fn view(s: &Poc) -> Element<'_, Msg> {
    let sidebar = panel(
        column![
            svg(s.logo.clone()).width(160),
            text("Inicio").size(15).color(ESCARCHA),
            text("Buscar").size(15).color(ESCARCHA),
            text("Biblioteca").size(15).color(ESCARCHA),
        ]
        .spacing(18),
        TELON,
        Length::Fixed(240.0),
    );
    let main = container(
        column![
            text("Hola. Pon algo bueno.").font(BESLEY).size(28).color(ESCARCHA),
            track_list(s)
        ]
        .spacing(16),
    )
    .padding(16)
    .width(Length::Fill);
    let mut queue = column![text("Cola").size(15).color(ESCARCHA)].spacing(16);
    queue = queue.push(button(text("Loader")).on_press(Msg::ToggleLoader));
    if s.loader_on {
        queue = queue.push(loader(s));
        queue = queue.push(text("Un momento. Ya suena.").size(15).color(NIEBLA));
    }
    let queue = panel(queue, TELON, Length::Fixed(300.0));
    let controls = container(
        row![text("Reproducir").size(15).color(LUNA), text("0:42 / 3:15").size(13).color(NIEBLA)]
            .spacing(24),
    )
    .padding(16)
    .height(72);
    container(column![row![sidebar, main, queue].spacing(8).height(Length::Fill), controls])
        .padding(8)
        .style(|_| container::Style { background: Some(NOCHE.into()), ..Default::default() })
        .into()
}

fn subscription(s: &Poc) -> Subscription<Msg> {
    if s.loader_on {
        // Mismo ritmo que el timer de 16 ms de la PoC de Slint.
        iced::time::every(std::time::Duration::from_millis(16)).map(Msg::Tick)
    } else {
        Subscription::none()
    }
}

fn main() -> iced::Result {
    iced::application(boot, update, view)
        .title("Jack45 PoC Iced")
        .subscription(subscription)
        .theme(|_: &Poc| Theme::Dark)
        .font(include_bytes!("../../../assets/fonts/Besley-Medium.ttf").as_slice())
        .window_size((1280.0, 800.0))
        .run()
}
