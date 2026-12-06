//! What floor plans write on a mass (#563): the area of its mass floor (the default), its volume,
//! both or nothing, chosen by `plan_label` in `mass_create` and `element_set`.

use cc_engine::{ErrorCode, Session};
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, args: Value) -> Value {
    s.execute(name, args).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn fails(s: &mut Session, name: &str, args: Value) -> ErrorCode {
    s.execute(name, args).unwrap_err().code
}

fn id(v: &Value) -> u64 {
    v["id"].as_u64().unwrap()
}

/// The texts the ground floor plan writes on mass `m`.
fn mass_texts(s: &mut Session, plan: u64, m: u64) -> Vec<String> {
    let d = s.drawing(cc_core::ViewId(plan)).unwrap();
    d.prims
        .iter()
        .filter_map(|p| match p {
            cc_views::Prim::Text { text, element, .. } if element.is_some_and(|e| e.0 == m) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_mass_writes_its_area_its_volume_or_both_in_plans() {
    let mut s = Session::default();
    let levels = run(&mut s, "levels_list", json!({}));
    let ground = levels[0]["name"].clone();
    let plans = run(&mut s, "views_list", json!({"category": "floor_plan"}));
    let plan = plans.as_array().unwrap().iter().find(|v| v["name"] == ground).map(id).unwrap();
    // 2 x 3 m, 4 m high: 6 m² of floor, 24 m³.
    let outline = json!([[0, 0], [2, 0], [2, 3], [0, 3]]);
    let m = id(&run(&mut s, "mass_create", json!({"outline": outline, "height": 4.0})));
    let has = |texts: &[String], what: &str| texts.iter().any(|t| t.contains(what));
    let texts = mass_texts(&mut s, plan, m);
    assert!(has(&texts, "6") && has(&texts, "m²") && !has(&texts, "m³"), "{texts:?}");

    run(&mut s, "element_set", json!({"id": m, "params": {"plan_label": "area_and_volume"}}));
    let texts = mass_texts(&mut s, plan, m);
    assert_eq!(texts.len(), 2, "{texts:?}");
    assert!(texts[0].contains("m²") && texts[1].contains("24") && texts[1].contains("m³"), "{texts:?}");

    run(&mut s, "element_set", json!({"id": m, "params": {"plan_label": "volume"}}));
    let texts = mass_texts(&mut s, plan, m);
    assert!(texts.len() == 1 && texts[0].contains("m³"), "{texts:?}");

    run(&mut s, "element_set", json!({"id": m, "params": {"plan_label": "none"}}));
    assert!(mass_texts(&mut s, plan, m).is_empty());
    let e = run(&mut s, "element_get", json!({"id": m}));
    assert_eq!(e["params"]["plan_label"], "none", "{e}");

    // Created with a label; an unknown one is refused.
    let v =
        id(&run(&mut s, "mass_create", json!({"outline": [[5, 0], [7, 0], [7, 3], [5, 3]], "plan_label": "volume"})));
    let texts = mass_texts(&mut s, plan, v);
    assert!(texts.len() == 1 && texts[0].contains("m³"), "{texts:?}");
    let args = json!({"outline": outline, "plan_label": "weight"});
    assert_eq!(fails(&mut s, "mass_create", args), ErrorCode::InvalidArguments);
}
