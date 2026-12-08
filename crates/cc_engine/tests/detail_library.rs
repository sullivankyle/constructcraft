//! The detail components shipped in `library/detail`: a break line and a
//! section cut marker load from their files and draw as expected.

// Test helpers outside #[test] functions may fail loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use cc_engine::Session;
use cc_views::Prim;
use glam::DVec2;
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, args: Value) -> Value {
    s.execute(name, args).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn library(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../library/detail").join(name)
}

/// The points of the lines element `id` draws in `view`.
fn points_of(s: &mut Session, view: u64, id: u64) -> Vec<DVec2> {
    let d = s.drawing(cc_core::ViewId(view)).unwrap();
    d.prims
        .iter()
        .filter_map(|p| match p {
            Prim::Line { a, b, element: Some(e), .. } if e.0 == id => Some([*a, *b]),
            _ => None,
        })
        .flatten()
        .collect()
}

fn extent(points: &[DVec2]) -> (DVec2, DVec2) {
    let min = points.iter().fold(DVec2::splat(f64::MAX), |m, p| m.min(*p));
    let max = points.iter().fold(DVec2::splat(f64::MIN), |m, p| m.max(*p));
    (min, max)
}

#[test]
fn the_library_break_line_and_cut_marker_load_and_draw() {
    let mut s = Session::default();
    let view = run(&mut s, "view_create", json!({"kind": "drafting", "name": "Detail 1"}))["id"].as_u64().unwrap();
    for file in ["Break Line.ccomp", "Section Cut Marker.ccomp"] {
        run(&mut s, "component_load", json!({"path": library(file)}));
    }

    // The break line: a zig-zag in the middle of a line Length long, centered on its point.
    let place = json!({"view": view, "type": "Break Line", "position": [2.0, 1.0]});
    let line = run(&mut s, "detail_component_place", place)["id"].as_u64().unwrap();
    let points = points_of(&mut s, view, line);
    assert_eq!(points.len(), 10, "five segments: {points:?}");
    let (min, max) = extent(&points);
    assert!((min - DVec2::new(1.5, 0.95)).length() < 1e-9 && (max - DVec2::new(2.5, 1.05)).length() < 1e-9);
    // Its Length and Zig are the element's own.
    run(&mut s, "element_set", json!({"id": line, "params": {"overrides": {"Length": 3.0, "Zig": 0.2}}}));
    let (min, max) = extent(&points_of(&mut s, view, line));
    assert!((min - DVec2::new(0.5, 0.9)).length() < 1e-9 && (max - DVec2::new(3.5, 1.1)).length() < 1e-9);

    // The cut marker: a filled triangle pointing down at its point, under the letter.
    let place = json!({"view": view, "type": "Section Cut Marker", "position": [0.0, 0.0]});
    let marker = run(&mut s, "detail_component_place", place)["id"].as_u64().unwrap();
    let d = s.drawing(cc_core::ViewId(view)).unwrap();
    let mine = |e: &Option<cc_core::ElementId>| e.is_some_and(|e| e.0 == marker);
    let fill = d.prims.iter().find_map(|p| match p {
        Prim::Fill { pts, element, .. } if mine(element) => Some(pts.clone()),
        _ => None,
    });
    let fill = fill.expect("a filled triangle");
    assert!(fill.len() >= 3);
    let (min, max) = extent(&fill);
    assert!(min.y.abs() < 1e-9 && max.y > 0.0, "the point is at the bottom: {fill:?}");
    let letter = d.prims.iter().find_map(|p| match p {
        Prim::Text { text, pos, element, .. } if mine(element) => Some((text.clone(), *pos)),
        _ => None,
    });
    let (text, pos) = letter.expect("the letter");
    assert_eq!(text, "A");
    assert!(pos.y > max.y, "the letter is above the triangle");
}
