//! Python scripts and plugins over the engine, in `cc_script`'s Python
//! interpreter ([`cc_script::python`]): no files, OS or network; the code
//! reaches the project only through the engine's commands.
//!
//! - [`run_python_script`] runs a script once (`ccad python file.py`): its
//!   arguments are `ccad.args`, and its result the value of its global
//!   `result`.
//! - A plugin whose `main` is a `.py` file is a Python plugin
//!   ([`crate::plugin`]): `main.py` registers commands with `ccad.command`
//!   (also a decorator) and event handlers with `ccad.on`, reads
//!   `ccad.settings` and keeps data with `ccad.data`; `import name` loads
//!   `name.py` from the plugin's folder. `ccad.file`, `ccad.process`,
//!   `ccad.http` and catalogs are Lua's only, for now.
//!
//! Python runs on its own thread: a run's time limit always gives control
//! back, even when the code is stuck inside one library call.

use crate::api::{API_VERSION, code_name};
use crate::script::{ScriptOptions, ScriptOutput};
use cc_engine::{EngineError, ErrorCode, Session};
use cc_script::python::{Failure, Finished, Job, Python};
use serde_json::{Value, json};

pub use cc_script::python::{ALLOWED_MODULES, MAX_SOURCE};

/// An engine error for Python code (`ccad.CommandError`, which keeps the code).
pub(crate) fn failure_of(e: EngineError) -> Failure {
    Failure::with_code(code_name(e.code), e.message)
}

/// A failed Python run as an engine error: an engine command's error that
/// went through uncaught keeps its code; anything else is a script error.
pub(crate) fn engine_error_of(f: Failure) -> EngineError {
    use ErrorCode::*;
    let codes = [UnknownCommand, InvalidArguments, NotFound, Rejected, Io, Internal, Script, Pending, Cancelled];
    let code = f.code.and_then(|c| codes.into_iter().find(|k| code_name(*k) == c));
    EngineError::new(code.unwrap_or(Script), f.message)
}

/// The engine's functions for Python code: `run`, `commands`, `describe`;
/// `None` for other operations.
pub(crate) fn engine_call(session: Option<&mut Session>, op: &str, value: &Value) -> Option<Result<Value, Failure>> {
    if !matches!(op, "run" | "commands" | "describe") {
        return None;
    }
    let Some(session) = session else {
        return Some(Err(Failure::new(format!("ccad.{op} is only available while a script or plugin command runs"))));
    };
    Some(match op {
        "run" => {
            let Some(name) = value.get("name").and_then(Value::as_str) else {
                return Some(Err(Failure::new("ccad.run: the command's name is a string")));
            };
            let args = match value.get("args") {
                None | Some(Value::Null) => json!({}),
                Some(a) => a.clone(),
            };
            session.execute(name, args).map_err(failure_of)
        }
        "commands" => Ok(Value::Array(
            session
                .commands()
                .into_iter()
                .map(|c| json!({ "name": c.name, "kind": c.kind, "group": c.group, "description": c.description }))
                .collect(),
        )),
        _ => Ok(match value.as_str().and_then(|name| session.describe(name)) {
            Some(c) => json!({
                "name": c.name, "kind": c.kind, "group": c.group,
                "description": c.description, "schema": c.input_schema,
            }),
            None => Value::Null,
        }),
    })
}

/// Start an interpreter for scripts and plugins.
pub(crate) fn interpreter() -> Result<Python, EngineError> {
    Python::new(API_VERSION).map_err(engine_error_of)
}

/// Run the Python `source` (named `name` in errors) over `session` with
/// `args`. Each command it runs is its own undo step; the commands are not
/// restricted (scripts are the user's own).
pub fn run_python_script(
    session: &mut Session,
    source: &str,
    name: &str,
    args: Value,
    options: ScriptOptions,
) -> ScriptOutput {
    let mut python = match interpreter() {
        Ok(p) => p,
        Err(e) => return ScriptOutput { result: Err(e), output: Vec::new() },
    };
    let job = Job::Exec { source: source.to_string(), filename: name.to_string(), args };
    let Finished { result, output } = python.run(job, options.limits.time, &mut |op, value| match op {
        "plugin" | "module" => Ok(Value::Null),
        _ => engine_call(Some(&mut *session), op, &value)
            .unwrap_or_else(|| Err(Failure::new(format!("ccad.{op} is only available in plugins")))),
    });
    ScriptOutput { result: result.map_err(engine_error_of), output }
}
