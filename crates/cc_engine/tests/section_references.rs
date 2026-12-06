//! Section marks that reference another view (typical 2D details): the
//! mark is drawn in a plan, section, elevation or drafting view without
//! cutting the model, its heads read the target's number and sheet, many
//! marks may stand for one view, and deleting either view cleans up.

// Test helpers outside #[test] functions may fail loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use cc_core::{ElementId, ElementKind, ViewId, ViewKind};
use cc_engine::{ErrorCode, Session};
use cc_views::Prim;
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, args: Value) -> Value {
    s.execute(name, args).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn fails(s: &mut Session, name: &str, args: Value) -> ErrorCode {
    s.execute(name, args).map(|v| panic!("{name} should fail, gave {v}")).unwrap_err().code
}

fn id(v: &Value) -> u64 {
    v["id"].as_u64().unwrap()
}

fn plans(s: &mut Session) -> Vec<u64> {
    let plans = run(s, "views_list", json!({"category": "floor_plan"}));
    plans.as_array().unwrap().iter().map(id).collect()
}

/// The texts drawn in a view.
fn texts(s: &mut Session, view: u64) -> Vec<String> {
    let d = s.drawing(ViewId(view)).unwrap();
    d.prims
        .iter()
        .filter_map(|p| match p {
            Prim::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn marks(s: &Session) -> Vec<ElementId> {
    let p = s.project();
    p.elements.values().filter(|e| matches!(e.kind, ElementKind::SectionReference(_))).map(|e| e.id).collect()
}

fn mark(s: &mut Session, view: u64, target: u64, start: [f64; 2], end: [f64; 2]) -> u64 {
    let out = run(s, "section_reference_create", json!({"view": view, "target": target, "start": start, "end": end}));
    assert_eq!(out["category"], "viewmark", "{out}");
    id(&out)
}

#[test]
fn many_marks_in_several_views_stand_for_one_drafting_view() {
    let mut s = Session::default();
    let plans = plans(&mut s);
    let (a, b) = (plans[0], plans[1]);
    let detail = id(&run(&mut s, "view_create", json!({"kind": "drafting", "name": "Typical Footing"})));
    let section = id(&run(&mut s, "view_create", json!({"kind": "section", "start": [0.0, 0.0], "end": [10.0, 0.0]})));

    let m1 = mark(&mut s, a, detail, [0.0, 2.0], [4.0, 2.0]);
    let m2 = mark(&mut s, a, detail, [0.0, 6.0], [4.0, 6.0]);
    let m3 = mark(&mut s, b, detail, [1.0, 1.0], [1.0, 5.0]);
    let m4 = mark(&mut s, section, detail, [2.0, 0.5], [2.0, 2.5]);
    assert_eq!(marks(&s).len(), 4);

    // The plan draws its two marks, each an element of the view, opening the
    // drafting view; none is a live section mark and none cuts the model.
    let d = s.drawing(ViewId(a)).unwrap();
    assert_eq!(d.section_references.len(), 2);
    assert!(d.section_references.iter().all(|h| h.view == ViewId(detail)));
    assert!(d.sections.iter().all(|h| h.view != ViewId(detail)));
    let head = d.section_references[0].start;
    assert_eq!(d.section_reference_at(head, 0.01).map(|h| h.view), Some(ViewId(detail)));
    let owned = |id: u64| d.prims.iter().any(|p| p.element() == Some(ElementId(id)));
    assert!(owned(m1) && owned(m2) && !owned(m3));
    // No far extent: every line of the mark lies on its line or in its heads.
    for p in &d.prims {
        if let Prim::Line { a: p0, b: p1, element: Some(e), .. } = p
            && *e == ElementId(m1)
        {
            assert!(p0.y > -0.5 && p0.y < 4.5 && p1.y > -0.5 && p1.y < 4.5, "{p0} {p1}");
        }
    }
    assert_eq!(s.drawing(ViewId(section)).unwrap().section_references.len(), 1);

    // While the drafting view is on no sheet the heads read a dash over a dash (#574).
    let list = run(&mut s, "section_references_list", json!({"target": detail}));
    assert_eq!(list.as_array().unwrap().len(), 4);
    assert_eq!(list[0]["number"], "-");
    assert_eq!(list[0]["sheet"], "-");
    assert_eq!(run(&mut s, "section_references_list", json!({"view": a})).as_array().unwrap().len(), 2);

    // Placed on a sheet, every mark reads its number there and the sheet's number.
    let sheet = id(&run(&mut s, "view_create", json!({"kind": "sheet"})));
    run(&mut s, "sheet_place_view", json!({"sheet": sheet, "view": detail}));
    let number = match &s.project().view(ViewId(sheet)).unwrap().kind {
        ViewKind::Sheet { number, .. } => number.clone(),
        _ => panic!("a sheet"),
    };
    for view in [a, b, section] {
        let t = texts(&mut s, view);
        assert!(t.contains(&number) && t.contains(&"1".to_string()), "{view}: {t:?}");
    }
    let got = run(&mut s, "element_get", json!({"id": m3}));
    assert_eq!(got["derived"]["sheet"], number.as_str());
    assert_eq!(got["derived"]["number"], "1");
    assert_eq!(got["derived"]["target_name"], "Typical Footing");

    // The plan's sheet, exported, shows the mark with the detail's sheet number.
    let other = id(&run(&mut s, "view_create", json!({"kind": "sheet"})));
    run(&mut s, "sheet_place_view", json!({"sheet": other, "view": b}));
    let svg = std::env::temp_dir().join(format!("ccad-section-ref-{}.svg", std::process::id()));
    run(&mut s, "sheet_export", json!({"sheet": other, "path": svg}));
    assert!(std::fs::read_to_string(&svg).unwrap().contains(&format!(">{number}<")), "the detail's sheet number");

    // Moved by element_set; the mark keeps its drafting view.
    run(&mut s, "element_set", json!({"id": m4, "params": {"end": [2.0, 3.5]}}));
    let ElementKind::SectionReference(r) = s.project().element(ElementId(m4)).unwrap().kind else { panic!() };
    assert_eq!((r.end.y, r.target), (3.5, ViewId(detail)));
}

#[test]
fn deleting_the_views_deletes_their_marks() {
    let mut s = Session::default();
    let plans = plans(&mut s);
    let (a, b) = (plans[0], plans[1]);
    let detail = id(&run(&mut s, "view_create", json!({"kind": "drafting"})));
    let other = id(&run(&mut s, "view_create", json!({"kind": "drafting"})));
    mark(&mut s, a, detail, [0.0, 0.0], [3.0, 0.0]);
    mark(&mut s, b, detail, [0.0, 0.0], [3.0, 0.0]);
    let kept = mark(&mut s, b, other, [0.0, 4.0], [3.0, 4.0]);

    // Deleting a parent deletes only its own marks.
    run(&mut s, "view_delete", json!({"view": a}));
    assert_eq!(marks(&s).len(), 2);
    run(&mut s, "undo", json!({}));
    assert_eq!(marks(&s).len(), 3);

    // Deleting the drafting view deletes every mark standing for it, in one undo step.
    run(&mut s, "view_delete", json!({"view": detail}));
    assert_eq!(marks(&s), vec![ElementId(kept)]);
    run(&mut s, "undo", json!({}));
    assert_eq!(marks(&s).len(), 3);
    assert_eq!(s.drawing(ViewId(a)).unwrap().section_references.len(), 1);

    // One mark is deleted like any element.
    run(&mut s, "elements_delete", json!({"ids": [kept]}));
    assert_eq!(marks(&s).len(), 2);
}

#[test]
fn marks_go_in_and_stand_for_2d_views_only() {
    let mut s = Session::default();
    let plan = plans(&mut s)[0];
    let detail = id(&run(&mut s, "view_create", json!({"kind": "drafting"})));
    let three_d = id(&run(&mut s, "view_create", json!({"kind": "three_d"})));
    let sheet = id(&run(&mut s, "view_create", json!({"kind": "sheet"})));
    let args = |view: u64, target: u64| json!({"view": view, "target": target, "start": [0, 0], "end": [2, 0]});
    // Not the mark's own view, a 3D view or a sheet.
    for (view, target) in [(plan, plan), (plan, three_d), (plan, sheet), (detail, detail)] {
        assert_eq!(fails(&mut s, "section_reference_create", args(view, target)), ErrorCode::InvalidArguments);
    }
    // The mark goes in a 2D view that holds marks, not a 3D view or a sheet.
    for view in [three_d, sheet] {
        assert_eq!(fails(&mut s, "section_reference_create", args(view, detail)), ErrorCode::InvalidArguments);
    }
    // A line with no length.
    let short = json!({"view": plan, "target": detail, "start": [1, 1], "end": [1, 1]});
    assert_eq!(fails(&mut s, "section_reference_create", short), ErrorCode::InvalidArguments);
    // element_set cannot point a mark at a 3D view.
    let m = mark(&mut s, plan, detail, [0.0, 0.0], [2.0, 0.0]);
    let set = json!({"id": m, "params": {"target": three_d}});
    assert_eq!(fails(&mut s, "element_set", set), ErrorCode::InvalidArguments);
    assert!(marks(&s).contains(&ElementId(m)));
}

#[test]
fn a_drafting_view_references_a_section_and_marks_turn() {
    let mut s = Session::default();
    let plan = plans(&mut s)[0];
    let detail = id(&run(&mut s, "view_create", json!({"kind": "drafting", "name": "Wall Detail"})));
    let section = id(&run(&mut s, "view_create", json!({"kind": "section", "start": [0.0, 0.0], "end": [8.0, 0.0]})));
    // Marks in the drafting view standing for the section and for the plan.
    let in_detail = mark(&mut s, detail, section, [0.0, 0.0], [0.0, 3.0]);
    let to_plan = mark(&mut s, detail, plan, [2.0, 0.0], [2.0, 3.0]);
    assert_eq!(s.drawing(ViewId(detail)).unwrap().section_references.len(), 2);
    let sheet = id(&run(&mut s, "view_create", json!({"kind": "sheet"})));
    run(&mut s, "sheet_place_view", json!({"sheet": sheet, "view": section}));
    let number = match &s.project().view(ViewId(sheet)).unwrap().kind {
        ViewKind::Sheet { number, .. } => number.clone(),
        _ => panic!("a sheet"),
    };
    let got = run(&mut s, "element_get", json!({"id": in_detail}));
    assert_eq!((got["derived"]["number"].clone(), got["derived"]["sheet"].clone()), (json!("1"), json!(number)));
    assert!(texts(&mut s, detail).contains(&number));

    // elements_turn (the Space key) flips a mark: its ends swap.
    let out = run(&mut s, "elements_turn", json!({"ids": [in_detail]}));
    assert_eq!(out["changed"], json!([in_detail]));
    let ElementKind::SectionReference(r) = s.project().element(ElementId(in_detail)).unwrap().kind else { panic!() };
    assert_eq!((r.start.y, r.end.y), (3.0, 0.0));

    // Deleting a plan target deletes the marks standing for it.
    run(&mut s, "view_delete", json!({"view": plan}));
    assert_eq!(marks(&s), vec![ElementId(in_detail)]);
    assert!(!marks(&s).contains(&ElementId(to_plan)));
}

#[test]
fn files_with_dangling_marks_are_repaired() {
    let mut s = Session::default();
    let plan = plans(&mut s)[0];
    let detail = id(&run(&mut s, "view_create", json!({"kind": "drafting"})));
    let gone = id(&run(&mut s, "view_create", json!({"kind": "drafting"})));
    let good = mark(&mut s, plan, detail, [0.0, 0.0], [2.0, 0.0]);
    let dangling = mark(&mut s, plan, gone, [0.0, 3.0], [2.0, 3.0]);
    let wrong = mark(&mut s, plan, detail, [0.0, 6.0], [2.0, 6.0]);
    let three_d = id(&run(&mut s, "view_create", json!({"kind": "three_d"})));
    let mut project = s.project().clone();
    project.views.remove(&ViewId(gone));
    // A mark pointing to a 3D view is not valid either.
    if let Some(ElementKind::SectionReference(r)) = project.elements.get_mut(&ElementId(wrong)).map(|e| &mut e.kind) {
        r.target = ViewId(three_d);
    }
    let ron = cc_core::to_ron(&project).unwrap();
    let (project, repairs) = cc_core::from_ron_with_repairs(&ron).unwrap();
    assert!(repairs >= 2, "{repairs}");
    assert!(project.elements.contains_key(&ElementId(good)));
    assert!(!project.elements.contains_key(&ElementId(dangling)));
    assert!(!project.elements.contains_key(&ElementId(wrong)));
}
