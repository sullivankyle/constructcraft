//! Slabs in the plans of the levels they lie in (issue #607): a floor shows
//! in a plan by its elevation against the plan's range, not by the level it
//! is assigned to, so the same slab draws the same whichever level holds it.

// Test helpers outside #[test] functions may fail loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use cc_core::{ViewId, ViewKind};
use cc_engine::Session;
use cc_views::{LineStyle, Prim};
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, args: Value) -> Value {
    s.execute(name, args).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn id(v: &Value) -> u64 {
    v["id"].as_u64().unwrap_or_else(|| panic!("no id in {v}"))
}

/// The ids and elevations of the levels, from the lowest up.
fn levels(s: &mut Session) -> Vec<(u64, f64)> {
    let levels = run(s, "levels_list", json!({}));
    let mut all: Vec<(u64, f64)> = levels
        .as_array()
        .unwrap()
        .iter()
        .map(|l| (l["id"].as_u64().unwrap(), l["elevation"].as_f64().unwrap()))
        .collect();
    all.sort_by(|a, b| a.1.total_cmp(&b.1));
    all
}

/// The floor plan of `level`, architectural or structural.
fn plan_of(s: &Session, level: u64, structural: bool) -> ViewId {
    let plan = s.project().views.values().find(|v| match v.kind {
        ViewKind::FloorPlan { level: l, structural: st, mep, .. } => l.0 == level && st == structural && mep.is_none(),
        _ => false,
    });
    plan.unwrap_or_else(|| panic!("no floor plan of level {level}")).id
}

/// The styles of the lines of `element` in the floor plan of `level`.
fn lines(s: &mut Session, (level, structural): (u64, bool), element: u64) -> Vec<LineStyle> {
    let d = s.drawing(plan_of(s, level, structural)).unwrap();
    d.prims
        .iter()
        .filter_map(|p| match p {
            Prim::Line { style, element: Some(e), .. } if e.0 == element => Some(*style),
            _ => None,
        })
        .collect()
}

/// Whether every line is of `style` (and there is one).
fn all(lines: &[LineStyle], style: LineStyle) -> bool {
    !lines.is_empty() && lines.iter().all(|s| *s == style)
}

const SLAB: [[f64; 2]; 4] = [[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]];

#[test]
fn a_slab_shows_by_its_elevation_whichever_level_holds_it() {
    let mut s = Session::default();
    let all_levels = levels(&mut s);
    assert!(all_levels.len() >= 2, "the template has an upper level");
    let ((ground, ground_z), (upper, upper_z)) = (all_levels[0], all_levels[1]);
    let rise = upper_z - ground_z;

    // The same slab at the upper level's floor: on the ground floor raised by
    // a story (case 1), and on the upper level with no offset (case 2).
    let raised = json!({"boundary": SLAB, "level": ground, "offset": rise});
    let raised = id(&run(&mut s, "floor_create", raised));
    let lifted = json!({"boundary": SLAB.map(|[x, y]| [x + 10.0, y]), "level": upper});
    let lifted = id(&run(&mut s, "floor_create", lifted));

    for level in [ground, upper] {
        run(&mut s, "view_create", json!({"kind": "structural_plan", "level": level}));
    }
    for structural in [false, true] {
        let (below, above) = ((ground, structural), (upper, structural));
        for slab in [raised, lifted] {
            // The ground floor plan sees it overhead, dashed.
            let seen = lines(&mut s, below, slab);
            assert!(all(&seen, LineStyle::Hidden), "slab {slab} below (structural {structural}): {seen:?}");
            // The upper plan sees it under its cut plane, as the floor it stands on.
            let seen = lines(&mut s, above, slab);
            assert!(all(&seen, LineStyle::Projection), "slab {slab} above (structural {structural}): {seen:?}");
        }
    }
}

#[test]
fn a_slab_shows_only_in_the_plans_whose_range_holds_it() {
    let mut s = Session::default();
    let all_levels = levels(&mut s);
    let ((ground, _), (upper, upper_z)) = (all_levels[0], all_levels[1]);
    // Two more stories above: the ground slab is far below their plans, and
    // a slab of the top story far above the ground floor's plan.
    let second = id(&run(&mut s, "level_create", json!({"name": "L2", "elevation": upper_z + 3.0})));
    let third = id(&run(&mut s, "level_create", json!({"name": "L3", "elevation": upper_z + 6.0})));
    let ground_slab = id(&run(&mut s, "floor_create", json!({"boundary": SLAB, "level": ground})));
    let top_slab = id(&run(&mut s, "floor_create", json!({"boundary": SLAB, "level": third})));

    assert!(all(&lines(&mut s, (ground, false), ground_slab), LineStyle::Projection));
    for level in [upper, second, third] {
        let seen = lines(&mut s, (level, false), ground_slab);
        assert!(seen.is_empty(), "the ground slab in the plan of {level}: {seen:?}");
    }
    for level in [ground, upper] {
        let seen = lines(&mut s, (level, false), top_slab);
        assert!(seen.is_empty(), "the top slab in the plan of {level}: {seen:?}");
    }
    // The story below the top slab sees it overhead; its own plan, as its floor.
    assert!(all(&lines(&mut s, (second, false), top_slab), LineStyle::Hidden));
    assert!(all(&lines(&mut s, (third, false), top_slab), LineStyle::Projection));
}

#[test]
fn a_sunken_slab_shows_in_its_own_plan_and_floors_above_hide_lower_ones() {
    let mut s = Session::default();
    let all_levels = levels(&mut s);
    let ((ground, _), (upper, _)) = (all_levels[0], all_levels[1]);
    // A slab a little under the upper level's floor (a sunken bathroom), outside its slab.
    let sunken = json!({"boundary": SLAB, "level": upper, "offset": -0.2});
    let sunken = id(&run(&mut s, "floor_create", sunken));
    assert!(all(&lines(&mut s, (upper, false), sunken), LineStyle::Projection));
    // Under the upper floor's slab, a slab lower in the story is not seen from above.
    let mezzanine = json!({"boundary": SLAB.map(|[x, y]| [x + 20.0, y]), "level": upper, "offset": -0.5});
    let mezzanine = id(&run(&mut s, "floor_create", mezzanine));
    let cover = [[19.0, -1.0], [27.0, -1.0], [27.0, 5.0], [19.0, 5.0]];
    run(&mut s, "floor_create", json!({"boundary": cover, "level": upper}));
    let seen = lines(&mut s, (upper, false), mezzanine);
    assert!(seen.is_empty(), "the covered slab: {seen:?}");
    // The ground floor plan sees both overhead.
    assert!(all(&lines(&mut s, (ground, false), sunken), LineStyle::Hidden));
}

#[test]
fn a_ceiling_shows_in_the_ceiling_plan_of_the_story_it_hangs_in() {
    let mut s = Session::default();
    let all_levels = levels(&mut s);
    let ((ground, _), (upper, _)) = (all_levels[0], all_levels[1]);
    // On the upper level, but hung under its floor: in the ground floor's story.
    let ceiling = id(&run(&mut s, "ceiling_create", json!({"boundary": SLAB, "level": upper, "offset": -0.4})));
    let ceiling_lines = |s: &mut Session, level: u64| {
        let plan = s.project().views.values().find(|v| match v.kind {
            ViewKind::CeilingPlan { level: l, .. } => l.0 == level,
            _ => false,
        });
        let plan = plan.unwrap_or_else(|| panic!("no ceiling plan of level {level}")).id;
        let d = s.drawing(plan).unwrap();
        d.prims.iter().filter(|p| matches!(p, Prim::Line { element: Some(e), .. } if e.0 == ceiling)).count()
    };
    assert!(ceiling_lines(&mut s, ground) > 0);
    assert_eq!(ceiling_lines(&mut s, upper), 0);
}
