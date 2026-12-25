//! Pure math & keyframe easing helpers mirrored from GAUGE so GRAIN previews keyframe
//! curves identically without linking the physics/compositor engine.

pub mod clock;
pub mod handles;
pub mod lie;
pub mod speed;
pub mod time;
pub mod time_map;
pub mod value;

pub use clock::{Affine, PastEnd};
pub use speed::{RampKey, Speed};
pub use time::{Rate, Ratio, Time};
pub use time_map::TimeMap;
pub use value::{Interp, Rgba, Value};
