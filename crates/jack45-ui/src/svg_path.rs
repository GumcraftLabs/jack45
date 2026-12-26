//! Lector mínimo de datos de ruta SVG (`d`) para dibujar los recursos de
//! marca en `canvas` sin redibujarlos a mano. Soporta los comandos que usan
//! los SVG aprobados: M, L, H, V, C, A y Z, absolutos y relativos.

use iced::Point;
use iced::widget::canvas::path::{Builder, Path};

#[derive(Debug, Clone, PartialEq)]
pub enum Seg {
    Move(Point),
    Line(Point),
    Cubic(Point, Point, Point),
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError(pub usize);

struct Lexer<'a> {
    s: &'a [u8],
    i: usize,
}

impl Lexer<'_> {
    fn skip(&mut self) {
        while self.i < self.s.len()
            && (self.s[self.i].is_ascii_whitespace() || self.s[self.i] == b',')
        {
            self.i += 1;
        }
    }

    fn command(&mut self) -> Option<u8> {
        self.skip();
        let c = *self.s.get(self.i)?;
        c.is_ascii_alphabetic().then(|| {
            self.i += 1;
            c
        })
    }

    fn number(&mut self) -> Result<f32, ParseError> {
        self.skip();
        let start = self.i;
        let mut seen_dot = false;
        let mut seen_exp = false;
        while let Some(&c) = self.s.get(self.i) {
            let ok = c.is_ascii_digit()
                || ((c == b'-' || c == b'+')
                    && (self.i == start || matches!(self.s[self.i - 1], b'e' | b'E')))
                || (c == b'.' && !seen_dot && !seen_exp)
                || ((c == b'e' || c == b'E') && !seen_exp && self.i > start);
            if !ok {
                break;
            }
            seen_dot |= c == b'.';
            seen_exp |= c == b'e' || c == b'E';
            self.i += 1;
        }
        std::str::from_utf8(&self.s[start..self.i])
            .ok()
            .and_then(|t| t.parse().ok())
            .ok_or(ParseError(start))
    }

    fn flag(&mut self) -> Result<bool, ParseError> {
        self.skip();
        match self.s.get(self.i) {
            Some(b'0') => {
                self.i += 1;
                Ok(false)
            }
            Some(b'1') => {
                self.i += 1;
                Ok(true)
            }
            _ => Err(ParseError(self.i)),
        }
    }

    fn has_number(&mut self) -> bool {
        self.skip();
        self.s
            .get(self.i)
            .is_some_and(|c| c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'.'))
    }
}

/// Convierte un arco elíptico SVG en curvas cúbicas (SVG 1.1, apéndice F.6).
#[allow(clippy::too_many_arguments)]
fn arc_to_cubics(
    from: Point,
    mut rx: f32,
    mut ry: f32,
    x_rot_deg: f32,
    large: bool,
    sweep: bool,
    to: Point,
    out: &mut Vec<Seg>,
) {
    if (from.x - to.x).abs() < f32::EPSILON && (from.y - to.y).abs() < f32::EPSILON {
        return;
    }
    rx = rx.abs();
    ry = ry.abs();
    if rx == 0.0 || ry == 0.0 {
        out.push(Seg::Line(to));
        return;
    }
    let phi = x_rot_deg.to_radians();
    let (sin, cos) = phi.sin_cos();
    let dx = (from.x - to.x) / 2.0;
    let dy = (from.y - to.y) / 2.0;
    let x1p = cos * dx + sin * dy;
    let y1p = -sin * dx + cos * dy;
    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
    }
    let num = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p;
    let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let mut coef = (num / den).max(0.0).sqrt();
    if large == sweep {
        coef = -coef;
    }
    let cxp = coef * rx * y1p / ry;
    let cyp = -coef * ry * x1p / rx;
    let cx = cos * cxp - sin * cyp + (from.x + to.x) / 2.0;
    let cy = sin * cxp + cos * cyp + (from.y + to.y) / 2.0;
    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;
    let theta1 = angle(1.0, 0.0, ux, uy);
    let mut delta = angle(ux, uy, vx, vy);
    if !sweep && delta > 0.0 {
        delta -= std::f32::consts::TAU;
    } else if sweep && delta < 0.0 {
        delta += std::f32::consts::TAU;
    }
    let pieces = (delta.abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let step = delta / pieces as f32;
    let k = 4.0 / 3.0 * (step / 4.0).tan();
    let point = |t: f32| {
        let (st, ct) = t.sin_cos();
        let x = rx * ct;
        let y = ry * st;
        Point::new(cos * x - sin * y + cx, sin * x + cos * y + cy)
    };
    let deriv = |t: f32| {
        let (st, ct) = t.sin_cos();
        let x = -rx * st;
        let y = ry * ct;
        (cos * x - sin * y, sin * x + cos * y)
    };
    let mut t = theta1;
    for i in 0..pieces {
        let t2 = t + step;
        let p0 = point(t);
        let p3 = if i + 1 == pieces { to } else { point(t2) };
        let (d0x, d0y) = deriv(t);
        let (d3x, d3y) = deriv(t2);
        out.push(Seg::Cubic(
            Point::new(p0.x + k * d0x, p0.y + k * d0y),
            Point::new(p3.x - k * d3x, p3.y - k * d3y),
            p3,
        ));
        t = t2;
    }
}

pub fn parse(d: &str) -> Result<Vec<Seg>, ParseError> {
    let mut lx = Lexer {
        s: d.as_bytes(),
        i: 0,
    };
    let mut out = Vec::new();
    let mut cur = Point::ORIGIN;
    let mut start = Point::ORIGIN;
    let mut cmd = None;
    loop {
        let c = match lx.command() {
            Some(c) => c,
            None if lx.has_number() && cmd.is_some() => match cmd {
                // Coordenadas extra tras M se tratan como L.
                Some(b'M') => b'L',
                Some(b'm') => b'l',
                Some(c) => c,
                None => unreachable!(),
            },
            None => {
                lx.skip();
                if lx.i >= lx.s.len() {
                    return Ok(out);
                }
                return Err(ParseError(lx.i));
            }
        };
        cmd = Some(c);
        let rel = c.is_ascii_lowercase();
        let base = if rel { cur } else { Point::ORIGIN };
        let pt = |lx: &mut Lexer<'_>| -> Result<Point, ParseError> {
            let x = lx.number()?;
            let y = lx.number()?;
            Ok(Point::new(base.x + x, base.y + y))
        };
        match c.to_ascii_uppercase() {
            b'M' => {
                cur = pt(&mut lx)?;
                start = cur;
                out.push(Seg::Move(cur));
            }
            b'L' => {
                cur = pt(&mut lx)?;
                out.push(Seg::Line(cur));
            }
            b'H' => {
                let x = lx.number()?;
                cur = Point::new(if rel { cur.x + x } else { x }, cur.y);
                out.push(Seg::Line(cur));
            }
            b'V' => {
                let y = lx.number()?;
                cur = Point::new(cur.x, if rel { cur.y + y } else { y });
                out.push(Seg::Line(cur));
            }
            b'C' => {
                let c1 = pt(&mut lx)?;
                let c2 = pt(&mut lx)?;
                cur = pt(&mut lx)?;
                out.push(Seg::Cubic(c1, c2, cur));
            }
            b'A' => {
                let rx = lx.number()?;
                let ry = lx.number()?;
                let rot = lx.number()?;
                let large = lx.flag()?;
                let sweep = lx.flag()?;
                let to = pt(&mut lx)?;
                arc_to_cubics(cur, rx, ry, rot, large, sweep, to, &mut out);
                cur = to;
            }
            b'Z' => {
                out.push(Seg::Close);
                cur = start;
                cmd = None;
            }
            _ => return Err(ParseError(lx.i)),
        }
    }
}

/// Construye la ruta escalada por `k`. Se escalan las coordenadas y no el
/// marco, para que el grosor de los trazos sea igual en todos los renderers.
pub fn build(segments: &[Seg], k: f32) -> Path {
    let s = |p: Point| Point::new(p.x * k, p.y * k);
    Path::new(|b: &mut Builder| {
        for seg in segments {
            match *seg {
                Seg::Move(p) => b.move_to(s(p)),
                Seg::Line(p) => b.line_to(s(p)),
                Seg::Cubic(c1, c2, p) => b.bezier_curve_to(s(c1), s(c2), s(p)),
                Seg::Close => b.close(),
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn end(segs: &[Seg]) -> Point {
        segs.iter()
            .rev()
            .find_map(|s| match s {
                Seg::Move(p) | Seg::Line(p) | Seg::Cubic(_, _, p) => Some(*p),
                Seg::Close => None,
            })
            .unwrap()
    }

    #[test]
    fn parses_brand_moustache_with_arc() {
        let d = "M66.5 94.5C73.7 90 82.6 91.5 89.3 95.5C95.9 99.5 103.2 98 108.2 89.5C110.4 100 100.9 107.5 89.3 106.5C79.3 105.6 71.5 104.5 66.5 101.5A4.3 4.3 0 0 0 66.5 94.5Z";
        let segs = parse(d).unwrap();
        assert!(matches!(segs[0], Seg::Move(p) if p == Point::new(66.5, 94.5)));
        assert_eq!(*segs.last().unwrap(), Seg::Close);
        let e = end(&segs);
        assert!((e.x - 66.5).abs() < 1e-4 && (e.y - 94.5).abs() < 1e-4);
    }

    #[test]
    fn arc_follows_the_spindle_circle() {
        // El arco del bigote recorre el eje del disco: círculo de radio 4,3
        // centrado en (64, 98). Todos sus puntos deben quedar a esa distancia.
        let mut out = Vec::new();
        arc_to_cubics(
            Point::new(66.5, 101.5),
            4.3,
            4.3,
            0.0,
            false,
            false,
            Point::new(66.5, 94.5),
            &mut out,
        );
        assert!(!out.is_empty());
        for s in &out {
            if let Seg::Cubic(_, _, p) = s {
                let r = ((p.x - 64.0).powi(2) + (p.y - 98.0).powi(2)).sqrt();
                assert!((r - 4.3).abs() < 0.05, "r = {r}");
                assert!(p.x >= 66.4, "el arco pasa por la derecha del eje");
            }
        }
    }

    #[test]
    fn supports_relative_and_implicit_commands() {
        let segs = parse("m10 10 l5 0 h5 v5 z M0 0 1 1 2 2").unwrap();
        assert_eq!(segs[0], Seg::Move(Point::new(10.0, 10.0)));
        assert_eq!(segs[1], Seg::Line(Point::new(15.0, 10.0)));
        assert_eq!(segs[2], Seg::Line(Point::new(20.0, 10.0)));
        assert_eq!(segs[3], Seg::Line(Point::new(20.0, 15.0)));
        assert_eq!(segs[4], Seg::Close);
        assert_eq!(segs[6], Seg::Line(Point::new(1.0, 1.0)));
        assert_eq!(segs[7], Seg::Line(Point::new(2.0, 2.0)));
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse("M10 Q").is_err());
        assert!(parse("X1 2").is_err());
    }
}
