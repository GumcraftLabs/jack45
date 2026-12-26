//! Loader keyframes shared by both UI proofs of concept.
//! Transcribed from the brand reference `loader.html` (3.6 s cycle).

#[derive(Clone, Copy)]
pub struct Bezier(pub f32, pub f32, pub f32, pub f32);

pub const EASE_IN_OUT: Bezier = Bezier(0.42, 0.0, 0.58, 1.0);

impl Bezier {
    fn sample(a: f32, b: f32, t: f32) -> f32 {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    }

    pub fn ease(self, x: f32) -> f32 {
        let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
        for _ in 0..24 {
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

pub const PERIOD_S: f32 = 3.6;

/// (fraction, value, timing to next keyframe)
const MOUSTACHE: &[(f32, f32, Bezier)] = &[
    (0.00, 0.0, Bezier(0.5, 0.0, 0.8, 0.4)),
    (0.37, 360.0, Bezier(0.1, 0.7, 0.3, 1.0)),
    (0.41, 371.0, EASE_IN_OUT),
    (0.47, 357.0, EASE_IN_OUT),
    (0.53, 360.0, EASE_IN_OUT),
    (1.00, 360.0, EASE_IN_OUT),
];

/// (fraction, (translate_y, degrees), timing)
const HAT: &[(f32, (f32, f32), Bezier)] = &[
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
        let (a, b) = (w[0], w[1]);
        if p >= a.0 && p <= b.0 {
            let local = (p - a.0) / (b.0 - a.0);
            return (a.1, b.1, a.2.ease(local));
        }
    }
    let last = frames[frames.len() - 1].1;
    (last, last, 0.0)
}

pub struct Pose {
    pub moustache_deg: f32,
    pub hat_ty: f32,
    pub hat_deg: f32,
    /// True while something moves (the last 1.5 s are a still pause).
    pub moving: bool,
}

pub fn pose(elapsed_s: f32) -> Pose {
    let p = (elapsed_s % PERIOD_S) / PERIOD_S;
    let (m0, m1, mt) = segment(MOUSTACHE, p);
    let ((ty0, d0), (ty1, d1), ht) = segment(HAT, p);
    Pose {
        moustache_deg: m0 + (m1 - m0) * mt,
        hat_ty: ty0 + (ty1 - ty0) * ht,
        hat_deg: d0 + (d1 - d0) * ht,
        moving: p < 0.58,
    }
}
