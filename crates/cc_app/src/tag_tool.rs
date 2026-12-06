//! The Tag tool: a click on an element in a floor plan tags it there
//! (`tag_set` with `shown` and `hidden: false`), even where the plan does
//! not tag its category by itself (beams, columns and footings in a plan
//! without structure tags), and shows a hidden tag again.

use crate::modify::paint_ghost;
use crate::paint::Xf;
use crate::state::AppState;
use crate::t;
use cc_core::{ElementId, PlanTransform, View};
use cc_engine::Ref;
use cc_engine::commands::tags::TagSet;
use cc_views::Drawing2D;
use egui::{Painter, Response};
use std::collections::BTreeSet;

/// Whether element `id` can carry a tag.
fn taggable(state: &AppState, id: ElementId) -> bool {
    let p = state.project();
    p.element(id).is_some_and(|e| cc_core::tag::TagTarget::of(e, p).is_some())
}

/// Tag the element `id` in `view`; errors go to the status bar.
pub fn tag(state: &mut AppState, view: &View, id: ElementId) {
    let command = TagSet {
        view: Ref::Id(view.id.0),
        ids: vec![id.0],
        shown: Some(true),
        hidden: Some(false),
        ..Default::default()
    };
    crate::actions::run_command(state, command);
}

/// The tool in a floor plan: the taggable element under the pointer lights
/// up, and a click tags it.
pub fn tool(resp: &Response, painter: &Painter, state: &mut AppState, view: &View, xf: &Xf, drawing: &Drawing2D) {
    let Some(raw) = resp.hover_pos().map(|p| xf.to_world(p)) else { return };
    let hit = drawing.hit_test(raw, 6.0 / xf.scale);
    let lit: BTreeSet<ElementId> = hit.filter(|id| taggable(state, *id)).into_iter().collect();
    paint_ghost(painter, xf, drawing, &lit, &PlanTransform::IDENTITY);
    if !resp.clicked() {
        return;
    }
    match hit {
        Some(id) if taggable(state, id) => tag(state, view, id),
        Some(_) => state.message = t!("msg-tag-none"),
        None => {}
    }
}
