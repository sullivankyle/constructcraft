//! Section marks in plans: picked with the Select tool, moved by dragging,
//! their ends and the pieces of a split line dragged by their handles,
//! flipped with Space. Every change goes through `view_set`.
//!
//! Section marks that stand for a drafting view (see
//! `cc_core::section_ref`) are drawn by the Section tool when its options
//! name a drafting view, in plans, sections and elevations
//! (`section_reference_create`); they are elements of their view, picked,
//! moved and deleted as such, and a double click opens their drafting view.

use crate::paint::{HIGHLIGHT, PREVIEW, Xf};
use crate::state::AppState;
use crate::t;
use crate::table::{readonly_row, row, section};
use crate::tools::Drag;
use cc_core::section_ref::SectionReference;
use cc_core::{ElementId, ElementKind, View, ViewCategory, ViewId, ViewKind};
use cc_engine::Ref;
use cc_engine::commands::section_ref::SectionReferenceCreate;
use cc_views::{Drawing2D, SectionHandle};
use egui::{Color32, Painter, Pos2, Response, Stroke, Ui};
use glam::DVec2;

/// Screen distance at which a handle is grabbed, points.
const GRIP_PX: f32 = 7.0;

/// The selected section's mark in `drawing`.
fn selected(state: &AppState, drawing: &Drawing2D) -> Option<SectionHandle> {
    let view = state.section_selection?;
    drawing.sections.iter().find(|s| s.view == view).cloned()
}

/// A section mark's line pieces and head circles in one color.
fn outline(painter: &Painter, xf: &Xf, pieces: &[(DVec2, DVec2)], ends: [DVec2; 2], radius: f64, color: Color32) {
    let stroke = Stroke::new(2.0, color);
    for &(a, b) in pieces {
        painter.line_segment([xf.to_screen(a), xf.to_screen(b)], stroke);
    }
    for c in ends {
        painter.circle_stroke(xf.to_screen(c), (radius * xf.scale) as f32, stroke);
    }
}

fn mark_outline(painter: &Painter, xf: &Xf, s: &SectionHandle, color: Color32) {
    outline(painter, xf, &s.pieces, [s.start, s.end], s.radius, color);
}

/// The mark as it would be with other ends.
fn preview(painter: &Painter, xf: &Xf, s: &SectionHandle, start: DVec2, end: DVec2, segments: Option<[f64; 2]>) {
    let pieces = cc_views::section_pieces(start, end, segments, s.head);
    outline(painter, xf, &pieces, [start, end], s.radius, PREVIEW);
}

/// Where the piece of a split line next to one head ends, `t` from that
/// head along the line: kept off the head and short of the other piece.
fn segment_length(s: &SectionHandle, at_start: bool, p: DVec2) -> f64 {
    let (head, other) = if at_start { (s.start, s.end) } else { (s.end, s.start) };
    let dir = (other - head).normalize_or_zero();
    let length = head.distance(other);
    let other_piece = s.segments.map_or(0.0, |[a, b]| if at_start { b } else { a });
    let max = (length - other_piece).max(s.head);
    (p - head).dot(dir).clamp(s.head, max.min(cc_core::MAX_SECTION_SEGMENT))
}

/// A double click on a section mark or an elevation marker opens its view
/// (also when it follows a click so closely that it counts as a triple one).
/// Returns whether it did.
pub fn open(resp: &Response, state: &mut AppState, xf: &Xf, drawing: &Drawing2D) -> bool {
    if !(resp.double_clicked() || resp.triple_clicked()) {
        return false;
    }
    let Some(p) = resp.hover_pos().map(|p| xf.to_world(p)) else { return false };
    let tol = 5.0 / xf.scale.max(1e-9);
    let view = drawing
        .section_at(p, tol)
        .map(|h| h.view)
        .or_else(|| drawing.section_reference_at(p, tol).map(|h| h.view))
        .or_else(|| drawing.mark_at(p).map(|m| m.view));
    let Some(view) = view.filter(|v| state.project().view(*v).is_some()) else { return false };
    state.interaction.drag = None;
    state.open_view(view);
    true
}

/// Section marks under the Select tool in a plan. Returns `true` when they
/// took the pointer this frame (the element selection is left alone).
pub fn select(ui: &Ui, resp: &Response, painter: &Painter, state: &mut AppState, xf: &Xf, drawing: &Drawing2D) -> bool {
    if drawing.sections.is_empty() && !matches!(state.interaction.drag, Some(Drag::Section { .. })) {
        if resp.clicked() || resp.drag_started() {
            state.section_selection = None;
        }
        return false;
    }
    let raw = resp.hover_pos().map(|p| xf.to_world(p));
    let tol = 5.0 / xf.scale;
    let shift = ui.input(|i| i.modifiers.shift);
    let current = selected(state, drawing);
    let idle = state.interaction.drag.is_none();

    // The selected mark and its handles: squares at the ends, circles where
    // the pieces of a split line end.
    let mut grips: Vec<(Pos2, Drag)> = Vec::new();
    if let Some(s) = &current {
        mark_outline(painter, xf, s, HIGHLIGHT);
        if idle {
            for (at_start, at, fixed) in [(true, s.start, s.end), (false, s.end, s.start)] {
                let p = xf.to_screen(at);
                let r = egui::Rect::from_center_size(p, egui::vec2(9.0, 9.0));
                painter.rect_filled(r, 1.5, Color32::WHITE);
                painter.rect_stroke(r, 1.5, Stroke::new(1.5, HIGHLIGHT), egui::StrokeKind::Middle);
                grips.push((p, Drag::Section { view: s.view, part: Part::End { at_start, fixed }, start: at }));
            }
            for (at_start, at) in s.segment_ends().into_iter().flat_map(|[a, b]| [(true, a), (false, b)]) {
                let p = xf.to_screen(at);
                painter.circle(p, 4.5, Color32::WHITE, Stroke::new(1.5, HIGHLIGHT));
                grips.push((p, Drag::Section { view: s.view, part: Part::Segment { at_start }, start: at }));
            }
        }
    }
    let grip_at = |p: Pos2| grips.iter().find(|(at, _)| at.distance(p) <= GRIP_PX).map(|(_, d)| d.clone());

    // Pre-selection highlight.
    if idle
        && let Some(h) = raw.and_then(|p| drawing.section_at(p, tol))
        && Some(h.view) != state.section_selection
    {
        mark_outline(painter, xf, h, HIGHLIGHT.gamma_multiply(0.7));
    }
    if idle && resp.hover_pos().and_then(grip_at).is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }

    if resp.drag_started_by(egui::PointerButton::Primary) {
        let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or_default();
        let w = xf.to_world(origin);
        if let Some(drag) = grip_at(origin) {
            state.interaction.drag = Some(drag);
            return true;
        }
        if let Some(h) = drawing.section_at(w, tol) {
            state.section_selection = Some(h.view);
            state.selection.clear();
            state.interaction.drag = Some(Drag::Section { view: h.view, part: Part::Body, start: w });
            return true;
        }
        state.section_selection = None;
        return false;
    }

    if let Some(Drag::Section { view, part, start }) = state.interaction.drag.clone() {
        let Some(s) = drawing.sections.iter().find(|s| s.view == view).cloned() else {
            state.interaction.drag = None;
            return true;
        };
        let level = state.active_view.and_then(|v| state.project().view(v)).and_then(|v| v.level());
        // Where the drag would leave the section.
        let mut moved: Option<(DVec2, DVec2, Option<[f64; 2]>)> = None;
        if let Some(raw) = raw.or(state.cursor) {
            match part {
                Part::Body => {
                    let mut d = raw - start;
                    if shift {
                        d = if d.x.abs() >= d.y.abs() { DVec2::new(d.x, 0.0) } else { DVec2::new(0.0, d.y) };
                    }
                    let step = crate::tools::round_step(xf.scale);
                    let d = (d / step).round() * step;
                    preview(painter, xf, &s, s.start + d, s.end + d, s.segments);
                    crate::tools::label(
                        painter,
                        xf.to_screen(raw),
                        format!("{} {}", t!("label-move"), cc_views::format::length(d.length())),
                    );
                    moved = (d.length() > 1e-6).then_some((s.start + d, s.end + d, s.segments));
                }
                Part::End { at_start, fixed } => {
                    let snap = crate::tools::snap_at(state, level, raw, Some(fixed), &[], xf.scale, shift);
                    crate::tools::draw_snap(painter, xf, snap);
                    let (a, b) = if at_start { (snap.point, fixed) } else { (fixed, snap.point) };
                    preview(painter, xf, &s, a, b, s.segments);
                    crate::tools::temp_dimension(painter, xf, fixed, snap.point, None, None, 0.0);
                    moved = (a.distance(b) > 0.1).then_some((a, b, s.segments));
                }
                Part::Segment { at_start } => {
                    let t = segment_length(&s, at_start, raw);
                    let [s0, s1] = s.segments.unwrap_or_default();
                    let segments = if at_start { [t, s1] } else { [s0, t] };
                    preview(painter, xf, &s, s.start, s.end, Some(segments));
                    let head = if at_start { s.start } else { s.end };
                    crate::tools::label(
                        painter,
                        xf.to_screen(raw),
                        cc_views::format::length(head.distance(raw).min(t)),
                    );
                    moved = Some((s.start, s.end, Some(segments)));
                }
            }
        }
        if resp.drag_stopped() {
            state.interaction.drag = None;
            if let Some((a, b, segments)) = moved {
                set(state, view, a, b, segments);
            }
        }
        return true;
    }

    if resp.clicked() {
        if let Some(h) = raw.and_then(|p| drawing.section_at(p, tol)) {
            state.section_selection = Some(h.view);
            state.selection.clear();
            return true;
        }
        state.section_selection = None;
    }
    false
}

/// What a drag of a section mark holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Part {
    /// The whole mark, moved.
    Body,
    /// One end; `fixed` is the other.
    End { at_start: bool, fixed: DVec2 },
    /// The inner end of a split line's piece next to the start or the end.
    Segment { at_start: bool },
}

fn set(state: &mut AppState, view: ViewId, a: DVec2, b: DVec2, new_segments: Option<[f64; 2]>) {
    crate::engine_edit::view(state, view, None, |x| {
        if let ViewKind::Section { start, end, segments, .. } = &mut x.kind {
            (*start, *end, *segments) = (a, b, new_segments);
        }
    });
}

/// Turn the selected section to look the other way (Space).
pub fn flip(state: &mut AppState) -> bool {
    let Some(view) = state.section_selection else { return false };
    // A callout's detail view follows its parent section.
    if state.project().view(view).is_none_or(|v| v.is_detail()) {
        return false;
    }
    let done = crate::engine_edit::view(state, view, None, |x| {
        x.kind.flip_section();
    });
    if done {
        state.message = t!("msg-section-flipped");
    }
    done
}

/// Split the section's line (a piece next to each head, a quarter of it
/// long), or draw it whole again.
pub fn set_split(state: &mut AppState, view: ViewId, split: bool) {
    crate::engine_edit::view(state, view, None, |x| {
        if let ViewKind::Section { start, end, segments, .. } = &mut x.kind {
            let quarter = (start.distance(*end) * 0.25).min(cc_core::MAX_SECTION_SEGMENT);
            *segments = split.then_some([quarter, quarter]);
        }
    });
}

/// The drafting view the Section tool's marks stand for, if its options
/// name one that still is.
pub fn reference_target(state: &AppState) -> Option<ViewId> {
    state.section_reference.filter(|v| state.project().view(*v).is_some_and(View::is_drafting))
}

/// The Section tool's options: a new section view (a live cut of the
/// model) or a drafting view its marks stand for.
pub fn options(ui: &mut Ui, state: &mut AppState) {
    let drafting: Vec<(ViewId, String)> =
        state.project().views_of(ViewCategory::Drafting).map(|v| (v.id, v.name.clone())).collect();
    let mut target = reference_target(state);
    ui.label(t!("callout-shows"));
    let current = target.and_then(|d| drafting.iter().find(|(id, _)| *id == d)).map(|(_, n)| n.clone());
    egui::ComboBox::from_id_salt("section-target")
        .selected_text(current.unwrap_or_else(|| t!("section-new-view")))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut target, None, t!("section-new-view"));
            for (id, name) in &drafting {
                ui.selectable_value(&mut target, Some(*id), name);
            }
        });
    if target != state.section_reference {
        state.interaction.anchor = None;
    }
    state.section_reference = target;
    let hint = if target.is_some() { t!("hint-section-reference") } else { t!("msg-section-hint") };
    ui.label(crate::theme::muted(hint));
}

/// The Section tool when its marks stand for a drafting view, in a plan, a
/// section or an elevation: two clicks give the ends of the line (snapped
/// in plans, rounded to the zoom elsewhere), the heads looking to its
/// right; the mark made is selected and the tool stays on for the next.
pub fn reference_tool(ui: &Ui, resp: &Response, painter: &Painter, state: &mut AppState, view: &View, xf: &Xf) {
    let Some(target) = reference_target(state) else { return };
    let Some(raw) = resp.hover_pos().map(|p| xf.to_world(p)) else { return };
    let anchor = state.interaction.anchor;
    let p = if view.is_plan() {
        let shift = ui.input(|i| i.modifiers.shift);
        let s = crate::tools::snap_at(state, view.level(), raw, anchor, &[], xf.scale, shift);
        crate::tools::draw_snap(painter, xf, s);
        s.point
    } else {
        let step = crate::tools::round_step(xf.scale);
        (raw / step).round() * step
    };
    if let Some(a) = anchor {
        let stroke = Stroke::new(1.5, PREVIEW);
        painter.line_segment([xf.to_screen(a), xf.to_screen(p)], stroke);
        let look = -(p - a).normalize_or_zero().perp();
        let mid = (a + p) * 0.5;
        painter.arrow(xf.to_screen(mid), (xf.to_screen(mid + look) - xf.to_screen(mid)).normalized() * 30.0, stroke);
    }
    if !resp.clicked() {
        return;
    }
    let Some(a) = anchor else {
        state.interaction.anchor = Some(p);
        return;
    };
    if a.distance(p) <= 0.1 {
        return;
    }
    state.interaction.anchor = None;
    let command = SectionReferenceCreate {
        view: Ref::Id(view.id.0),
        target: Ref::Id(target.0),
        start: a.to_array(),
        end: p.to_array(),
        type_ref: None,
    };
    if crate::tools::run_create(state, command).is_some() {
        state.section_selection = None;
        let name = state.project().view(target).map(|v| v.name.clone()).unwrap_or_default();
        state.message = t!("msg-section-reference-created", "name" => name);
    }
}

/// A mark standing for a drafting view in the properties palette: its
/// view, the drafting view it stands for (another one picked from the
/// list), what its heads read, and buttons to flip it and open its view.
pub fn reference_props(ui: &mut Ui, state: &mut AppState, id: ElementId, r: &SectionReference) {
    let p = state.project();
    let view_name = p.view(r.view).map(|v| v.name.clone()).unwrap_or_default();
    let drafting: Vec<(ViewId, String)> = p.views_of(ViewCategory::Drafting).map(|v| (v.id, v.name.clone())).collect();
    let labels = p.view(r.target).map(|v| cc_views::section_labels(p, v));
    let mut target = r.target;
    let (mut flip, mut open) = (false, false);
    section(ui, "section-reference", t!("section-section-reference"), |ui| {
        readonly_row(ui, &t!("prop-view"), view_name);
        row(ui, &t!("prop-section-reference-target"), |ui| {
            let current = drafting.iter().find(|(v, _)| *v == target).map(|(_, n)| n.clone()).unwrap_or_default();
            let combo = egui::ComboBox::from_id_salt(("section-reference-target", id.0)).selected_text(current);
            combo.show_ui(ui, |ui| {
                for (v, name) in &drafting {
                    ui.selectable_value(&mut target, *v, name);
                }
            });
        });
        if let Some((number, sheet)) = labels {
            readonly_row(ui, &t!("prop-section-reference-number"), number);
            readonly_row(ui, &t!("prop-section-reference-sheet"), sheet);
        }
        flip = row(ui, "", |ui| ui.button(t!("section-reference-flip")).clicked());
        open = row(ui, "", |ui| ui.button(t!("callout-open")).clicked());
    });
    if target != r.target {
        crate::engine_edit::element(state, id, None, |e| {
            if let ElementKind::SectionReference(x) = &mut e.kind {
                x.target = target;
            }
        });
    }
    if flip {
        crate::engine_edit::element(state, id, None, |e| {
            if let ElementKind::SectionReference(x) = &mut e.kind {
                *x = x.flipped();
            }
        });
    }
    if open && state.project().view(target).is_some_and(View::is_drafting) {
        state.open_view(target);
    }
}
