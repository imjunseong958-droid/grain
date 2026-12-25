//! Parameter values and keyframed animation.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const WHITE: Self = Self::rgb(255, 255, 255);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Parse `#rrggbb` or `#rrggbbaa`.
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.strip_prefix('#')?;
        if !matches!(hex.len(), 6 | 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let channel = |index: usize| u8::from_str_radix(&hex[index..index + 2], 16).ok();
        Some(Self {
            r: channel(0)?,
            g: channel(2)?,
            b: channel(4)?,
            a: if hex.len() == 8 { channel(6)? } else { 255 },
        })
    }

    fn lerp(self, other: Self, t: f64) -> Self {
        let mix = |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * t).round() as u8;
        Self {
            r: mix(self.r, other.r),
            g: mix(self.g, other.g),
            b: mix(self.b, other.b),
            a: mix(self.a, other.a),
        }
    }
}

impl fmt::Display for Rgba {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)?;
        if self.a != 255 {
            write!(f, "{:02x}", self.a)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Number(f64),
    Bool(bool),
    Text(String),
    Color(Rgba),
    Enum(String),
}

impl Value {
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            _ => None,
        }
    }

    /// It `t` of the way to `other`, `t` already eased: numbers and colors move, and so do two
    /// keys of cage handles, each handle on its own ([`crate::math::handles::blend_keys`]). Anything
    /// else holds at this one.
    pub fn interpolate(&self, other: &Self, t: f64) -> Self {
        match (self, other) {
            (Self::Number(a), Self::Number(b)) => Self::Number(a + (b - a) * t),
            (Self::Color(a), Self::Color(b)) => Self::Color(a.lerp(*b, t)),
            (Self::Text(a), Self::Text(b)) => match crate::math::handles::blend_keys(a, b, t) {
                Some(blended) => Self::Text(blended),
                None => self.clone(),
            },
            _ => self.clone(),
        }
    }
}

/// A cubic curve from (0, 0) to (1, 1) through two control points, as a graph editor draws one:
/// across is time, up is the value's way from this keyframe to the next. Time only goes forward, so
/// the control points stay within 0 to 1 across. Up they may overshoot, for a bounce.
///
/// The numbers are ten-thousandths, which is all a document writes, so that a curve compares and
/// hashes exactly and prints as it reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Bezier {
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
}

/// How far a curve may overshoot, up or down.
const BEZIER_REACH: f64 = 5.0;

impl Bezier {
    /// The curve through (`x1`, `y1`) and (`x2`, `y2`), if those can be one.
    pub fn new(x1: f64, y1: f64, x2: f64, y2: f64) -> Option<Self> {
        let across = 0.0..=1.0;
        let up = -BEZIER_REACH..=BEZIER_REACH;
        (across.contains(&x1) && across.contains(&x2) && up.contains(&y1) && up.contains(&y2)).then(
            || {
                let units = |value: f64| (value * 10_000.0).round() as i32;
                Self {
                    x1: units(x1),
                    y1: units(y1),
                    x2: units(x2),
                    y2: units(y2),
                }
            },
        )
    }

    /// Whether its control points go past 0 or 1 up, which is what lets it overshoot.
    pub fn overshoots(self) -> bool {
        let up = 0..=10_000;
        !up.contains(&self.y1) || !up.contains(&self.y2)
    }

    fn points(self) -> [f64; 4] {
        [self.x1, self.y1, self.x2, self.y2].map(|units| f64::from(units) / 10_000.0)
    }

    /// The cubic through 0, `a`, `b`, 1 at `s`.
    fn cubic(a: f64, b: f64, s: f64) -> f64 {
        let a1 = 3.0 * a;
        let a2 = 3.0 * (b - 2.0 * a);
        let a3 = 1.0 - 3.0 * b + 3.0 * a;
        s * (a1 + s * (a2 + s * a3))
    }

    /// Where along the curve it is `t` across. Bracketed Newton-Raphson converges in 4-5
    /// iterations to ~1e-14 (with bisection fallback where the slope vanishes).
    fn along(self, t: f64) -> f64 {
        if t <= 0.0 {
            return 0.0;
        }
        if t >= 1.0 {
            return 1.0;
        }
        let [x1, _, x2, _] = self.points();
        let a1 = 3.0 * x1;
        let a2 = 3.0 * (x2 - 2.0 * x1);
        let a3 = 1.0 - 3.0 * x2 + 3.0 * x1;
        let (mut low, mut high) = (0.0f64, 1.0f64);
        let mut s = t;
        for _ in 0..48 {
            let f = s * (a1 + s * (a2 + s * a3)) - t;
            if f.abs() <= 1e-13 {
                return s;
            }
            if f < 0.0 {
                low = s;
            } else {
                high = s;
            }
            if high - low <= 1e-13 {
                return 0.5 * (low + high);
            }
            let df = a1 + s * (2.0 * a2 + s * 3.0 * a3);
            if df > 1e-9 {
                let next = s - f / df;
                if next > low && next < high {
                    s = next;
                    continue;
                }
            }
            s = 0.5 * (low + high);
        }
        0.5 * (low + high)
    }

    /// Exact closed-form area `integral_0^t y(x^-1(tau)) dtau = integral_0^{s(t)} y(s) x'(s) ds`.
    /// Because `y(s)` is cubic and `x'(s)` is quadratic in `s`, their product is an exact
    /// degree-5 polynomial integrated term-by-term with zero numerical quadrature error.
    pub(crate) fn integral(self, t: f64) -> f64 {
        if t <= 0.0 {
            return 0.0;
        }
        let s = if t >= 1.0 { 1.0 } else { self.along(t) };
        let [x1, y1, x2, y2] = self.points();
        let a1 = 3.0 * x1;
        let a2 = 3.0 * (x2 - 2.0 * x1);
        let a3 = 1.0 - 3.0 * x2 + 3.0 * x1;
        let c1 = 3.0 * y1;
        let c2 = 3.0 * (y2 - 2.0 * y1);
        let c3 = 1.0 - 3.0 * y2 + 3.0 * y1;
        // y(s) * x'(s) = p1*s + p2*s^2 + p3*s^3 + p4*s^4 + p5*s^5
        let p1 = c1 * a1;
        let p2 = 2.0 * c1 * a2 + c2 * a1;
        let p3 = 3.0 * c1 * a3 + 2.0 * c2 * a2 + c3 * a1;
        let p4 = 3.0 * c2 * a3 + 2.0 * c3 * a2;
        let p5 = 3.0 * c3 * a3;
        s * s * (p1 / 2.0 + s * (p2 / 3.0 + s * (p3 / 4.0 + s * (p4 / 5.0 + s * (p5 / 6.0)))))
    }

    /// How far up the curve is when it is `t` across.
    pub fn at(self, t: f64) -> f64 {
        let [_, y1, _, y2] = self.points();
        Self::cubic(y1, y2, self.along(t))
    }

    /// The curve split where it is `t` across, as two curves that together draw it. Each half
    /// resolves independently: a flat half (where the value neither rises nor falls) returns
    /// `None` without discarding the other half. Horizontal control points are clamped to `[0, 1]`
    /// (guarding both floating-point rounding and steep S-curve sub-arcs), and vertical control
    /// points that exceed [`BEZIER_REACH`] on a near-flat half are projected onto
    /// `[-BEZIER_REACH, BEZIER_REACH]²` in the cubic Bernstein $L^2[0,1]$ metric.
    pub(crate) fn split(self, t: f64) -> (Option<Self>, Option<Self>) {
        let [x1, y1, x2, y2] = self.points();
        let s = self.along(t);
        // De Casteljau on (0,0), (x1,y1), (x2,y2), (1,1).
        let lerp = |a: f64, b: f64| a + (b - a) * s;
        let (ax, ay) = (lerp(0.0, x1), lerp(0.0, y1));
        let (bx, by) = (lerp(x1, x2), lerp(y1, y2));
        let (cx, cy) = (lerp(x2, 1.0), lerp(y2, 1.0));
        let (dx, dy) = (lerp(ax, bx), lerp(ay, by));
        let (ex, ey) = (lerp(bx, cx), lerp(by, cy));
        let (mx, my) = (lerp(dx, ex), lerp(dy, ey));
        const FLAT: f64 = 1e-6;
        // Exact L²[0,1] projection onto [-BEZIER_REACH, BEZIER_REACH]² for Bernstein basis
        // B₁(s) = 3(1-s)²s, B₂(s) = 3(1-s)s², whose Gram matrix is proportional to [[4, 3], [3, 4]].
        let project_y = |y1: f64, y2: f64| {
            let reach = -BEZIER_REACH..=BEZIER_REACH;
            if reach.contains(&y1) && reach.contains(&y2) {
                return (y1, y2);
            }
            let clamp_y = |v: f64| v.clamp(-BEZIER_REACH, BEZIER_REACH);
            let a1 = clamp_y(y1);
            let a2 = clamp_y(y2 + 0.75 * (y1 - a1));
            let b2 = clamp_y(y2);
            let b1 = clamp_y(y1 + 0.75 * (y2 - b2));
            let cost = |u1: f64, u2: f64| {
                let d1 = u1 - y1;
                let d2 = u2 - y2;
                4.0 * d1 * d1 + 6.0 * d1 * d2 + 4.0 * d2 * d2
            };
            if cost(a1, a2) <= cost(b1, b2) {
                (a1, a2)
            } else {
                (b1, b2)
            }
        };
        let half = |x1: f64, y1: f64, x2: f64, y2: f64| {
            let (y1, y2) = project_y(y1, y2);
            Self::new(x1.clamp(0.0, 1.0), y1, x2.clamp(0.0, 1.0), y2)
        };
        let head = (mx >= FLAT && my.abs() >= FLAT)
            .then(|| half(ax / mx, ay / my, dx / mx, dy / my))
            .flatten();
        let tail = (1.0 - mx >= FLAT && (1.0 - my).abs() >= FLAT)
            .then(|| {
                half(
                    (ex - mx) / (1.0 - mx),
                    (ey - my) / (1.0 - my),
                    (cx - mx) / (1.0 - mx),
                    (cy - my) / (1.0 - my),
                )
            })
            .flatten();
        (head, tail)
    }
}

impl std::fmt::Display for Bezier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [x1, y1, x2, y2] = self.points();
        write!(f, "{x1},{y1},{x2},{y2}")
    }
}

/// How a keyframe's value moves toward the next keyframe.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Interp {
    #[default]
    Linear,
    Hold,
    EaseIn,
    EaseOut,
    Ease,
    Bezier(Bezier),
}

impl Interp {
    /// The ones with names.
    pub const ALL: [Self; 5] = [
        Self::Linear,
        Self::Hold,
        Self::EaseIn,
        Self::EaseOut,
        Self::Ease,
    ];

    /// It as a document writes it: its name, or a curve's four numbers.
    pub fn name(self) -> std::borrow::Cow<'static, str> {
        match self {
            Self::Linear => "linear".into(),
            Self::Hold => "hold".into(),
            Self::EaseIn => "ease-in".into(),
            Self::EaseOut => "ease-out".into(),
            Self::Ease => "ease".into(),
            Self::Bezier(curve) => curve.to_string().into(),
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        if let Some(named) = Self::ALL.into_iter().find(|interp| interp.name() == text) {
            return Some(named);
        }
        let numbers: Vec<f64> = text
            .split(',')
            .map(|number| number.parse().ok().filter(|n: &f64| n.is_finite()))
            .collect::<Option<_>>()?;
        match numbers[..] {
            [x1, y1, x2, y2] => Bezier::new(x1, y1, x2, y2).map(Self::Bezier),
            _ => None,
        }
    }

    /// It as a curve, for those that are one. The named easings are cubics in `t`, which a curve
    /// with its control points a third of the way across each draws exactly.
    pub(crate) fn as_curve(self) -> Option<Bezier> {
        let (y1, y2) = match self {
            Self::Linear | Self::Hold => return None,
            Self::Bezier(curve) => return Some(curve),
            Self::EaseIn => (0.0, 1.0 / 3.0),
            Self::EaseOut => (2.0 / 3.0, 1.0),
            Self::Ease => (0.0, 1.0),
        };
        Bezier::new(1.0 / 3.0, y1, 2.0 / 3.0, y2)
    }

    /// How far from this keyframe to the next it is, `t` of the way across.
    pub fn curve(self, t: f64) -> f64 {
        match self {
            Self::Linear => t,
            Self::Hold => 0.0,
            Self::EaseIn => t * t,
            Self::EaseOut => 1.0 - (1.0 - t) * (1.0 - t),
            Self::Ease => t * t * (3.0 - 2.0 * t),
            Self::Bezier(curve) => curve.at(t),
        }
    }

    /// Exact closed-form integral `integral_0^t curve(u) du` for `t in [0, 1]`.
    pub(crate) fn integral(self, t: f64) -> f64 {
        match self {
            Self::Hold => 0.0,
            Self::Linear => 0.5 * t * t,
            Self::EaseIn => (t * t * t) / 3.0,
            Self::EaseOut => t * t - (t * t * t) / 3.0,
            Self::Ease => t * t * t * (1.0 - 0.5 * t),
            Self::Bezier(curve) => curve.integral(t),
        }
    }

    /// Split this interpolation at `t` across `(0, 1)` into `(head, tail)`.
    /// Curves and named easings split via De Casteljau on each half independently
    /// (a flat half falls back to [`Self::Linear`]); `Linear` and `Hold` stay as
    /// they are on both sides.
    pub(crate) fn split(self, t: f64) -> (Self, Self) {
        let Some(curve) = self.as_curve() else {
            return (self, self);
        };
        let (head, tail) = curve.split(t);
        (
            head.map_or(Self::Linear, Self::Bezier),
            tail.map_or(Self::Linear, Self::Bezier),
        )
    }
}
