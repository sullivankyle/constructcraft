//! Live link: outside clients (`ccad mcp --live`, Python, scripts) run engine commands in the
//! project open in this window, the way the command palette does, so their changes show up at
//! once and can be undone with Ctrl+Z. See `cc_engine::live` for the protocol.
//!
//! A thread accepts connections on `127.0.0.1` and passes each request to the interface thread,
//! which runs it between frames ([`poll`]) and sends the reply back. Requests must carry the
//! token written to the discovery file, which only this user can read. Requests read and write
//! files only in the open project's folder and those of `CONSTRUCTCRAFT_LIVE_DIRS`
//! (`cc_engine::live::run_request`), and cannot replace the open project: the window's own File
//! tab opens and creates, so the app always knows what file it has open. `project_save` without
//! a path saves the open project to its file with the window's own Save ([`save`]).

use crate::state::AppState;
use cc_engine::live::{Endpoint, error, new_token};
use serde_json::Value;
use std::io::BufReader;
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};

/// Requests run per frame at most, so a flood cannot freeze the window.
const PER_FRAME: usize = 64;

struct Request {
    command: String,
    args: Value,
    reply: Sender<Value>,
}

/// The running live link; dropping it removes the discovery file.
pub struct Live {
    rx: Receiver<Request>,
    endpoint: Endpoint,
    /// The discovery file.
    path: std::path::PathBuf,
    /// Folders besides the open project's where requests may read and write files
    /// (`CONSTRUCTCRAFT_LIVE_DIRS`, read at start).
    folders: Vec<std::path::PathBuf>,
}

impl Drop for Live {
    fn drop(&mut self) {
        // Only remove the file if it is still ours (another window may have started since).
        if Endpoint::read_from(&self.path).is_some_and(|e| e.token == self.endpoint.token) {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// Start the live link, unless `CONSTRUCTCRAFT_LIVE=0`. Failures are logged, never fatal.
pub fn start(ctx: &egui::Context) -> Option<Live> {
    if cc_engine::live::disabled_by_env() {
        return None;
    }
    start_at(ctx, cc_engine::live::discovery_path()?)
}

/// Start the live link, writing its endpoint to `path`.
fn start_at(ctx: &egui::Context, path: std::path::PathBuf) -> Option<Live> {
    let port = std::env::var(cc_engine::live::ENV_PORT).ok().and_then(|p| p.trim().parse::<u16>().ok()).unwrap_or(0);
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(e) => {
            log::warn!("live link: cannot listen on 127.0.0.1:{port}: {e}");
            return None;
        }
    };
    let endpoint = Endpoint { port: listener.local_addr().ok()?.port(), token: new_token(), pid: std::process::id() };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&path, endpoint.to_json().to_string()) {
        log::warn!("live link: cannot write {}: {e}", path.display());
        return None;
    }
    let (tx, rx) = channel();
    let token = endpoint.token.clone();
    let ctx = ctx.clone();
    std::thread::Builder::new()
        .name("live-link".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let (tx, token, ctx) = (tx.clone(), token.clone(), ctx.clone());
                let _ = std::thread::Builder::new()
                    .name("live-client".into())
                    .spawn(move || serve(stream, &tx, &token, &ctx));
            }
        })
        .ok()?;
    log::info!("live link on 127.0.0.1:{} ({})", endpoint.port, path.display());
    let folders = cc_engine::live::env_folders();
    Some(Live { rx, endpoint, path, folders })
}

/// One client: requests go to the interface thread, which runs them between frames.
fn serve(stream: TcpStream, tx: &Sender<Request>, token: &str, ctx: &egui::Context) {
    let _ = stream.set_nodelay(true);
    let Ok(out) = stream.try_clone() else { return };
    cc_engine::live::serve_connection(BufReader::new(stream), out, token, |command, args| {
        let (reply, rx) = channel();
        tx.send(Request { command, args, reply }).ok()?;
        ctx.request_repaint();
        rx.recv().ok()
    });
}

/// Run the requests that arrived since the last frame on the open project.
pub fn poll(live: Option<&Live>, state: &mut AppState, ctx: &egui::Context) {
    let Some(live) = live else { return };
    let mut ran = false;
    for _ in 0..PER_FRAME {
        let Ok(req) = live.rx.try_recv() else { break };
        let _ = req.reply.send(run(state, &req.command, req.args, &live.folders));
        ran = true;
    }
    if ran {
        // Draw the result, and come back for requests that did not fit in this frame.
        ctx.request_repaint();
    }
}

fn run(state: &mut AppState, command: &str, args: Value, folders: &[std::path::PathBuf]) -> Value {
    if !state.project_open || state.show_home {
        return error(Value::Null, "rejected", "no project is open in ConstructCraft; open or create one first");
    }
    if state.sketch.is_some() || state.component_env.is_some() {
        return error(Value::Null, "rejected", "ConstructCraft is in a sketch or component editor; finish it first");
    }
    if command == "project_save" {
        return save(state, &args);
    }
    cc_engine::live::run_request(&mut state.session, command, args, folders)
}

/// `project_save` over the link: the window's own Save (title, unsaved flag, recent projects),
/// for a project that already has a file. Saving to another path would change the window's
/// file, so it is refused (Save As is the user's, in the File tab).
fn save(state: &mut AppState, args: &Value) -> Value {
    let empty = serde_json::Map::new();
    let object = match args {
        Value::Null => &empty,
        Value::Object(o) => o,
        _ => return error(Value::Null, "invalid_arguments", "project_save: the arguments must be an object"),
    };
    if let Some(key) = object.keys().find(|k| *k != "path") {
        return error(Value::Null, "invalid_arguments", &format!("project_save: unknown field `{key}`"));
    }
    if object.get("path").is_some_and(|p| !p.is_null()) {
        return error(
            Value::Null,
            "rejected",
            "project_save with a path would change the file open in ConstructCraft; over the live link save              without a path (to the open file), or use Save As in the app's File tab",
        );
    }
    let Some(path) = state.session.doc.path.clone() else {
        return error(
            Value::Null,
            "rejected",
            "the project open in ConstructCraft has no file yet; save it once from the app (Ctrl+S)",
        );
    };
    if crate::actions::save(state, false) {
        serde_json::json!({ "result": { "path": path } })
    } else {
        // The window shows the error too.
        let message = state.dialogs.error.clone().unwrap_or_else(|| "the project was not saved".into());
        error(Value::Null, "io", &message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A client on a real socket edits the open project between frames, the edit is one undo
    /// step, and bad tokens, file commands and unknown commands are refused.
    #[test]
    fn a_client_edits_the_open_project() {
        let dir = std::env::temp_dir().join(format!("cc-live-test-{}", std::process::id()));
        let file = dir.join("live.json");
        let ctx = egui::Context::default();
        let live = start_at(&ctx, file.clone()).expect("live link starts");
        let end = Endpoint::read_from(&file).expect("discovery file written");
        assert_eq!(end.token, live.endpoint.token);

        let mut state = AppState::new(cc_core::Document::new(crate::actions::new_project()));
        state.project_open = true;
        state.show_home = false;
        let walls =
            |s: &AppState| s.project().elements.values().filter(|e| e.category() == cc_core::Category::Wall).count();
        let before = walls(&state);

        // The client blocks until the interface thread answers, so it runs on a thread of its own.
        let client = std::thread::spawn(move || {
            let mut c = cc_engine::live::Client::connect_to(&end).unwrap();
            let made = c.call("wall_create", json!({ "start": [0, 0], "end": [5, 0] }));
            let save = c.call("project_save", json!({}));
            let unknown = c.call("no_such_command", json!({}));
            let mut bad = cc_engine::live::Client::connect_to(&Endpoint { token: "nope".into(), ..end }).unwrap();
            (made, save, unknown, bad.call("elements_list", json!({})))
        });
        while !client.is_finished() {
            poll(Some(&live), &mut state, &ctx);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let (made, save, unknown, bad) = client.join().unwrap();
        assert!(made.as_ref().is_ok_and(|v| v["id"].is_u64()), "{made:?}");
        assert_eq!(walls(&state), before + 1);
        assert_eq!(save.unwrap_err()["code"], "rejected");
        assert_eq!(unknown.unwrap_err()["code"], "unknown_command");
        assert_eq!(bad.unwrap_err()["code"], "rejected");

        // One undo step removes the wall.
        state.session.execute("undo", json!({})).unwrap();
        assert_eq!(walls(&state), before);

        drop(live);
        assert!(Endpoint::read_from(&file).is_none(), "discovery file removed on exit");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// `project_save` without a path saves the open file with the window's Save; with a path,
    /// or before the project has a file, it is refused and nothing is written.
    #[test]
    fn a_client_saves_the_open_file() {
        let dir = std::env::temp_dir().join(format!("cc-live-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut state = AppState::new(cc_core::Document::new(crate::actions::new_project()));
        state.project_open = true;
        state.show_home = false;

        let unsaved = run(&mut state, "project_save", json!({}), &[]);
        assert_eq!(unsaved["error"]["code"], "rejected", "{unsaved}");

        let file = dir.join("model.ccad");
        state.session.execute("project_save", json!({ "path": file })).unwrap();
        run(&mut state, "wall_create", json!({ "start": [0, 0], "end": [5, 0] }), &[]);
        assert!(state.session.doc.is_dirty());
        let before = std::fs::read(&file).unwrap();

        let other = dir.join("other.ccad");
        for (args, code) in [
            (json!({ "path": other }), "rejected"),
            (json!({ "path": file, "extra": 1 }), "invalid_arguments"),
            (json!([]), "invalid_arguments"),
        ] {
            let reply = run(&mut state, "project_save", args.clone(), &[]);
            assert_eq!(reply["error"]["code"], code, "{args}: {reply}");
        }
        assert!(!other.exists());
        assert!(state.session.doc.is_dirty());

        let saved = run(&mut state, "project_save", json!({}), &[]);
        assert!(saved.get("error").is_none(), "{saved}");
        assert_eq!(saved["result"]["path"], json!(file));
        assert!(!state.session.doc.is_dirty(), "the unsaved flag is cleared");
        assert_ne!(std::fs::read(&file).unwrap(), before, "the file holds the new wall");
        assert_eq!(state.session.doc.path.as_deref(), Some(file.as_path()));
        let _ = std::fs::remove_dir_all(dir);
    }
}
