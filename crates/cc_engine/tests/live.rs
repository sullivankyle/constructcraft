//! The live link without the app: requests work with files only in the allowed folders (the
//! open project's folder and the extra ones), never the project's own file, and cannot replace
//! the open project; each edit is one undo step, the connection checks the token and bounds its lines, and the client reports
//! a lost or broken connection as an `io` error.

// Test helpers outside #[test] functions may fail loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use cc_engine::Session;
use cc_engine::live::{Client, Endpoint, MAX_LINE, new_token, run_request, serve_connection, switched_off};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};

fn walls(s: &mut Session) -> usize {
    s.execute("elements_list", json!({ "category": "wall" })).unwrap().as_array().map_or(0, Vec::len)
}

/// Serve `requests` (one JSON value per line) over an in-memory connection, running each in `s`.
fn serve(s: &mut Session, token: &str, requests: &[Value]) -> Vec<Value> {
    let input: String = requests.iter().map(|r| format!("{r}\n")).collect();
    let mut out = Vec::new();
    serve_connection(input.as_bytes(), &mut out, token, |command, args| Some(run_request(s, &command, args, &[])));
    String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

#[test]
fn endpoints_round_trip_and_tokens_differ() {
    let e = Endpoint { port: 4242, token: new_token(), pid: 7 };
    assert_eq!(Endpoint::from_json(&e.to_json()), Some(e.clone()));
    assert_eq!(e.token.len(), 32);
    assert_ne!(new_token(), new_token());
    // A discovery file that a crash or another program left half written is ignored.
    for bad in [
        json!({}),
        json!({ "port": 0, "token": "t" }),
        json!({ "port": 70000, "token": "t" }),
        json!({ "port": 4242, "token": "" }),
        json!({ "port": 4242 }),
        json!({ "port": "4242", "token": "t" }),
    ] {
        assert_eq!(Endpoint::from_json(&bad), None, "{bad}");
    }
    let missing = std::env::temp_dir().join(format!("cc-live-missing-{}.json", std::process::id()));
    assert_eq!(Endpoint::read_from(&missing), None);
}

#[test]
fn the_switch_turns_it_off() {
    for off in ["0", "off", "FALSE", " no "] {
        assert!(switched_off(off), "{off}");
    }
    for on in ["1", "on", "", "yes"] {
        assert!(!switched_off(on), "{on}");
    }
}

#[test]
fn an_edit_is_one_undo_step() {
    let mut s = Session::default();
    let before = walls(&mut s);
    let made = run_request(&mut s, "wall_create", json!({ "start": [0, 0], "end": [5, 0] }), &[]);
    assert!(made["result"]["id"].is_u64(), "{made}");
    assert_eq!(walls(&mut s), before + 1);
    let undone = run_request(&mut s, "undo", json!({}), &[]);
    assert!(undone.get("error").is_none(), "{undone}");
    assert_eq!(walls(&mut s), before);
    let redone = run_request(&mut s, "redo", json!({}), &[]);
    assert!(redone.get("error").is_none(), "{redone}");
    assert_eq!(walls(&mut s), before + 1);
}

#[test]
fn view_image_is_allowed() {
    // It returns the picture instead of writing a file, so the link lets it through.
    let mut s = Session::default();
    let views = s.execute("views_list", json!({ "category": "floor_plan" })).unwrap();
    let plan = views[0]["id"].clone();
    let request = json!({ "token": "t", "id": 1, "command": "view_image", "args": { "view": plan, "max_px": 200 } });
    let replies = serve(&mut s, "t", &[request]);
    assert!(replies[0].get("error").is_none(), "{replies:?}");
    assert_eq!(replies[0]["result"]["$image"]["mime"], "image/png");
}

#[test]
fn files_are_refused() {
    let mut s = Session::default();
    let file = std::env::temp_dir().join(format!("cc-live-{}.ccad", std::process::id()));
    for (command, args) in [
        ("project_save", json!({ "path": file })),
        ("project_open", json!({ "path": file })),
        ("project_new", json!({})),
    ] {
        let reply = run_request(&mut s, command, args, &[]);
        assert_eq!(reply["error"]["code"], "rejected", "{command}: {reply}");
    }
    assert!(!file.exists(), "nothing was saved");
    // With no folder allowed (the project has no file), an edit that reads the file it is given
    // is refused too, and leaves nothing behind.
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let depth = s.doc.undo_depth();
    let reply = run_request(&mut s, "image_import", json!({ "path": manifest, "view": "Level 1" }), &[]);
    assert_eq!(reply["error"]["code"], "rejected", "{reply}");
    assert_eq!(s.doc.undo_depth(), depth);
    // The session's own file access is back afterwards.
    assert!(s.file_access().is_all());
}

#[test]
fn errors_are_replies() {
    let mut s = Session::default();
    let unknown = run_request(&mut s, "no_such_command", json!({}), &[]);
    assert_eq!(unknown["error"]["code"], "unknown_command", "{unknown}");
    let invalid = run_request(&mut s, "wall_create", json!({ "start": "here" }), &[]);
    assert_eq!(invalid["error"]["code"], "invalid_arguments", "{invalid}");
}

#[test]
fn a_connection_checks_the_token_and_keeps_ids() {
    let mut s = Session::default();
    let before = walls(&mut s);
    let replies = serve(
        &mut s,
        "secret",
        &[
            json!({ "token": "secret", "id": 1, "command": "wall_create", "args": { "start": [0, 0], "end": [5, 0] } }),
            json!({ "token": "secret", "id": "two" }),
            json!({ "token": "secret", "id": 3, "command": "project_save", "args": {} }),
            json!({ "token": "wrong", "id": 4, "command": "wall_create", "args": { "start": [0, 0], "end": [5, 0] } }),
            // Never read: a wrong token ends the connection.
            json!({ "token": "secret", "id": 5, "command": "wall_create", "args": { "start": [0, 0], "end": [5, 0] } }),
        ],
    );
    assert_eq!(replies.len(), 4, "{replies:?}");
    assert_eq!(replies[0]["id"], 1);
    assert!(replies[0]["result"]["id"].is_u64(), "{}", replies[0]);
    assert_eq!(replies[1]["id"], "two");
    assert_eq!(replies[1]["error"]["code"], "invalid_arguments");
    assert_eq!(replies[2]["id"], 3);
    assert_eq!(replies[2]["error"]["code"], "rejected");
    assert_eq!(replies[3]["id"], 4);
    assert_eq!(replies[3]["error"]["code"], "rejected");
    assert_eq!(walls(&mut s), before + 1, "only the first request ran");
}

#[test]
fn bad_lines_are_answered_and_long_ones_end_the_connection() {
    let mut out = Vec::new();
    let mut input = b"not json\n\n   \n".to_vec();
    input.extend(std::iter::repeat_n(b' ', MAX_LINE + 10));
    input.extend_from_slice(b"\n{\"token\":\"t\",\"id\":9,\"command\":\"undo\"}\n");
    let mut ran = 0;
    serve_connection(&input[..], &mut out, "t", |_, _| {
        ran += 1;
        Some(json!({ "result": null }))
    });
    let replies: Vec<Value> =
        String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(replies.len(), 2, "{replies:?}");
    assert_eq!(replies[0]["error"]["code"], "invalid_arguments");
    assert!(replies[1]["error"]["message"].as_str().unwrap().contains("too long"));
    assert_eq!(ran, 0);
}

#[test]
fn a_gone_app_ends_the_connection() {
    let mut out = Vec::new();
    let input = b"{\"token\":\"t\",\"id\":1,\"command\":\"undo\"}\n{\"token\":\"t\",\"id\":2,\"command\":\"undo\"}\n";
    serve_connection(&input[..], &mut out, "t", |_, _| None);
    assert!(out.is_empty());
}

/// A server on a real socket that answers each request with `answer`, then closes.
fn fake_app(answers: Vec<&'static str>) -> (Endpoint, std::thread::JoinHandle<Vec<Value>>) {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let end = Endpoint { port: listener.local_addr().unwrap().port(), token: new_token(), pid: 0 };
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut out = stream.try_clone().unwrap();
        let mut reader = BufReader::new(stream);
        let mut seen = Vec::new();
        for answer in answers {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            seen.push(serde_json::from_str(&line).unwrap());
            writeln!(out, "{answer}").unwrap();
        }
        seen
    });
    (end, server)
}

#[test]
fn the_client_sends_the_token_and_reads_replies() {
    let (end, server) =
        fake_app(vec![r#"{"id":1,"result":{"id":42}}"#, r#"{"id":2,"error":{"code":"rejected","message":"no"}}"#]);
    let mut c = Client::connect_to(&end).unwrap();
    assert_eq!(c.call("wall_create", json!({ "start": [0, 0] })), Ok(json!({ "id": 42 })));
    assert_eq!(c.call("project_save", json!({})).unwrap_err()["code"], "rejected");
    let seen = server.join().unwrap();
    assert_eq!(seen[0]["token"], end.token);
    assert_eq!(seen[0]["command"], "wall_create");
    assert_eq!(seen[0]["args"]["start"], json!([0, 0]));
    assert_eq!((seen[0]["id"].as_u64(), seen[1]["id"].as_u64()), (Some(1), Some(2)));
    // The app closed the connection: the next call says so.
    assert_eq!(c.call("undo", json!({})).unwrap_err()["code"], "io");
}

#[test]
fn a_bad_reply_or_no_app_is_an_io_error() {
    let (end, server) = fake_app(vec!["this is not json"]);
    let mut c = Client::connect_to(&end).unwrap();
    assert_eq!(c.call("undo", json!({})).unwrap_err()["code"], "io");
    server.join().unwrap();
    // Nothing listens on the port any more.
    assert!(Client::connect_to(&end).is_err());
}

/// A fresh folder in the temporary folder, empty.
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("cc-live-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn plan(s: &mut Session) -> u64 {
    s.execute("views_list", json!({ "category": "floor_plan" })).unwrap()[0]["id"].as_u64().unwrap()
}

#[test]
fn exports_and_imports_work_inside_the_allowed_folders() {
    let allowed = scratch("allowed");
    let outside = scratch("outside");
    let extra = [allowed.clone()];
    let mut s = Session::default();
    let view = plan(&mut s);
    run_request(&mut s, "wall_create", json!({ "start": [0, 0], "end": [5, 0] }), &extra);

    // Exports into an allowed folder (or one inside it) are written.
    std::fs::create_dir_all(allowed.join("sheets")).unwrap();
    for path in [allowed.join("plan.png"), allowed.join("sheets").join("plan.pdf"), allowed.join("plan.dxf")] {
        let reply = run_request(&mut s, "view_export", json!({ "view": view, "path": path, "dpi": 72 }), &extra);
        assert!(reply.get("error").is_none(), "{}: {reply}", path.display());
        assert!(path.is_file(), "{}", path.display());
    }
    // Outside, or climbing out with `..`, they are refused with the allowed folders named.
    for path in [outside.join("plan.png"), allowed.join("..").join(outside.file_name().unwrap()).join("x.png")] {
        let reply = run_request(&mut s, "view_export", json!({ "view": view, "path": path }), &extra);
        assert_eq!(reply["error"]["code"], "rejected", "{reply}");
        let message = reply["error"]["message"].as_str().unwrap();
        assert!(message.contains(allowed.file_name().unwrap().to_str().unwrap()), "{message}");
        assert!(message.contains("CONSTRUCTCRAFT_LIVE_DIRS"), "{message}");
    }
    assert!(!outside.join("plan.png").exists());

    // Folders inside an allowed one that do not exist yet are created for the export,
    // but none are made outside.
    let deep = allowed.join("_exports").join("plans").join("plan.png");
    let reply = run_request(&mut s, "view_export", json!({ "view": view, "path": deep, "dpi": 72 }), &extra);
    assert!(reply.get("error").is_none(), "{reply}");
    assert!(deep.is_file());
    let stray = outside.join("_exports").join("plan.png");
    let reply = run_request(&mut s, "view_export", json!({ "view": view, "path": stray }), &extra);
    assert_eq!(reply["error"]["code"], "rejected", "{reply}");
    assert!(!outside.join("_exports").exists());

    // An edit reads a picture from an allowed folder, but not from outside.
    std::fs::copy(allowed.join("plan.png"), outside.join("plan.png")).unwrap();
    let depth = s.doc.undo_depth();
    let image = run_request(&mut s, "image_import", json!({ "path": allowed.join("plan.png"), "view": view }), &extra);
    assert!(image["result"]["id"].is_u64(), "{image}");
    assert_eq!(s.doc.undo_depth(), depth + 1, "one undo step");
    let refused =
        run_request(&mut s, "image_import", json!({ "path": outside.join("plan.png"), "view": view }), &extra);
    assert_eq!(refused["error"]["code"], "rejected", "{refused}");
    assert_eq!(s.doc.undo_depth(), depth + 1);

    // Replacing the open project stays refused, even from an allowed folder.
    let saved = allowed.join("other.ccad");
    s.execute("project_save", json!({ "path": saved })).unwrap();
    for (command, args) in [("project_open", json!({ "path": saved })), ("project_new", json!({}))] {
        let reply = run_request(&mut s, command, args, &extra);
        assert_eq!(reply["error"]["code"], "rejected", "{command}: {reply}");
    }
    assert!(s.file_access().is_all(), "the session's own access is back");
    let _ = std::fs::remove_dir_all(&allowed);
    let _ = std::fs::remove_dir_all(&outside);
}

#[test]
fn the_project_folder_is_allowed_but_not_the_project_file() {
    let dir = scratch("project");
    let file = dir.join("model.ccad");
    let mut s = Session::default();
    let view = plan(&mut s);
    s.execute("project_save", json!({ "path": file })).unwrap();
    let before = std::fs::read(&file).unwrap();

    let reply = run_request(&mut s, "view_export", json!({ "view": view, "path": dir.join("plan.svg") }), &[]);
    assert!(reply.get("error").is_none(), "{reply}");
    assert!(dir.join("plan.svg").is_file());

    // An export may not overwrite the open project, whatever its format.
    let reply = run_request(&mut s, "view_export", json!({ "view": view, "path": file, "format": "svg" }), &[]);
    assert_eq!(reply["error"]["code"], "rejected", "{reply}");
    assert_eq!(std::fs::read(&file).unwrap(), before);
    // Nor may a save, with or without a path (the app saves through its own File action).
    for args in [json!({}), json!({ "path": dir.join("copy.ccad") })] {
        let reply = run_request(&mut s, "project_save", args, &[]);
        assert_eq!(reply["error"]["code"], "rejected", "{reply}");
    }
    assert!(!dir.join("copy.ccad").exists());

    // Folders that do not exist are left out; repeats count once.
    let missing = dir.join("missing");
    let folders = cc_engine::live::allowed_folders(&s, &[missing, dir.clone(), dir.join(".")]);
    assert_eq!(folders, vec![std::fs::canonicalize(&dir).unwrap()]);
    let _ = std::fs::remove_dir_all(&dir);
}
