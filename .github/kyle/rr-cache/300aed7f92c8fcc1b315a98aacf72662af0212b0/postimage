//! Live link: how the desktop app and outside clients (`ccad mcp --live`, scripts) find each
//! other and talk. The app listens on a local TCP port and writes the port and a random token to a
//! small file in the user's settings folder; a client reads that file, connects to
//! `127.0.0.1:<port>` and sends one JSON request per line:
//!
//! ```text
//! {"token": "…", "id": 1, "command": "wall_create", "args": {"start": [0, 0], "end": [5, 0]}}
//! ```
//!
//! and reads one JSON reply per line: `{"id": 1, "result": …}` or `{"id": 1, "error": {…}}`.
//! The command runs in the app's open project, as one undo step, the way the command palette
//! runs it ([`run_request`]). It may read and write files only inside the allowed folders
//! ([`allowed_folders`]: the open project's folder and those of [`ENV_DIRS`]), and never the
//! open project's own file; commands that replace the open project (new, open, IFC or Revit
//! import) or work with files they do not check are refused, so the app always knows which
//! file it has open.

use crate::{FileAccess, Grants, Session};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

/// Environment variable that turns the app's live link off (`0`, `off`, `false`, `no`).
pub const ENV_SWITCH: &str = "CONSTRUCTCRAFT_LIVE";
/// Environment variable that fixes the port (otherwise the system picks a free one).
pub const ENV_PORT: &str = "CONSTRUCTCRAFT_LIVE_PORT";
/// Environment variable naming more folders the live link may read and write files in, besides
/// the open project's folder: a list in the system's path separator (`;` on Windows, `:`
/// elsewhere).
pub const ENV_DIRS: &str = "CONSTRUCTCRAFT_LIVE_DIRS";
/// Longest request line read, in bytes; a longer one ends the connection.
pub const MAX_LINE: usize = 16 * 1024 * 1024;

/// Where the app writes the live link's port and token.
pub fn discovery_path() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    }?;
    Some(base.join("ConstructCAD").join("live.json"))
}

/// The address of a running app's live link.
#[derive(Debug, Clone, PartialEq)]
pub struct Endpoint {
    pub port: u16,
    pub token: String,
    pub pid: u32,
}

impl Endpoint {
    pub fn to_json(&self) -> Value {
        json!({ "port": self.port, "token": self.token, "pid": self.pid })
    }

    /// The endpoint in `v`; `None` when the port or token is missing or invalid.
    pub fn from_json(v: &Value) -> Option<Endpoint> {
        let token = v.get("token")?.as_str()?;
        if token.is_empty() {
            return None;
        }
        Some(Endpoint {
            port: u16::try_from(v.get("port")?.as_u64()?).ok().filter(|p| *p != 0)?,
            token: token.to_string(),
            pid: v.get("pid").and_then(Value::as_u64).and_then(|p| u32::try_from(p).ok()).unwrap_or(0),
        })
    }

    /// The endpoint the running app wrote, if any.
    pub fn read() -> Option<Endpoint> {
        Endpoint::read_from(&discovery_path()?)
    }

    pub fn read_from(path: &Path) -> Option<Endpoint> {
        let text = std::fs::read_to_string(path).ok()?;
        Endpoint::from_json(&serde_json::from_str(&text).ok()?)
    }
}

/// A random token (128 bits from the standard library's randomly seeded hashers).
pub fn new_token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut out = String::new();
    for i in 0..2u64 {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(i);
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
        h.write_u32(std::process::id());
        out.push_str(&format!("{:016x}", h.finish()));
    }
    out
}

/// Whether `value` (of [`ENV_SWITCH`]) turns the live link off.
pub fn switched_off(value: &str) -> bool {
    matches!(value.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no")
}

/// Whether the environment turned the live link off.
pub fn disabled_by_env() -> bool {
    std::env::var(ENV_SWITCH).is_ok_and(|v| switched_off(&v))
}

/// The folders [`ENV_DIRS`] names (empty entries are skipped).
pub fn env_folders() -> Vec<PathBuf> {
    std::env::var_os(ENV_DIRS)
        .map(|v| std::env::split_paths(&v).filter(|p| !p.as_os_str().is_empty()).collect())
        .unwrap_or_default()
}

/// The folders a request may read and write files in, canonical and without repeats: the open
/// project's folder (once it has a file) and `extra`. Folders that do not exist are left out.
pub fn allowed_folders(session: &Session, extra: &[PathBuf]) -> Vec<PathBuf> {
    let project =
        session.doc.path.as_deref().and_then(|p| crate::files::lexical(p).ok()?.parent().map(Path::to_path_buf));
    let mut out: Vec<PathBuf> = Vec::new();
    for dir in project.into_iter().chain(extra.iter().cloned()) {
        if let Ok(key) = std::fs::canonicalize(&dir)
            && key.is_dir()
            && !out.contains(&key)
        {
            out.push(key);
        }
    }
    out
}

/// Reading and writing inside `folders`, but never the open project's file.
fn grants(session: &Session, folders: &[PathBuf]) -> Grants {
    let note = if folders.is_empty() {
        format!(
            "over the live link files are allowed only in the open project's folder, and this project has no file              yet (save it once from the app), or in the folders of {ENV_DIRS}"
        )
    } else {
        let list: Vec<String> = folders.iter().map(|f| f.display().to_string()).collect();
        format!(
            "over the live link files are allowed only in {} (the open project's folder and {ENV_DIRS}), and the              open project's own file is never written",
            list.join("; ")
        )
    };
    let mut g = Grants::new().with_note(note);
    for dir in folders {
        // Both only fail for a folder that went away since it was listed: then it is not granted.
        let _ = g.grant_read_dir(dir);
        let _ = g.grant_write_dir(dir);
    }
    if let Some(path) = &session.doc.path {
        g.protect(path);
    }
    g
}

/// An error reply.
pub fn error(id: Value, code: &str, message: &str) -> Value {
    json!({ "id": id, "error": { "code": code, "message": message } })
}

/// Run one request in `session`: `{"result": …}` (plus `"printed"`, the lines plugins printed)
/// or `{"error": …}`. An edit is one undo step, as from the palette. Files may be read and
/// written only inside [`allowed_folders`] (the open project's folder and `extra`), never the
/// open project's own file; `File` commands that do not check their paths
/// ([`Command::CHECKS_PATHS`](crate::Command::CHECKS_PATHS)), which replace the open project or
/// read files they do not check, are refused.
pub fn run_request(session: &mut Session, command: &str, args: Value, extra: &[PathBuf]) -> Value {
    if session.kind_of(command) == Some(crate::CommandKind::File) && !crate::registry::checks_paths(command) {
        return error(
            Value::Null,
            "rejected",
            &format!(
                "{command} replaces the open project or works with files the live link does not check; use the                  app's File tab (Save is Ctrl+S)"
            ),
        );
    }
    let folders = allowed_folders(session, extra);
    let access = FileAccess::Granted(grants(session, &folders));
    let result = session.with_files(access, |s| s.execute(command, args));
    let printed = session.take_extension_messages();
    match result {
        Ok(out) => {
            let mut v = json!({ "result": out });
            if !printed.is_empty() {
                v["printed"] = json!(printed);
            }
            v
        }
        Err(e) => json!({ "error": e }),
    }
}

/// Serve one connection: read requests from `input`, check the token, pass each command and
/// its arguments to `dispatch` and write its reply (with the request's `id`) to `output`.
/// Returns when the client closes the connection, sends a wrong token or an over-long line,
/// writing fails, or `dispatch` returns `None` (the app is gone).
pub fn serve_connection(
    mut input: impl BufRead,
    mut output: impl Write,
    token: &str,
    mut dispatch: impl FnMut(String, Value) -> Option<Value>,
) {
    let mut buf = Vec::new();
    loop {
        buf.clear();
        let read = std::io::Read::take(&mut input, (MAX_LINE + 1) as u64).read_until(b'\n', &mut buf);
        match read {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        if buf.len() > MAX_LINE {
            let _ = writeln!(output, "{}", error(Value::Null, "invalid_arguments", "request too long"));
            return;
        }
        let line = String::from_utf8_lossy(&buf);
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Err(e) => error(Value::Null, "invalid_arguments", &format!("not JSON: {e}")),
            Ok(msg) => {
                let id = msg.get("id").cloned().unwrap_or(Value::Null);
                if msg.get("token").and_then(Value::as_str) != Some(token) {
                    // A wrong token ends the connection.
                    let _ = writeln!(output, "{}", error(id, "rejected", "bad or missing token"));
                    let _ = output.flush();
                    return;
                }
                match msg.get("command").and_then(Value::as_str) {
                    None => error(id, "invalid_arguments", "a request needs a command"),
                    Some(command) => {
                        let args = msg.get("args").cloned().unwrap_or(json!({}));
                        let Some(mut v) = dispatch(command.to_string(), args) else { return };
                        v["id"] = id;
                        v
                    }
                }
            }
        };
        if writeln!(output, "{reply}").and_then(|()| output.flush()).is_err() {
            return;
        }
    }
}

/// A client of a running app's live link (blocking, one request at a time).
pub struct Client {
    token: String,
    reader: std::io::BufReader<std::net::TcpStream>,
    writer: std::net::TcpStream,
    next: u64,
}

impl Client {
    /// Connect to the app that wrote the discovery file.
    pub fn connect() -> Result<Client, String> {
        let end = Endpoint::read().ok_or_else(|| {
            "ConstructCraft is not running with its live link (no live.json). Open the app first.".to_string()
        })?;
        Client::connect_to(&end)
    }

    pub fn connect_to(end: &Endpoint) -> Result<Client, String> {
        let stream = std::net::TcpStream::connect(("127.0.0.1", end.port))
            .map_err(|e| format!("cannot reach ConstructCraft on port {}: {e}. Is the app open?", end.port))?;
        let _ = stream.set_nodelay(true);
        let writer = stream.try_clone().map_err(|e| e.to_string())?;
        Ok(Client { token: end.token.clone(), reader: std::io::BufReader::new(stream), writer, next: 1 })
    }

    /// Run `command` in the app's open project: `Ok(result)` or `Err(error object)`. A lost
    /// connection or a reply that is not JSON is an error with the code `io`.
    pub fn call(&mut self, command: &str, args: Value) -> Result<Value, Value> {
        let id = self.next;
        self.next += 1;
        let msg = json!({ "token": self.token, "id": id, "command": command, "args": args });
        let io = |e: std::io::Error| json!({ "code": "io", "message": format!("live link: {e}") });
        writeln!(self.writer, "{msg}").map_err(io)?;
        self.writer.flush().map_err(io)?;
        let mut line = String::new();
        if self.reader.read_line(&mut line).map_err(io)? == 0 {
            return Err(json!({ "code": "io", "message": "live link: ConstructCraft closed the connection" }));
        }
        let reply: Value = serde_json::from_str(&line)
            .map_err(|e| json!({ "code": "io", "message": format!("live link: bad reply: {e}") }))?;
        match reply.get("error") {
            Some(e) => Err(e.clone()),
            None => Ok(reply.get("result").cloned().unwrap_or(Value::Null)),
        }
    }
}
