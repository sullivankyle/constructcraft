//! Viewport titles: a viewport title type draws the drawing's number in a
//! bubble left of the name, a viewport keeps its own number, title type
//! and can hide its title (`viewport_title_type_create`,
//! `sheet_viewport_set`).

// Test helpers outside #[test] functions may fail loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use cc_core::{ViewId, ViewKind};
use cc_engine::Session;
use cc_views::Prim;
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, args: Value) -> Value {
    s.execute(name, args).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn id(v: &Value) -> ViewId {
    ViewId(v["id"].as_u64().unwrap())
}

fn texts(s: &mut Session, sheet: ViewId) -> Vec<String> {
    let composed = s.sheet(sheet).unwrap();
    composed
        .drawing
        .prims
        .iter()
        .filter_map(|p| match p {
            Prim::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_bubble_titles_one_viewport_and_another_has_none() {
    let mut s = Session::default();
    let pier = id(&run(&mut s, "view_create", json!({"kind": "drafting", "name": "CONCRETE PIER", "scale": 8})));
    let notes = id(&run(&mut s, "view_create", json!({"kind": "drafting", "name": "GENERAL NOTES"})));
    let sheet = id(&run(&mut s, "view_create", json!({"kind": "sheet"})));
    run(&mut s, "sheet_place_view", json!({"sheet": sheet.0, "view": notes.0, "center": [100.0, 150.0]}));
    run(&mut s, "sheet_place_view", json!({"sheet": sheet.0, "view": pier.0, "center": [300.0, 150.0]}));
    // By default both are titled with their names, and no bubble.
    let shown = texts(&mut s, sheet);
    assert!(shown.contains(&"CONCRETE PIER".into()) && shown.contains(&"GENERAL NOTES".into()), "{shown:?}");
    assert!(!shown.contains(&"2".into()), "{shown:?}");

    let made = run(&mut s, "viewport_title_type_create", json!({"name": "Detail", "style": {"bubble": true}}));
    run(&mut s, "sheet_viewport_set", json!({"sheet": sheet.0, "view": pier.0, "number": "3", "title_type": "Detail"}));
    run(&mut s, "sheet_viewport_set", json!({"sheet": sheet.0, "view": notes.0, "hide_title": true}));
    let shown = texts(&mut s, sheet);
    assert!(shown.contains(&"3".into()) && shown.contains(&"CONCRETE PIER".into()), "{shown:?}");
    assert!(!shown.contains(&"GENERAL NOTES".into()), "the notes view has no title: {shown:?}");
    // The bubble is a circle centered on the number, left of the name.
    let composed = s.sheet(sheet).unwrap();
    let pos = |t: &str| {
        composed.drawing.prims.iter().find_map(|p| match p {
            Prim::Text { text, pos, .. } if text == t => Some(*pos),
            _ => None,
        })
    };
    let (number, name) = (pos("3").unwrap(), pos("CONCRETE PIER").unwrap());
    assert!(number.x < name.x, "{number} {name}");
    let around = composed
        .drawing
        .prims
        .iter()
        .filter(|p| matches!(p, Prim::Line { a, .. } if (a.distance(number) - 5.0).abs() < 1e-6))
        .count();
    assert!(around >= 30, "a 10 mm bubble around the number: {around} chords");

    // Kept on the viewport, and shown by view_get.
    let got = run(&mut s, "view_get", json!({"view": sheet.0}));
    let vps = got["params"]["viewports"].as_array().unwrap();
    let vp = vps.iter().find(|v| v["view"] == pier.0).unwrap();
    assert_eq!((vp["number"].as_str(), vp["title_type"].as_u64()), (Some("3"), made["id"].as_u64()));

    // `null` goes back to the project's first (still the bubble); an empty number to its place (2nd).
    run(&mut s, "sheet_viewport_set", json!({"sheet": sheet.0, "view": pier.0, "number": "", "title_type": null}));
    assert!(texts(&mut s, sheet).contains(&"2".into()));
    // type_set turns the bubble off.
    run(&mut s, "type_set", json!({"type": made["id"], "params": {"style": {"bubble": false}}}));
    assert!(!texts(&mut s, sheet).contains(&"2".into()));

    // Refused: a view not on the sheet, a number of two lines, a type that is none, bad sizes.
    let other = id(&run(&mut s, "view_create", json!({"kind": "drafting", "name": "Other"})));
    for args in [
        json!({"sheet": sheet.0, "view": other.0, "hide_title": true}),
        json!({"sheet": sheet.0, "view": pier.0, "number": "1\n2"}),
        json!({"sheet": sheet.0, "view": pier.0, "title_type": "Nothing"}),
    ] {
        assert!(s.execute("sheet_viewport_set", args.clone()).is_err(), "{args}");
    }
    assert!(s.execute("viewport_title_type_create", json!({"style": {"name_size": 0.0}})).is_err());

    // Saved and read back.
    let path = std::env::temp_dir().join(format!("ccad-viewport-titles-{}.ccad", std::process::id()));
    run(&mut s, "project_save", json!({"path": path}));
    let mut back = Session::default();
    run(&mut back, "project_open", json!({"path": path}));
    let _ = std::fs::remove_file(&path);
    let Some(ViewKind::Sheet { viewports, .. }) = back.project().view(sheet).map(|v| &v.kind) else { panic!("sheet") };
    assert!(viewports.iter().any(|vp| vp.view == notes && vp.hide_title));
}
