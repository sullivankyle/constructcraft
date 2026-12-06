//! Placing and drawing in the 3D view (issue #544): the ghost of a door,
//! window or niche follows the pointer and snaps into the wall under it,
//! with the temporary dimensions from its center to the wall's ends and the
//! typed distances of the plan tool, its center or edges lining up with
//! those of the wall's other openings (a dashed guide shows which); off any
//! wall that takes it, the ghost
//! stands greyed where the pointer is, and a click places nothing. Walls are
//! drawn point after point on the plane of the work level, snapped as in
//! plans, with their ghost and temporary dimension. Both are made through
//! the same engine commands as in plans.

use crate::modify3d::{Frame, PlaneXf, pick_element, ray_plane_z};
use crate::opening_place::{self, Placement};
use crate::paint::PREVIEW;
use crate::state::AppState;
use crate::t;
use crate::tools::{Tool, WallMode};
use cc_core::cad::CadSnap;
use cc_core::{Category, ElementId, ElementKind, ElementTypeId, LevelId, Project, ViewId};
use cc_geom::WallGeom;
use egui::{Color32, Painter, Pos2, Response, Stroke, Ui};
use glam::{DVec2, DVec3};
use std::sync::Arc;

/// Half the thickness of the ghost of an opening off any wall.
const FREE_HALF: f64 = 0.075;
/// Ghost edges drawn at most.
const MAX_GHOST_EDGES: usize = 20_000;

/// Whether `tool` places or draws in the 3D view (it then takes the clicks there).
pub fn works_in_3d(tool: &Tool) -> bool {
    matches!(tool, Tool::Hosted { .. } | Tool::Wall { .. })
}

/// What a ghost's edges were built for: the revision, the type, the wall's
/// half thickness and the flips (facing, hand).
type GhostKey = (u64, ElementTypeId, u64, bool, bool);
/// Edges of a ghost, in the opening's own frame (see [`ghost_edges`]).
type Edges = Arc<Vec<(DVec3, DVec3)>>;

/// The ghost of one 3D view, kept while what it was built for stays.
#[derive(Default)]
pub struct Cache {
    ghost: Option<(GhostKey, Edges)>,
}

/// Run the active tool in a 3D view (after the scene is painted).
pub fn handle(ui: &Ui, resp: &Response, painter: &Painter, state: &mut AppState, view_id: ViewId, frame: Frame) {
    match state.tool.clone() {
        Tool::Hosted { category, type_id } => hosted(ui, resp, painter, state, (view_id, frame), category, type_id),
        Tool::Wall { type_id } => wall(ui, resp, painter, state, frame, type_id),
        _ => {}
    }
}

/// Where the ghost of a door, window or niche goes for the pointer.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Aim {
    /// Into the wall under the pointer.
    Wall(InWall),
    /// Off any wall that takes it: standing at `at` (on what is under the
    /// pointer, else on the work plane), facing the eye. A click places
    /// nothing and says why (`why`, a message key).
    Free { at: DVec3, why: &'static str },
}

/// An opening aimed into a wall.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct InWall {
    pub host: ElementId,
    pub placement: Placement,
    /// The face the pointer is on (1 the wall's left, -1 its right), which
    /// the opening faces, as in plans.
    pub side: f64,
    /// The other opening of the wall it lines up with.
    pub guide: Option<Guide>,
}

/// An opening of the wall another one lines up with: where along the wall
/// (`u`, its edge or center lined up) and its bottom and top.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Guide {
    pub u: f64,
    pub z0: f64,
    pub z1: f64,
}

/// The lines across wall `g` at the edges and the centers of its openings
/// and niches: the snap features an opening placed in it lines up with
/// (see [`opening_place::place`]), as plans line openings up with the
/// marks of a drawing.
pub(crate) fn opening_lines(g: &WallGeom) -> CadSnap {
    let reach = g.half + 0.01;
    let lines = spans(g)
        .flat_map(|(u0, u1, _, _)| [u0, (u0 + u1) * 0.5, u1])
        .map(|u| (g.world(u, -reach), g.world(u, reach)))
        .collect();
    CadSnap { lines, ..Default::default() }
}

/// The openings and niches of `g`: `(u0, u1, z0, z1)`.
fn spans(g: &WallGeom) -> impl Iterator<Item = (f64, f64, f64, f64)> + '_ {
    let openings = g.openings.iter().map(|o| (o.u0, o.u1, o.z0, o.z1));
    openings.chain(g.recesses.iter().map(|r| (r.u0, r.u1, r.z0, r.z1)))
}

/// The opening of `g` that `placement` lined up with, if any.
pub(crate) fn lined_up(g: &WallGeom, placement: &Placement) -> Option<Guide> {
    let (u, _) = g.local(placement.snapped?.point);
    spans(g)
        .find(|(u0, u1, _, _)| [*u0, (*u0 + *u1) * 0.5, *u1].iter().any(|x| (x - u).abs() < 1e-6))
        .map(|(_, _, z0, z1)| Guide { u, z0, z1 })
}

/// Where an opening `width` wide goes for the pointer at `cursor`: into the
/// wall under it (a door or window under it stands for its wall), placed
/// as the plan tool places it ([`opening_place::place`]: kept inside the
/// wall, at the typed distances, its center or an edge lined up with those
/// of the wall's other openings within the snap distance); else free on
/// what is under the pointer or on the work plane. `None` when the pointer
/// is on nothing at all.
pub(crate) fn aim(state: &AppState, view_id: ViewId, frame: &Frame, cursor: Pos2, width: f64) -> Option<Aim> {
    let ray = frame.ray(cursor);
    let project = state.project();
    let hit = pick_element(state, view_id, ray);
    let wall = hit.and_then(|(id, p)| {
        let host = project.element(id)?.as_hosted().map_or(id, |h| h.host);
        let w = project.element(host)?.as_wall()?;
        Some((host, w.spline.is_some(), p))
    });
    let Some((host, spline, p)) = wall else {
        let z = state.work_level().map_or(0.0, |l| project.level_elevation(l));
        let at = hit.map(|(_, p)| p).or_else(|| ray_plane_z(ray, z))?;
        return Some(Aim::Free { at, why: "hint-hosted" });
    };
    // Spline walls host nothing yet.
    if spline {
        return Some(Aim::Free { at: p, why: "msg-spline-wall-hosts" });
    }
    let Some(g) = state.session.geom().walls.get(&host) else {
        return Some(Aim::Free { at: p, why: "hint-hosted" });
    };
    let (u, v) = g.local(p.truncate());
    let r = crate::tools::SNAP_PX / frame.ppm_at(p);
    let Some(placement) = opening_place::place(g, width, (u, v), &opening_lines(g), r, &state.typed) else {
        return Some(Aim::Free { at: p, why: "msg-wall-too-short" });
    };
    let guide = lined_up(g, &placement);
    Some(Aim::Wall(InWall { host, placement, side: if v < 0.0 { -1.0 } else { 1.0 }, guide }))
}

/// A click (or Enter after a typed distance) with the opening aimed: it is
/// made in its wall, through the plan tool's commands; else the status bar
/// says why not.
pub(crate) fn click_hosted(state: &mut AppState, category: Category, type_id: ElementTypeId, aim: &Aim) {
    match aim {
        Aim::Wall(w) if w.placement.outside => state.message = t!("msg-opening-past-wall-end"),
        Aim::Wall(w) => {
            let Some(ty) = state.project().element_type(type_id) else { return };
            let sill = crate::tools::hosted_sill(state.hosted_sill, category, ty);
            let flip_hand = state.interaction.flip_hand;
            state.typed.clear();
            let (host, offset, flip_facing) = (w.host, w.placement.offset, w.side < 0.0);
            crate::tools::create_opening(state, category, type_id, host, offset, sill, flip_facing, flip_hand);
        }
        Aim::Free { why, .. } => state.message = crate::i18n::tr(why),
    }
}

/// Doors, windows and niches: the ghost under the pointer, then a click.
fn hosted(
    ui: &Ui,
    resp: &Response,
    painter: &Painter,
    state: &mut AppState,
    (view_id, frame): (ViewId, Frame),
    category: Category,
    type_id: ElementTypeId,
) {
    if resp.hovered() && ui.input(|i| i.key_pressed(egui::Key::Space)) {
        state.interaction.flip_hand = !state.interaction.flip_hand;
    }
    let Some(cursor) = resp.hover_pos() else { return };
    let Some(ty) = state.project().element_type(type_id) else { return };
    let Some(size) = ty.opening_size() else { return };
    let (sill, depth) = (crate::tools::hosted_sill(state.hosted_sill, category, ty), ty.opening_depth());
    let flip_hand = state.interaction.flip_hand;
    let aimed = aim(state, view_id, &frame, cursor, size.0);
    match &aimed {
        Some(Aim::Wall(w)) => {
            let Some(half) = state.session.geom().walls.get(&w.host).map(|g| g.half) else { return };
            let edges = ghost(state, view_id, (category, type_id), size, half, (w.side < 0.0, flip_hand));
            let Some(g) = state.session.geom().walls.get(&w.host) else { return };
            let offset = w.placement.offset;
            let (origin, dir, normal) = g.frame_at(offset);
            let stand = Stand { origin: origin + dir * (offset - size.0 * 0.5), dir, normal, z: g.base_z + sill };
            let faces = Faces { half, side: w.side, depth };
            paint_ghost(painter, &frame, &stand, &edges, size, faces, PREVIEW);
            if let Some(guide) = w.guide {
                paint_guide(painter, &frame, g, w.side, guide, (stand.z, stand.z + size.1));
            }
            // The temporary dimensions on the floor, beside the face the pointer is on.
            let plane = PlaneXf::new(frame, g.base_z, g.world(offset, 0.0).extend(g.base_z));
            opening_place::paint_dimensions(painter, &plane, g, offset, w.side, &state.typed);
            if w.placement.outside {
                crate::tools::label(painter, cursor, t!("msg-opening-past-wall-end"));
            }
        }
        Some(Aim::Free { at, why }) => {
            let edges = ghost(state, view_id, (category, type_id), size, FREE_HALF, (false, flip_hand));
            // Facing the eye.
            let dir = frame.camera.forward().cross(DVec3::Z).truncate().normalize_or(DVec2::X);
            let stand = Stand { origin: at.truncate() - dir * size.0 * 0.5, dir, normal: dir.perp(), z: at.z + sill };
            let faces = Faces { half: FREE_HALF, side: 1.0, depth };
            paint_ghost(painter, &frame, &stand, &edges, size, faces, Color32::GRAY);
            if *why != "hint-hosted" {
                crate::tools::label(painter, cursor, crate::i18n::tr(why));
            }
        }
        None => {}
    }
    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter)) && !state.typed.is_empty();
    if resp.clicked() || enter {
        match aimed {
            Some(aimed) => click_hosted(state, category, type_id, &aimed),
            None => state.message = t!("hint-hosted"),
        }
    }
}

/// The edges of the pieces of an opening (see [`ghost_edges`]), built once
/// per revision, type, wall thickness and flips.
fn ghost(
    state: &mut AppState,
    view_id: ViewId,
    (category, type_id): (Category, ElementTypeId),
    size: (f64, f64),
    half: f64,
    (flip_facing, flip_hand): (bool, bool),
) -> Edges {
    let key = (state.session.doc.revision(), type_id, half.to_bits(), flip_facing, flip_hand);
    if let Some((k, edges)) = state.view3d.get(&view_id).and_then(|v| v.place.ghost.as_ref())
        && *k == key
    {
        return edges.clone();
    }
    let edges = Arc::new(ghost_edges(state.project(), (category, type_id), size, half, (flip_facing, flip_hand)));
    if let Some(v) = state.view3d.get_mut(&view_id) {
        v.place.ghost = Some((key, edges.clone()));
    }
    edges
}

/// The edges of the pieces of an opening of `type_id`, `size` (width,
/// height) in a wall `half` thick on each side, as the model builds them
/// ([`cc_geom::opening_parts`]), in the opening's own frame: `x` along the
/// wall from its start edge, `y` across it to the wall's left, `z` up from
/// its sill.
pub(crate) fn ghost_edges(
    project: &Project,
    (category, type_id): (Category, ElementTypeId),
    (width, height): (f64, f64),
    half: f64,
    (flip_facing, flip_hand): (bool, bool),
) -> Vec<(DVec3, DVec3)> {
    let hosted = cc_core::Hosted { host: ElementId(0), offset: 0.0, sill_height: 0.0, flip_facing, flip_hand };
    let kind = match category {
        Category::Door => ElementKind::Door(hosted),
        Category::Niche => ElementKind::Niche(hosted),
        Category::WallOpening => ElementKind::WallOpening(hosted),
        _ => ElementKind::Window(hosted),
    };
    let element = cc_core::Element {
        id: ElementId(0),
        level: project.levels.first().map_or(LevelId(0), |l| l.id),
        type_id,
        mark: String::new(),
        comments: String::new(),
        kind,
        uid: Default::default(),
        phase_created: Default::default(),
        phase_demolished: None,
        design_option: None,
        paints: Vec::new(),
        plugin_data: Default::default(),
    };
    let mut edges = Vec::new();
    for part in cc_geom::opening_parts(project, &element, width, height, half) {
        if part.void || part.plan_only {
            continue;
        }
        let mut solid = cc_geom::Solid::new(element.id, category, [0, 0, 0]);
        solid.add_part(&part);
        edges.extend(solid.feature_edges().into_iter().flatten());
        if edges.len() > MAX_GHOST_EDGES {
            edges.truncate(MAX_GHOST_EDGES);
            break;
        }
    }
    edges
}

/// Where a ghost stands: the plan point of its start edge on the wall's
/// centerline, the wall's direction and left normal there, and the height
/// of its sill.
#[derive(Debug, Clone, Copy)]
struct Stand {
    origin: DVec2,
    dir: DVec2,
    normal: DVec2,
    z: f64,
}

impl Stand {
    /// The world point of a point of the opening's own frame.
    fn world(&self, p: DVec3) -> DVec3 {
        (self.origin + self.dir * p.x + self.normal * p.y).extend(self.z + p.z)
    }
}

/// The wall faces a ghost's outline is drawn on: both, `half` either side
/// of the centerline, or for a niche (`depth`, its recess) the face `side`
/// and the back of the recess.
#[derive(Debug, Clone, Copy)]
struct Faces {
    half: f64,
    side: f64,
    depth: Option<f64>,
}

impl Faces {
    /// The two `y`s of the outline, and whether it is open between them.
    fn ys(&self) -> [f64; 2] {
        match self.depth {
            Some(d) => [self.side * self.half, self.side * (self.half - d.min(2.0 * self.half))],
            None => [-self.half, self.half],
        }
    }
}

/// The guide of an opening lined up with `guide`: a dashed upright line on
/// the face `side` of `g`, through the other opening and the ghost (from
/// `z0` to `z1`), as plans draw the line an opening lines up with.
fn paint_guide(painter: &Painter, frame: &Frame, g: &WallGeom, side: f64, guide: Guide, (z0, z1): (f64, f64)) {
    let at = g.world(guide.u, side * (g.half + 0.005));
    let (lo, hi) = (guide.z0.min(z0), guide.z1.max(z1));
    let reach = 0.15;
    let Some((a, b)) = frame.segment(at.extend(lo - reach), at.extend(hi + reach)) else { return };
    let stroke = Stroke::new(1.0, crate::tools::TEMP_DIM);
    painter.extend(egui::Shape::dashed_line(&[a, b], stroke, 4.0, 3.0));
    // Where it leaves the opening lined up with, as a guide's origin in plans.
    let mid = (guide.z0 + guide.z1) * 0.5;
    if let Some(c) = frame.screen(at.extend(mid)) {
        painter.circle_stroke(c, 3.0, stroke);
    }
}

/// Draw a ghost: the edges of its pieces and the outline of the hole it
/// makes in the wall (or of a niche's recess).
fn paint_ghost(
    painter: &Painter,
    frame: &Frame,
    stand: &Stand,
    edges: &[(DVec3, DVec3)],
    (width, height): (f64, f64),
    faces: Faces,
    color: Color32,
) {
    let line = |a: DVec3, b: DVec3, w: f32| {
        if let Some((sa, sb)) = frame.segment(stand.world(a), stand.world(b)) {
            painter.line_segment([sa, sb], Stroke::new(w, color));
        }
    };
    for (a, b) in edges {
        line(*a, *b, 1.0);
    }
    let corners = [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)];
    let ys = faces.ys();
    for (i, (x0, z0)) in corners.iter().enumerate() {
        let (x1, z1) = corners[(i + 1) % corners.len()];
        for y in ys {
            line(DVec3::new(*x0, y, *z0), DVec3::new(x1, y, z1), 2.0);
        }
        line(DVec3::new(*x0, ys[0], *z0), DVec3::new(*x0, ys[1], *z0), 1.0);
    }
}

/// The wall tool's point under the pointer at `cursor`: where its ray meets
/// the plane of `level`, snapped as in plans (the level's model points, the
/// acquired ones, angle steps and rounded lengths; Shift keeps the main
/// axis from the chain's anchor), and that plane as the pointer sees it.
pub(crate) fn wall_pick(
    state: &mut AppState,
    frame: &Frame,
    cursor: Pos2,
    level: LevelId,
    shift: bool,
) -> Option<(crate::tools::Snap, PlaneXf)> {
    let z = state.project().level_elevation(level);
    let hit = ray_plane_z(frame.ray(cursor), z)?;
    let plane = PlaneXf::new(*frame, z, hit);
    let anchor = state.interaction.anchor;
    let none = Default::default();
    let s = crate::tools::snap_on_level(state, Some(level), hit.truncate(), anchor, &[], plane.ppm, shift, &none);
    Some((s, plane))
}

/// A click (or Enter after a typed value) of the wall tool at `p`: the
/// chain's first point, else the straight wall from its anchor, made and
/// chained as in plans.
pub(crate) fn wall_click(state: &mut AppState, level: LevelId, type_id: ElementTypeId, p: DVec2) {
    match state.interaction.anchor {
        None => state.interaction.anchor = Some(p),
        Some(a) if a.distance(p) > 0.01 => crate::tools::place_wall_segment(state, level, type_id, a, p),
        Some(_) => {}
    }
}

/// The height the walls drawn reach: the options bar's top level when it
/// is above `z`, else `z` plus the wall height.
fn wall_top(state: &AppState, z: f64) -> f64 {
    match state.wall_top_level.and_then(|l| state.project().level(l)) {
        Some(l) if l.elevation > z + 1e-6 => l.elevation,
        _ => z + state.wall_height,
    }
}

/// Walls: drawn on the work level's plane (see [`AppState::work_level`]),
/// point after point as in plans, with the ghost of the wall and its
/// temporary dimension; the Line mode only (the others draw in plans).
fn wall(ui: &Ui, resp: &Response, painter: &Painter, state: &mut AppState, frame: Frame, type_id: ElementTypeId) {
    // Space swaps the sides of the walls drawn next, as in plans.
    if resp.hovered() && ui.input(|i| i.key_pressed(egui::Key::Space)) {
        state.interaction.wall_flip = !state.interaction.wall_flip;
        state.message = t!("msg-wall-side-flipped");
    }
    if state.wall_mode != WallMode::Line {
        if resp.clicked() {
            state.message = t!("msg-plan-only");
        }
        return;
    }
    let (Some(level), Some(cursor)) = (state.work_level(), resp.hover_pos()) else { return };
    let shift = ui.input(|i| i.modifiers.shift);
    let Some((s, plane)) = wall_pick(state, &frame, cursor, level, shift) else { return };
    crate::tools::draw_snap(painter, &plane, s);
    let mut p = s.point;
    if let Some(a) = state.interaction.anchor {
        if !state.typed.is_empty() {
            p = state.typed.apply(a, p, state.interaction.prev_dir);
        }
        let (center, half) = crate::tools::wall_body(state, type_id);
        paint_wall_ghost(painter, &frame, (a, p), (plane.z, wall_top(state, plane.z)), center, half);
        let side = (center + half).max(0.0);
        crate::tools::temp_dimension(painter, &plane, a, p, state.interaction.prev_dir, Some(&state.typed), side);
    }
    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter)) && !state.typed.is_empty();
    if resp.clicked() || enter {
        wall_click(state, level, type_id, p);
    }
}

/// The ghost of a straight wall drawn from `a` to `b`, from `z0` up to
/// `z1`: its location line and its body, `half` either side of its
/// centerline `center` to the left of the line.
fn paint_wall_ghost(
    painter: &Painter,
    frame: &Frame,
    (a, b): (DVec2, DVec2),
    (z0, z1): (f64, f64),
    center: f64,
    half: f64,
) {
    let line = |p: DVec3, q: DVec3, w: f32| {
        if let Some((sp, sq)) = frame.segment(p, q) {
            painter.line_segment([sp, sq], Stroke::new(w, PREVIEW));
        }
    };
    line(a.extend(z0), b.extend(z0), 1.0);
    let left = (b - a).normalize_or_zero().perp();
    let faces = [center + half, center - half].map(|v| (a + left * v, b + left * v));
    for z in [z0, z1] {
        for (p, q) in faces {
            line(p.extend(z), q.extend(z), 1.5);
        }
        line(faces[0].0.extend(z), faces[1].0.extend(z), 1.5);
        line(faces[0].1.extend(z), faces[1].1.extend(z), 1.5);
    }
    for (p, q) in faces {
        line(p.extend(z0), p.extend(z1), 1.5);
        line(q.extend(z0), q.extend(z1), 1.5);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::CameraState;

    /// A camera looking at `target`, the other settings as the default
    /// camera's (so these tests keep building when the camera gains fields).
    #[allow(clippy::needless_update)]
    fn camera(target: DVec3, yaw_deg: f64, pitch_deg: f64, distance: f64) -> CameraState {
        CameraState { target, yaw_deg, pitch_deg, distance, ..Default::default() }
    }

    /// A project with one wall 8 m long along X from the origin (its left
    /// face toward +Y), and its 3D view.
    fn one_wall() -> (AppState, ViewId, ElementId) {
        let mut state = AppState::new(cc_core::Document::new(cc_core::Project::from_template()));
        let wall = cc_engine::commands::create::WallCreate { start: [0.0, 0.0], end: [8.0, 0.0], ..Default::default() };
        let id = ElementId(state.session.run(wall).unwrap()["id"].as_u64().unwrap());
        state.session.geometry();
        let view = state.project().views_of(cc_core::ViewCategory::ThreeD).next().unwrap().id;
        state.session.view_geometry(view);
        (state, view, id)
    }

    fn geom(state: &AppState, wall: ElementId) -> cc_geom::WallGeom {
        state.session.geom().walls[&wall].clone()
    }

    /// A 3D view looking at `p` along `toward` from a little away and
    /// above; the pointer at the middle of the view points at `p`.
    fn looking_at(p: DVec3, toward: DVec2) -> (Frame, Pos2) {
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let yaw = toward.x.atan2(toward.y).to_degrees();
        let camera = camera(p, yaw, 8.0, 3.0);
        (Frame::new(rect, camera), rect.center())
    }

    /// The point of face `side` of `g` at `u`, 1 m up, and the pointer on it.
    fn on_face(g: &cc_geom::WallGeom, u: f64, side: f64) -> (Frame, Pos2) {
        let p = g.world(u, side * g.half).extend(g.base_z + 1.0);
        looking_at(p, -g.normal_at(u) * side)
    }

    /// Issue #544: the ghost of a window follows the pointer into the wall
    /// under it, on the face the pointer is on, and a click places it there.
    #[test]
    fn openings_follow_the_pointer_into_walls() {
        let (mut state, view, wall) = one_wall();
        let window = state.project().default_type(Category::Window).unwrap();
        let g = geom(&state, wall);
        let (frame, cursor) = on_face(&g, 3.3, -1.0);
        let aimed = aim(&state, view, &frame, cursor, 1.0);
        let Some(Aim::Wall(w)) = aimed else { panic!("aimed into the wall: {aimed:?}") };
        assert_eq!(w.host, wall);
        assert!((w.placement.offset - 3.3).abs() < 1e-3, "{w:?}");
        assert_eq!(w.side, -1.0);
        let before = state.project().elements.len();
        click_hosted(&mut state, Category::Window, window, &Aim::Wall(w));
        assert_eq!(state.project().elements.len(), before + 1, "{}", state.message);
        let new = state.selection.iter().next().copied().unwrap();
        let e = state.project().element(new).unwrap();
        assert!(matches!(&e.kind, ElementKind::Window(h) if h.host == wall && h.flip_facing));
        // Over the window just placed the wall is still aimed into.
        state.session.view_geometry(view);
        let (frame, cursor) = on_face(&geom(&state, wall), 3.3, 1.0);
        assert!(matches!(aim(&state, view, &frame, cursor, 1.0), Some(Aim::Wall(w)) if w.host == wall));
    }

    /// Issue #544: the opening placed lines up with the center or the edges
    /// of the wall's other openings near the pointer, and says which one.
    #[test]
    fn openings_line_up_with_the_others_in_the_wall() {
        let (mut state, view, wall) = one_wall();
        let args =
            cc_engine::commands::create::HostedArgs { wall: Some(wall.0), offset: Some(2.0), ..Default::default() };
        state.session.run(cc_engine::commands::create::WindowCreate { args }).unwrap();
        state.session.view_geometry(view);
        let g = geom(&state, wall);
        let o = g.openings.first().cloned().unwrap();
        // The lines across the wall at its edges and center.
        let us: Vec<f64> = opening_lines(&g).lines.iter().map(|(a, b)| g.local((*a + *b) * 0.5).0).collect();
        let expected = [o.u0, (o.u0 + o.u1) * 0.5, o.u1];
        assert!(us.iter().zip(expected).all(|(u, e)| (u - e).abs() < 1e-9), "{us:?}");
        // An opening aimed a little beside the window's center lines up with it.
        let (frame, cursor) = on_face(&g, 2.03, -1.0);
        let Some(Aim::Wall(w)) = aim(&state, view, &frame, cursor, 0.7) else { panic!("aimed into the wall") };
        assert!((w.placement.offset - 2.0).abs() < 1e-9, "{w:?}");
        let guide = w.guide.expect("the window it lines up with");
        assert!((guide.u - 2.0).abs() < 1e-9 && guide.z0 == o.z0 && guide.z1 == o.z1, "{guide:?}");
        // Its edge lines up with the window's edge.
        let (frame, cursor) = on_face(&g, o.u1 + 0.35 + 0.02, -1.0);
        let Some(Aim::Wall(w)) = aim(&state, view, &frame, cursor, 0.7) else { panic!("aimed into the wall") };
        assert!((w.placement.offset - (o.u1 + 0.35)).abs() < 1e-9, "{w:?}");
        assert!(w.guide.is_some_and(|g| (g.u - o.u1).abs() < 1e-9));
        // Away from it, the pointer is followed and nothing is lined up.
        let (frame, cursor) = on_face(&g, 5.5, -1.0);
        let Some(Aim::Wall(w)) = aim(&state, view, &frame, cursor, 0.7) else { panic!("aimed into the wall") };
        assert!((w.placement.offset - 5.5).abs() < 1e-3 && w.guide.is_none(), "{w:?}");
    }

    /// Off any wall the ghost stands free (on the work plane when nothing is
    /// under the pointer), and a click places nothing.
    #[test]
    fn off_walls_the_ghost_is_free_and_nothing_is_placed() {
        let (mut state, view, _) = one_wall();
        let door = state.project().default_type(Category::Door).unwrap();
        // Looking down at the ground away from the wall.
        let z = state.work_level().map_or(0.0, |l| state.project().level_elevation(l));
        let ground = DVec3::new(4.0, -6.0, z);
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let camera = camera(ground, 0.0, 60.0, 5.0);
        let frame = Frame::new(rect, camera);
        let aimed = aim(&state, view, &frame, rect.center(), 0.9).unwrap();
        let Aim::Free { at, why } = aimed.clone() else { panic!("{aimed:?}") };
        assert!(at.distance(ground) < 1e-3, "{at}");
        assert_eq!(why, "hint-hosted");
        let before = state.project().elements.len();
        click_hosted(&mut state, Category::Door, door, &aimed);
        assert_eq!(state.project().elements.len(), before);
        assert_eq!(state.message, t!("hint-hosted"));
    }

    /// Issue #304: the Niche tool places niches in the face of the wall the
    /// pointer is on.
    #[test]
    fn the_niche_tool_places_niches_in_the_face_aimed_at() {
        let (mut state, view, wall) = one_wall();
        crate::actions::activate_category_tool(&mut state, Category::Niche);
        let niche = state.project().default_type(Category::Niche).expect("a niche type");
        let tool = state.tool.clone();
        assert!(matches!(tool, Tool::Hosted { category: Category::Niche, type_id } if type_id == niche));
        assert_eq!(tool.key(), "tool-niche");
        let width = state.project().element_type(niche).and_then(|t| t.opening_size()).unwrap().0;
        for (u, side) in [(2.0, 1.0), (6.0, -1.0)] {
            state.session.view_geometry(view);
            let (frame, cursor) = on_face(&geom(&state, wall), u, side);
            let aimed = aim(&state, view, &frame, cursor, width).unwrap();
            let before = state.project().elements.len();
            click_hosted(&mut state, Category::Niche, niche, &aimed);
            assert_eq!(state.project().elements.len(), before + 1, "{aimed:?}");
            let new = state.selection.iter().next().copied().unwrap();
            let e = state.project().element(new).unwrap();
            assert!(matches!(&e.kind, ElementKind::Niche(h) if h.host == wall && h.flip_facing == (side < 0.0)));
        }
        // The wall is recessed, not opened, by them.
        let after = &state.session.geometry().walls[&wall];
        assert!(after.openings.is_empty());
        assert_eq!(after.recesses.len(), 2);
    }

    /// The ghost is the opening's pieces, as the model builds them, about
    /// its outline in the wall.
    #[test]
    fn ghosts_are_the_pieces_of_the_opening() {
        let (state, _, _) = one_wall();
        let door = state.project().default_type(Category::Door).unwrap();
        let (w, h) = state.project().element_type(door).and_then(|t| t.opening_size()).unwrap();
        let edges = ghost_edges(state.project(), (Category::Door, door), (w, h), 0.1, (false, false));
        assert!(!edges.is_empty());
        let points = edges.iter().flat_map(|(a, b)| [*a, *b]);
        let (lo, hi) = points.fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(lo, hi), p| (lo.min(p), hi.max(p)));
        assert!(((lo.x + hi.x) * 0.5 - w * 0.5).abs() < 0.05, "centered in the opening: {lo} {hi}");
        assert!(lo.z.abs() < 0.1 && (hi.z - h).abs() < 0.2, "from the sill to the head: {lo} {hi}");
        // A niche's outline runs from its face to the back of its recess.
        let faces = Faces { half: 0.1, side: -1.0, depth: Some(0.05) };
        assert_eq!(faces.ys(), [-0.1, -0.05]);
        assert_eq!(Faces { depth: None, ..faces }.ys(), [-0.1, 0.1]);
    }

    /// Issue #544: the wall tool picks its points on the work level's plane
    /// in a 3D view, snapped as in plans, and makes chained walls through
    /// the plan tool's command.
    #[test]
    fn walls_are_drawn_on_the_work_plane() {
        let (mut state, view, first) = one_wall();
        state.active_view = Some(view);
        let wall_type = state.project().default_type(Category::Wall).unwrap();
        state.set_tool(Tool::Wall { type_id: wall_type });
        let level = state.work_level().unwrap();
        assert_eq!(Some(level), state.project().levels.first().map(|l| l.id), "no plan was active yet");
        let z = state.project().level_elevation(level);
        // Looking down at a free spot away from the wall.
        let spot = DVec3::new(3.0, -5.0, z);
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let frame = Frame::new(rect, camera(spot, 20.0, 50.0, 12.0));
        let (s, plane) = wall_pick(&mut state, &frame, rect.center(), level, false).unwrap();
        assert!((plane.z - z).abs() < 1e-9);
        // A free point, rounded to the zoom's step, where the ray meets the plane.
        assert!(s.is_free() && s.point.distance(spot.truncate()) < 0.3, "{:?}", s.point);
        let a = s.point;
        let b = a + DVec2::new(4.0, 0.0);
        let before = state.project().elements.len();
        wall_click(&mut state, level, wall_type, a);
        assert_eq!(state.project().elements.len(), before, "the first point makes nothing");
        wall_click(&mut state, level, wall_type, b);
        wall_click(&mut state, level, wall_type, b + DVec2::new(0.0, 3.0));
        assert_eq!(state.project().elements.len(), before + 2, "{}", state.message);
        let made = |p: DVec2, q: DVec2| {
            state.project().elements.values().any(|e| {
                e.level == level && e.as_wall().is_some_and(|w| w.start.distance(p) < 1e-9 && w.end.distance(q) < 1e-9)
            })
        };
        assert!(made(a, b) && made(b, b + DVec2::new(0.0, 3.0)));
        assert_eq!(state.interaction.anchor, Some(b + DVec2::new(0.0, 3.0)), "the chain goes on");
        // Near the end of a wall on screen, the point snaps to it.
        state.session.view_geometry(view);
        let start = state.project().element(first).and_then(|e| e.as_wall()).unwrap().start;
        let near = frame.screen(start.extend(z)).unwrap() + egui::vec2(1.0, -1.0);
        let (s, _) = wall_pick(&mut state, &frame, near, level, false).unwrap();
        assert!(s.point.distance(start) < 1e-9, "{:?} for {start}", s.point);
    }

    /// The work level is the active plan's, then that of the plan last active.
    #[test]
    fn the_work_level_is_the_last_plan_s() {
        let (mut state, view, _) = one_wall();
        let plans: Vec<(ViewId, LevelId)> =
            state.project().views.values().filter_map(|v| v.level().map(|l| (v.id, l))).collect();
        let (plan, level) = *plans.last().unwrap();
        state.active_view = Some(plan);
        state.sync();
        assert_eq!(state.work_level(), Some(level));
        state.active_view = Some(view);
        state.sync();
        assert_eq!(state.active_level(), None);
        assert_eq!(state.work_level(), Some(level));
    }
}
