//! View ranges of floor plans: `view_range_set` on one
//! plan, on several and on every plan, `view_get`'s `range`, `view_set`'s
//! `range`, view templates carrying the range to their plans, undo, the
//! checks, and the plans drawing the columns and beams of other levels.

// Test helpers outside #[test] functions may fail loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use cc_core::view_range::{RangeLevel, RangePlane, ViewRange};
use cc_core::{ViewId, ViewKind};
use cc_engine::{ErrorCode, Session};
use cc_views::{LineStyle, Prim};
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, args: Value) -> Value {
    s.execute(name, args).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn fails(s: &mut Session, name: &str, args: Value) -> ErrorCode {
    s.execute(name, args).map(|v| panic!("{name} should fail, gave {v}")).unwrap_err().code
}

fn id(v: &Value) -> u64 {
    v["id"].as_u64().unwrap_or_else(|| panic!("no id in {v}"))
}

/// The architectural floor plan of `level`.
fn plan_of(s: &Session, level: u64) -> u64 {
    let plan = s.project().views.values().find(|v| match v.kind {
        ViewKind::FloorPlan { level: l, structural, mep, .. } => l.0 == level && !structural && mep.is_none(),
        _ => false,
    });
    plan.unwrap_or_else(|| panic!("no floor plan of level {level}")).id.0
}

/// A session with four levels 3 m apart (the template's two and two more),
/// a column from the lowest to the highest and a beam on the third level
/// with its top on it; returns the levels, the column and the beam.
fn tower() -> (Session, Vec<u64>, u64, u64) {
    let mut s = Session::default();
    let levels = run(&mut s, "levels_list", json!({}));
    let (ground, first) = (id(&levels[0]), id(&levels[1]));
    let second = id(&run(&mut s, "level_create", json!({"name": "Second", "above": first, "height": 3.0})));
    let roof = id(&run(&mut s, "level_create", json!({"name": "Roof", "above": second, "height": 3.0})));
    let column = id(&run(&mut s, "column_create", json!({"position": [2, 2], "level": ground, "top_level": roof})));
    let beam = json!({"start": [0, 6], "end": [6, 6], "level": second, "top_offset": 0.0});
    let beam = id(&run(&mut s, "beam_create", beam));
    (s, vec![ground, first, second, roof], column, beam)
}

/// The styles of the lines of `element` in plan `view` (its cut pattern's left out).
fn lines(s: &mut Session, view: u64, element: u64) -> Vec<LineStyle> {
    let d = s.drawing(ViewId(view)).unwrap();
    d.prims
        .iter()
        .filter_map(|p| match p {
            Prim::Line { style, element: Some(e), .. } if e.0 == element && *style != LineStyle::Hatch => Some(*style),
            _ => None,
        })
        .collect()
}

fn all(lines: &[LineStyle], style: LineStyle) -> bool {
    !lines.is_empty() && lines.iter().all(|l| *l == style)
}

fn range_of(s: &Session, view: u64) -> Option<ViewRange> {
    s.project().view(ViewId(view)).unwrap().range
}

#[test]
fn new_floor_plans_start_with_a_range() {
    let (mut s, levels, _, _) = tower();
    // The template's plans and those of new levels.
    for level in &levels {
        assert_eq!(range_of(&s, plan_of(&s, *level)), Some(ViewRange::default()), "{level}");
    }
    // Plans made by view_create, a structural plan too; not ceiling plans.
    let plan = id(&run(&mut s, "view_create", json!({"kind": "floor_plan", "level": levels[1]})));
    assert_eq!(range_of(&s, plan), Some(ViewRange::default()));
    let structural = id(&run(&mut s, "view_create", json!({"kind": "structural_plan", "level": levels[2]})));
    assert_eq!(range_of(&s, structural), Some(ViewRange::default()));
    let ceiling = id(&run(&mut s, "view_create", json!({"kind": "ceiling_plan", "level": levels[1]})));
    assert_eq!(range_of(&s, ceiling), None);
    // A copy keeps its plan's range.
    run(&mut s, "view_range_set", json!({"views": [plan], "depth": {"level": "below"}}));
    let copy = id(&run(&mut s, "view_duplicate", json!({"view": plan})));
    assert_eq!(range_of(&s, copy), range_of(&s, plan));
}

/// Levels closer together than the cut height: a new plan's top sits on
/// its cut plane, so the range is in order and can be set again as it is.
#[test]
fn dense_levels_get_a_range_in_order() {
    let mut s = Session::default();
    // The range is fitted when the plan is made: the level above comes first.
    // The first floor is at 3 m; the mezzanine's cut plane, at 4.7 m, is over the loft.
    run(&mut s, "level_create", json!({"name": "Loft", "elevation": 4.0}));
    let mezzanine = id(&run(&mut s, "level_create", json!({"name": "Mezzanine", "elevation": 3.5})));
    let plan = plan_of(&s, mezzanine);
    let range = range_of(&s, plan).unwrap();
    assert_eq!(range.top, RangePlane { level: RangeLevel::This, offset: 1.2 });
    run(&mut s, "view_range_set", json!({"views": [plan]}));
    let v = run(&mut s, "view_get", json!({"view": plan}));
    assert_eq!(v["range_elevations"]["top"], v["range_elevations"]["cut"]);
}

#[test]
fn a_plan_without_a_range_draws_only_its_own_level() {
    let (mut s, levels, column, beam) = tower();
    let first = plan_of(&s, levels[1]);
    // As before ranges (a plan of an older file): the beam of the ground
    // floor is not in the first floor's plan; the column that rises through
    // it is, cut (upstream #573).
    run(&mut s, "view_range_set", json!({"views": [first], "clear": true}));
    assert_eq!(range_of(&s, first), None);
    assert_eq!(run(&mut s, "view_get", json!({"view": first}))["range"], Value::Null);
    assert!(all(&lines(&mut s, first, column), LineStyle::Cut));
    assert!(lines(&mut s, first, beam).is_empty());
    // Its own plan draws it cut.
    let ground = plan_of(&s, levels[0]);
    assert!(all(&lines(&mut s, ground, column), LineStyle::Cut));
}

#[test]
fn one_plan_gets_a_range_and_draws_the_column_through_it() {
    let (mut s, levels, column, beam) = tower();
    let first = plan_of(&s, levels[1]);
    let out = run(&mut s, "view_range_set", json!({"views": [first]}));
    assert_eq!(out["views"][0]["id"], json!(first));
    assert_eq!(range_of(&s, first), Some(ViewRange::default()));
    // The column from the ground floor to the roof is cut; the beam of the level above is dashed.
    assert!(all(&lines(&mut s, first, column), LineStyle::Cut));
    assert!(all(&lines(&mut s, first, beam), LineStyle::Hidden));
    // view_get shows it, shaped as the commands take it, and its elevations.
    let v = run(&mut s, "view_get", json!({"view": first}));
    assert_eq!(v["range"]["top"], json!({"level": "above", "offset": 0.0}));
    assert_eq!(v["range"]["bottom"], json!({"level": "this", "offset": 0.0}));
    assert_eq!(v["range"]["cut"], json!(1.2));
    assert_eq!(v["range_elevations"]["top"], json!(6.0));
    assert_eq!(v["range_elevations"]["bottom"], json!(3.0));
    // A top under the beam leaves it out; the other plans are untouched.
    let low = json!({"views": [first], "top": {"level": "this", "offset": 2.0}});
    run(&mut s, "view_range_set", low);
    assert!(lines(&mut s, first, beam).is_empty());
    assert_eq!(range_of(&s, plan_of(&s, levels[2])), Some(ViewRange::default()));
    // Clearing goes back to the plan's own level (and the columns passing through it).
    run(&mut s, "view_range_set", json!({"views": [first], "clear": true}));
    assert_eq!(range_of(&s, first), None);
    assert!(all(&lines(&mut s, first, column), LineStyle::Cut));
}

#[test]
fn many_plans_and_every_plan_at_once() {
    let (mut s, levels, column, _) = tower();
    let plans: Vec<u64> = levels.iter().map(|l| plan_of(&s, *l)).collect();
    // Two plans named, a specific level for the view depth and a cut height.
    let depth = json!({"level": levels[0], "offset": -0.5});
    let args = json!({"views": [plans[1], plans[2]], "depth": depth, "cut": 1.5});
    run(&mut s, "view_range_set", args);
    for p in [plans[1], plans[2]] {
        let r = range_of(&s, p).unwrap();
        assert_eq!(r.depth, RangePlane { level: RangeLevel::Level(cc_core::LevelId(levels[0])), offset: -0.5 });
        let v = run(&mut s, "view_get", json!({"view": p}));
        assert_eq!(v["params"]["cut_height"], json!(1.5));
        assert!(all(&lines(&mut s, p, column), LineStyle::Cut));
    }
    assert_eq!(range_of(&s, plans[3]), Some(ViewRange::default()));
    // Every floor plan: structural and services plans too.
    let out = run(&mut s, "view_range_set", json!({"all": true, "depth": {"level": "below"}}));
    let floor_plans = s.project().views.values().filter(|v| v.kind.takes_range()).count();
    assert_eq!(out["views"].as_array().unwrap().len(), floor_plans);
    assert!(s.project().views.values().filter(|v| v.kind.takes_range()).all(|v| v.range.is_some()));
    // Fields left out kept each plan's: the depth's offset stays.
    assert_eq!(range_of(&s, plans[1]).unwrap().depth.offset, -0.5);
    assert_eq!(range_of(&s, plans[1]).unwrap().depth.level, RangeLevel::Below);
}

#[test]
fn a_range_set_is_one_undo_step() {
    let (mut s, levels, column, _) = tower();
    let first = plan_of(&s, levels[1]);
    run(&mut s, "view_range_set", json!({"all": true, "clear": true}));
    assert!(s.project().views.values().all(|v| v.range.is_none()));
    assert!(all(&lines(&mut s, first, column), LineStyle::Cut));
    run(&mut s, "view_range_set", json!({"all": true}));
    assert!(all(&lines(&mut s, first, column), LineStyle::Cut));
    run(&mut s, "undo", json!({}));
    assert!(s.project().views.values().all(|v| v.range.is_none()));
    assert!(all(&lines(&mut s, first, column), LineStyle::Cut));
    run(&mut s, "redo", json!({}));
    assert_eq!(range_of(&s, first), Some(ViewRange::default()));
}

#[test]
fn ranges_out_of_order_and_wrong_views_are_refused() {
    let (mut s, levels, _, _) = tower();
    let first = plan_of(&s, levels[1]);
    // The bottom above the cut plane.
    let high = json!({"views": [first], "bottom": {"level": "this", "offset": 2.0}});
    assert_eq!(fails(&mut s, "view_range_set", high), ErrorCode::InvalidArguments);
    // The top under the cut plane.
    let low = json!({"views": [first], "top": {"level": "this", "offset": 1.0}});
    assert_eq!(fails(&mut s, "view_range_set", low), ErrorCode::InvalidArguments);
    // The view depth above the bottom.
    let depth = json!({"views": [first], "depth": {"level": "above"}});
    assert_eq!(fails(&mut s, "view_range_set", depth), ErrorCode::InvalidArguments);
    // An offset too large, an unknown level, a cleared range with planes, nothing named.
    let far = json!({"views": [first], "top": {"offset": 1e5}});
    assert_eq!(fails(&mut s, "view_range_set", far), ErrorCode::InvalidArguments);
    let unknown = json!({"views": [first], "top": {"level": "Nowhere"}});
    assert_eq!(fails(&mut s, "view_range_set", unknown), ErrorCode::NotFound);
    let both = json!({"views": [first], "clear": true, "cut": 1.0});
    assert_eq!(fails(&mut s, "view_range_set", both), ErrorCode::InvalidArguments);
    assert_eq!(fails(&mut s, "view_range_set", json!({})), ErrorCode::InvalidArguments);
    // Only floor plans take one.
    let elevation = id(&run(&mut s, "view_create", json!({"kind": "elevation"})));
    assert_eq!(fails(&mut s, "view_range_set", json!({"views": [elevation]})), ErrorCode::InvalidArguments);
    let ceiling = id(&run(&mut s, "view_create", json!({"kind": "ceiling_plan"})));
    assert_eq!(fails(&mut s, "view_range_set", json!({"views": [ceiling]})), ErrorCode::InvalidArguments);
    // Nothing changed.
    assert_eq!(range_of(&s, first), Some(ViewRange::default()));
    // view_set takes the range too, checked the same way, and a cut height out of it is refused.
    run(&mut s, "view_set", json!({"view": first, "range": {"depth": {"level": "below"}}}));
    assert_eq!(range_of(&s, first).unwrap().depth.level, RangeLevel::Below);
    let over = json!({"view": first, "params": {"cut_height": 3.5}});
    assert_eq!(fails(&mut s, "view_set", over), ErrorCode::InvalidArguments);
    run(&mut s, "view_set", json!({"view": first, "range": null}));
    assert_eq!(range_of(&s, first), None);
}

#[test]
fn a_template_sets_the_range_of_its_plans() {
    let (mut s, levels, column, _) = tower();
    let plans: Vec<u64> = levels.iter().map(|l| plan_of(&s, *l)).collect();
    let t = id(&run(&mut s, "template_create", json!({"name": "Framing", "view": plans[1]})));
    run(&mut s, "view_template_assign", json!({"views": [plans[1], plans[2]], "template": t}));
    let range = json!({"top": {"level": "above"}, "bottom": {"level": "this"}, "depth": {"level": "below"}});
    let out = run(&mut s, "template_set", json!({"template": t, "view_range": range}));
    assert_eq!(out["include"]["view_range"], json!(true));
    assert_eq!(out["view_range"]["depth"], json!({"level": "below", "offset": 0.0}));
    for p in [plans[1], plans[2]] {
        assert_eq!(range_of(&s, p).unwrap().depth.level, RangeLevel::Below, "{p}");
        assert!(all(&lines(&mut s, p, column), LineStyle::Cut));
    }
    assert_eq!(range_of(&s, plans[3]).unwrap().depth.level, RangeLevel::This);
    // The plans' range is the template's: setting it on one is refused,
    // and `all` skips them.
    let set = json!({"views": [plans[1]], "top": {"offset": 0.5}});
    assert_eq!(fails(&mut s, "view_range_set", set), ErrorCode::Rejected);
    let out = run(&mut s, "view_range_set", json!({"all": true, "bottom": {"offset": 0.1}}));
    let skipped: Vec<u64> = out["skipped"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect();
    assert!(skipped.contains(&plans[1]) && skipped.contains(&plans[2]), "{out}");
    assert_eq!(range_of(&s, plans[3]).unwrap().bottom.offset, 0.1);
    // A range out of order in one of its plans is refused.
    let bad = json!({"template": t, "view_range": {"bottom": {"level": "above"}}});
    assert_eq!(fails(&mut s, "template_set", bad), ErrorCode::InvalidArguments);
    // Undo takes the template's range back from its plans.
    run(&mut s, "undo", json!({}));
    run(&mut s, "undo", json!({}));
    assert_eq!(range_of(&s, plans[1]).unwrap().depth.level, RangeLevel::This);
    // Without the template controlling it, plans keep their own.
    run(&mut s, "redo", json!({}));
    run(&mut s, "template_set", json!({"template": t, "include": {"view_range": false}}));
    run(&mut s, "view_range_set", json!({"views": [plans[1]], "top": {"offset": 0.5}}));
    assert_eq!(range_of(&s, plans[1]).unwrap().top.offset, 0.5);
    assert_eq!(range_of(&s, plans[2]).unwrap().top.offset, 0.0);
}

#[test]
fn deleting_a_level_a_range_measures_from_leaves_the_plans_own() {
    let (mut s, levels, _, _) = tower();
    let roof = plan_of(&s, levels[3]);
    let depth = json!({"views": [roof], "depth": {"level": levels[1]}});
    run(&mut s, "view_range_set", depth);
    run(&mut s, "level_delete", json!({"level": levels[1]}));
    let r = range_of(&s, roof).unwrap();
    assert_eq!(r.depth.level, RangeLevel::This);
}

/// A range in a saved file is read back as it was; a plan without one (as
/// in older files) reads with none.
#[test]
fn ranges_are_saved_and_read_back() {
    let (mut s, levels, _, _) = tower();
    let first = plan_of(&s, levels[1]);
    run(&mut s, "view_range_set", json!({"views": [first], "depth": {"level": "unlimited"}}));
    let ground = plan_of(&s, levels[0]);
    run(&mut s, "view_range_set", json!({"views": [ground], "clear": true}));
    let text = cc_core::to_ron(s.project()).unwrap();
    let back = cc_core::from_ron(&text).unwrap();
    assert_eq!(back.view(ViewId(first)).unwrap().range, range_of(&s, first));
    assert_eq!(back.view(ViewId(first)).unwrap().range.unwrap().depth.level, RangeLevel::Unlimited);
    assert!(back.views.values().all(|v| v.range == range_of(&s, v.id.0)));
    assert!(back.view(ViewId(ground)).unwrap().range.is_none() && !text.contains("range: None"));
}
