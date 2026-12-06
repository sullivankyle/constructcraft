//! `element_set` (and the other merge patches) refuse a field the value does
//! not have, at any depth, instead of dropping it silently; the known fields
//! still go through, empty values included.

// Test helpers outside #[test] functions may fail loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use cc_engine::{ErrorCode, Session};
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, args: Value) -> Value {
    s.execute(name, args).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn fails(s: &mut Session, name: &str, args: Value) -> (ErrorCode, String) {
    let e = s.execute(name, args).map(|v| panic!("{name} should fail, gave {v}")).unwrap_err();
    (e.code, e.message)
}

#[test]
fn unknown_fields_in_params_are_refused() {
    let mut s = Session::default();
    let beam =
        run(&mut s, "beam_create", json!({"start": [0, 0], "end": [4, 0], "top_offset": 3.0}))["id"].as_u64().unwrap();
    let before = run(&mut s, "element_get", json!({"id": beam}))["params"].clone();
    let (code, message) = fails(&mut s, "element_set", json!({"id": beam, "params": {"no_such_field": 1}}));
    assert_eq!(code, ErrorCode::InvalidArguments);
    assert_eq!(message, "unknown field `no_such_field`");
    // Nothing changed, and nothing to undo.
    assert_eq!(run(&mut s, "element_get", json!({"id": beam}))["params"], before);
    // A known field changes, even to an empty value; an unknown one is refused even empty.
    run(&mut s, "element_set", json!({"id": beam, "params": {"top_offset": 0.5}}));
    run(&mut s, "element_set", json!({"id": beam, "params": {"top_offset": 0.0}}));
    let (code, _) = fails(&mut s, "element_set", json!({"id": beam, "params": {"no_such_field": null}}));
    assert_eq!(code, ErrorCode::InvalidArguments);

    // Deeper: a field inside a reinforcement layout.
    let set = run(&mut s, "rebar_create", json!({"host": beam, "layout": "stirrups"}));
    let set = set["created"].as_array().map_or_else(|| set["id"].as_u64().unwrap(), |c| c[0].as_u64().unwrap());
    let layout = run(&mut s, "element_get", json!({"id": set}))["params"]["layout"].clone();
    let variant = layout.as_object().unwrap().keys().next().unwrap().clone();
    let (code, message) =
        fails(&mut s, "element_set", json!({"id": set, "params": {"layout": {variant.clone(): {"spacingg": 0.2}}}}));
    assert_eq!(code, ErrorCode::InvalidArguments);
    // serde names the field without the variant (`layout.spacingg`).
    assert_eq!(message, "unknown field `layout.spacingg`");
    run(&mut s, "element_set", json!({"id": set, "params": {"layout": {variant: {"spacing": 0.2}}}}));
}
