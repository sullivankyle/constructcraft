//! Moving a viewport on its own sheet with `sheet_place_view`
//! `move_from_sheet`, keeping its place in the sheet's order.

// Test helpers outside #[test] functions may fail loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use cc_core::{ViewId, ViewKind};
use cc_engine::{ErrorCode, Session};
use glam::DVec2;
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, args: Value) -> Value {
    s.execute(name, args).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn id(v: &Value) -> u64 {
    v["id"].as_u64().unwrap()
}

/// The views on `sheet` with their centers, in order.
fn placed(s: &Session, sheet: u64) -> Vec<(u64, DVec2)> {
    match s.project().view(ViewId(sheet)).map(|v| &v.kind) {
        Some(ViewKind::Sheet { viewports, .. }) => viewports.iter().map(|vp| (vp.view.0, vp.center)).collect(),
        _ => panic!("not a sheet"),
    }
}

#[test]
fn a_viewport_moves_on_its_own_sheet() {
    let mut s = Session::default();
    let a = id(&run(&mut s, "view_create", json!({"kind": "drafting", "name": "A"})));
    let b = id(&run(&mut s, "view_create", json!({"kind": "drafting", "name": "B"})));
    let sheet = id(&run(&mut s, "view_create", json!({"kind": "sheet"})));
    run(&mut s, "sheet_place_view", json!({"sheet": sheet, "view": a, "center": [100.0, 100.0]}));
    run(&mut s, "sheet_place_view", json!({"sheet": sheet, "view": b, "center": [200.0, 100.0]}));
    // Without move_from_sheet, placing it again is still refused.
    let again = json!({"sheet": sheet, "view": a, "center": [150.0, 50.0]});
    assert_eq!(s.execute("sheet_place_view", again).unwrap_err().code, ErrorCode::Rejected);
    // With it, the viewport moves and keeps its place (first, drawing 1).
    run(
        &mut s,
        "sheet_place_view",
        json!({"sheet": sheet, "view": a, "center": [150.0, 50.0], "move_from_sheet": true}),
    );
    assert_eq!(placed(&s, sheet), vec![(a, DVec2::new(150.0, 50.0)), (b, DVec2::new(200.0, 100.0))]);
    // One undo puts it back; a move needs a center.
    run(&mut s, "undo", json!({}));
    assert_eq!(placed(&s, sheet)[0], (a, DVec2::new(100.0, 100.0)));
    let no_center = json!({"sheet": sheet, "view": a, "move_from_sheet": true});
    assert_eq!(s.execute("sheet_place_view", no_center).unwrap_err().code, ErrorCode::Rejected);
}
