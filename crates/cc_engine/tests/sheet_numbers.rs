//! New sheets follow the last sheet created: its paper, its title block
//! and the next number of its numbering (#575).

use cc_engine::{ErrorCode, Session};
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, args: Value) -> Value {
    s.execute(name, args).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn fails(s: &mut Session, name: &str, args: Value) -> ErrorCode {
    s.execute(name, args).map(|v| panic!("{name} should fail, gave {v}")).unwrap_err().code
}

fn new_sheet(s: &mut Session, args: Value) -> Value {
    let mut args = args;
    args["kind"] = json!("sheet");
    run(s, "view_create", args)["params"].clone()
}

#[test]
fn a_new_sheet_takes_the_paper_title_block_and_numbering_of_the_last() {
    let mut s = Session::default();
    let other = run(&mut s, "title_block_create", json!({"name": "Carimbo E"}))["id"].as_u64().unwrap();
    let first = run(&mut s, "view_create", json!({"kind": "sheet"}));
    let first_tb = first["params"]["title_block"].clone();
    assert_ne!(first_tb, json!(other));
    let args = json!({"sheet": first["id"], "size": "A1", "number": "E-01", "portrait": true, "title_block": other});
    run(&mut s, "sheet_set", args);
    let next = new_sheet(&mut s, json!({}));
    assert_eq!(next["size"], "A1", "{next}");
    assert_eq!(next["portrait"], true, "{next}");
    assert_eq!(next["title_block"], json!(other), "{next}");
    assert_eq!(next["number"], "E-02", "{next}");
    assert_eq!(new_sheet(&mut s, json!({}))["number"], "E-03");
}

#[test]
fn the_first_sheet_keeps_the_defaults() {
    let mut s = Session::default();
    // The template's sheets go first.
    for sheet in run(&mut s, "views_list", json!({"category": "sheet"})).as_array().unwrap().clone() {
        run(&mut s, "view_delete", json!({"view": sheet["id"]}));
    }
    let first = new_sheet(&mut s, json!({}));
    assert_eq!(first["size"], "A3", "{first}");
    assert_eq!(first["number"], "A101", "{first}");
    assert!(first["title_block"].is_u64(), "{first}");
    assert_eq!(new_sheet(&mut s, json!({}))["number"], "A102");
}

#[test]
fn the_next_number_keeps_its_zero_padding_and_skips_numbers_in_use() {
    let mut s = Session::default();
    for (last, next) in [("E-09", "E-10"), ("A099", "A100"), ("7", "8"), ("X-999", "X-1000")] {
        let sheet = run(&mut s, "view_create", json!({"kind": "sheet"}));
        run(&mut s, "sheet_set", json!({"sheet": sheet["id"], "number": last}));
        assert_eq!(new_sheet(&mut s, json!({}))["number"], next, "after {last}");
    }
    // E-02 and E-03 are taken by older sheets: after E-01 comes E-04.
    let mut s = Session::default();
    for n in ["E-02", "E-03", "E-01"] {
        let sheet = run(&mut s, "view_create", json!({"kind": "sheet"}));
        run(&mut s, "sheet_set", json!({"sheet": sheet["id"], "number": n}));
    }
    assert_eq!(new_sheet(&mut s, json!({}))["number"], "E-04");
}

#[test]
fn a_last_number_without_digits_falls_back_to_the_default_numbering() {
    let mut s = Session::default();
    let sheet = run(&mut s, "view_create", json!({"kind": "sheet"}));
    run(&mut s, "sheet_set", json!({"sheet": sheet["id"], "number": "CAPA"}));
    // Four sheets with the template's: A105 onward, skipping the one in use.
    run(&mut s, "view_create", json!({"kind": "sheet", "number": "A105"}));
    let last = run(&mut s, "view_create", json!({"kind": "sheet", "number": "INDICE"}));
    assert_eq!(last["params"]["number"], "INDICE");
    assert_eq!(new_sheet(&mut s, json!({}))["number"], "A106");
}

#[test]
fn explicit_size_number_and_title_block_are_honoured() {
    let mut s = Session::default();
    let tb = run(&mut s, "title_block_create", json!({"name": "Carimbo B"}))["id"].as_u64().unwrap();
    let sheet = new_sheet(&mut s, json!({"size": "a2", "number": " E-05 ", "title_block": "Carimbo B"}));
    assert_eq!(sheet["size"], "A2", "{sheet}");
    assert_eq!(sheet["number"], "E-05", "{sheet}");
    assert_eq!(sheet["title_block"], json!(tb), "{sheet}");
    let custom = new_sheet(&mut s, json!({"size": {"width": 1000, "height": 594}, "title_block": null}));
    assert!(custom["title_block"].is_null(), "{custom}");
    assert_eq!(custom["number"], "E-06", "{custom}");
    // Bad values, and sheet parameters on other views, are refused.
    for bad in [
        json!({"kind": "sheet", "size": "B4"}),
        json!({"kind": "sheet", "size": {"width": 10, "height": 10}}),
        json!({"kind": "sheet", "number": "  "}),
        json!({"kind": "sheet", "title_block": "Nope"}),
        json!({"kind": "three_d", "size": "A1"}),
        json!({"kind": "drafting", "number": "E-09"}),
        json!({"kind": "legend", "title_block": null}),
    ] {
        assert!(s.execute("view_create", bad.clone()).is_err(), "{bad}");
    }
}

#[test]
fn a_number_in_use_is_refused() {
    let mut s = Session::default();
    new_sheet(&mut s, json!({"number": "E-01"}));
    let sheets = |s: &mut Session| run(s, "views_list", json!({"category": "sheet"})).as_array().map(Vec::len);
    let before = sheets(&mut s);
    assert_eq!(fails(&mut s, "view_create", json!({"kind": "sheet", "number": "E-01"})), ErrorCode::InvalidArguments);
    let err = s.execute("view_create", json!({"kind": "sheet", "number": " E-01"})).unwrap_err();
    assert!(err.message.contains("E-01"), "{}", err.message);
    assert_eq!(sheets(&mut s), before);
}
