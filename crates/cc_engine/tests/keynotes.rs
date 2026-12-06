//! Keynotes: the project's table loaded from a keynote file
//! (`keynotes_load`, `keynotes_list`), shown by schedules (`Keynote`,
//! `KeynoteText`) and listed by a keynote legend.

// Test helpers outside #[test] functions may fail loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use cc_engine::{ErrorCode, Session};
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, args: Value) -> Value {
    s.execute(name, args).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

/// The command fails and leaves no undo step.
fn refused(s: &mut Session, name: &str, args: Value) -> ErrorCode {
    let depth = s.doc.undo_depth();
    let code = s.execute(name, args.clone()).map(|v| panic!("{name} {args} should fail, gave {v}")).unwrap_err().code;
    assert_eq!(s.doc.undo_depth(), depth, "{name} {args} left an undo step");
    code
}

const FILE: &str = "# Division 03\n03\tConcrete\n03 30 00\tCast-in-place concrete\t03\n09 21 16\tGypsum board\n";

/// A session with the keynote file loaded and a wall whose type points to `03 30 00`.
fn keynoted_wall() -> Session {
    let mut s = Session::default();
    assert_eq!(run(&mut s, "keynotes_load", json!({"text": FILE}))["count"], 3);
    let wall = run(&mut s, "wall_create", json!({"start": [0, 0], "end": [4, 0]}));
    run(&mut s, "type_set", json!({"type": wall["type"]["id"], "info": {"keynote": "03 30 00"}}));
    s
}

#[test]
fn a_keynote_file_loads_in_one_undo_step() {
    let mut s = Session::default();
    let depth = s.doc.undo_depth();
    run(&mut s, "keynotes_load", json!({"text": FILE}));
    assert_eq!(s.doc.undo_depth(), depth + 1);
    let list = run(&mut s, "keynotes_list", json!({}));
    assert_eq!(list[1], json!({"key": "03 30 00", "text": "Cast-in-place concrete", "parent": "03"}));
    assert_eq!(list[2]["parent"], Value::Null);
    s.doc.undo();
    assert_eq!(run(&mut s, "keynotes_list", json!({})), json!([]));
}

#[test]
fn a_file_with_a_line_without_a_tab_is_refused() {
    let mut s = Session::default();
    assert_eq!(
        refused(&mut s, "keynotes_load", json!({"text": "A\tok\nB without tab\n"})),
        ErrorCode::InvalidArguments
    );
    assert_eq!(refused(&mut s, "keynotes_load", json!({})), ErrorCode::InvalidArguments);
}

#[test]
fn schedules_show_the_key_and_its_text() {
    let mut s = keynoted_wall();
    let view = run(&mut s, "view_create", json!({"kind": "schedule", "category": "wall"}))["id"].clone();
    run(&mut s, "schedule_set", json!({"view": view, "fields": ["Keynote", "KeynoteText"]}));
    let table = run(&mut s, "schedule_table", json!({"view": view}));
    let row: Vec<&str> = table["rows"][0]["cells"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
    assert_eq!(row, ["03 30 00", "Cast-in-place concrete"]);
}

#[test]
fn a_keynote_legend_lists_the_keynotes_in_use_and_their_parents() {
    let mut s = keynoted_wall();
    let view = run(&mut s, "view_create", json!({"kind": "keynote_legend"}))["id"].as_u64().unwrap();
    assert_eq!(run(&mut s, "view_get", json!({"view": view}))["category"], "legend");
    let d = s.printed_drawing(cc_core::ViewId(view)).unwrap();
    let texts: Vec<&str> = d
        .prims
        .iter()
        .filter_map(|p| match p {
            cc_views::Prim::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    for shown in ["03", "Concrete", "03 30 00", "Cast-in-place concrete"] {
        assert!(texts.contains(&shown), "{shown} missing from {texts:?}");
    }
    assert!(!texts.contains(&"Gypsum board"), "a keynote no type uses is left out");
}

#[test]
fn keynotes_are_saved_with_the_project() {
    let mut s = keynoted_wall();
    let dir = std::env::temp_dir().join(format!("ccad-keynotes-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("keynotes.ccad");
    run(&mut s, "project_save", json!({"path": path}));
    let mut reopened = Session::default();
    run(&mut reopened, "project_open", json!({"path": path}));
    assert_eq!(run(&mut reopened, "keynotes_list", json!({})).as_array().unwrap().len(), 3);
}
