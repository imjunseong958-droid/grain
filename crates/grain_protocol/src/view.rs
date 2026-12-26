//! Read-only project snapshot view delivered from `gauged` (`WIRE_VERSION = 3`).
//!
//! Projects the active sequence's 4D World + Layer-E `OutputGraph` alongside minimal media and
//! sequence playback metadata. Edits go back exclusively as typed operations ([`EditOp`](crate::EditOp)).

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// A project view carried by editor snapshots (`WIRE_VERSION = 3`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TimelineView {
    pub name: String,
    pub sources: Vec<ViewSource>,
    pub sequences: Vec<ViewSequence>,
    /// The first sequence's id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sequence: Option<String>,
    pub fps: f64,
    /// The rate as documents write it: `24`, `29.97`, or `num/den`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drop_frame: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample_rate: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// The timecode of its first frame, in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<f64>,
    /// Where its last clip or world output ends.
    pub duration: f64,
    /// Optional 4D World + Layer-E OutputGraph summary for the active sequence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world: Option<ViewWorld>,
    /// Each media's readable name, by id: filled by the editor, never read from or written to JSON.
    #[serde(skip)]
    pub media_names: HashMap<String, String>,
}

/// Summary of the active sequence's 4D World and Layer-E OutputGraph.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ViewWorld {
    pub frame: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
    pub domains: usize,
    pub sensors: Vec<String>,
    pub lights: usize,
    pub media_sources: usize,
    pub annotations: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<ViewOutputGraph>,
}

/// Layer-E post-observer view and finishing DAG projected onto the editor.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ViewOutputGraph {
    pub cuts: Vec<ViewObserverCut>,
    pub optical_ops: Vec<ViewOutputKernelOp>,
    pub audio_ops: Vec<ViewOutputKernelOp>,
    pub overlays: Vec<ViewOutputOverlay>,
    pub annotations: usize,
}

/// One Layer-E observer cut in seconds for UI display and inspection.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ViewObserverCut {
    pub id: String,
    pub observer_id: String,
    pub layer: i32,
    pub out_start: f64,
    pub duration: f64,
    pub world_start: f64,
    pub time_scale: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_observer_id: Option<String>,
    pub audio_offset: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transition: Option<String>,
    pub transition_duration: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blend: Option<String>,
    pub opacity: f64,
}

/// One Layer-E optical or audio finishing kernel op for UI display and toggling.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ViewOutputKernelOp {
    pub id: String,
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub op: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asset_path: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, f64>,
    pub mix: f64,
    pub opacity: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blend: Option<String>,
    pub enabled: bool,
}

/// One Layer-E screen-space overlay in seconds for UI display and inspection.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ViewOutputOverlay {
    pub id: String,
    pub kind: String,
    pub stage: String,
    pub z_order: i32,
    pub start: f64,
    pub duration: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asset_path: Option<String>,
    pub rect_norm: [f64; 4],
    pub opacity: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blend: Option<String>,
    pub enabled: bool,
}

impl TimelineView {
    /// Frames a second: `fps`, or 30 where it is not a positive number.
    pub fn rate(&self) -> f64 {
        if self.fps.is_finite() && self.fps > 0.0 {
            self.fps
        } else {
            30.0
        }
    }

    /// Layer-E observer cut `id` of the active sequence (accepts either `<id>` or `cut:<id>`).
    pub fn output_cut(&self, id: &str) -> Option<&ViewObserverCut> {
        let id = id.strip_prefix("cut:").unwrap_or(id);
        self.world
            .as_ref()?
            .output
            .as_ref()?
            .cuts
            .iter()
            .find(|cut| cut.id == id)
    }

    /// Media `id`.
    pub fn source(&self, id: &str) -> Option<&ViewSource> {
        self.sources.iter().find(|source| source.id == id)
    }

    /// Whether the active sequence carries a trackless 4D World or Layer-E OutputGraph program.
    pub fn has_world_program(&self) -> bool {
        self.world.as_ref().is_some_and(|w| {
            w.domains > 0
                || w.media_sources > 0
                || w.output.as_ref().is_some_and(|o| {
                    !o.cuts.is_empty()
                        || !o.optical_ops.is_empty()
                        || !o.audio_ops.is_empty()
                        || !o.overlays.is_empty()
                })
        })
    }

    /// Whether the first sequence has any playable program content (4D World / OutputGraph).
    pub fn has_clips(&self) -> bool {
        self.has_world_program()
    }

    /// The whole frame nearest `seconds`, at [`TimelineView::rate`].
    pub fn frame_at(&self, seconds: f64) -> i64 {
        (seconds * self.rate()).round() as i64
    }
}

/// A media of the project.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ViewSource {
    pub id: String,
    /// Its file, as the document names it.
    pub path: String,
    pub duration: f64,
    /// Its picture rate, or the timecode rate of sound-only media.
    pub rate: String,
    pub fps: f64,
    pub has_audio: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channels: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample_rate: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recipe: Option<String>,
    #[serde(skip_serializing_if = "is_zero")]
    pub steps: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shows: Vec<String>,
}

impl ViewSource {
    pub fn is_made(&self) -> bool {
        self.steps > 0 || self.recipe.is_some()
    }

    pub fn steps_in_document(&self) -> bool {
        self.recipe.as_deref().is_none_or(str::is_empty) && self.steps > 0
    }

    pub fn uncarried(&self) -> bool {
        self.recipe
            .as_deref()
            .is_some_and(|recipe| !recipe.is_empty())
            && self.steps == 0
    }

    pub fn is_picture(&self) -> bool {
        self.width.is_some()
    }
}

/// One knot of a non-linear [`ViewWarp`] mapping observer time to world time (seconds).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ViewWarpKnot {
    pub obs: f64,
    pub world: f64,
    pub interp: String,
}

/// Non-linear observer-to-world time warp on a [`ViewSequence`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ViewWarp {
    pub knots: Vec<ViewWarpKnot>,
    pub before_rate: f64,
    pub after_rate: f64,
}

/// A sequence of the project.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ViewSequence {
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub rate: String,
    pub fps: f64,
    pub drop_frame: bool,
    pub duration: f64,
    pub color: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metres: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warp: Option<ViewWarp>,
}

fn is_zero(count: &usize) -> bool {
    *count == 0
}
