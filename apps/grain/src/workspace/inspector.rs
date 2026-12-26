//! Unified project Inspector modal over the window:
//! - **Timing**: Observer-to-world TimeWarp controls and per-track Solo/Mute + insert FX chain
//!   (add/enable/remove) dispatching typed `EditOp`s directly to `gauged`.
//! - **Geometry Spreadsheet**: 4-class Houdini-style `GeoTable` attribute inspector
//!   (`Detail` / `Primitive` / `Point` / `Vertex`) with groups, world AABB bounds, Merkle hash,
//!   and `ManifoldReport` topological health for procedural `gen=mesh@1` clips at the playhead.
//!
//! Obeys `grain_ui::motion` ("One room", neutral surface, Reduce Motion, `theme::motion`, Kit
//! controls, Esc and click-outside dismiss via `Workspace::open_modal`).

use gpui::{
    div, prelude::*, px, AnimationExt, AnyElement, App, ClickEvent, Context, DismissEvent,
    EventEmitter, FocusHandle, Focusable, KeyBinding, SharedString, Window,
};
use grain_session::session::Session;
use grain_state::inspector::{
    active_sequence, bounds_label, manifold_badge, op_add_output_audio_op, op_add_output_cut,
    op_add_output_optical_op, op_add_output_overlay, op_add_track_fx, op_remove_output_cut,
    op_remove_output_op, op_remove_output_overlay, op_remove_track_fx, op_set_sequence_warp,
    op_set_track_muted, op_set_track_solo, op_toggle_output_op, op_toggle_track_fx,
    spreadsheet_rows, warp_summary, GeoAttrClass, InspectorTab, QUICK_OPTICAL_OPS,
    QUICK_OUTPUT_AUDIO_OPS, QUICK_TRACK_FX,
};
use grain_state::model::{
    EditOp, GeoSpreadsheet, Track, TrackKind, ViewOutputGraph, ViewOutputKernelOp,
};
use grain_ui::icons::Icon;
use grain_ui::motion;
use grain_ui::theme::{self, motion as scene, radius, space, text};
use grain_ui::ui;

/// Maximum dimensions `(width, height)` for the Inspector modal placed by `ui::modal_bounds`.
pub const MOST: (f32, f32) = (780.0, 580.0);

const INSPECTOR: &str = "Inspector";

gpui::actions!(grain, [CloseInspector]);

fn bind_inspector(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", CloseInspector, Some(INSPECTOR))]);
}

/// Unified Timing & Geometry Spreadsheet inspector opened over the window via
/// [`super::Workspace::open_modal`].
pub struct InspectorView {
    session: gpui::Entity<Session>,
    focus_handle: FocusHandle,
    tab: InspectorTab,
    tab_switch: u64,
    attr_class: GeoAttrClass,
    selected_clip: Option<String>,
    _observe: gpui::Subscription,
}

impl EventEmitter<DismissEvent> for InspectorView {}

impl InspectorView {
    pub fn new(session: gpui::Entity<Session>, cx: &mut Context<Self>) -> Self {
        bind_inspector(cx);
        let observe = cx.observe(&session, |_, _, cx| cx.notify());
        session.update(cx, |s, _| s.refresh_geo_spreadsheet(None, 16));
        Self {
            session,
            focus_handle: cx.focus_handle(),
            tab: InspectorTab::Timing,
            tab_switch: 0,
            attr_class: GeoAttrClass::Point,
            selected_clip: None,
            _observe: observe,
        }
    }

    pub fn show_tab(&mut self, tab: InspectorTab, cx: &mut Context<Self>) {
        if self.tab != tab {
            self.tab = tab;
            self.tab_switch += 1;
        }
        if tab == InspectorTab::Geometry {
            self.session
                .update(cx, |s, _| s.refresh_geo_spreadsheet(None, 16));
        }
        cx.notify();
    }

    fn apply(&self, op: EditOp, cx: &mut Context<Self>) {
        self.session.update(cx, |s, _| s.apply_ops(vec![op]));
    }

    fn render_timing(&self, cx: &mut Context<Self>) -> AnyElement {
        let session = self.session.read(cx);
        if !session.state.has_snapshot {
            return div()
                .p(px(space::S16))
                .child(ui::label(
                    "Connect to gauged to inspect observer TimeWarp and audio tracks.",
                    text::BODY,
                    theme::ink3(),
                ))
                .into_any_element();
        }
        let tl = &session.state.snapshot.timeline;
        let seq = active_sequence(tl);
        let seq_id = seq.map(|s| s.id.clone());
        let seq_dur = seq.map_or(4.0, |s| s.duration.max(1.0));
        let warp_text = seq
            .map(warp_summary)
            .unwrap_or_else(|| "Linear (1.00×)".to_owned());
        let has_warp = seq.and_then(|s| s.warp.as_ref()).is_some();

        let audio_tracks: Vec<Track> = tl
            .tracks
            .iter()
            .filter(|t| t.kind == TrackKind::Audio)
            .cloned()
            .collect();

        let timing_card =
            self.render_timing_card(seq_id.clone(), seq_dur, &warp_text, has_warp, cx);

        let mut tracks_col = div().flex().flex_col().gap(px(space::S8));
        if audio_tracks.is_empty() {
            tracks_col = tracks_col.child(ui::label(
                "No audio tracks in this sequence.",
                text::BODY,
                theme::ink3(),
            ));
        } else {
            for track in &audio_tracks {
                tracks_col = tracks_col.child(self.render_track_card(track, seq_id.clone(), cx));
            }
        }

        div()
            .id("inspector-timing-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(space::S12))
            .p(px(space::S16))
            .child(timing_card)
            .child(ui::label(
                "AUDIO TRACKS · SOLO / FX",
                text::META_STRONG,
                theme::ink3(),
            ))
            .child(tracks_col)
            .into_any_element()
    }

    fn render_timing_card(
        &self,
        seq_id: Option<String>,
        seq_dur: f64,
        warp_text: &str,
        has_warp: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut warp_btns = div().flex().items_center().gap(px(space::S4));
        for &(label, rate) in &[("0.5×", 0.5), ("0.75×", 0.75), ("1.5×", 1.5), ("2.0×", 2.0)] {
            let seq = seq_id.clone();
            warp_btns = warp_btns.child(
                ui::button(SharedString::from(format!("warp-{label}")), label)
                    .small()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.apply(
                            op_set_sequence_warp(Some(rate), seq_dur, seq.as_deref()),
                            cx,
                        );
                    })),
            );
        }
        if has_warp {
            let seq = seq_id.clone();
            warp_btns =
                warp_btns.child(ui::button("warp-clear", "Clear").small().ghost().on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.apply(op_set_sequence_warp(None, seq_dur, seq.as_deref()), cx);
                    }),
                ));
        }

        div()
            .rounded(px(radius::CARD))
            .bg(theme::card())
            .border_1()
            .border_color(theme::line())
            .p(px(space::S12))
            .flex()
            .flex_col()
            .gap(px(space::S8))
            .child(ui::label(
                "OBSERVER TIMEWARP",
                text::META_STRONG,
                theme::ink3(),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(space::S8))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(space::S8))
                            .child(ui::label("TimeWarp", text::BODY_NAME, theme::ink()))
                            .child(ui::label(
                                warp_text.to_owned(),
                                text::TIMECODE,
                                if has_warp {
                                    theme::warn()
                                } else {
                                    theme::ink2()
                                },
                            )),
                    )
                    .child(warp_btns),
            )
            .into_any_element()
    }

    fn render_track_card(
        &self,
        track: &Track,
        seq_id: Option<String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tid = track.id.clone();
        let next_solo = !track.solo;
        let next_muted = !track.muted;
        let seq_solo = seq_id.clone();
        let seq_mute = seq_id.clone();
        let tid_solo = tid.clone();
        let tid_mute = tid.clone();

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(space::S8))
            .child(ui::label(track.id.clone(), text::BODY_NAME, theme::ink()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::S4))
                    .child(
                        ui::button(SharedString::from(format!("solo-{tid}")), "Solo")
                            .small()
                            .kind(if track.solo {
                                ui::Kind::Primary
                            } else {
                                ui::Kind::Secondary
                            })
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.apply(
                                    op_set_track_solo(&tid_solo, next_solo, seq_solo.as_deref()),
                                    cx,
                                );
                            })),
                    )
                    .child(
                        ui::button(SharedString::from(format!("mute-{tid}")), "Mute")
                            .small()
                            .kind(if track.muted {
                                ui::Kind::Danger
                            } else {
                                ui::Kind::Secondary
                            })
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.apply(
                                    op_set_track_muted(&tid_mute, next_muted, seq_mute.as_deref()),
                                    cx,
                                );
                            })),
                    ),
            );

        // Track FX chain
        let mut fx_row = div().flex().flex_wrap().items_center().gap(px(space::S4));
        fx_row = fx_row.child(ui::label("FX:", text::META_STRONG, theme::ink3()));
        for (idx, fx) in track.effects.iter().enumerate() {
            let tid_tog = tid.clone();
            let tid_rem = tid.clone();
            let seq_tog = seq_id.clone();
            let seq_rem = seq_id.clone();
            let next_en = !fx.enabled;
            let fx_name = fx.fx.clone();
            fx_row = fx_row.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::S2))
                    .rounded(px(radius::SMALL))
                    .bg(theme::well())
                    .border_1()
                    .border_color(theme::line())
                    .px(px(space::S4))
                    .py(px(space::S2))
                    .child(
                        ui::button(
                            SharedString::from(format!("tfx-tog-{tid}-{idx}")),
                            if fx.enabled {
                                fx_name
                            } else {
                                format!("{fx_name} (off)")
                            },
                        )
                        .small()
                        .ghost()
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| {
                                this.apply(
                                    op_toggle_track_fx(&tid_tog, idx, next_en, seq_tog.as_deref()),
                                    cx,
                                );
                            },
                        )),
                    )
                    .child(
                        ui::icon_button(
                            SharedString::from(format!("tfx-del-{tid}-{idx}")),
                            Icon::Close,
                        )
                        .tooltip("Remove effect")
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| {
                                this.apply(
                                    op_remove_track_fx(&tid_rem, idx, seq_rem.as_deref()),
                                    cx,
                                );
                            },
                        )),
                    ),
            );
        }
        for &(fx_id, label) in QUICK_TRACK_FX {
            let tid_add = tid.clone();
            let seq_add = seq_id.clone();
            fx_row = fx_row.child(
                ui::button(
                    SharedString::from(format!("tfx-add-{tid}-{label}")),
                    format!("+{label}"),
                )
                .small()
                .ghost()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.apply(op_add_track_fx(&tid_add, fx_id, seq_add.as_deref()), cx);
                })),
            );
        }

        div()
            .rounded(px(radius::CARD))
            .bg(theme::card())
            .border_1()
            .border_color(theme::line())
            .p(px(space::S12))
            .flex()
            .flex_col()
            .gap(px(space::S8))
            .child(header)
            .child(fx_row)
            .into_any_element()
    }

    fn render_geometry_spreadsheet(&self, cx: &mut Context<Self>) -> AnyElement {
        let session = self.session.read(cx);
        let sheets: Vec<(String, GeoSpreadsheet)> = session
            .geo_spreadsheets
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let playhead = session.state.position;

        let mut clip_bar = div().flex().flex_wrap().items_center().gap(px(space::S4));
        let active_clip_id = self
            .selected_clip
            .as_ref()
            .filter(|id| sheets.iter().any(|(k, _)| k == *id))
            .cloned()
            .or_else(|| sheets.first().map(|(k, _)| k.clone()));

        for (cid, _) in &sheets {
            let selected = active_clip_id.as_deref() == Some(cid.as_str());
            let cid_click = cid.clone();
            clip_bar = clip_bar.child(
                ui::button(SharedString::from(format!("geo-clip-{cid}")), cid.clone())
                    .small()
                    .kind(if selected {
                        ui::Kind::Primary
                    } else {
                        ui::Kind::Secondary
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.selected_clip = Some(cid_click.clone());
                        cx.notify();
                    })),
            );
        }
        clip_bar = clip_bar.child(
            ui::button("geo-refresh", format!("Refresh @ {playhead:.2}s"))
                .small()
                .ghost()
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.session
                        .update(cx, |s, _| s.refresh_geo_spreadsheet(None, 16));
                })),
        );

        let entity = cx.entity().clone();
        let class_switch = ui::segmented(
            "geo-attr-class",
            &[
                (GeoAttrClass::Detail, "Detail"),
                (GeoAttrClass::Primitive, "Primitive"),
                (GeoAttrClass::Point, "Point"),
                (GeoAttrClass::Vertex, "Vertex"),
            ],
            self.attr_class,
            move |next, _, cx| {
                entity.update(cx, |this, cx| {
                    this.attr_class = next;
                    cx.notify();
                });
            },
        );

        let body = if let Some((_, sheet)) = active_clip_id
            .as_deref()
            .and_then(|id| sheets.iter().find(|(k, _)| k == id))
        {
            let rows = spreadsheet_rows(sheet, self.attr_class);
            let manifold_color = if sheet.manifold.watertight {
                theme::pos()
            } else if sheet.manifold.non_manifold_edges > 0 {
                theme::neg()
            } else {
                theme::warn()
            };
            let hash_short: String = sheet.content_hash.chars().take(12).collect();

            let summary = div()
                .rounded(px(radius::CARD))
                .bg(theme::card())
                .border_1()
                .border_color(theme::line())
                .p(px(space::S12))
                .flex()
                .flex_col()
                .gap(px(space::S6))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(ui::label(
                            format!(
                                "{} pts · {} verts · {} prims ({} poly / {} curve)",
                                sheet.point_count,
                                sheet.vertex_count,
                                sheet.prim_count,
                                sheet.polygon_count,
                                sheet.polyline_count
                            ),
                            text::TIMECODE,
                            theme::ink(),
                        ))
                        .child(ui::chip(manifold_badge(sheet), manifold_color)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(ui::label(
                            format!("Bounds: {}", bounds_label(sheet)),
                            text::MONO_SMALL,
                            theme::ink2(),
                        ))
                        .child(ui::label(
                            format!("Hash: {hash_short}"),
                            text::MONO_SMALL,
                            theme::ink3(),
                        )),
                );

            let mut table = div()
                .rounded(px(radius::CARD))
                .bg(theme::well())
                .border_1()
                .border_color(theme::line())
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(space::S8))
                        .px(px(space::S12))
                        .py(px(space::S6))
                        .border_b_1()
                        .border_color(theme::line())
                        .child(div().w(px(140.0)).child(ui::label(
                            "ATTRIBUTE",
                            text::META_STRONG,
                            theme::ink3(),
                        )))
                        .child(div().w(px(90.0)).child(ui::label(
                            "TYPE",
                            text::META_STRONG,
                            theme::ink3(),
                        )))
                        .child(div().w(px(64.0)).child(ui::label(
                            "COUNT",
                            text::META_STRONG,
                            theme::ink3(),
                        )))
                        .child(div().flex_1().child(ui::label(
                            "SAMPLE",
                            text::META_STRONG,
                            theme::ink3(),
                        ))),
                );

            if rows.is_empty() {
                table = table.child(div().p(px(space::S12)).child(ui::label(
                    format!("No {} attributes on this clip.", self.attr_class.label()),
                    text::META,
                    theme::ink3(),
                )));
            } else {
                for row in rows {
                    table = table.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(space::S8))
                            .px(px(space::S12))
                            .py(px(space::S6))
                            .border_b_1()
                            .border_color(theme::line())
                            .child(div().w(px(140.0)).child(ui::label(
                                row.name,
                                text::TIMECODE_STRONG,
                                theme::ink(),
                            )))
                            .child(div().w(px(90.0)).child(ui::label(
                                row.kind,
                                text::MONO_SMALL,
                                theme::accent_ink(),
                            )))
                            .child(div().w(px(64.0)).child(ui::label(
                                row.count.to_string(),
                                text::MONO_SMALL,
                                theme::ink2(),
                            )))
                            .child(div().flex_1().overflow_hidden().child(ui::label(
                                row.preview,
                                text::MONO_SMALL,
                                theme::ink2(),
                            ))),
                    );
                }
            }

            div()
                .flex()
                .flex_col()
                .gap(px(space::S12))
                .child(summary)
                .child(class_switch)
                .child(table)
                .into_any_element()
        } else {
            div()
                .rounded(px(radius::CARD))
                .bg(theme::card())
                .border_1()
                .border_color(theme::line())
                .p(px(space::S16))
                .child(ui::label(
                    "No procedural `gen=mesh@1` clips active in this sequence.",
                    text::BODY,
                    theme::ink3(),
                ))
                .into_any_element()
        };

        div()
            .id("inspector-geo-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(space::S12))
            .p(px(space::S16))
            .child(clip_bar)
            .child(body)
            .into_any_element()
    }

    fn render_output_graph(&self, cx: &mut Context<Self>) -> AnyElement {
        let session = self.session.read(cx);
        if !session.state.has_snapshot {
            return div()
                .p(px(space::S16))
                .child(ui::label(
                    "Connect to gauged to inspect Layer-P World and Layer-E OutputGraph.",
                    text::BODY,
                    theme::ink3(),
                ))
                .into_any_element();
        }
        let tl = &session.state.snapshot.timeline;
        let seq = active_sequence(tl);
        let seq_id = seq.map(|s| s.id.clone());
        let seq_dur = tl.duration.max(seq.map_or(2.0, |s| s.duration)).max(1.0);
        let playhead = session.state.position.max(0.0);
        let world = tl.world.clone();
        let output = world
            .as_ref()
            .and_then(|w| w.output.clone())
            .unwrap_or_default();
        let default_observer = world
            .as_ref()
            .and_then(|w| w.sensors.first().cloned())
            .unwrap_or_else(|| "cam0".to_owned());

        // 1. Layer-P World summary card (read-only physical manifold status).
        let world_summary = match world.as_ref() {
            Some(w) => format!(
                "{} · {} domains · {} sensors · {} lights · {} media · {} annotations",
                if w.frame.is_empty() {
                    "metric_y_up"
                } else {
                    w.frame.as_str()
                },
                w.domains,
                w.sensors.len(),
                w.lights,
                w.media_sources,
                w.annotations
            ),
            None => "No Layer-P World declared yet (Layer-E ops still attach cleanly).".to_owned(),
        };
        let world_card = div()
            .rounded(px(radius::CARD))
            .bg(theme::card())
            .border_1()
            .border_color(theme::line())
            .p(px(space::S12))
            .flex()
            .flex_col()
            .gap(px(space::S4))
            .child(ui::label(
                "LAYER-P WORLD (FROZEN CAUSAL BASE)",
                text::META_STRONG,
                theme::ink3(),
            ))
            .child(ui::label(world_summary, text::BODY, theme::ink2()));

        // 2. Observer Cuts card.
        let cuts_card = self.render_cuts_card(
            &output,
            &default_observer,
            playhead,
            seq_dur,
            seq_id.clone(),
            cx,
        );

        // 3. Layer-E Optical Filters card.
        let optical_card = self.render_optical_ops_card(&output, seq_id.clone(), cx);

        // 4. Layer-E Audio Finishing card.
        let audio_card = self.render_audio_ops_card(&output, seq_id.clone(), cx);

        // 5. Layer-E Screen-Space Overlays card.
        let overlays_card = self.render_overlays_card(&output, playhead, seq_dur, seq_id, cx);

        div()
            .id("inspector-output-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(space::S12))
            .p(px(space::S16))
            .child(world_card)
            .child(cuts_card)
            .child(optical_card)
            .child(audio_card)
            .child(overlays_card)
            .into_any_element()
    }

    fn render_cuts_card(
        &self,
        output: &ViewOutputGraph,
        default_observer: &str,
        playhead: f64,
        seq_dur: f64,
        seq_id: Option<String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let next_idx = output.cuts.len() + 1;
        let obs_add = default_observer.to_owned();
        let seq_add = seq_id.clone();
        let mut list = div().flex().flex_col().gap(px(space::S6));
        if output.cuts.is_empty() {
            list = list.child(ui::label(
                "No observer cuts (renders default World camera continuously).",
                text::BODY,
                theme::ink3(),
            ));
        } else {
            for cut in &output.cuts {
                let cid = cut.id.clone();
                let seq_del = seq_id.clone();
                let desc = match cut.transition.as_deref() {
                    Some(tr) => format!(
                        "{} · {} · {:.2}s..{:.2}s ({:.2}×) · {tr}",
                        cut.id,
                        cut.observer_id,
                        cut.out_start,
                        cut.out_start + cut.duration,
                        cut.time_scale
                    ),
                    None => format!(
                        "{} · {} · {:.2}s..{:.2}s ({:.2}×)",
                        cut.id,
                        cut.observer_id,
                        cut.out_start,
                        cut.out_start + cut.duration,
                        cut.time_scale
                    ),
                };
                list = list.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(space::S8))
                        .rounded(px(radius::SMALL))
                        .bg(theme::well())
                        .px(px(space::S8))
                        .py(px(space::S4))
                        .child(ui::label(desc, text::TIMECODE, theme::ink()))
                        .child(
                            ui::icon_button(
                                SharedString::from(format!("out-cut-del-{cid}")),
                                Icon::Close,
                            )
                            .tooltip("Remove observer cut")
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, _, cx| {
                                    this.apply(op_remove_output_cut(&cid, seq_del.as_deref()), cx);
                                },
                            )),
                        ),
                );
            }
        }
        div()
            .rounded(px(radius::CARD))
            .bg(theme::card())
            .border_1()
            .border_color(theme::line())
            .p(px(space::S12))
            .flex()
            .flex_col()
            .gap(px(space::S8))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(ui::label("OBSERVER CUTS", text::META_STRONG, theme::ink3()))
                    .child(ui::button("out-cut-add", "+Cut").small().ghost().on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.apply(
                                op_add_output_cut(
                                    &format!("cut{next_idx}"),
                                    &obs_add,
                                    playhead,
                                    (seq_dur - playhead).clamp(1.0, 2.0),
                                    seq_add.as_deref(),
                                ),
                                cx,
                            );
                        }),
                    )),
            )
            .child(list)
            .into_any_element()
    }

    fn render_optical_ops_card(
        &self,
        output: &ViewOutputGraph,
        seq_id: Option<String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let chips = self.render_output_op_chips("optical", &output.optical_ops, seq_id.clone(), cx);
        let next_idx = output.optical_ops.len() + 1;
        let mut quick = div().flex().flex_wrap().items_center().gap(px(space::S4));
        for &(kind, kop, label) in QUICK_OPTICAL_OPS {
            let seq_add = seq_id.clone();
            let id = format!("opt_{}_{next_idx}", label.to_ascii_lowercase());
            quick = quick.child(
                ui::button(
                    SharedString::from(format!("out-opt-add-{label}")),
                    format!("+{label}"),
                )
                .small()
                .ghost()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.apply(
                        op_add_output_optical_op(&id, kind, kop, seq_add.as_deref()),
                        cx,
                    );
                })),
            );
        }
        div()
            .rounded(px(radius::CARD))
            .bg(theme::card())
            .border_1()
            .border_color(theme::line())
            .p(px(space::S12))
            .flex()
            .flex_col()
            .gap(px(space::S8))
            .child(ui::label(
                "OPTICAL FILTERS & GRADE (LAYER E)",
                text::META_STRONG,
                theme::ink3(),
            ))
            .child(chips)
            .child(quick)
            .into_any_element()
    }

    fn render_audio_ops_card(
        &self,
        output: &ViewOutputGraph,
        seq_id: Option<String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let chips = self.render_output_op_chips("audio", &output.audio_ops, seq_id.clone(), cx);
        let next_idx = output.audio_ops.len() + 1;
        let mut quick = div().flex().flex_wrap().items_center().gap(px(space::S4));
        for &(kind, label) in QUICK_OUTPUT_AUDIO_OPS {
            let seq_add = seq_id.clone();
            let id = format!("aud_{}_{next_idx}", label.to_ascii_lowercase());
            quick = quick.child(
                ui::button(
                    SharedString::from(format!("out-aud-add-{label}")),
                    format!("+{label}"),
                )
                .small()
                .ghost()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.apply(op_add_output_audio_op(&id, kind, seq_add.as_deref()), cx);
                })),
            );
        }
        div()
            .rounded(px(radius::CARD))
            .bg(theme::card())
            .border_1()
            .border_color(theme::line())
            .p(px(space::S12))
            .flex()
            .flex_col()
            .gap(px(space::S8))
            .child(ui::label(
                "AUDIO FINISHING & MASTERING (LAYER E)",
                text::META_STRONG,
                theme::ink3(),
            ))
            .child(chips)
            .child(quick)
            .into_any_element()
    }

    fn render_output_op_chips(
        &self,
        channel: &'static str,
        ops: &[ViewOutputKernelOp],
        seq_id: Option<String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut row = div().flex().flex_wrap().items_center().gap(px(space::S4));
        if ops.is_empty() {
            return row
                .child(ui::label("None", text::BODY, theme::ink3()))
                .into_any_element();
        }
        for op in ops {
            let id_tog = op.id.clone();
            let id_del = op.id.clone();
            let seq_tog = seq_id.clone();
            let seq_del = seq_id.clone();
            let next_en = !op.enabled;
            let text_label = if op.enabled {
                format!("{} ({})", op.id, op.kind)
            } else {
                format!("{} ({}) [off]", op.id, op.kind)
            };
            row = row.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::S2))
                    .rounded(px(radius::SMALL))
                    .bg(theme::well())
                    .border_1()
                    .border_color(theme::line())
                    .px(px(space::S4))
                    .py(px(space::S2))
                    .child(
                        ui::button(
                            SharedString::from(format!("out-{channel}-tog-{}", op.id)),
                            text_label,
                        )
                        .small()
                        .ghost()
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| {
                                this.apply(
                                    op_toggle_output_op(
                                        channel,
                                        &id_tog,
                                        next_en,
                                        seq_tog.as_deref(),
                                    ),
                                    cx,
                                );
                            },
                        )),
                    )
                    .child(
                        ui::icon_button(
                            SharedString::from(format!("out-{channel}-del-{}", op.id)),
                            Icon::Close,
                        )
                        .tooltip("Remove op")
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| {
                                this.apply(
                                    op_remove_output_op(channel, &id_del, seq_del.as_deref()),
                                    cx,
                                );
                            },
                        )),
                    ),
            );
        }
        row.into_any_element()
    }

    fn render_overlays_card(
        &self,
        output: &ViewOutputGraph,
        playhead: f64,
        seq_dur: f64,
        seq_id: Option<String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let next_idx = output.overlays.len() + 1;
        let mut list = div().flex().flex_col().gap(px(space::S6));
        if output.overlays.is_empty() {
            list = list.child(ui::label(
                "No screen-space overlays.",
                text::BODY,
                theme::ink3(),
            ));
        } else {
            for ov in &output.overlays {
                let oid = ov.id.clone();
                let seq_del = seq_id.clone();
                let label = format!(
                    "{} · {} [{}] · {:.2}s..{:.2}s{}",
                    ov.id,
                    ov.kind,
                    ov.stage,
                    ov.start,
                    ov.start + ov.duration,
                    ov.text
                        .as_deref()
                        .map(|t| format!(" · \"{t}\""))
                        .unwrap_or_default()
                );
                list = list.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(space::S8))
                        .rounded(px(radius::SMALL))
                        .bg(theme::well())
                        .px(px(space::S8))
                        .py(px(space::S4))
                        .child(ui::label(label, text::TIMECODE, theme::ink()))
                        .child(
                            ui::icon_button(
                                SharedString::from(format!("out-ov-del-{oid}")),
                                Icon::Close,
                            )
                            .tooltip("Remove overlay")
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, _, cx| {
                                    this.apply(
                                        op_remove_output_overlay(&oid, seq_del.as_deref()),
                                        cx,
                                    );
                                },
                            )),
                        ),
                );
            }
        }
        let mut quick = div().flex().items_center().gap(px(space::S4));
        for &(kind, label, sample_text) in &[
            ("title", "+Title", Some("Title")),
            ("subtitle", "+Subtitle", Some("Subtitle")),
            ("hud", "+HUD", None),
        ] {
            let seq_add = seq_id.clone();
            let id = format!("{kind}_{next_idx}");
            quick = quick.child(
                ui::button(SharedString::from(format!("out-ov-add-{kind}")), label)
                    .small()
                    .ghost()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.apply(
                            op_add_output_overlay(
                                &id,
                                kind,
                                sample_text,
                                playhead,
                                (seq_dur - playhead).clamp(1.0, 2.0),
                                seq_add.as_deref(),
                            ),
                            cx,
                        );
                    })),
            );
        }
        div()
            .rounded(px(radius::CARD))
            .bg(theme::card())
            .border_1()
            .border_color(theme::line())
            .p(px(space::S12))
            .flex()
            .flex_col()
            .gap(px(space::S8))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(ui::label(
                        "SCREEN OVERLAYS (TITLES / SUBTITLES / HUD)",
                        text::META_STRONG,
                        theme::ink3(),
                    ))
                    .child(quick),
            )
            .child(list)
            .into_any_element()
    }
}

impl Focusable for InspectorView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for InspectorView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity().clone();
        let tabs = ui::segmented(
            "inspector-tabs",
            &[
                (InspectorTab::Timing, "Timing"),
                (InspectorTab::Output, "Output Graph"),
                (InspectorTab::Geometry, "Geometry Spreadsheet"),
            ],
            self.tab,
            move |next, _, cx| {
                entity.update(cx, |this, cx| this.show_tab(next, cx));
            },
        );
        let content = match self.tab {
            InspectorTab::Timing => self.render_timing(cx),
            InspectorTab::Output => self.render_output_graph(cx),
            InspectorTab::Geometry => self.render_geometry_spreadsheet(cx),
        };
        div()
            .key_context(INSPECTOR)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|_, _: &CloseInspector, _, cx| cx.emit(DismissEvent)))
            .on_mouse_down_out(cx.listener(|_, _, _, cx| {
                cx.stop_propagation();
                cx.emit(DismissEvent);
            }))
            .size_full()
            .bg(theme::chrome())
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(space::S12))
                    .px(px(space::S16))
                    .py(px(space::S12))
                    .border_b_1()
                    .border_color(theme::line())
                    .child(ui::label("Inspector", text::TITLE, theme::ink()))
                    .child(tabs)
                    .child(
                        ui::icon_button("inspector-close", Icon::Close)
                            .tooltip("Close Inspector")
                            .key("Esc")
                            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                                cx.emit(DismissEvent);
                            })),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(content)
                    .with_animation(
                        ("inspector-tab", self.tab_switch),
                        motion::animation(scene::APPEAR),
                        |body, t| body.opacity(t),
                    ),
            )
    }
}
