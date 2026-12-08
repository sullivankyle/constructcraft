//! Feet and inches with no zero feet (`3"`, not `0'-3"`): `units_set`
//! turns on `feet_inches_drop_zero_feet`, and dimensions and level heads
//! write lengths under a foot in inches alone.

// Test helpers outside #[test] functions may fail loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use cc_core::ViewId;
use cc_engine::Session;
use cc_views::Prim;
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, args: Value) -> Value {
    s.execute(name, args).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn texts(s: &mut Session, view: ViewId) -> Vec<String> {
    let d = s.drawing(view).unwrap();
    d.prims
        .iter()
        .filter_map(|p| match p {
            Prim::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn dimensions_and_level_heads_drop_zero_feet() {
    let mut s = Session::default();
    let plan = ViewId(run(&mut s, "views_list", json!({"category": "floor_plan"}))[0]["id"].as_u64().unwrap());
    let elevation = ViewId(run(&mut s, "views_list", json!({"category": "elevation"}))[0]["id"].as_u64().unwrap());
    let ground = s.project().levels.iter().map(|l| l.elevation).fold(f64::INFINITY, f64::min);
    assert!(ground.abs() < 1e-9, "the default project has a level at 0");
    run(&mut s, "dimension_create", json!({"view": plan.0, "a": [0.0, 0.0], "b": [0.0762, 0.0], "offset": 1.0}));

    // Off by default: zero feet are written.
    run(&mut s, "units_set", json!({"preset": "imperial"}));
    assert_eq!(run(&mut s, "units_get", json!({}))["feet_inches_drop_zero_feet"], false);
    assert!(texts(&mut s, plan).iter().any(|t| t == "0'-3\""));
    assert!(texts(&mut s, elevation).iter().any(|t| t.ends_with("0'-0\"")));

    run(&mut s, "units_set", json!({"values": {"feet_inches_drop_zero_feet": true}}));
    assert_eq!(run(&mut s, "units_get", json!({}))["feet_inches_drop_zero_feet"], true);
    let shown = texts(&mut s, plan);
    assert!(shown.iter().any(|t| t == "3\"") && !shown.iter().any(|t| t.contains("0'-")), "{shown:?}");
    let shown = texts(&mut s, elevation);
    assert!(shown.iter().any(|t| t.ends_with("0\"") && !t.contains('\'')), "{shown:?}");
    assert!(!shown.iter().any(|t| t.contains("0'-0\"")), "{shown:?}");

    // Kept in the file.
    let path = std::env::temp_dir().join(format!("ccad-zero-feet-{}.ccad", std::process::id()));
    run(&mut s, "project_save", json!({"path": path}));
    let mut back = Session::default();
    run(&mut back, "project_open", json!({"path": path}));
    let _ = std::fs::remove_file(&path);
    assert_eq!(run(&mut back, "units_get", json!({}))["feet_inches_drop_zero_feet"], true);
}
