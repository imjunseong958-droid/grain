//! Minimal exact affine clock map and past-end frame clamping for GRAIN timeline preview.

use crate::math::time::{Rate, Time, FLICKS_PER_SECOND, MAX_TIME};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Affine {
    pub origin: Time,
    pub offset: Time,
    pub num: i64,
    pub den: i64,
}

impl Affine {
    pub fn new(origin: Time, offset: Time, num: i64, den: i64) -> Option<Self> {
        if den <= 0 || num == 0 {
            return None;
        }
        Some(Self {
            origin,
            offset,
            num,
            den,
        })
    }

    pub fn at(&self, t: Time) -> Time {
        let delta = i128::from(t.flicks()) - i128::from(self.origin.flicks());
        let mapped = i128::from(self.offset.flicks())
            + (delta * i128::from(self.num)) / i128::from(self.den);
        let clamped = mapped.clamp(
            -i128::from(MAX_TIME.flicks()),
            i128::from(MAX_TIME.flicks()),
        );
        Time::from_flicks(clamped as i64)
    }

    pub fn frame(&self, at: Time, rate: Rate) -> i64 {
        let mapped = self.at(at);
        let num = i128::from(mapped.flicks()) * i128::from(rate.num());
        let den = i128::from(FLICKS_PER_SECOND) * i128::from(rate.den());
        num.div_euclid(den) as i64
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PastEnd {
    #[default]
    Held,
    Loop,
    PingPong,
}

impl PastEnd {
    pub fn frame(self, frame: i64, frames: i64) -> i64 {
        if frames <= 0 {
            return 0;
        }
        match self {
            Self::Held => frame.clamp(0, frames - 1),
            Self::Loop => frame.rem_euclid(frames),
            Self::PingPong => {
                if frames == 1 {
                    return 0;
                }
                let period = (frames - 1) * 2;
                let r = frame.rem_euclid(period);
                if r < frames {
                    r
                } else {
                    period - r
                }
            }
        }
    }
}
