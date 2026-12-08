//! Text types format their notes: bold, italic, underline, letters' width,
//! line spacing and tab stops (paper millimeters), in the drawing and its
//! exports.

// Test helpers outside #[test] functions may fail loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use cc_engine::{ErrorCode, Session};
use cc_views::{LineStyle, Prim};
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, args: Value) -> Value {
    s.execute(name, args).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

#[test]
fn a_formatted_text_type_draws_bold_underlined_text_aligned_on_its_tabs() {
    let mut s = Session::default();
    let view = run(&mut s, "view_create", json!({"kind": "drafting", "name": "Notes"}))["id"].as_u64().unwrap();
    let text_type = run(&mut s, "types_list", json!({"category": "text"}))[0]["id"].clone();
    let notes = run(&mut s, "type_duplicate", json!({"type": text_type, "name": "Notes 2.5"}))["id"].clone();
    let format = json!({"bold": true, "underline": true, "width_factor": 0.8, "line_spacing": 1.5, "tab_stops": [8.0]});
    run(&mut s, "type_set", json!({"type": notes, "params": {"format": format}}));
    let got = run(&mut s, "type_get", json!({"type": notes}));
    assert_eq!(got["params"]["format"]["tab_stops"], json!([8.0]), "{got}");
    // A bad format is refused.
    let bad = s.execute("type_set", json!({"type": notes, "params": {"format": {"width_factor": 0}}})).unwrap_err();
    assert_eq!(bad.code, ErrorCode::InvalidArguments);

    // Numbered notes: the numbers differ in width, the texts after the tab line up.
    let note = json!({"view": view, "type": notes, "position": [0.0, 0.0], "text": "1.\tFirst note\n10.\tSecond note"});
    let id = run(&mut s, "text_create", note)["id"].as_u64().unwrap();
    let d = s.drawing(cc_core::ViewId(view)).unwrap();
    let texts: Vec<_> = d
        .prims
        .iter()
        .filter_map(|p| match p {
            Prim::Text { text, pos, style, element: Some(e), .. } if e.0 == id => Some((text.as_str(), *pos, *style)),
            _ => None,
        })
        .collect();
    let at = |t: &str| texts.iter().find(|(x, ..)| *x == t).unwrap_or_else(|| panic!("{t} in {texts:?}")).1;
    let (first, second) = (at("First note"), at("Second note"));
    assert!((first.x - second.x).abs() < 1e-9, "aligned on the tab: {first} {second}");
    let scale = run(&mut s, "view_get", json!({"view": view}))["scale"].as_f64().unwrap();
    assert!((first.x - at("1.").x - 8.0 * scale / 1000.0).abs() < 1e-9, "at the 8 mm stop");
    // One and a half times the normal spacing of 1.6 text heights.
    assert!((first.y - second.y - 1.5 * 1.6 * 2.5 * scale / 1000.0).abs() < 1e-9);
    assert!(texts.iter().all(|(.., st)| st.bold && !st.italic && st.width_factor == 0.8));
    // Each piece is underlined.
    let underlines = d
        .prims
        .iter()
        .filter(|p| {
            matches!(p, Prim::Line { style: LineStyle::Annotation, element: Some(e), a, b, .. }
                if e.0 == id && (a.y - b.y).abs() < 1e-12)
        })
        .count();
    assert_eq!(underlines, 4);

    // The SVG export writes the pieces bold.
    let path = std::env::temp_dir().join(format!("ccad-text-format-{}.svg", std::process::id()));
    run(&mut s, "view_export", json!({"view": view, "path": path}));
    let svg = std::fs::read_to_string(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    let bold = svg.lines().filter(|l| l.starts_with("<text") && l.contains(r#"font-weight="bold""#)).count();
    assert_eq!(bold, 4, "{svg}");
}

#[test]
fn title_block_texts_take_a_format() {
    let mut s = Session::default();
    let tb = run(&mut s, "types_list", json!({"category": "titleblock"}))[0]["id"].clone();
    let piece = json!({"kind": "text", "x": 20, "y": 100, "text": "ENGINEER, SE", "size": 3.5,
        "format": {"bold": true, "width_factor": 0.75}});
    run(&mut s, "component_sheet_piece_add", json!({"type": tb, "piece": piece}));
    let sheet = run(&mut s, "view_create", json!({"kind": "sheet", "name": "S1"}))["id"].as_u64().unwrap();
    let composed = s.sheet(cc_core::ViewId(sheet)).unwrap();
    let style = composed.drawing.prims.iter().find_map(|p| match p {
        Prim::Text { text, style, .. } if text == "ENGINEER, SE" => Some(*style),
        _ => None,
    });
    let style = style.expect("the text on the sheet");
    assert!(style.bold && style.width_factor == 0.75);
    let bad = json!({"kind": "text", "x": 20, "y": 90, "text": "x", "format": {"tab_stops": [5, 2]}});
    let err = s.execute("component_sheet_piece_add", json!({"type": tb, "piece": bad})).unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidArguments);
}
