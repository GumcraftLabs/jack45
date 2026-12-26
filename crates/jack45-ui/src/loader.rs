//! Loader nativo de Jack45.
//!
//! Equivalente en `canvas` de `loader.html` (skill jack45-brand), sin
//! WebView. Ciclo de 3,6 s: giro del bigote (1,33 s, 360°), asiento del
//! sombrero (0,75 s, 11°) y pausa sin movimiento (1,5 s). Durante la pausa
//! no se dibuja ni se piden cuadros.

use std::sync::LazyLock;
use std::time::Duration;

use iced::mouse;
use iced::widget::canvas::{self, Fill, LineJoin, Stroke};
use iced::{Color, Rectangle, Renderer, Theme, Vector};

use crate::svg_path::{self, Seg};

/// Rutas del símbolo, copiadas sin cambios de los SVG de la marca.
const HAT: [&str; 2] = [
    "M35.5 58.5C35.5 32 45.5 19 64 19C82.5 19 92.5 32 92.5 58.5C84 60.5 75 61 64 61C53 61 44 60.5 35.5 58.5Z",
    "M17.5 54C25 61.5 41 65 64 65C87 65 103 61.5 110.5 54C113.5 51 117.5 53.5 116.5 57.5C113.5 70 93 77 64 77C35 77 14.5 70 11.5 57.5C10.5 53.5 14.5 51 17.5 54Z",
];
const MOUSTACHE: [&str; 2] = [
    "M66.5 94.5C73.7 90 82.6 91.5 89.3 95.5C95.9 99.5 103.2 98 108.2 89.5C110.4 100 100.9 107.5 89.3 106.5C79.3 105.6 71.5 104.5 66.5 101.5A4.3 4.3 0 0 0 66.5 94.5Z",
    "M61.5 94.5C54.3 90 45.4 91.5 38.7 95.5C32.1 99.5 24.8 98 19.8 89.5C17.6 100 27.1 107.5 38.7 106.5C48.7 105.6 56.5 104.5 61.5 101.5A4.3 4.3 0 0 1 61.5 94.5Z",
];

/// Ejes de transformación del SVG original (`transform-origin`).
const MOUSTACHE_ORIGIN: Vector = Vector::new(64.0, 98.0);
const HAT_ORIGIN: Vector = Vector::new(112.0, 67.0);
const VIEWBOX: f32 = 128.0;

/// Trazos del sombrero y del bigote, ya interpretados.
type Shapes = (Vec<Vec<Seg>>, Vec<Vec<Seg>>);

static SHAPES: LazyLock<Shapes> = LazyLock::new(|| {
    let parse = |d: &[&str; 2]| {
        d.iter()
            .map(|p| svg_path::parse(p).unwrap_or_default())
            .collect()
    };
    (parse(&HAT), parse(&MOUSTACHE))
});

pub const CYCLE: Duration = Duration::from_millis(3600);
/// Fracción del ciclo en la que todo queda quieto (58 % → 100 %).
const STILL_FROM: f32 = 0.58;
/// Esperas más cortas no muestran loader.
pub const SHOW_AFTER: Duration = Duration::from_millis(400);

/// `cubic-bezier(x1, y1, x2, y2)` de CSS.
#[derive(Debug, Clone, Copy)]
struct Bezier(f32, f32, f32, f32);

const EASE_IN_OUT: Bezier = Bezier(0.42, 0.0, 0.58, 1.0);

impl Bezier {
    fn sample(a: f32, b: f32, t: f32) -> f32 {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    }

    fn ease(self, x: f32) -> f32 {
        let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
        for _ in 0..28 {
            let mid = 0.5 * (lo + hi);
            if Self::sample(self.0, self.2, mid) < x {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Self::sample(self.1, self.3, 0.5 * (lo + hi))
    }
}

/// `@keyframes j45-giro`: (fracción, grados, curva hasta el siguiente).
const GIRO: [(f32, f32, Bezier); 6] = [
    (0.00, 0.0, Bezier(0.5, 0.0, 0.8, 0.4)),
    (0.37, 360.0, Bezier(0.1, 0.7, 0.3, 1.0)),
    (0.41, 371.0, EASE_IN_OUT),
    (0.47, 357.0, EASE_IN_OUT),
    (0.53, 360.0, EASE_IN_OUT),
    (1.00, 360.0, EASE_IN_OUT),
];

/// `@keyframes j45-sombrero`: (fracción, (translateY px, grados), curva).
const SOMBRERO: [(f32, (f32, f32), Bezier); 7] = [
    (0.00, (0.0, 0.0), Bezier(0.1, 0.7, 0.3, 1.0)),
    (0.30, (0.0, 0.0), Bezier(0.1, 0.7, 0.3, 1.0)),
    (0.37, (-5.0, 11.0), Bezier(0.5, 0.0, 0.7, 1.0)),
    (0.46, (0.0, -2.0), EASE_IN_OUT),
    (0.52, (0.0, 1.0), EASE_IN_OUT),
    (0.58, (0.0, 0.0), EASE_IN_OUT),
    (1.00, (0.0, 0.0), EASE_IN_OUT),
];

fn segment<T: Copy>(frames: &[(f32, T, Bezier)], p: f32) -> (T, T, f32) {
    for w in frames.windows(2) {
        if p >= w[0].0 && p <= w[1].0 {
            let local = (p - w[0].0) / (w[1].0 - w[0].0);
            return (w[0].1, w[1].1, w[0].2.ease(local));
        }
    }
    let last = frames[frames.len() - 1].1;
    (last, last, 0.0)
}

/// Pose del loader en un instante.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub moustache_deg: f32,
    pub hat_translate_y: f32,
    pub hat_deg: f32,
}

impl Pose {
    pub const REST: Self = Self {
        moustache_deg: 0.0,
        hat_translate_y: 0.0,
        hat_deg: 0.0,
    };
}

fn progress(elapsed: Duration) -> f32 {
    (elapsed.as_secs_f32() % CYCLE.as_secs_f32()) / CYCLE.as_secs_f32()
}

pub fn pose(elapsed: Duration) -> Pose {
    let p = progress(elapsed);
    let (m0, m1, mt) = segment(&GIRO, p);
    let ((y0, d0), (y1, d1), ht) = segment(&SOMBRERO, p);
    Pose {
        moustache_deg: m0 + (m1 - m0) * mt,
        hat_translate_y: y0 + (y1 - y0) * ht,
        hat_deg: d0 + (d1 - d0) * ht,
    }
}

/// Cuándo pedir el próximo cuadro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wake {
    /// En movimiento: cuadros a ritmo de animación.
    Animate,
    /// En la pausa: despertar al terminar.
    After(Duration),
}

pub fn wake(elapsed: Duration) -> Wake {
    let p = progress(elapsed);
    if p < STILL_FROM {
        Wake::Animate
    } else {
        let remaining = (1.0 - p) * CYCLE.as_secs_f32();
        Wake::After(Duration::from_secs_f32(remaining.max(0.001)))
    }
}

/// Programa de `canvas` que dibuja el loader.
#[derive(Debug, Clone, Copy)]
pub struct LoaderCanvas {
    pub pose: Pose,
    pub color: Color,
    /// Color real detrás: el trazo del bigote recorta el sombrero.
    pub background: Color,
}

impl<Message> canvas::Program<Message> for LoaderCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let side = bounds.width.min(bounds.height);
        let k = side / VIEWBOX;
        let (hat, moustache) = &*SHAPES;
        frame.translate(Vector::new(
            (bounds.width - side) / 2.0,
            (bounds.height - side) / 2.0,
        ));
        let hat_origin = HAT_ORIGIN * k;
        let moustache_origin = MOUSTACHE_ORIGIN * k;
        frame.with_save(|f| {
            f.translate(hat_origin + Vector::new(0.0, self.pose.hat_translate_y * k));
            f.rotate(self.pose.hat_deg.to_radians());
            f.translate(-hat_origin);
            for segs in hat {
                f.fill(&svg_path::build(segs, k), Fill::from(self.color));
            }
        });
        frame.with_save(|f| {
            f.translate(moustache_origin);
            f.rotate(self.pose.moustache_deg.to_radians());
            f.translate(-moustache_origin);
            for segs in moustache {
                let path = svg_path::build(segs, k);
                // paint-order: stroke → primero el trazo color fondo.
                f.stroke(
                    &path,
                    Stroke::default()
                        .with_color(self.background)
                        .with_width(4.0 * k)
                        .with_line_join(LineJoin::Round),
                );
                f.fill(&path, Fill::from(self.color));
            }
        });
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(v: u64) -> Duration {
        Duration::from_millis(v)
    }

    #[test]
    fn spin_takes_133_seconds_and_lands_on_360() {
        assert!(pose(ms(0)).moustache_deg.abs() < 1e-3);
        let at_spin_end = pose(ms(1332)).moustache_deg;
        assert!((at_spin_end - 360.0).abs() < 0.5, "{at_spin_end}");
        // Lenta al partir, rápida al final.
        assert!(pose(ms(333)).moustache_deg < 90.0);
    }

    #[test]
    fn hat_tilts_eleven_degrees_when_hit() {
        let p = pose(ms(1332));
        assert!((p.hat_deg - 11.0).abs() < 0.1);
        assert!((p.hat_translate_y + 5.0).abs() < 0.1);
        // Antes del golpe (30 %) el sombrero está quieto.
        assert_eq!(pose(ms(1000)).hat_deg, 0.0);
    }

    #[test]
    fn pause_lasts_one_and_a_half_seconds_without_motion() {
        let still_start = ms(2088); // 58 % de 3,6 s
        assert_eq!(
            pose(still_start + ms(1)),
            Pose {
                moustache_deg: 360.0,
                hat_translate_y: 0.0,
                hat_deg: 0.0,
            }
        );
        assert_eq!(pose(ms(3500)).hat_deg, 0.0);
        match wake(still_start + ms(10)) {
            Wake::After(d) => assert!((d.as_secs_f32() - 1.502).abs() < 0.01, "{d:?}"),
            Wake::Animate => panic!("la pausa no anima"),
        }
        assert_eq!(wake(ms(100)), Wake::Animate);
        assert_eq!(wake(ms(2000)), Wake::Animate);
    }

    #[test]
    fn cycle_repeats() {
        assert_eq!(pose(ms(500)), pose(ms(500) + CYCLE));
    }

    #[test]
    fn brand_paths_parse() {
        let (hat, moustache) = &*SHAPES;
        assert!(hat.iter().chain(moustache).all(|s| s.len() > 3));
    }
}
