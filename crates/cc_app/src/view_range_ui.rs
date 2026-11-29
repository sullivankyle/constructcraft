//! The View Range dialog of a floor plan or of a view template: whether it
//! has a range, and its top, cut plane, bottom and view depth, each a level
//! and an offset (see [`cc_core::view_range`]). Each change is applied when
//! the range it makes runs down in order (`view_range_set`, or
//! `template_set` for a template), so the plan shows it at once; until
//! then the dialog keeps it and says why. OK keeps the changes, Cancel
//! undoes them.

use crate::dialog::Dialog;
use crate::graphics_dialog::{Edits, Target};
use crate::state::AppState;
use crate::t;
use crate::theme::PALETTE;
use cc_core::ViewKind;
use cc_core::view_range::{RangeLevel, RangePlane, ViewRange};
use cc_engine::Ref;
use cc_engine::commands::view_range::range_arg;
use egui::{Context, RichText, Ui};
use std::hash::{Hash, Hasher};

/// The open View Range dialog.
pub struct ViewRangeDialog {
    target: Target,
    /// The range shown (`None`: none), and the cut height.
    range: Option<ViewRange>,
    cut: f64,
    /// Why the range shown is not applied yet.
    error: Option<String>,
    edits: Edits,
}

/// The range and cut height of a floor plan or a template (`None` for other views).
fn current(state: &AppState, target: Target) -> Option<(Option<ViewRange>, f64)> {
    let p = state.project();
    match target {
        Target::View(id) => {
            let v = p.view(id)?;
            match v.kind {
                ViewKind::FloorPlan { cut_height, .. } => Some((v.range, cut_height)),
                _ => None,
            }
        }
        Target::Template(id) => p.template(id).map(|t| (t.view_range, t.cut_height)),
    }
}

/// Open the View Range of a floor plan or a view template.
pub fn open(state: &mut AppState, target: Target) {
    let Some((range, cut)) = current(state, target) else { return };
    let edits = Edits::begin(state);
    state.dialogs.view_range = Some(ViewRangeDialog { target, range, cut, error: None, edits });
}

fn key(parts: impl Hash) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut h);
    h.finish()
}

/// Run the command that gives the target `range` and `cut` (merged with the
/// last one of `merge`, a value being dragged); the engine's message when
/// it refuses them.
fn apply(
    state: &mut AppState,
    target: Target,
    (range, cut): (Option<ViewRange>, f64),
    merge: u64,
) -> Result<(), String> {
    use cc_engine::commands::{graphics, view_range};
    let result = match target {
        Target::View(id) => {
            let (top, bottom, depth, cut, clear) = match &range {
                Some(r) => {
                    let arg = range_arg(r);
                    (arg.top, arg.bottom, arg.depth, Some(cut), false)
                }
                None => (None, None, None, None, true),
            };
            let views = vec![Ref::Id(id.0)];
            let command = view_range::ViewRangeSet { views, all: false, top, cut, bottom, depth, clear };
            state.session.run_merged(merge, command)
        }
        Target::Template(id) => {
            let arg = range.as_ref().map(|r| view_range::RangeArg { cut: Some(cut), ..range_arg(r) });
            let command =
                graphics::TemplateSet { template: Ref::Id(id.0), view_range: Some(arg), ..Default::default() };
            state.session.run_merged(merge, command)
        }
    };
    result.map(|_| ()).map_err(|e| e.message)
}

/// The levels a plane can be measured from, by name.
fn level_items(state: &AppState) -> Vec<(RangeLevel, String)> {
    let mut items = vec![
        (RangeLevel::This, t!("vr-level-this")),
        (RangeLevel::Above, t!("vr-level-above")),
        (RangeLevel::Below, t!("vr-level-below")),
        (RangeLevel::Unlimited, t!("vr-level-unlimited")),
    ];
    items.extend(state.project().levels.iter().map(|l| (RangeLevel::Level(l.id), l.name.clone())));
    items
}

/// A plane's row: its level and its offset. Returns whether either changed,
/// and the offset's response (dragged or not).
fn plane_row(
    ui: &mut Ui,
    (title, tip): (&str, &str),
    plane: &mut RangePlane,
    items: &[(RangeLevel, String)],
) -> (bool, egui::Response) {
    let mut changed = false;
    let response = crate::settings::setting(ui, title, Some(tip), |ui| {
        let drag = crate::settings::drag(
            ui,
            crate::properties::length_drag(&mut plane.offset).speed(0.01).range(-1000.0..=1000.0),
        );
        changed |= crate::settings::combo_items(ui, ("view-range", title), 170.0, &mut plane.level, items);
        drag
    });
    // No limit has no offset.
    if plane.level == RangeLevel::Unlimited {
        plane.offset = 0.0;
    }
    (changed || response.changed(), response)
}

/// Show the open View Range dialog.
pub fn show(ctx: &Context, state: &mut AppState) {
    let Some(dialog) = state.dialogs.view_range.as_ref() else { return };
    let (target, edits) = (dialog.target, dialog.edits);
    let (mut range, mut cut, error) = (dialog.range, dialog.cut, dialog.error.clone());
    // The plan or the template is gone (an undo): the dialog closes.
    let Some(applied) = current(state, target) else {
        edits.finish(state, false);
        state.dialogs.view_range = None;
        return;
    };
    let items = level_items(state);
    let (use_title, use_tip) = (t!("vr-use"), t!("vr-use-tip"));
    let (top, top_tip) = (t!("vr-top"), t!("vr-top-tip"));
    let (cut_title, cut_tip) = (t!("vr-cut"), t!("vr-cut-tip"));
    let (bottom, bottom_tip) = (t!("vr-bottom"), t!("vr-bottom-tip"));
    let (depth, depth_tip) = (t!("vr-depth"), t!("vr-depth-tip"));
    let this_level = t!("vr-level-this");
    let mut changed = false;
    let mut dragging: Option<&str> = None;
    let mut stopped = false;
    let mut ok = 0;
    let response = Dialog::new("view-range", t!("dlg-view-range")).width(620.0).show(
        ctx,
        |ui| {
            let mut on = range.is_some();
            if crate::settings::switch_setting(ui, &use_title, Some(use_tip.as_str()), &mut on).changed() {
                range = if on { Some(ViewRange::default()) } else { None };
                changed = true;
            }
            ui.add_enabled_ui(range.is_some(), |ui| {
                let mut shown = range.unwrap_or_default();
                let (a, r) = plane_row(ui, (top.as_str(), top_tip.as_str()), &mut shown.top, &items);
                changed |= a;
                dragging = dragging.or(r.dragged().then_some("top"));
                stopped |= r.drag_stopped() || r.lost_focus();
                let r = crate::settings::setting(ui, &cut_title, Some(cut_tip.as_str()), |ui| {
                    let r = crate::settings::drag(
                        ui,
                        crate::properties::length_drag(&mut cut).speed(0.01).range(-1000.0..=1000.0),
                    );
                    ui.label(RichText::new(this_level.as_str()).color(PALETTE.text_muted));
                    r
                });
                changed |= r.changed();
                dragging = dragging.or(r.dragged().then_some("cut"));
                stopped |= r.drag_stopped() || r.lost_focus();
                let (a, r) = plane_row(ui, (bottom.as_str(), bottom_tip.as_str()), &mut shown.bottom, &items);
                changed |= a;
                dragging = dragging.or(r.dragged().then_some("bottom"));
                stopped |= r.drag_stopped() || r.lost_focus();
                let (a, r) = plane_row(ui, (depth.as_str(), depth_tip.as_str()), &mut shown.depth, &items);
                changed |= a;
                dragging = dragging.or(r.dragged().then_some("depth"));
                stopped |= r.drag_stopped() || r.lost_focus();
                if range.is_some() {
                    range = Some(shown);
                }
            });
            if let Some(e) = &error {
                ui.add_space(8.0);
                ui.add(egui::Label::new(RichText::new(e.as_str()).color(PALETTE.danger)).wrap());
            }
        },
        |f| {
            ok = f.primary(t!("action-ok"));
            f.secondary(t!("action-cancel"));
        },
    );
    // Applied as soon as it runs in order; one undo step while a value is dragged.
    let error = if (range, cut) == applied {
        None
    } else if changed {
        let merge = key(("view-range", target, dragging.unwrap_or("set")));
        apply(state, target, (range, cut), merge).err()
    } else {
        error
    };
    // A drag or a typed value ends its undo step, as does a change made at once.
    if stopped || (changed && dragging.is_none()) {
        state.session.doc.break_merge();
    }
    let ok_clicked = response.clicked == Some(ok);
    // OK stays open while the range shown cannot be applied.
    if (response.clicked.is_some() || response.dismissed) && !(ok_clicked && error.is_some()) {
        edits.finish(state, ok_clicked);
        state.dialogs.view_range = None;
        return;
    }
    if let Some(d) = state.dialogs.view_range.as_mut() {
        (d.range, d.cut, d.error) = (range, cut, error);
    }
}
