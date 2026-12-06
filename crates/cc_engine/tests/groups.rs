//! Groups (issue #568): named, renamed, edited by adding and taking out
//! elements, deleted with or without their elements, and placed again as
//! copies, each copy a new group that remembers the one it came from.

// Test helpers outside #[test] functions may fail loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use cc_engine::{ErrorCode, Session};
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

fn ids(v: &Value) -> Vec<u64> {
    v.as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect()
}

/// Two walls with a door in the first, and a column apart.
fn sample(s: &mut Session) -> (u64, u64, u64, u64) {
    let a = id(&run(s, "wall_create", json!({"start": [0, 0], "end": [4, 0]})));
    let b = id(&run(s, "wall_create", json!({"start": [4, 0], "end": [4, 3]})));
    let door = id(&run(s, "door_create", json!({"wall": a})));
    let c = id(&run(s, "column_create", json!({"position": [8, 8]})));
    (a, b, door, c)
}

fn group(s: &mut Session, gid: u64) -> Value {
    let list = run(s, "groups_list", json!({}));
    list.as_array().unwrap().iter().find(|g| g["id"] == gid).cloned().unwrap_or(Value::Null)
}

#[test]
fn groups_are_named_and_renamed_with_unique_names() {
    let mut s = Session::default();
    let (a, b, _, c) = sample(&mut s);
    let g = id(&run(&mut s, "group_create", json!({"ids": [a, b], "name": "  Bathroom "})));
    assert_eq!(group(&mut s, g)["name"], "Bathroom");
    // A name is not empty and not taken.
    let door_wall = id(&run(&mut s, "wall_create", json!({"start": [0, 6], "end": [3, 6]})));
    assert_eq!(
        fails(&mut s, "group_create", json!({"ids": [c, door_wall], "name": "Bathroom"})),
        ErrorCode::InvalidArguments
    );
    let other = id(&run(&mut s, "group_create", json!({"ids": [c, door_wall], "name": "Kitchen"})));
    assert_eq!(fails(&mut s, "group_rename", json!({"group": g, "name": "Kitchen"})), ErrorCode::InvalidArguments);
    assert_eq!(fails(&mut s, "group_rename", json!({"group": g, "name": " "})), ErrorCode::InvalidArguments);
    assert_eq!(fails(&mut s, "group_rename", json!({"group": 999_999, "name": "X"})), ErrorCode::NotFound);
    // Renaming to its own name is fine; a group is found by its name too.
    run(&mut s, "group_rename", json!({"group": g, "name": "Bathroom"}));
    run(&mut s, "group_rename", json!({"group": "Bathroom", "name": "Suite"}));
    assert_eq!(group(&mut s, g)["name"], "Suite");
    // The list is ordered by name.
    let names: Vec<String> = run(&mut s, "groups_list", json!({}))
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["name"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(names, ["Kitchen", "Suite"]);
    run(&mut s, "undo", json!({}));
    assert_eq!(group(&mut s, g)["name"], "Bathroom", "a rename is one undo step");
    assert!(group(&mut s, other).is_object());
}

#[test]
fn elements_are_added_and_taken_out_and_an_empty_group_goes() {
    let mut s = Session::default();
    let (a, b, _, c) = sample(&mut s);
    let d = id(&run(&mut s, "column_create", json!({"position": [10, 8]})));
    let g = id(&run(&mut s, "group_create", json!({"ids": [a, b]})));
    let other = id(&run(&mut s, "group_create", json!({"ids": [d, c]})));
    // Adding an element of another group moves it here.
    let out = run(&mut s, "group_add", json!({"group": g, "ids": [c, a]}));
    assert_eq!(ids(&out["added"]), vec![c], "a member already in is ignored");
    assert_eq!(ids(&group(&mut s, g)["members"]), vec![a, b, c]);
    assert_eq!(ids(&group(&mut s, other)["members"]), vec![d]);
    assert_eq!(run(&mut s, "element_get", json!({"id": c}))["group"], g);
    // Nothing new to add is refused.
    assert_eq!(fails(&mut s, "group_add", json!({"group": g, "ids": [a]})), ErrorCode::InvalidArguments);
    // Moving the last member out of a group deletes that group.
    run(&mut s, "group_add", json!({"group": g, "ids": [d]}));
    assert!(group(&mut s, other).is_null());
    run(&mut s, "undo", json!({}));
    assert_eq!(ids(&group(&mut s, other)["members"]), vec![d], "an add is one undo step");

    // Taking out: only members, and the last one deletes the group.
    assert_eq!(fails(&mut s, "group_remove", json!({"group": g, "ids": [d]})), ErrorCode::InvalidArguments);
    let out = run(&mut s, "group_remove", json!({"group": g, "ids": [c]}));
    assert_eq!(out["group_deleted"], false);
    assert!(run(&mut s, "element_get", json!({"id": c}))["group"].is_null());
    let out = run(&mut s, "group_remove", json!({"group": g, "ids": [a, b]}));
    assert_eq!(out["group_deleted"], true);
    assert!(group(&mut s, g).is_null());
    assert!(s.project().element(cc_core::ElementId(a)).is_some(), "the elements stay");
    run(&mut s, "undo", json!({}));
    assert_eq!(ids(&group(&mut s, g)["members"]), vec![a, b]);
}

#[test]
fn deleting_a_group_deletes_its_elements_or_only_the_group() {
    let mut s = Session::default();
    let (a, b, door, c) = sample(&mut s);
    let g = id(&run(&mut s, "group_create", json!({"ids": [a, b], "name": "Walls"})));
    let out = run(&mut s, "group_delete", json!({"group": "Walls"}));
    assert_eq!(ids(&out["deleted"]), vec![a, b]);
    let p = s.project();
    assert!(p.groups.is_empty());
    for gone in [a, b, door] {
        assert!(p.element(cc_core::ElementId(gone)).is_none(), "{gone} goes (the door with its wall)");
    }
    assert!(p.element(cc_core::ElementId(c)).is_some());
    run(&mut s, "undo", json!({}));
    assert_eq!(ids(&group(&mut s, g)["members"]), vec![a, b], "one undo step brings back group and elements");
    run(&mut s, "group_delete", json!({"group": g, "elements": false}));
    assert!(s.project().groups.is_empty());
    assert!(s.project().element(cc_core::ElementId(a)).is_some());
}

#[test]
fn placing_a_group_copies_its_elements_as_a_new_group() {
    let mut s = Session::default();
    let (a, b, _, _) = sample(&mut s);
    let g = id(&run(&mut s, "group_create", json!({"ids": [a, b], "name": "Corner"})));
    let base = group(&mut s, g)["base"].clone();
    let (bx, by) = (base[0].as_f64().unwrap(), base[1].as_f64().unwrap());
    // The base point is the low corner of the walls' bodies.
    assert!(bx <= 0.0 && by < 0.0 && bx > -0.5 && by > -0.5, "{base}");
    let before = s.project().elements.len();

    let placed = run(&mut s, "group_place", json!({"group": g, "delta": [10, 0]}));
    assert_eq!(placed["name"], "Corner 2");
    assert_eq!(placed["source"], g);
    let created = ids(&placed["created"]);
    assert_eq!(created.len(), 3, "both walls and the door of the first");
    assert_eq!(s.project().elements.len(), before + 3);
    let copy = group(&mut s, id(&placed));
    assert_eq!(ids(&copy["members"]), created);
    assert_eq!(copy["source"], g);
    let start = |s: &mut Session, w: u64| run(s, "element_get", json!({"id": w}))["params"]["start"].clone();
    let walls: Vec<u64> = created
        .iter()
        .copied()
        .filter(|w| s.project().element(cc_core::ElementId(*w)).is_some_and(|e| e.as_wall().is_some()))
        .collect();
    assert_eq!(start(&mut s, walls[0]), json!([10.0, 0.0]));
    // The door is hosted by the copied wall.
    let door = created.iter().copied().find(|d| !walls.contains(d)).unwrap();
    let host = s.project().element(cc_core::ElementId(door)).and_then(|e| e.as_hosted()).map(|h| h.host.0);
    assert_eq!(host, Some(walls[0]));

    // One undo step takes the copy and its group away.
    run(&mut s, "undo", json!({}));
    assert_eq!(s.project().elements.len(), before);
    assert_eq!(s.project().groups.len(), 1);
    run(&mut s, "redo", json!({}));

    // By position: the base point lands there. A copy of a copy names the original.
    let again = run(&mut s, "group_place", json!({"group": id(&placed), "position": [bx, by + 20.0]}));
    assert_eq!(again["name"], "Corner 3");
    assert_eq!(again["source"], g);
    let moved = group(&mut s, id(&again))["base"].clone();
    assert!((moved[0].as_f64().unwrap() - bx).abs() < 1e-9 && (moved[1].as_f64().unwrap() - by - 20.0).abs() < 1e-9);

    // On another level, with a name of its own.
    let upper = id(&run(&mut s, "level_create", json!({"name": "Upper", "elevation": 3.0})));
    let up = run(&mut s, "group_place", json!({"group": g, "delta": [0, 0], "level": "Upper", "name": "Upper corner"}));
    assert_eq!(up["name"], "Upper corner");
    for e in ids(&up["created"]) {
        assert_eq!(s.project().element(cc_core::ElementId(e)).map(|e| e.level.0), Some(upper));
    }

    // Deleting the original forgets it as a source.
    run(&mut s, "group_delete", json!({"group": g}));
    assert!(group(&mut s, id(&placed))["source"].is_null());

    // Refused: no place given, both given, a taken name, a missing group.
    let p = id(&placed);
    assert_eq!(fails(&mut s, "group_place", json!({"group": p})), ErrorCode::InvalidArguments);
    let both = json!({"group": p, "delta": [1, 0], "position": [0, 0]});
    assert_eq!(fails(&mut s, "group_place", both), ErrorCode::InvalidArguments);
    let taken = json!({"group": p, "delta": [1, 0], "name": "Corner 3"});
    assert_eq!(fails(&mut s, "group_place", taken), ErrorCode::InvalidArguments);
    assert_eq!(fails(&mut s, "group_place", json!({"group": 999_999, "delta": [1, 0]})), ErrorCode::NotFound);
}

/// A group's `source` survives a save and load.
#[test]
fn a_placed_group_keeps_its_source_in_the_file() {
    let mut s = Session::default();
    let (a, b, _, _) = sample(&mut s);
    let g = id(&run(&mut s, "group_create", json!({"ids": [a, b]})));
    let placed = id(&run(&mut s, "group_place", json!({"group": g, "delta": [10, 0]})));
    let text = cc_core::to_ron(s.project()).unwrap();
    let p = cc_core::from_ron(&text).unwrap();
    assert_eq!(p.groups[&cc_core::GroupId(placed)].source, Some(cc_core::GroupId(g)));
}
