//! Issue 573: a column whose base is below a plan's level and whose top is
//! above its cut plane passes through the plan and is drawn cut there, with
//! its tag, as in the plan of its own level. Columns of other levels that
//! end at the level, or stand wholly above the cut, are not drawn.

// Test helpers outside #[test] functions may fail loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use cc_engine::Session;
use cc_views::{LineStyle, Prim};
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, args: Value) -> Value {
    s.execute(name, args).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn id(v: &Value) -> u64 {
    v["id"].as_u64().unwrap()
}

/// The ids `elements_list` gives for `view`.
fn listed(s: &mut Session, view: u64) -> Vec<u64> {
    let list = run(s, "elements_list", json!({"view": view}));
    list.as_array().unwrap().iter().map(id).collect()
}

/// The cut fills and the lines of `style` of `element` in `view`, and its texts.
fn drawn(s: &mut Session, view: u64, element: u64, style: LineStyle) -> (usize, usize, usize) {
    let d = s.drawing(cc_core::ViewId(view)).unwrap();
    let of = |e: &Option<cc_core::ElementId>| e.is_some_and(|e| e.0 == element);
    let fills = d.prims.iter().filter(|p| matches!(p, Prim::Fill { cut: true, element, .. } if of(element))).count();
    let lines =
        d.prims.iter().filter(|p| matches!(p, Prim::Line { style: st, element, .. } if *st == style && of(element)));
    let texts = d.prims.iter().filter(|p| matches!(p, Prim::Text { element, .. } if of(element))).count();
    (fills, lines.count(), texts)
}

#[test]
fn a_column_through_a_plans_level_is_drawn_cut_with_its_tag() {
    let mut s = Session::default();
    run(&mut s, "level_create", json!({"elevation": 6.0, "name": "L2"}));
    // Térreo 0.00 to L2 6.00: through Pavimento 1 (3.00, cut at 4.20).
    let through = id(&run(&mut s, "column_create", json!({"position": [0, 0], "level": "Térreo", "top_level": "L2"})));
    run(&mut s, "element_set", json!({"id": through, "mark": "P1"}));
    // Térreo to Pavimento 1: ends at the plan's level.
    let below = id(&run(&mut s, "column_create", json!({"position": [5, 0], "level": "Térreo"})));
    // Térreo to 0.50 over Pavimento 1: above the level, below the cut.
    let stub = id(&run(
        &mut s,
        "column_create",
        json!({"position": [10, 0], "level": "Térreo", "top_level": "Pavimento 1", "top_offset": 0.5}),
    ));
    // L2 and up: wholly above the cut.
    let above = id(&run(&mut s, "column_create", json!({"position": [15, 0], "level": "L2", "height": 3.0})));

    for kind in ["floor_plan", "structural_plan"] {
        let plan = id(&run(&mut s, "view_create", json!({"kind": kind, "level": "Pavimento 1"})));
        let shown = listed(&mut s, plan);
        assert!(shown.contains(&through), "{kind}: the column through the level is listed: {shown:?}");
        assert!(!shown.contains(&below), "{kind}: a column ending at the level is not: {shown:?}");
        assert!(!shown.contains(&above), "{kind}: a column above the cut is not: {shown:?}");
        assert!(shown.contains(&stub), "{kind}: a column reaching between the level and the cut is: {shown:?}");

        let (fills, cut, _) = drawn(&mut s, plan, through, LineStyle::Cut);
        assert!(fills > 0 && cut >= 4, "{kind}: drawn cut and hatched ({fills} fills, {cut} cut lines)");
        let (fills, cut, _) = drawn(&mut s, plan, stub, LineStyle::Cut);
        let (_, seen, _) = drawn(&mut s, plan, stub, LineStyle::Projection);
        assert_eq!((fills, cut), (0, 0), "{kind}: the stub is not cut");
        assert!(seen >= 4, "{kind}: the stub is seen below the cut");
    }

    // The structural plan tags it, once; the Térreo plan still does.
    let plan = id(&run(&mut s, "view_create", json!({"kind": "structural_plan", "level": "Pavimento 1"})));
    let (_, _, texts) = drawn(&mut s, plan, through, LineStyle::Cut);
    assert!(texts >= 1, "the column through the level is tagged");
    let ground = id(&run(&mut s, "view_create", json!({"kind": "structural_plan", "level": "Térreo"})));
    let (fills, _, ground_texts) = drawn(&mut s, ground, through, LineStyle::Cut);
    assert!(fills > 0);
    assert_eq!(texts, ground_texts, "the same tag in both plans");
    assert!(listed(&mut s, ground).contains(&through));
}
