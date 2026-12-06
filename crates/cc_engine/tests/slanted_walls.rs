//! Slanted walls (issue #546): a wall whose whole body leans by an angle
//! from the vertical about its base.

// Test helpers outside #[test] functions may fail loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use cc_core::wall_slant::CrossSection;
use cc_core::{ElementId, ViewId, Wall};
use cc_engine::{ErrorCode, Session};
use cc_views::Prim;
use glam::DVec3;
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, args: Value) -> Value {
    s.execute(name, args).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn refused(s: &mut Session, name: &str, args: Value) -> String {
    let e = s.execute(name, args).map(|v| panic!("{name} should fail, gave {v}")).unwrap_err();
    assert_eq!(e.code, ErrorCode::InvalidArguments, "{}", e.message);
    e.message
}

fn id(v: &Value) -> u64 {
    v["id"].as_u64().unwrap_or_else(|| panic!("no id in {v}"))
}

fn derived(s: &mut Session, id: u64) -> Value {
    run(s, "element_get", json!({"id": id}))["derived"].clone()
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("not a number: {v}"))
}

fn close(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() < 1e-6, "{what}: {a} vs {b}");
}

fn wall(s: &Session, id: u64) -> Wall {
    s.project().element(ElementId(id)).and_then(|e| e.as_wall()).cloned().unwrap()
}

/// A wall 6 m long and 3 m high along +x from the origin, leaning `angle` degrees.
fn slanted(s: &mut Session, angle: f64) -> u64 {
    id(&run(s, "wall_create", json!({"start": [0, 0], "end": [6, 0], "height": 3.0, "slant_angle": angle})))
}

/// The bounds of the solids of element `id`.
fn bounds(s: &mut Session, id: u64) -> (DVec3, DVec3) {
    let g = s.geometry();
    let points = || g.solids.iter().filter(|x| x.element.0 == id).flat_map(|x| x.faces.iter().flat_map(|f| &f.verts));
    let lo = points().fold(DVec3::splat(f64::INFINITY), |a, p| a.min(*p));
    let hi = points().fold(DVec3::splat(f64::NEG_INFINITY), |a, p| a.max(*p));
    (lo, hi)
}

#[test]
fn a_slanted_wall_leans_and_keeps_its_volume() {
    let mut s = Session::default();
    let upright = id(&run(&mut s, "wall_create", json!({"start": [0, 5], "end": [6, 5], "height": 3.0})));
    let w = slanted(&mut s, 20.0);
    assert_eq!(wall(&s, w).cross_section, CrossSection::Slanted);
    let d = derived(&mut s, w);
    let t = num(&d["thickness"]);
    let k = 20f64.to_radians().tan();
    // A shear: the volume is the upright wall's, its top stands out 3 tan(20°).
    close(num(&d["volume"]), 6.0 * 3.0 * t, "analytic volume");
    close(num(&d["volume"]), num(&derived(&mut s, upright)["volume"]), "as the upright wall");
    close(num(&d["slant"]["angle"]), 20.0, "angle");
    close(num(&d["slant"]["offset"]), 3.0 * k, "offset of the top");
    close(num(&d["slant"]["normal_thickness"]), t * 20f64.to_radians().cos(), "thickness square to the faces");
    let mesh: f64 = s.geometry().solids.iter().filter(|x| x.element.0 == w).map(|x| x.volume()).sum();
    close(mesh, 6.0 * 3.0 * t, "the mesh's volume");
    // Positive leans toward the exterior (left, +y here) face.
    let (lo, hi) = bounds(&mut s, w);
    close(lo.y, -t / 2.0, "the foot of the right face");
    close(hi.y, t / 2.0 + 3.0 * k, "the top of the left face");
    // The faces lean: a point at mid height lies inside, one at the base's place does not.
    let g = s.geometry().walls[&ElementId(w)].clone();
    close(g.slant, k, "the wall's geometry leans");
    // Negative leans the other way.
    let other = id(&run(
        &mut s,
        "wall_create",
        json!({"start": [0, -5], "end": [6, -5], "height": 3.0, "cross_section": "Slanted", "slant_angle": -20.0}),
    ));
    let (lo, _) = bounds(&mut s, other);
    close(lo.y, -5.0 - t / 2.0 - 3.0 * k, "leaning toward the interior face");
}

#[test]
fn plans_cut_the_wall_where_it_stands_at_the_cut_height() {
    let mut s = Session::default();
    let w = slanted(&mut s, 30.0);
    let t = num(&derived(&mut s, w)["thickness"]);
    let view = run(&mut s, "views_list", json!({"category": "floor_plan"}))[0]["id"].as_u64().unwrap();
    let cut = match &s.project().view(ViewId(view)).unwrap().kind {
        cc_core::ViewKind::FloorPlan { cut_height, .. } => *cut_height,
        other => panic!("{other:?}"),
    };
    let d = s.drawing(ViewId(view)).unwrap();
    let mine = |e: &Option<ElementId>| e.is_some_and(|e| e.0 == w);
    let ys: Vec<f64> = d
        .prims
        .iter()
        .filter_map(|p| match p {
            Prim::Fill { pts, element, cut: true, .. } if mine(element) => Some(pts),
            _ => None,
        })
        .flat_map(|pts| pts.iter().map(|p| p.y))
        .collect();
    assert!(!ys.is_empty(), "the wall is cut");
    let shift = cut * 30f64.to_radians().tan();
    let lo = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    close(lo, -t / 2.0 + shift, "the cut's right face");
    close(hi, t / 2.0 + shift, "the cut's left face");
    // Its foot below the cut, where it leans out, is seen as projection.
    let foot = d.prims.iter().any(|p| {
        matches!(p, Prim::Line { a, b, style: cc_views::LineStyle::Projection, element, .. }
            if mine(element) && (a.y + t / 2.0).abs() < 1e-6 && (b.y + t / 2.0).abs() < 1e-6)
    });
    assert!(foot, "the foot of the face that turns up is drawn");
}

#[test]
fn doors_and_windows_lean_with_the_wall() {
    let mut s = Session::default();
    let w = slanted(&mut s, 15.0);
    let k = 15f64.to_radians().tan();
    let t = num(&derived(&mut s, w)["thickness"]);
    let window = id(&run(&mut s, "window_create", json!({"wall": w, "offset": 3.0})));
    let g = s.geometry().walls[&ElementId(w)].clone();
    let o = g.openings.iter().find(|o| o.element.0 == window).cloned().unwrap();
    // The opening goes through the leaning body: the volume loses the opening's box, sheared.
    let area = (o.u1 - o.u0) * (o.z1 - o.z0);
    close(num(&derived(&mut s, w)["volume"]), (18.0 - area) * t, "less the opening");
    let mesh: f64 = s.geometry().solids.iter().filter(|x| x.element.0 == w).map(|x| x.volume()).sum();
    close(mesh, (18.0 - area) * t, "the mesh's volume");
    // The window's pieces moved with the wall at their heights.
    let (lo, hi) = bounds(&mut s, window);
    assert!(lo.y > -t / 2.0 - 0.05 + o.z0 * k - 1e-6, "the window's foot leans: {lo}");
    assert!(hi.y > t / 2.0 + o.z0 * k - 0.05, "the window's head leans: {hi}");
    assert!(hi.y <= t / 2.0 + o.z1 * k + 0.1, "within the wall: {hi}");
}

#[test]
fn element_set_slants_and_straightens_a_wall() {
    let mut s = Session::default();
    let w = id(&run(&mut s, "wall_create", json!({"start": [0, 0], "end": [6, 0], "height": 3.0})));
    run(&mut s, "element_set", json!({"id": w, "params": {"cross_section": "Slanted", "slant_angle": 10.0}}));
    assert!(wall(&s, w).is_slanted());
    let got = run(&mut s, "element_get", json!({"id": w}));
    assert_eq!(got["params"]["cross_section"], json!("Slanted"), "{got}");
    close(num(&got["params"]["slant_angle"]), 10.0, "angle");
    run(&mut s, "element_set", json!({"id": w, "params": {"cross_section": "Vertical"}}));
    assert!(!wall(&s, w).is_slanted());
    assert!(derived(&mut s, w).get("slant").is_none());
    run(&mut s, "undo", json!({}));
    assert!(wall(&s, w).is_slanted());
    // Past the limit.
    let m = refused(&mut s, "element_set", json!({"id": w, "params": {"slant_angle": 80.0}}));
    assert!(m.contains("75"), "{m}");
    refused(&mut s, "wall_create", json!({"start": [0, 3], "end": [6, 3], "slant_angle": -76.0}));
    refused(&mut s, "wall_create", json!({"start": [0, 3], "end": [6, 3], "cross_section": "Tapered"}));
}

#[test]
fn curved_curtain_profiled_and_attached_walls_stand_upright() {
    let mut s = Session::default();
    // Arcs and splines.
    refused(&mut s, "wall_create", json!({"start": [0, 0], "end": [6, 0], "bulge": 0.3, "slant_angle": 10.0}));
    refused(&mut s, "wall_create", json!({"start": [0, 0], "end": [6, 0], "through": [[3, 1]], "slant_angle": 10.0}));
    // Curtain walls.
    let curtain = id(&run(&mut s, "curtain_type_create", json!({"name": "Glass"})));
    refused(&mut s, "wall_create", json!({"start": [0, 0], "end": [6, 0], "type": curtain, "slant_angle": 10.0}));
    let w = slanted(&mut s, 10.0);
    refused(&mut s, "element_set", json!({"id": w, "type": curtain}));
    // Profiles and attached tops.
    refused(&mut s, "wall_profile_slope", json!({"wall": w, "top_end": 2.0}));
    let floor = id(&run(
        &mut s,
        "floor_create",
        json!({"boundary": [[-2, -4], [12, -4], [12, 8], [-2, 8]], "height_offset": 3.2}),
    ));
    refused(&mut s, "wall_attach", json!({"ids": [w], "top": floor}));
    refused(&mut s, "element_set", json!({"id": w, "params": {"attach_top": floor}}));
    // Reinforcement and framing.
    refused(&mut s, "wall_rebar_create", json!({"walls": [w]}));
    refused(&mut s, "wall_framing_create", json!({"walls": [w]}));
    // An upright wall with a profile does not become slanted.
    let p = id(&run(&mut s, "wall_create", json!({"start": [0, 3], "end": [6, 3], "height": 3.0})));
    run(&mut s, "wall_profile_slope", json!({"wall": p, "top_end": 2.0}));
    refused(&mut s, "element_set", json!({"id": p, "params": {"cross_section": "Slanted", "slant_angle": 5.0}}));
}

#[test]
fn flipping_keeps_the_lean_in_the_world() {
    let mut s = Session::default();
    let w = slanted(&mut s, 12.0);
    let before = bounds(&mut s, w);
    run(&mut s, "wall_flip", json!({"walls": [w]}));
    close(wall(&s, w).slant_angle, -12.0, "the angle changes sign");
    let after = bounds(&mut s, w);
    assert!(before.0.distance(after.0) < 1e-6 && before.1.distance(after.1) < 1e-6, "{before:?} {after:?}");
}

#[test]
fn a_bad_angle_in_a_file_is_repaired_on_opening() {
    let mut s = Session::default();
    let w = slanted(&mut s, 10.0);
    let mut p = s.doc.project.clone();
    if let Some(cc_core::ElementKind::Wall(wall)) = p.elements.get_mut(&ElementId(w)).map(|e| &mut e.kind) {
        wall.slant_angle = 300.0;
        wall.bulge = 0.2;
    }
    let dir = std::env::temp_dir().join(format!("ccad-slanted-wall-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("damaged.ccad");
    std::fs::write(&path, cc_core::to_ron(&p).unwrap()).unwrap();
    let out = run(&mut s, "project_open", json!({"path": path}));
    assert!(out["repairs"].as_u64().unwrap() >= 2, "{out}");
    let back = wall(&s, w);
    assert_eq!(back.slant_angle, 0.0);
    assert_eq!(back.cross_section, CrossSection::Vertical);
}
