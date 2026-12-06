//! Columns and beams follow the view's detail level outside plans too:
//! sections and 3D views draw a steel profile with its fillets at fine,
//! with square corners at medium and as its bounding box at coarse.

// Test helpers outside #[test] functions may fail loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use cc_core::{DetailLevel, ElementId};
use cc_engine::Session;
use cc_views::Prim;
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, args: Value) -> Value {
    s.execute(name, args).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

/// The most points of a cut fill of element `id` in `view`.
fn cut_points(s: &mut Session, view: u64, id: u64) -> usize {
    let d = s.drawing(cc_core::ViewId(view)).unwrap();
    d.prims
        .iter()
        .filter_map(|p| match p {
            Prim::Fill { pts, element: Some(e), .. } if e.0 == id => Some(pts.len()),
            _ => None,
        })
        .max()
        .unwrap_or(0)
}

#[test]
fn sections_and_3d_draw_members_at_the_views_detail_level() {
    let mut s = Session::default();
    run(&mut s, "profile_import", json!({"series": "W", "designations": ["W310x38,7"]}));
    let beam_type =
        run(&mut s, "profile_type_create", json!({"category": "beam", "profile": "W310x38,7"}))["id"].clone();
    let column_type =
        run(&mut s, "profile_type_create", json!({"category": "column", "profile": "W310x38,7"}))["id"].clone();
    let beam = run(&mut s, "beam_create", json!({"start": [0.0, 0.0], "end": [6.0, 0.0], "type": beam_type}))["id"]
        .as_u64()
        .unwrap();
    let column =
        run(&mut s, "column_create", json!({"position": [10.0, 0.0], "type": column_type}))["id"].as_u64().unwrap();
    let section = run(&mut s, "view_create", json!({"kind": "section", "start": [3.0, -2.0], "end": [3.0, 2.0]}))["id"]
        .as_u64()
        .unwrap();
    let mut points = Vec::new();
    for detail in ["fine", "medium", "coarse"] {
        run(&mut s, "view_set", json!({"view": section, "detail": detail}));
        points.push(cut_points(&mut s, section, beam));
    }
    // Fillets (arcs as chords), then the twelve corners of an I, then its box.
    assert!(points[0] > 12, "{points:?}");
    assert_eq!(points[1..], [12, 4], "{points:?}");

    // Each level shows one body per member; the element's body is the fine one, the others are drawn only.
    let geom = s.geometry();
    for id in [beam, column] {
        let bodies: Vec<_> = geom.solids.iter().filter(|b| b.element == ElementId(id)).collect();
        assert_eq!(bodies.len(), 3, "element {id}");
        assert!(bodies[0].detail.shows(DetailLevel::Fine) && !bodies[0].detail.shows(DetailLevel::Medium));
        assert!(!bodies[0].secondary && bodies[1..].iter().all(|b| b.secondary));
        assert_eq!(geom.body_of(ElementId(id)).count(), 1);
        assert!(!bodies[0].secondary && bodies[1..].iter().all(|b| b.secondary));
        assert_eq!(geom.body_of(ElementId(id)).count(), 1);
        for level in [DetailLevel::Coarse, DetailLevel::Medium, DetailLevel::Fine] {
            assert_eq!(bodies.iter().filter(|b| b.detail.shows(level)).count(), 1, "{level:?}");
        }
    }
    // The volume stays the fine section's.
    let volume = run(&mut s, "element_get", json!({"id": beam}))["derived"]["volume"].as_f64().unwrap();
    let area = 0.004_95; // W310x38,7: 49,5 cm²
    assert!((volume / 6.0 - area).abs() / area < 0.05, "{volume}");
}

#[test]
fn a_rectangular_member_keeps_one_body() {
    let mut s = Session::default();
    let beam = run(&mut s, "beam_create", json!({"start": [0.0, 0.0], "end": [4.0, 0.0]}))["id"].as_u64().unwrap();
    let geom = s.geometry();
    let bodies: Vec<_> = geom.solids.iter().filter(|b| b.element == ElementId(beam)).collect();
    assert_eq!(bodies.len(), 1);
    assert!(bodies[0].detail.is_all());
}
