//! Sheet composer: paper, title block and placed viewports.
//!
//! A double click on a placed plan, elevation, section or drafting view
//! activates it on the sheet: the rest of the sheet dims, the view becomes
//! the active view (its properties, the ribbon's tools) and the tools work
//! on it in place, drawn where the sheet places it. A double click outside
//! it, or *Deactivate View*, gives the sheet back.

use crate::paint::{HIGHLIGHT, Xf};
use crate::state::AppState;

use cc_core::{ViewId, ViewKind};
use egui::{Color32, Rect, Sense, Stroke, Ui};
use glam::DVec2;
use std::collections::BTreeSet;

pub fn show(ui: &mut Ui, state: &mut AppState, sheet_id: ViewId) {
    let Some(sheet) = state.sheet(sheet_id) else { return };
    let paper = sheet.paper;
    let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
    let rect = resp.rect;
    painter.rect_filled(rect, 0.0, crate::theme::PALETTE.sheet_bg);

    let st = state.view2d.entry(sheet_id).or_default();
    if st.needs_fit(rect) {
        st.fit((DVec2::ZERO, paper), rect);
    }
    st.navigate(ui, &resp, rect);
    let zooming = st.region(ui, &resp, &painter, rect);
    let xf = st.xf(rect);
    let to = |p: DVec2| xf.to_screen(p);

    // Paper with shadow; border, title block and viewports come composed.
    let paper_rect = Rect::from_two_pos(to(DVec2::ZERO), to(paper));
    painter.rect_filled(paper_rect.translate(egui::vec2(4.0, 4.0)), 0.0, Color32::from_black_alpha(60));
    painter.rect_filled(paper_rect, 0.0, Color32::WHITE);
    // Kept between frames on whole pixels: what is drawn over it follows.
    let paper_painter = painter.with_clip_rect(paper_rect.intersect(rect));
    // The sheet's drawing is in paper millimeters: its scale is points per millimeter.
    let (none, weights) = (BTreeSet::new(), state.prefs.line_weights);
    let xf = state.paint_cache.paint(&paper_painter, sheet_id, &sheet, &sheet.drawing, xf, &none, xf.scale, weights);
    let to = |p: DVec2| xf.to_screen(p);

    let placed = &sheet.viewports;
    for p in placed {
        if state.sheet_selection == Some((sheet_id, p.index)) {
            let frame = Rect::from_two_pos(
                to(p.center - p.half - DVec2::splat(4.0)),
                to(p.center + p.half + DVec2::new(25.0, 6.0)),
            );
            painter.rect_stroke(frame, 0.0, Stroke::new(1.5, HIGHLIGHT), egui::StrokeKind::Middle);
        }
    }

    let nav = state.view2d.get(&sheet_id).map(crate::canvas::View2DState::nav).unwrap_or_default();
    if let Some(cmd) = crate::canvas::view_toolbar(ui, state, rect, sheet_id, nav) {
        crate::canvas::zoom(state, sheet_id, cmd, 1.0);
    }
    // A view activated here is edited in place.
    let active = state.active_viewport.filter(|(s, _)| *s == sheet_id).map(|(_, v)| v);
    if let Some(view) = active {
        match placed.iter().find(|p| p.view == view) {
            Some(p) => edit_in_place(ui, &resp, &painter, state, p, xf, rect, zooming),
            None => state.active_viewport = None,
        }
        return;
    }
    let selected_view = state
        .sheet_selection
        .filter(|(s, _)| *s == sheet_id)
        .and_then(|(_, i)| placed.iter().find(|p| p.index == i))
        .map(|p| p.view);
    resp.context_menu(|ui| {
        if let Some(view) = selected_view {
            if editable_in_place(state, view) && ui.button(crate::t!("action-activate-view")).clicked() {
                activate(state, sheet_id, view);
                ui.close();
            }
            if ui.button(crate::t!("action-open-view")).clicked() {
                state.open_view(view);
                ui.close();
            }
            ui.separator();
        }
        let enabled = crate::title_block_env::sheet_title_block_of(state, sheet_id).is_some();
        if ui.add_enabled(enabled, egui::Button::new(crate::t!("action-edit-title-block"))).clicked() {
            crate::title_block_env::edit_sheet(state, sheet_id);
            ui.close();
        }
    });
    if zooming {
        return;
    }
    // A view dragged from the project browser: outline the paper, place it where dropped.
    if resp.dnd_hover_payload::<crate::browser::ViewDrag>().is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Copy);
        painter.rect_stroke(paper_rect, 0.0, Stroke::new(2.0, HIGHLIGHT), egui::StrokeKind::Outside);
    }
    if let Some(drag) = resp.dnd_release_payload::<crate::browser::ViewDrag>()
        && let Some(pos) = ui.ctx().pointer_interact_pos()
    {
        let center = xf.to_world(pos).clamp(DVec2::ZERO, paper);
        crate::actions::place_on_sheet_at(state, sheet_id, drag.0, center);
        return;
    }
    // Select and drag viewports.
    let hit = |pos: egui::Pos2| {
        let w = xf.to_world(pos);
        placed.iter().rev().find(|p| (w - p.center).abs().cmple(p.half + DVec2::splat(4.0)).all()).map(|p| p.index)
    };
    if resp.clicked() {
        state.sheet_selection = resp.interact_pointer_pos().and_then(hit).map(|i| (sheet_id, i));
        state.selection.clear();
    }
    // A double click on a placed view activates it here (3D views and schedules open in their tab).
    if resp.double_clicked()
        && let Some(i) = resp.interact_pointer_pos().and_then(hit)
        && let Some(view) = placed.iter().find(|p| p.index == i).map(|p| p.view)
    {
        if editable_in_place(state, view) {
            activate(state, sheet_id, view);
        } else {
            state.open_view(view);
        }
        return;
    }
    if resp.drag_started_by(egui::PointerButton::Primary) {
        let origin = ui.input(|i| i.pointer.press_origin());
        state.sheet_selection = origin.and_then(hit).map(|i| (sheet_id, i));
    }
    if let Some((sid, index)) = state.sheet_selection {
        if sid == sheet_id && resp.dragged_by(egui::PointerButton::Primary) {
            let d = resp.drag_delta();
            let delta = DVec2::new(d.x as f64, -d.y as f64) / xf.scale;
            let key = sheet_id.0 ^ ((index as u64) << 48);
            crate::engine_edit::view(state, sheet_id, Some(key), |x| {
                if let ViewKind::Sheet { viewports, .. } = &mut x.kind
                    && let Some(vp) = viewports.get_mut(index)
                {
                    vp.center += delta;
                }
            });
        }
        if resp.drag_stopped() {
            state.session.doc.break_merge();
        }
    }
    if let Some(p) = resp.hover_pos() {
        state.cursor = Some(xf.to_world(p));
    }
}

/// The view that stands for `tab` as the active view: the view activated on
/// it when `tab` is a sheet with one, else `tab`.
pub fn active_inner(state: &AppState, tab: Option<ViewId>) -> Option<ViewId> {
    match state.active_viewport {
        Some((sheet, view)) if tab == Some(sheet) && state.project().view(view).is_some() => Some(view),
        _ => tab,
    }
}

/// Whether a placed view is edited on its sheet: plans, elevations,
/// sections, legends and drafting views (3D views, schedules and diagrams
/// open in their tab).
fn editable_in_place(state: &AppState, view: ViewId) -> bool {
    use cc_core::ViewCategory as C;
    state.project().view(view).is_some_and(|v| {
        matches!(v.category(), C::FloorPlan | C::CeilingPlan | C::Elevation | C::Section | C::Legend | C::Drafting)
    })
}

/// Activate `view` on `sheet`.
pub fn activate(state: &mut AppState, sheet: ViewId, view: ViewId) {
    state.active_viewport = Some((sheet, view));
    state.active_view = Some(view);
    state.sheet_selection = None;
    state.selection.clear();
}

/// Give the sheet back.
pub fn deactivate(state: &mut AppState) {
    if let Some((sheet, _)) = state.active_viewport.take() {
        state.active_view = Some(sheet);
    }
    state.selection.clear();
    state.set_tool(crate::tools::Tool::Select);
}

/// Where a view's drawing points show on screen inside its viewport, as the
/// sheet composes it: the printed drawing's `bounds` centered on the
/// viewport, at the view's scale (`sheet` maps paper millimeters to the screen).
pub fn viewport_xf(sheet: Xf, center: DVec2, bounds: Option<(DVec2, DVec2)>, scale: u32) -> Xf {
    let (lo, hi) = bounds.unwrap_or((DVec2::ZERO, DVec2::ONE));
    Xf { screen: sheet.to_screen(center), origin: (lo + hi) * 0.5, scale: sheet.scale * 1000.0 / scale.max(1) as f64 }
}

/// The view activated on the sheet: the sheet dimmed around it, the view
/// drawn live over its viewport and the tools run on it.
#[allow(clippy::too_many_arguments)]
fn edit_in_place(
    ui: &mut Ui,
    resp: &egui::Response,
    painter: &egui::Painter,
    state: &mut AppState,
    placed: &cc_views::PlacedViewport,
    sheet_xf: Xf,
    rect: Rect,
    zooming: bool,
) {
    let Some(view) = state.project().view(placed.view).cloned() else { return };
    let drawing = state.drawing(view.id).unwrap_or_default();
    let to = |p: DVec2| sheet_xf.to_screen(p);
    let frame = Rect::from_two_pos(to(placed.center - placed.half), to(placed.center + placed.half)).expand(6.0);
    // The rest of the sheet dimmed, the viewport framed.
    let dim = Color32::from_black_alpha(70);
    let canvas = painter.with_clip_rect(rect);
    for r in [
        Rect::from_min_max(rect.min, egui::pos2(rect.max.x, frame.min.y)),
        Rect::from_min_max(egui::pos2(rect.min.x, frame.max.y), rect.max),
        Rect::from_min_max(egui::pos2(rect.min.x, frame.min.y), egui::pos2(frame.min.x, frame.max.y)),
        Rect::from_min_max(egui::pos2(frame.max.x, frame.min.y), egui::pos2(rect.max.x, frame.max.y)),
    ] {
        canvas.rect_filled(r, 0.0, dim);
    }
    let inside = painter.with_clip_rect(frame.intersect(rect));
    inside.rect_filled(frame, 0.0, Color32::WHITE);
    // Anchored as the sheet composes it: on the printed drawing (no temporary hiding or unprinted underlay).
    let anchor = state.session.printed_drawing(view.id).and_then(|d| d.bounds());
    let xf = viewport_xf(sheet_xf, placed.center, anchor, view.scale);
    let px_per_mm = sheet_xf.scale;
    let xf = state.paint_cache.paint(
        &inside,
        view.id,
        &drawing,
        &drawing,
        xf,
        &state.selection,
        px_per_mm,
        state.prefs.line_weights,
    );
    canvas.rect_stroke(frame, 0.0, Stroke::new(2.0, HIGHLIGHT), egui::StrokeKind::Outside);

    // The chip naming the view, with the way back.
    let chip = Rect::from_min_size(rect.left_top() + egui::vec2(10.0, 10.0), egui::vec2(360.0, 28.0));
    canvas.rect_filled(chip, 6.0, HIGHLIGHT);
    canvas.text(
        egui::pos2(chip.left() + 10.0, chip.center().y),
        egui::Align2::LEFT_CENTER,
        crate::t!("sheet-view-active", "view" => view.name.clone()),
        egui::FontId::new(12.0, crate::theme::semibold()),
        Color32::WHITE,
    );
    let button = Rect::from_min_size(egui::pos2(chip.right() - 130.0, chip.top() + 3.0), egui::vec2(124.0, 22.0));
    if ui.put(button, egui::Button::new(crate::t!("action-deactivate-view"))).clicked() {
        deactivate(state);
        return;
    }
    if zooming {
        return;
    }
    // A double click outside the view gives the sheet back.
    if resp.double_clicked() && resp.interact_pointer_pos().is_some_and(|p| !frame.contains(p)) {
        deactivate(state);
        return;
    }
    if let Some(p) = resp.hover_pos() {
        state.cursor = Some(xf.to_world(p));
    }
    let editing = crate::text_tool::canvas(resp, state, view.id, &xf, &drawing)
        || crate::dim_edit::canvas(ui, resp, &inside, state, view.id, &xf, px_per_mm, &drawing);
    if !editing {
        crate::tools::handle(ui, resp, &inside, state, &view, &xf, &drawing);
    }
    crate::context_menu::tool(resp, state, view.id);
    crate::dim_edit::show(ui, state, view.id);
    crate::text_tool::show(ui, state, view.id);
}
