//! A dimension's own text: a prefix and a suffix around its value (outside
//! its type's), a line above the value and a line below the dimension line,
//! and text shown in place of its value, set through `element_set` and
//! kept in the file.

// Test helpers outside #[test] functions may fail loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use cc_engine::Session;
use cc_views::Prim;
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, args: Value) -> Value {
    s.execute(name, args).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

/// The texts drawn for element `id` in `view`.
fn texts_of(s: &mut Session, view: u64, id: u64) -> Vec<String> {
    let d = s.drawing(cc_core::ViewId(view)).unwrap();
    d.prims
        .iter()
        .filter(|p| p.element().is_some_and(|e| e.0 == id))
        .filter_map(|p| if let Prim::Text { text, .. } = p { Some(text.clone()) } else { None })
        .collect()
}

#[test]
fn a_dimension_shows_its_own_text_and_keeps_it() {
    let mut s = Session::default();
    let plan = run(&mut s, "views_list", json!({"category": "floor_plan"}))[0]["id"].as_u64().unwrap();
    let dim = run(&mut s, "dimension_create", json!({"view": plan, "a": [0.0, 0.0], "b": [4.0, 0.0], "offset": 1.0}));
    let id = dim["id"].as_u64().unwrap();
    // A new dimension has no text of its own, and shows only its value.
    assert_eq!(texts_of(&mut s, plan, id).len(), 1);
    let value = texts_of(&mut s, plan, id)[0].clone();

    run(
        &mut s,
        "element_set",
        json!({"id": id, "params": {"text": {"prefix": "EQ", "suffix": "VIF", "above": "CLEAR", "below": "TYP."}}}),
    );
    let mut texts = texts_of(&mut s, plan, id);
    texts.sort();
    let mut expected = vec![format!("EQ {value} VIF"), "CLEAR".to_string(), "TYP.".to_string()];
    expected.sort();
    assert_eq!(texts, expected);
    // Fields not given are kept.
    run(&mut s, "element_set", json!({"id": id, "params": {"text": {"below": ""}}}));
    let text = &run(&mut s, "element_get", json!({"id": id}))["params"]["text"];
    assert_eq!((text["prefix"].as_str(), text["below"].as_str()), (Some("EQ"), None), "{text}");

    // Two lines, or a text too long, are refused and change nothing.
    let before = run(&mut s, "element_get", json!({"id": id}));
    assert!(s.execute("element_set", json!({"id": id, "params": {"text": {"above": "A\nB"}}})).is_err());
    let long = "x".repeat(cc_core::MAX_DIMENSION_TEXT + 1);
    assert!(s.execute("element_set", json!({"id": id, "params": {"text": {"suffix": long}}})).is_err());
    assert_eq!(run(&mut s, "element_get", json!({"id": id})), before);

    // Saved and read back.
    let path = std::env::temp_dir().join(format!("ccad-dimension-text-{}.ccad", std::process::id()));
    run(&mut s, "project_save", json!({"path": path}));
    let mut back = Session::default();
    run(&mut back, "project_open", json!({"path": path}));
    let _ = std::fs::remove_file(&path);
    assert_eq!(run(&mut back, "element_get", json!({"id": id}))["params"]["text"]["above"], "CLEAR");
}

#[test]
fn replace_draws_text_and_no_number() {
    let mut s = Session::default();
    let plan = run(&mut s, "views_list", json!({"category": "floor_plan"}))[0]["id"].as_u64().unwrap();
    let dim = run(&mut s, "dimension_create", json!({"view": plan, "a": [0.0, 0.0], "b": [4.0, 0.0], "offset": 1.0}));
    let id = dim["id"].as_u64().unwrap();
    run(&mut s, "element_set", json!({"id": id, "params": {"text": {"replace": "EQ"}}}));
    let texts = texts_of(&mut s, plan, id);
    assert_eq!(texts, vec!["EQ".to_string()]);
    assert!(!texts[0].chars().any(|c| c.is_ascii_digit()));
    // Its own prefix and suffix still wrap the replacement.
    run(&mut s, "element_set", json!({"id": id, "params": {"text": {"prefix": "5", "suffix": "SPCS"}}}));
    assert_eq!(texts_of(&mut s, plan, id), vec!["5 EQ SPCS".to_string()]);
    // Cleared, the measured value comes back.
    run(&mut s, "element_set", json!({"id": id, "params": {"text": {"replace": "", "prefix": "", "suffix": ""}}}));
    assert!(texts_of(&mut s, plan, id)[0].chars().any(|c| c.is_ascii_digit()));
    // Two lines are refused.
    assert!(s.execute("element_set", json!({"id": id, "params": {"text": {"replace": "A\nB"}}})).is_err());
}
