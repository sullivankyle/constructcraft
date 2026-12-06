//! A dimension's text dragged off its spot: `text_offset`, set through
//! `element_set`, moves the drawn value, refuses bad moves, is cleared with
//! `null` and is kept in the file.

// Test helpers outside #[test] functions may fail loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use cc_engine::Session;
use cc_views::Prim;
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, args: Value) -> Value {
    s.execute(name, args).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

/// Where the value of dimension `id` is drawn in `view`.
fn text_at(s: &mut Session, view: u64, id: u64) -> [f64; 2] {
    let d = s.drawing(cc_core::ViewId(view)).unwrap();
    d.prims
        .iter()
        .filter(|p| p.element().is_some_and(|e| e.0 == id))
        .find_map(|p| if let Prim::Text { pos, .. } = p { Some([pos.x, pos.y]) } else { None })
        .unwrap()
}

#[test]
fn dragged_dimension_text_moves_and_is_kept() {
    let mut s = Session::default();
    let plan = run(&mut s, "views_list", json!({"category": "floor_plan"}))[0]["id"].as_u64().unwrap();
    let dim = run(&mut s, "dimension_create", json!({"view": plan, "a": [0.0, 0.0], "b": [4.0, 0.0], "offset": 1.0}));
    let id = dim["id"].as_u64().unwrap();
    let home = text_at(&mut s, plan, id);

    run(&mut s, "element_set", json!({"id": id, "params": {"text_offset": [0.5, 1.5]}}));
    let moved = text_at(&mut s, plan, id);
    assert!((moved[0] - home[0] - 0.5).abs() < 1e-9 && (moved[1] - home[1] - 1.5).abs() < 1e-9, "{moved:?}");

    // A move too far is refused and changes nothing.
    let before = run(&mut s, "element_get", json!({"id": id}));
    assert!(s.execute("element_set", json!({"id": id, "params": {"text_offset": [1.0e6, 0.0]}})).is_err());
    assert_eq!(run(&mut s, "element_get", json!({"id": id})), before);

    // Saved and read back.
    let path = std::env::temp_dir().join(format!("ccad-dimension-drag-{}.ccad", std::process::id()));
    run(&mut s, "project_save", json!({"path": path}));
    let mut t = Session::default();
    run(&mut t, "project_open", json!({"path": path}));
    let _ = std::fs::remove_file(&path);
    assert_eq!(text_at(&mut t, plan, id), moved);

    // null puts it back.
    run(&mut s, "element_set", json!({"id": id, "params": {"text_offset": null}}));
    assert_eq!(text_at(&mut s, plan, id), home);
}
