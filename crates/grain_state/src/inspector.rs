//! Pure, GPUI-free state, typed `EditOp` builders, and 4-class Geometry Spreadsheet table
//! projections for the unified editor Inspector (Timing + Geometry Spreadsheet).

use crate::model::{
    EditOp, EditParam, EditWarp, EditWarpKnot, GeoSpreadsheet, SequenceInfo, Timeline,
};
use serde_json::json;
use std::collections::BTreeMap;

/// Top-level page inside the unified Inspector modal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InspectorTab {
    #[default]
    Timing,
    Geometry,
}

/// Which of the 4 Houdini-style `GeoTable` attribute classes the Geometry Spreadsheet displays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GeoAttrClass {
    Detail,
    Primitive,
    #[default]
    Point,
    Vertex,
}

impl GeoAttrClass {
    pub const ALL: [Self; 4] = [Self::Detail, Self::Primitive, Self::Point, Self::Vertex];

    pub fn label(self) -> &'static str {
        match self {
            Self::Detail => "Detail",
            Self::Primitive => "Primitive",
            Self::Point => "Point",
            Self::Vertex => "Vertex",
        }
    }
}

/// Quick-add audio insert FX presets surfaced in the track strip.
pub const QUICK_TRACK_FX: &[(&str, &str)] = &[
    ("audio.eq@1", "EQ"),
    ("audio.comp@1", "Comp"),
    ("audio.reverb@1", "Reverb"),
    ("audio.kernel@1", "Kernel"),
];

/// Current active [`SequenceInfo`] of `timeline`, matching `timeline.sequence` or falling back to
/// the first sequence.
pub fn active_sequence(timeline: &Timeline) -> Option<&SequenceInfo> {
    if let Some(id) = timeline.sequence.as_deref()
        && let Some(found) = timeline.sequences.iter().find(|s| s.id == id)
    {
        return Some(found);
    }
    timeline.sequences.first()
}

/// Human-readable summary of a sequence's [`ViewWarp`] (e.g. `"0.50× · 2 knots"` or `"1.00× (linear)"`).
pub fn warp_summary(seq: &SequenceInfo) -> String {
    let Some(warp) = seq.warp.as_ref() else {
        return "Linear (1.00×)".to_owned();
    };
    let n = warp.knots.len();
    if n >= 2 {
        let first = &warp.knots[0];
        let last = &warp.knots[n - 1];
        let d_obs = (last.obs - first.obs).abs();
        let d_world = (last.world - first.world).abs();
        if d_obs > 1e-6 {
            return format!("{:.2}× · {n} knots", d_world / d_obs);
        }
    }
    format!("Custom · {n} knots (after {:.2}×)", warp.after_rate)
}

/// Build an [`EditOp::SetTrack`] toggling `solo` on `track_id`.
pub fn op_set_track_solo(track_id: &str, solo: bool, sequence: Option<&str>) -> EditOp {
    EditOp::SetTrack {
        track: track_id.to_owned(),
        sequence: sequence.map(str::to_owned),
        name: None,
        enabled: None,
        locked: None,
        muted: None,
        solo: Some(solo),
        params: BTreeMap::new(),
        role: None,
        sync_locked: None,
    }
}

/// Build an [`EditOp::SetTrack`] toggling `muted` on `track_id`.
pub fn op_set_track_muted(track_id: &str, muted: bool, sequence: Option<&str>) -> EditOp {
    EditOp::SetTrack {
        track: track_id.to_owned(),
        sequence: sequence.map(str::to_owned),
        name: None,
        enabled: None,
        locked: None,
        muted: Some(muted),
        solo: None,
        params: BTreeMap::new(),
        role: None,
        sync_locked: None,
    }
}

/// Build an [`EditOp::TrackFxAdd`] appending `fx` onto `track_id`.
pub fn op_add_track_fx(track_id: &str, fx: &str, sequence: Option<&str>) -> EditOp {
    let mut params = BTreeMap::new();
    if fx.starts_with("audio.kernel") {
        params.insert(
            "code".to_owned(),
            EditParam::from_json(json!("vec2(left, right)")),
        );
    }
    EditOp::TrackFxAdd {
        track: track_id.to_owned(),
        fx: fx.to_owned(),
        params,
        index: None,
        sequence: sequence.map(str::to_owned),
    }
}

/// Build an [`EditOp::TrackFxSet`] toggling `enabled` on a track insert effect.
pub fn op_toggle_track_fx(
    track_id: &str,
    index: usize,
    enabled: bool,
    sequence: Option<&str>,
) -> EditOp {
    EditOp::TrackFxSet {
        track: track_id.to_owned(),
        index,
        enabled: Some(enabled),
        params: BTreeMap::new(),
        sequence: sequence.map(str::to_owned),
    }
}

/// Build an [`EditOp::TrackFxRemove`] deleting a track insert effect.
pub fn op_remove_track_fx(track_id: &str, index: usize, sequence: Option<&str>) -> EditOp {
    EditOp::TrackFxRemove {
        track: track_id.to_owned(),
        index,
        sequence: sequence.map(str::to_owned),
    }
}

/// Build an [`EditOp::SetSequence`] setting a uniform observer-to-world time warp rate over
/// `[0, duration_sec]` or clearing the warp (`None`).
pub fn op_set_sequence_warp(
    rate: Option<f64>,
    duration_sec: f64,
    sequence: Option<&str>,
) -> EditOp {
    let warp = match rate {
        Some(r) => {
            let rate = r.clamp(0.1, 4.0);
            let span = duration_sec.max(1.0);
            EditWarp::Knots {
                knots: vec![
                    EditWarpKnot {
                        obs: 0.0,
                        world: 0.0,
                        interp: Some("linear".to_owned()),
                    },
                    EditWarpKnot {
                        obs: span,
                        world: span * rate,
                        interp: Some("linear".to_owned()),
                    },
                ],
                before_rate: rate,
                after_rate: rate,
            }
        }
        None => EditWarp::Clear { clear: true },
    };
    EditOp::SetSequence {
        width: None,
        height: None,
        name: None,
        rate: None,
        sample_rate: None,
        color: None,
        start: None,
        metres: None,
        warp: Some(warp),
        sequence: sequence.map(str::to_owned),
    }
}

/// Formatted single row in the Geometry Spreadsheet inspector view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpreadsheetRow {
    pub name: String,
    pub kind: String,
    pub count: usize,
    pub preview: String,
}

/// Format the manifold topological health badge for a [`GeoSpreadsheet`].
pub fn manifold_badge(sheet: &GeoSpreadsheet) -> String {
    let m = &sheet.manifold;
    if m.watertight {
        format!("Watertight · χ={}", m.euler_characteristic)
    } else if m.non_manifold_edges > 0 {
        format!(
            "Non-manifold ({} edges) · χ={}",
            m.non_manifold_edges, m.euler_characteristic
        )
    } else {
        format!(
            "Open ({} boundary edges) · χ={}",
            m.boundary_edges, m.euler_characteristic
        )
    }
}

/// Format world AABB bounds of a [`GeoSpreadsheet`] concisely.
pub fn bounds_label(sheet: &GeoSpreadsheet) -> String {
    match sheet.bounds {
        Some((min, max)) => format!(
            "[{:.2}, {:.2}, {:.2}] → [{:.2}, {:.2}, {:.2}]",
            min[0], min[1], min[2], max[0], max[1], max[2]
        ),
        None => "Empty".to_owned(),
    }
}

/// Project `sheet` into display rows for the chosen [`GeoAttrClass`].
pub fn spreadsheet_rows(sheet: &GeoSpreadsheet, class: GeoAttrClass) -> Vec<SpreadsheetRow> {
    match class {
        GeoAttrClass::Detail => sheet
            .detail
            .iter()
            .map(|(name, val)| SpreadsheetRow {
                name: name.clone(),
                kind: "detail".to_owned(),
                count: 1,
                preview: format!("{val:?}"),
            })
            .collect(),
        GeoAttrClass::Primitive => {
            let mut rows: Vec<SpreadsheetRow> = sheet
                .prim_attrs
                .iter()
                .map(|c| SpreadsheetRow {
                    name: c.name.clone(),
                    kind: format!("{:?}", c.attr_type).to_ascii_lowercase(),
                    count: c.len,
                    preview: format_sample(&c.sample),
                })
                .collect();
            for g in &sheet.prim_groups {
                rows.push(SpreadsheetRow {
                    name: format!("group:{}", g.name),
                    kind: "prim_group".to_owned(),
                    count: g.active,
                    preview: format!("{} / {} prims", g.active, g.total),
                });
            }
            rows
        }
        GeoAttrClass::Point => {
            let mut rows: Vec<SpreadsheetRow> = sheet
                .point_attrs
                .iter()
                .map(|c| SpreadsheetRow {
                    name: c.name.clone(),
                    kind: format!("{:?}", c.attr_type).to_ascii_lowercase(),
                    count: c.len,
                    preview: format_sample(&c.sample),
                })
                .collect();
            for g in &sheet.point_groups {
                rows.push(SpreadsheetRow {
                    name: format!("group:{}", g.name),
                    kind: "point_group".to_owned(),
                    count: g.active,
                    preview: format!("{} / {} pts", g.active, g.total),
                });
            }
            rows
        }
        GeoAttrClass::Vertex => sheet
            .vertex_attrs
            .iter()
            .map(|c| SpreadsheetRow {
                name: c.name.clone(),
                kind: format!("{:?}", c.attr_type).to_ascii_lowercase(),
                count: c.len,
                preview: format_sample(&c.sample),
            })
            .collect(),
    }
}

fn format_sample<T: std::fmt::Debug>(sample: &[T]) -> String {
    if sample.is_empty() {
        return "—".to_owned();
    }
    let shown: Vec<String> = sample.iter().take(3).map(|v| format!("{v:?}")).collect();
    if sample.len() > 3 {
        format!("{} … (+{})", shown.join(", "), sample.len() - 3)
    } else {
        shown.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ViewWarp, ViewWarpKnot};

    #[test]
    fn timing_tab_is_default_and_warp_ops_serialize_cleanly() {
        assert_eq!(InspectorTab::default(), InspectorTab::Timing);

        let set_warp = op_set_sequence_warp(Some(0.5), 4.0, Some("s1"));
        let json = serde_json::to_value(&set_warp).expect("serialize SetSequence warp");
        assert_eq!(json["op"], "set-sequence");
        assert!(json.get("tempo").is_none());
        assert_eq!(json["warp"]["afterRate"], 0.5);

        let clear_warp = op_set_sequence_warp(None, 4.0, None);
        let clear_json = serde_json::to_value(&clear_warp).expect("serialize clear warp");
        assert_eq!(clear_json["warp"]["clear"], true);

        let solo = op_set_track_solo("A1", true, Some("s1"));
        let solo_json = serde_json::to_value(&solo).expect("serialize SetTrack solo");
        assert_eq!(solo_json["solo"], true);
        assert!(solo_json.get("bus").is_none());
    }

    #[test]
    fn warp_summary_reports_linear_and_scaled_rates() {
        let mut seq = SequenceInfo::default();
        assert_eq!(warp_summary(&seq), "Linear (1.00×)");

        seq.warp = Some(ViewWarp {
            knots: vec![
                ViewWarpKnot {
                    obs: 0.0,
                    world: 0.0,
                    interp: "linear".to_owned(),
                },
                ViewWarpKnot {
                    obs: 4.0,
                    world: 2.0,
                    interp: "linear".to_owned(),
                },
            ],
            before_rate: 0.5,
            after_rate: 0.5,
        });
        assert_eq!(warp_summary(&seq), "0.50× · 2 knots");
    }
}
