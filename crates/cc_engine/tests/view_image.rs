//! `view_image`: a view or sheet as a PNG returned in the result, with no file written.

// Test helpers outside #[test] functions may fail loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use cc_engine::Session;
use serde_json::{Value, json};

/// The id of the first view of a category in the session's project.
fn first_view(s: &mut Session, category: &str) -> Value {
    let views = s.execute("views_list", json!({})).unwrap();
    views.as_array().unwrap().iter().find(|v| v["category"] == category).map(|v| v["id"].clone()).unwrap()
}

/// The PNG of a `view_image` result, checked against its width and height.
fn png(out: &Value) -> Vec<u8> {
    assert_eq!(out["$image"]["mime"], "image/png");
    let bytes = cc_core::raster::base64_decode(out["$image"]["data"].as_str().unwrap()).unwrap();
    let reader = png::Decoder::new(std::io::Cursor::new(&bytes[..])).read_info().unwrap();
    let info = reader.info();
    assert!(info.width > 0 && info.height > 0);
    assert_eq!(
        (info.width as f64, info.height as f64),
        (out["width"].as_f64().unwrap(), out["height"].as_f64().unwrap())
    );
    bytes
}

#[test]
fn a_plan_comes_back_as_a_png() {
    let mut s = Session::default();
    s.execute("wall_create", json!({ "start": [0, 0], "end": [5, 0] })).unwrap();
    let plan = first_view(&mut s, "floor_plan");
    let depth = s.doc.undo_depth();
    let out = s.execute("view_image", json!({ "view": plan })).unwrap();
    png(&out);
    assert_eq!(out["view"], plan);
    assert!(out["scale_text"].is_string(), "{out}");
    assert_eq!(s.doc.undo_depth(), depth, "a query changes nothing");
}

#[test]
fn the_long_side_stays_within_max_px_and_crop_zooms_in() {
    let mut s = Session::default();
    let sheet = s.execute("view_create", json!({ "kind": "sheet" })).unwrap()["id"].clone();
    let whole = s.execute("view_image", json!({ "view": sheet, "max_px": 300 })).unwrap();
    png(&whole);
    assert!(whole["width"].as_f64().unwrap().max(whole["height"].as_f64().unwrap()) <= 300.0, "{whole}");
    assert!(whole["scale_text"].is_null(), "a sheet has no scale");
    // The bottom-right 50 x 40 mm of the paper (where a title block sits), at 200 dpi: 394 x 315.
    let paper = &whole["paper_mm"];
    let w = paper[0].as_f64().unwrap();
    let part =
        s.execute("view_image", json!({ "view": sheet, "dpi": 200, "crop": [[w - 50.0, 0.0], [w, 40.0]] })).unwrap();
    png(&part);
    assert_eq!((part["width"].as_f64().unwrap(), part["height"].as_f64().unwrap()), (394.0, 315.0), "{part}");
    // A crop off the paper, and a resolution that is not positive, are errors.
    assert!(s.execute("view_image", json!({ "view": sheet, "crop": [[w + 1.0, 0], [w + 9.0, 5]] })).is_err());
    assert!(s.execute("view_image", json!({ "view": sheet, "dpi": 0 })).is_err());
}
