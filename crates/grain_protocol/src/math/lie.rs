//! Exact unit quaternion helpers for YXZ Euler handle slerp matching GAUGE (`gauge-geom::lie`).

use std::f64::consts::FRAC_PI_2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat {
    pub w: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Quat {
    pub const IDENTITY: Self = Self {
        w: 1.0,
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    pub fn normalize(self) -> Self {
        let n = (self.w * self.w + self.x * self.x + self.y * self.y + self.z * self.z).sqrt();
        if n > 1e-12 {
            Self {
                w: self.w / n,
                x: self.x / n,
                y: self.y / n,
                z: self.z / n,
            }
        } else {
            Self::IDENTITY
        }
    }

    pub fn mul(self, rhs: Self) -> Self {
        Self {
            w: self.w * rhs.w - self.x * rhs.x - self.y * rhs.y - self.z * rhs.z,
            x: self.w * rhs.x + self.x * rhs.w + self.y * rhs.z - self.z * rhs.y,
            y: self.w * rhs.y - self.x * rhs.z + self.y * rhs.w + self.z * rhs.x,
            z: self.w * rhs.z + self.x * rhs.y - self.y * rhs.x + self.z * rhs.w,
        }
    }

    pub fn to_basis(self) -> [[f64; 3]; 3] {
        let q = self.normalize();
        let (w, x, y, z) = (q.w, q.x, q.y, q.z);
        let right = [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y + w * z),
            2.0 * (x * z - w * y),
        ];
        let down = [
            2.0 * (x * y - w * z),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z + w * x),
        ];
        let forward = [
            2.0 * (x * z + w * y),
            2.0 * (y * z - w * x),
            1.0 - 2.0 * (x * x + y * y),
        ];
        [right, down, forward]
    }

    pub fn from_euler_yxz_deg(tilt: f64, pan: f64, roll: f64) -> Self {
        let (hx, hy, hz) = (
            tilt.to_radians() * 0.5,
            pan.to_radians() * 0.5,
            roll.to_radians() * 0.5,
        );
        let qy = Self {
            w: hy.cos(),
            x: 0.0,
            y: hy.sin(),
            z: 0.0,
        };
        let qx = Self {
            w: hx.cos(),
            x: hx.sin(),
            y: 0.0,
            z: 0.0,
        };
        let qz = Self {
            w: hz.cos(),
            x: 0.0,
            y: 0.0,
            z: hz.sin(),
        };
        qy.mul(qx).mul(qz).normalize()
    }

    pub fn to_euler_yxz_deg(self) -> (f64, f64, f64) {
        let [right, down, forward] = self.to_basis();
        let cos_tilt = right[1].hypot(down[1]);
        let tilt = if cos_tilt <= 1e-14 {
            FRAC_PI_2.copysign(-forward[1])
        } else {
            (-forward[1]).atan2(cos_tilt)
        };
        if cos_tilt <= 1e-7 {
            let pan = (-right[2]).atan2(right[0]);
            return (tilt.to_degrees(), pan.to_degrees(), 0.0);
        }
        let pan = forward[0].atan2(forward[2]);
        let (sin_pan, cos_pan) = pan.sin_cos();
        let (sin_tilt, cos_of_tilt) = tilt.sin_cos();
        let roll = (cos_of_tilt * right[1] + sin_tilt * (sin_pan * right[0] + cos_pan * right[2]))
            .atan2(cos_pan * right[0] - sin_pan * right[2])
            + 0.0;
        (tilt.to_degrees(), pan.to_degrees(), roll.to_degrees())
    }

    pub fn slerp(self, other: Self, t: f64) -> Self {
        let mut dot = self.w * other.w + self.x * other.x + self.y * other.y + self.z * other.z;
        let b = if dot < 0.0 {
            dot = -dot;
            Self {
                w: -other.w,
                x: -other.x,
                y: -other.y,
                z: -other.z,
            }
        } else {
            other
        };
        if dot > 0.9995 {
            return Self {
                w: self.w + t * (b.w - self.w),
                x: self.x + t * (b.x - self.x),
                y: self.y + t * (b.y - self.y),
                z: self.z + t * (b.z - self.z),
            }
            .normalize();
        }
        let theta = dot.clamp(-1.0, 1.0).acos();
        let sin_t = theta.sin();
        let w0 = ((1.0 - t) * theta).sin() / sin_t;
        let w1 = (t * theta).sin() / sin_t;
        Self {
            w: w0 * self.w + w1 * b.w,
            x: w0 * self.x + w1 * b.x,
            y: w0 * self.y + w1 * b.y,
            z: w0 * self.z + w1 * b.z,
        }
        .normalize()
    }
}
