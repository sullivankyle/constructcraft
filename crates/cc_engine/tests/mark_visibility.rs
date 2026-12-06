//! The marks of sections, elevations and callouts in other views (#574):
//! hidden by their view-graphics categories, one by one in a view through
//! `element_hide_in_view`, and labeled with a dash, never a word of the
//! view's name, while their view is on no sheet.

// Test helpers outside #[test] functions may fail loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use cc_core::{ViewId, ViewKind};
use cc_engine::Session;
use cc_views::Prim;
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, args: Value) -> Value {
    s.execute(name, args).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn id(v: &Value) -> u64 {
    v["id"].as_u64().unwrap()
}

fn first_plan(s: &mut Session) -> u64 {
    id(&run(s, "views_list", json!({"category": "floor_plan"}))[0])
}

fn section(s: &mut Session, name: &str, y: f64) -> u64 {
    id(&run(s, "view_create", json!({"kind": "section", "name": name, "start": [-1.0, y], "end": [9.0, y]})))
}

fn texts(s: &mut Session, view: u64) -> Vec<String> {
    s.drawing(ViewId(view))
        .unwrap()
        .prims
        .iter()
        .filter_map(|p| match p {
            Prim::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// The sections, elevations and callouts whose marks `view` draws.
fn marks(s: &mut Session, view: u64) -> (Vec<u64>, Vec<u64>, Vec<u64>) {
    let d = s.drawing(ViewId(view)).unwrap();
    (
        d.sections.iter().map(|h| h.view.0).collect(),
        d.marks.iter().map(|h| h.view.0).collect(),
        d.callouts.iter().map(|h| h.view.0).collect(),
    )
}

/// A house wall (so plans have extents for their elevation markers), a
/// section and a callout in the first plan.
fn setup(s: &mut Session) -> (u64, u64, u64) {
    run(s, "wall_create", json!({"start": [0.0, 0.0], "end": [8.0, 0.0]}));
    let plan = first_plan(s);
    let a = section(s, "Section A", 3.0);
    let detail = id(&run(s, "callout_create", json!({"parent": plan, "rect": [[1.0, -1.0], [3.0, 1.0]]})));
    (plan, a, detail)
}

#[test]
fn hiding_a_mark_category_removes_those_marks_from_the_view() {
    let mut s = Session::default();
    let (plan, a, detail) = setup(&mut s);
    let other = id(&run(&mut s, "view_duplicate", json!({"view": plan})));
    let (sections, elevations, callouts) = marks(&mut s, plan);
    assert_eq!(sections, [a]);
    assert!(elevations.len() >= 4, "{elevations:?}");
    assert_eq!(callouts, [detail]);
    let shown = s.drawing(ViewId(plan)).unwrap().prims.len();

    run(&mut s, "view_graphics_set", json!({"view": plan, "category": "sectionmark", "visible": false}));
    let (sections, elevations, callouts) = marks(&mut s, plan);
    assert!(sections.is_empty(), "{sections:?}");
    assert!(elevations.len() >= 4 && callouts == [detail], "only section marks go");
    assert!(s.drawing(ViewId(plan)).unwrap().prims.len() < shown, "their lines and heads go too");

    run(&mut s, "view_graphics_set", json!({"view": plan, "category": "elevationmark", "visible": false}));
    run(&mut s, "view_graphics_set", json!({"view": plan, "category": "calloutmark", "visible": false}));
    assert_eq!(marks(&mut s, plan), (vec![], vec![], vec![]));
    let names: Vec<String> = run(&mut s, "views_list", json!({"category": "elevation"}))
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap().to_string())
        .collect();
    let t = texts(&mut s, plan);
    assert!(names.iter().all(|n| !t.contains(n)), "no elevation labels: {t:?}");

    // Other views keep them; showing the category brings them back.
    let (sections, elevations, _) = marks(&mut s, other);
    assert_eq!(sections, [a]);
    assert!(elevations.len() >= 4);
    let g = run(&mut s, "view_graphics_get", json!({"view": plan}));
    let listed = |name: &str| g["categories"].as_array().unwrap().iter().find(|c| c["category"] == name).cloned();
    assert_eq!(listed("sectionmark").unwrap()["visible"], false);
    assert_eq!(listed("calloutmark").unwrap()["visible"], false);
    run(&mut s, "view_graphics_set", json!({"view": plan, "category": "sectionmark", "visible": true}));
    assert_eq!(marks(&mut s, plan).0, [a]);
}

#[test]
fn hiding_one_mark_in_a_view_hides_only_that_mark_there() {
    let mut s = Session::default();
    let (plan, a, detail) = setup(&mut s);
    let b = section(&mut s, "Section B", 5.0);
    let other = id(&run(&mut s, "view_duplicate", json!({"view": plan})));
    let elevation = id(&run(&mut s, "views_list", json!({"category": "elevation"}))[0]);

    let out = run(&mut s, "element_hide_in_view", json!({"view": plan, "ids": [a, elevation, detail]}));
    let mut expected = vec![a, elevation, detail];
    expected.sort_unstable();
    assert_eq!(out["hidden_marks"], json!(expected), "in id order");
    let (sections, elevations, callouts) = marks(&mut s, plan);
    assert_eq!(sections, [b], "only section A's mark goes");
    assert!(!elevations.contains(&elevation) && !elevations.is_empty());
    assert!(callouts.is_empty());
    let (sections, elevations, _) = marks(&mut s, other);
    assert_eq!(sections, [a, b], "only in that plan");
    assert!(elevations.contains(&elevation));
    let g = run(&mut s, "view_graphics_get", json!({"view": plan}));
    assert_eq!(g["hidden_marks"], json!(expected));

    // Kept through a save and a load.
    let text = cc_core::to_ron(s.project()).unwrap();
    let (loaded, repairs) = cc_core::from_ron_with_repairs(&text).unwrap();
    assert_eq!(repairs, 0);
    let hidden = &loaded.view(ViewId(plan)).unwrap().graphics.hidden_marks;
    assert_eq!(hidden.iter().map(|v| v.0).collect::<Vec<_>>(), expected);

    // Shown again, and dropped when the section is deleted.
    run(&mut s, "element_hide_in_view", json!({"view": plan, "ids": [elevation, detail], "hidden": false}));
    let (_, elevations, callouts) = marks(&mut s, plan);
    assert!(elevations.contains(&elevation) && callouts == [detail]);
    run(&mut s, "view_delete", json!({"view": a}));
    assert!(s.project().view(ViewId(plan)).unwrap().graphics.hidden_marks.is_empty());

    // A view without a mark (a plan, a sheet) is not a mark to hide.
    let sheet = id(&run(&mut s, "view_create", json!({"kind": "sheet"})));
    assert!(s.execute("element_hide_in_view", json!({"view": plan, "ids": [sheet]})).is_err());
    assert!(s.execute("element_hide_in_view", json!({"view": plan, "ids": [other]})).is_err());
}

#[test]
fn a_file_hiding_marks_of_missing_views_is_repaired() {
    let mut s = Session::default();
    let (plan, a, _) = setup(&mut s);
    run(&mut s, "element_hide_in_view", json!({"view": plan, "ids": [a]}));
    let text = cc_core::to_ron(s.project()).unwrap();
    let mut project = cc_core::from_ron(&text).unwrap();
    project.views.retain(|id, _| id.0 != a);
    let text = cc_core::to_ron(&project).unwrap();
    let (loaded, repairs) = cc_core::from_ron_with_repairs(&text).unwrap();
    assert!(repairs >= 1);
    assert!(loaded.view(ViewId(plan)).unwrap().graphics.hidden_marks.is_empty());
}

#[test]
fn an_unplaced_mark_shows_a_dash_not_a_word_of_its_name() {
    let mut s = Session::default();
    let plan = first_plan(&mut s);
    let a = section(&mut s, "Section column 0 deg test", 3.0);
    let t = texts(&mut s, plan);
    for word in ["Section", "column", "0", "deg", "test"] {
        assert!(!t.iter().any(|x| x == word), "{word} in {t:?}");
    }
    // The number and the sheet of both heads: dashes.
    assert_eq!(t.iter().filter(|x| *x == "-").count(), 4, "{t:?}");

    // On a sheet: the drawing's number over the sheet's, as before.
    let sheet = id(&run(&mut s, "view_create", json!({"kind": "sheet"})));
    run(&mut s, "sheet_place_view", json!({"sheet": sheet, "view": a}));
    let number = s.project().view(ViewId(sheet)).and_then(|v| match &v.kind {
        ViewKind::Sheet { number, .. } => Some(number.clone()),
        _ => None,
    });
    let t = texts(&mut s, plan);
    assert_eq!(t.iter().filter(|x| *x == "1").count(), 2, "{t:?}");
    assert_eq!(t.iter().filter(|x| Some(*x) == number.as_ref()).count(), 2, "{t:?}");
    assert!(!t.iter().any(|x| x == "-"), "{t:?}");
}
