//! The interpreter's side: built on its own thread, it runs jobs and sends
//! the code's calls to the host.

use super::{ALLOWED_MODULES, Failure, Finished, FromWorker, Job, ToWorker};
use crate::convert::{MAX_BYTES, MAX_DEPTH, MAX_VALUES};
use rustpython_vm::Context;
use rustpython_vm::builtins::{
    PyBaseExceptionRef, PyDict, PyFloat, PyInt, PyList, PyModuleDef, PyModuleSlots, PyStr, PyStrRef, PyTuple, PyTypeRef,
};
use rustpython_vm::compiler::Mode;
use rustpython_vm::function::FuncArgs;
use rustpython_vm::scope::Scope;
use rustpython_vm::signal::UserSignalReceiver;
use rustpython_vm::{AsObject, Interpreter, PyObjectRef, PyResult, Settings, VirtualMachine};
use serde_json::{Map, Number, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender};

/// The `ccad` module's Python code.
const PRELUDE: &str = include_str!("prelude.py");

/// Builtins taken away: they reach the console or the interpreter's exit.
const REMOVED_BUILTINS: &[&str] =
    &["open", "input", "breakpoint", "exit", "quit", "help", "copyright", "credits", "license"];

/// Functions of `sys` taken away: they could let code overflow the stack
/// (`setrecursionlimit`) or escape the run's checks.
const REMOVED_SYS: &[&str] = &[
    "setrecursionlimit",
    "settrace",
    "setprofile",
    "_getframe",
    "_getframemodulename",
    "set_int_max_str_digits",
    "setswitchinterval",
    "exit",
    "monitoring",
    "remote_exec",
    "_current_frames",
    "addaudithook",
];

/// Built-in modules replaced by empty ones: `marshal` makes code objects
/// from bytes, which RustPython runs without checking them; the others are
/// interpreter internals.
const EMPTIED_MODULES: &[&str] = &["marshal", "_testinternalcapi", "_interpreters", "_interpchannels", "_interpqueues"];

/// Deepest Python recursion (the thread's stack is sized for it).
const RECURSION_LIMIT: usize = 1000;

/// Lines of `print` output kept per run, and their total size.
const MAX_LINES: usize = 10_000;
const MAX_OUTPUT: usize = 1024 * 1024;

/// Longest error message kept.
const MAX_MESSAGE: usize = 4000;

/// Most functions a plugin registers.
const MAX_REGISTERED: usize = 4096;

#[derive(Default)]
struct Output {
    lines: Vec<String>,
    bytes: usize,
    dropped: bool,
}

impl Output {
    fn take(&mut self) -> Vec<String> {
        let mut lines = std::mem::take(&mut self.lines);
        if self.dropped {
            lines.push(format!("(output after {MAX_LINES} lines or {MAX_OUTPUT} bytes left out)"));
        }
        *self = Output::default();
        lines
    }

    fn push(&mut self, text: &str) {
        for line in text.split('\n') {
            if self.dropped || self.lines.len() >= MAX_LINES || self.bytes + line.len() > MAX_OUTPUT {
                self.dropped = true;
                return;
            }
            self.bytes += line.len();
            self.lines.push(line.to_string());
        }
    }
}

/// What the native functions share.
struct State {
    to_host: Sender<FromWorker>,
    from_host: Receiver<ToWorker>,
    output: RefCell<Output>,
    /// Functions registered by `ccad.command` and `ccad.on`.
    registered: RefCell<Vec<PyObjectRef>>,
    /// `ccad.CommandError`.
    error_class: RefCell<Option<PyTypeRef>>,
    /// The `ccad` module.
    ccad: RefCell<Option<PyObjectRef>>,
    /// The plugin's modules: `None` while one loads.
    modules: RefCell<HashMap<String, Option<PyObjectRef>>>,
}

impl State {
    /// Call the host and wait for its answer.
    fn call(&self, op: &str, value: Value) -> Result<Value, Failure> {
        self.to_host.send(FromWorker::Call(op.to_string(), value)).map_err(|_| Failure::new("the host is gone"))?;
        loop {
            match self.from_host.recv() {
                Ok(ToWorker::Reply(reply)) => return reply,
                // No job starts while one runs.
                Ok(ToWorker::Job(..)) => {}
                Err(_) => return Err(Failure::new("the host is gone")),
            }
        }
    }
}

/// Build the interpreter and serve jobs until the host goes.
pub(super) fn serve(from_host: Receiver<ToWorker>, to_host: Sender<FromWorker>, signals: UserSignalReceiver, api: u32) {
    let builder = Interpreter::builder(Settings::default());
    let defs: Vec<_> = rustpython_stdlib::stdlib_module_defs(&builder.ctx)
        .into_iter()
        .filter(|d| ALLOWED_MODULES.contains(&d.name.as_str()))
        .collect();
    // The interpreter's module table keeps the last definition of a name.
    let empty = empty_modules(&builder.ctx);
    let interpreter = builder
        .add_native_modules(&defs)
        .add_native_modules(&empty)
        .init_hook(move |vm| vm.set_user_signal_channel(signals))
        .build();
    let state = Rc::new(State {
        to_host: to_host.clone(),
        from_host,
        output: RefCell::default(),
        registered: RefCell::default(),
        error_class: RefCell::default(),
        ccad: RefCell::default(),
        modules: RefCell::default(),
    });
    interpreter.enter(|vm| {
        let ready = setup(vm, &state, api).map_err(|e| failure(vm, &state, &e));
        let ok = ready.is_ok();
        if to_host.send(FromWorker::Ready(ready)).is_err() || !ok {
            return;
        }
        while let Ok(message) = state.from_host.recv() {
            let ToWorker::Job(id, job) = message else { continue };
            let result = run_job(vm, &state, job);
            let output = state.output.borrow_mut().take();
            if to_host.send(FromWorker::Done(id, Finished { result, output })).is_err() {
                return;
            }
        }
    });
}

fn run_job(vm: &VirtualMachine, state: &Rc<State>, job: Job) -> Result<Value, Failure> {
    match job {
        Job::Exec { source, filename, args } => {
            let ccad = state.ccad.borrow().clone().ok_or_else(|| Failure::new("no ccad module"))?;
            let run = || -> PyResult<Value> {
                ccad.set_attr("args", to_py(vm, &args)?, vm)?;
                let code = vm
                    .compile(&source, Mode::Exec, filename.clone())
                    .map_err(|e| e.into_pyexception(vm, Some(&source)))?;
                let scope = vm.new_scope_with_builtins();
                scope.globals.set_item("__name__", vm.ctx.new_str("__main__").into(), vm)?;
                scope.globals.set_item("__file__", vm.ctx.new_str(filename.as_str()).into(), vm)?;
                vm.run_code_obj(code, scope.clone())?;
                match scope.globals.get_item_opt("result", vm)? {
                    Some(v) => from_py(vm, &v).map_err(|e| vm.new_type_error(format!("the script's result: {e}"))),
                    None => Ok(Value::Null),
                }
            };
            run().map_err(|e| failure(vm, state, &e))
        }
        Job::Call { handle, arg } => {
            let func = usize::try_from(handle).ok().and_then(|i| state.registered.borrow().get(i).cloned());
            let func = func.ok_or_else(|| Failure::new(format!("no registered function {handle}")))?;
            let call = || -> PyResult<Value> {
                let out = func.call((to_py(vm, &arg)?,), vm)?;
                from_py(vm, &out).map_err(|e| vm.new_type_error(format!("the result: {e}")))
            };
            call().map_err(|e| failure(vm, state, &e))
        }
    }
}

thread_local! {
    /// The empty modules of this thread's interpreters (made once per
    /// thread: a module definition lives as long as the program).
    static EMPTY: RefCell<Vec<&'static PyModuleDef>> = const { RefCell::new(Vec::new()) };
}

/// Empty modules named as [`EMPTIED_MODULES`].
fn empty_modules(ctx: &Context) -> Vec<&'static PyModuleDef> {
    EMPTY.with(|cell| {
        let mut list = cell.borrow_mut();
        if list.is_empty() {
            *list = EMPTIED_MODULES
                .iter()
                .map(|name| {
                    let def = PyModuleDef {
                        name: ctx.intern_str(*name),
                        doc: None,
                        methods: &[],
                        slots: PyModuleSlots::default(),
                    };
                    &*Box::leak(Box::new(def))
                })
                .collect();
        }
        list.clone()
    })
}

/// `code.__new__`: refused.
fn refuse_new(_: PyTypeRef, _: FuncArgs, vm: &VirtualMachine) -> PyResult {
    Err(vm.new_type_error("code objects cannot be made in ConstructCraft (compile source text instead)"))
}

/// Make code objects impossible to forge: RustPython trusts their
/// bytecode. They come only from compiling source.
fn harden(vm: &VirtualMachine) {
    let code = vm.ctx.types.code_type;
    for name in ["replace", "__replace__", "__new__"] {
        code.attributes.remove(vm.ctx.intern_str(name));
    }
    code.slots.new.store(Some(refuse_new));
    code.modified();
    // Swapping a function's code for one with other free variables.
    let function = vm.ctx.types.function_type;
    function.attributes.remove(vm.ctx.intern_str("__code__"));
    function.modified();
}

/// Take away what reaches the computer, and make the `ccad` module.
fn setup(vm: &VirtualMachine, state: &Rc<State>, api: u32) -> PyResult<()> {
    harden(vm);
    let builtins = vm.builtins.clone();
    for name in REMOVED_BUILTINS {
        let _ = builtins.dict().del_item(*name, vm);
    }
    let sys = vm.sys_module.clone();
    let setrecursionlimit = sys.get_attr("setrecursionlimit", vm)?;
    setrecursionlimit.call((RECURSION_LIMIT,), vm)?;
    for name in REMOVED_SYS {
        let _ = sys.dict().del_item(*name, vm);
    }

    // `_ccad`: the host's functions, given to the prelude only.
    let native = vm.ctx.new_dict();
    let s = state.clone();
    let host = vm.new_function("host", move |op: PyStrRef, value: PyObjectRef, vm: &VirtualMachine| -> PyResult {
        let value = from_py(vm, &value).map_err(|e| vm.new_type_error(format!("{}: {e}", op.as_wtf8())))?;
        let op = op.to_string_lossy().into_owned();
        match s.call(&op, value) {
            Ok(v) => to_py(vm, &v),
            Err(f) => Err(command_error(vm, &s, f)),
        }
    });
    native.set_item("host", host.into(), vm)?;
    let s = state.clone();
    let register = vm.new_function("register", move |f: PyObjectRef, vm: &VirtualMachine| -> PyResult {
        let mut list = s.registered.borrow_mut();
        if list.len() >= MAX_REGISTERED {
            return Err(vm.new_runtime_error(format!("at most {MAX_REGISTERED} functions are registered")));
        }
        list.push(f);
        Ok(vm.ctx.new_int(list.len() - 1).into())
    });
    native.set_item("register", register.into(), vm)?;
    let s = state.clone();
    let set_error = vm.new_function("set_error", move |cls: PyTypeRef| {
        *s.error_class.borrow_mut() = Some(cls);
    });
    native.set_item("set_error", set_error.into(), vm)?;
    let encode = vm.new_function("json_encode", |v: PyObjectRef, vm: &VirtualMachine| -> PyResult<String> {
        let value = from_py(vm, &v).map_err(|e| vm.new_type_error(format!("ccad.json.encode: {e}")))?;
        Ok(serde_json::to_string(&value).unwrap_or_default())
    });
    native.set_item("json_encode", encode.into(), vm)?;
    let decode = vm.new_function("json_decode", |text: PyStrRef, vm: &VirtualMachine| -> PyResult {
        let value: Value = serde_json::from_str(&text.to_string_lossy())
            .map_err(|e| vm.new_value_error(format!("ccad.json.decode: {e}")))?;
        to_py(vm, &value)
    });
    native.set_item("json_decode", decode.into(), vm)?;
    native.set_item("version", vm.ctx.new_str(env!("CARGO_PKG_VERSION")).into(), vm)?;
    native.set_item("api", vm.ctx.new_int(api).into(), vm)?;
    let native = vm.new_module("_ccad", native, None);

    let dict = vm.ctx.new_dict();
    dict.set_item("_ccad", native.into(), vm)?;
    let module = vm.new_module("ccad", dict.clone(), None);
    let code =
        vm.compile(PRELUDE, Mode::Exec, "<ccad>".to_string()).map_err(|e| e.into_pyexception(vm, Some(PRELUDE)))?;
    vm.run_code_obj(code, Scope::with_builtins(None, dict.clone(), vm))?;
    let _ = dict.del_item("_ccad", vm);
    let module: PyObjectRef = module.into();
    // A global, as in Lua, and a module to import.
    builtins.set_attr("ccad", module.clone(), vm)?;
    *state.ccad.borrow_mut() = Some(module);

    let s = state.clone();
    let print = vm.new_function("print", move |args: FuncArgs, vm: &VirtualMachine| -> PyResult<()> {
        let sep = match args.kwargs.get("sep") {
            Some(v) if !vm.is_none(v) => v.str(vm)?.to_string_lossy().into_owned(),
            _ => " ".to_string(),
        };
        let mut line = String::new();
        for (i, v) in args.args.iter().enumerate() {
            if i > 0 {
                line.push_str(&sep);
            }
            if line.len() > MAX_OUTPUT {
                break;
            }
            line.push_str(&v.str(vm)?.to_string_lossy());
        }
        s.output.borrow_mut().push(&line);
        Ok(())
    });
    builtins.set_attr("print", print, vm)?;

    let s = state.clone();
    let original = builtins.get_attr("__import__", vm)?;
    let import = vm.new_function("__import__", move |args: FuncArgs, vm: &VirtualMachine| -> PyResult {
        guarded_import(vm, &s, &original, args)
    });
    builtins.set_attr("__import__", import, vm)?;
    Ok(())
}

/// `__import__`: the allowed modules, `ccad` and the plugin's modules.
fn guarded_import(vm: &VirtualMachine, state: &Rc<State>, original: &PyObjectRef, args: FuncArgs) -> PyResult {
    let name = match args.args.first() {
        Some(n) => n.str(vm)?.to_string_lossy().into_owned(),
        None => return Err(vm.new_type_error("__import__: a module name")),
    };
    let level = match args.args.get(4).or_else(|| args.kwargs.get("level")) {
        Some(l) => l.try_index(vm)?.try_to_primitive::<i64>(vm)?,
        None => 0,
    };
    if level != 0 {
        return Err(vm.new_import_error(
            format!("relative imports are not supported (\"{name}\")"),
            vm.ctx.new_str(name.as_str()),
        ));
    }
    let top = name.split('.').next().unwrap_or_default();
    if ALLOWED_MODULES.contains(&top) {
        return original.call(args, vm);
    }
    if name == "ccad" {
        return state
            .ccad
            .borrow()
            .clone()
            .ok_or_else(|| vm.new_import_error("no ccad module", vm.ctx.new_str("ccad")));
    }
    if let Some(entry) = state.modules.borrow().get(&name) {
        return match entry {
            Some(m) => Ok(m.clone()),
            None => Err(vm.new_import_error(format!("\"{name}\" imports itself"), vm.ctx.new_str(name.as_str()))),
        };
    }
    let not_found = || {
        vm.new_import_error(
            format!(
                "no module named \"{name}\" (Python code may import {}, ccad and, in plugins, the plugin's own modules)",
                ALLOWED_MODULES.join(", ")
            ),
            vm.ctx.new_str(name.as_str()),
        )
    };
    if name.contains('.') || name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return Err(not_found());
    }
    let found = state
        .call("module", Value::String(name.clone()))
        .map_err(|f| vm.new_import_error(f.message, vm.ctx.new_str(name.as_str())))?;
    let (Some(source), Some(filename)) =
        (found.get("source").and_then(Value::as_str), found.get("filename").and_then(Value::as_str))
    else {
        return Err(not_found());
    };
    state.modules.borrow_mut().insert(name.clone(), None);
    let load = || -> PyResult {
        let code =
            vm.compile(source, Mode::Exec, filename.to_string()).map_err(|e| e.into_pyexception(vm, Some(source)))?;
        let dict = vm.ctx.new_dict();
        dict.set_item("__file__", vm.ctx.new_str(filename).into(), vm)?;
        let module = vm.new_module(&name, dict.clone(), None);
        vm.run_code_obj(code, Scope::with_builtins(None, dict, vm))?;
        Ok(module.into())
    };
    match load() {
        Ok(module) => {
            state.modules.borrow_mut().insert(name, Some(module.clone()));
            Ok(module)
        }
        Err(e) => {
            state.modules.borrow_mut().remove(&name);
            Err(e)
        }
    }
}

/// A host's failure as a `ccad.CommandError` (when it carries an engine
/// error code) or a `RuntimeError`.
fn command_error(vm: &VirtualMachine, state: &State, f: Failure) -> PyBaseExceptionRef {
    if let (Some(code), Some(cls)) = (&f.code, state.error_class.borrow().clone()) {
        let args = vec![vm.ctx.new_str(code.as_str()).into(), vm.ctx.new_str(f.message.as_str()).into()];
        if let Ok(e) = cls.as_object().call(args, vm).and_then(|e| {
            e.downcast::<rustpython_vm::builtins::PyBaseException>().map_err(|_| vm.new_type_error("not an exception"))
        }) {
            return e;
        }
    }
    vm.new_runtime_error(f.message)
}

/// An exception that went through uncaught as a failure: an engine error
/// keeps its code; the message is the error's last line with where it was
/// raised (`file:line: `).
fn failure(vm: &VirtualMachine, state: &State, e: &PyBaseExceptionRef) -> Failure {
    let mut text = String::new();
    let _ = vm.write_exception(&mut text, e);
    let last = text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or_default().trim().to_string();
    let place = text.lines().rev().find_map(|l| {
        let l = l.trim();
        let rest = l.strip_prefix("File \"")?;
        let (file, rest) = rest.split_once('"')?;
        let line = rest.strip_prefix(", line ")?;
        let line: String = line.chars().take_while(char::is_ascii_digit).collect();
        (!file.starts_with('<') || file == "<string>").then(|| format!("{file}:{line}: "))
    });
    let mut message = format!("{}{last}", place.unwrap_or_default());
    if message.len() > MAX_MESSAGE {
        let mut cut = MAX_MESSAGE;
        while !message.is_char_boundary(cut) {
            cut -= 1;
        }
        message.truncate(cut);
        message.push('…');
    }
    let code = state.error_class.borrow().as_ref().and_then(|cls| {
        if !e.fast_isinstance(cls) {
            return None;
        }
        let code = e.as_object().get_attr("code", vm).ok()?;
        Some(code.str(vm).ok()?.to_string_lossy().into_owned())
    });
    match code {
        // The command's own message, without the script's place.
        Some(code) => {
            let message = e
                .as_object()
                .get_attr("message", vm)
                .ok()
                .and_then(|m| m.str(vm).ok())
                .map(|m| m.to_string_lossy().into_owned())
                .unwrap_or(message);
            Failure::with_code(code, message)
        }
        None => Failure::new(message),
    }
}

/// A JSON value as a Python value.
pub(super) fn to_py(vm: &VirtualMachine, value: &Value) -> PyResult {
    let mut count = 0;
    to_py_at(vm, value, 0, &mut count)
}

fn to_py_at(vm: &VirtualMachine, value: &Value, depth: usize, count: &mut usize) -> PyResult {
    *count += 1;
    if depth > MAX_DEPTH || *count > MAX_VALUES {
        return Err(vm.new_value_error("value too deep or too large for Python"));
    }
    Ok(match value {
        Value::Null => vm.ctx.none(),
        Value::Bool(b) => vm.ctx.new_bool(*b).into(),
        Value::Number(n) => match (n.as_i64(), n.as_u64()) {
            (Some(i), _) => vm.ctx.new_int(i).into(),
            (None, Some(u)) => vm.ctx.new_int(u).into(),
            _ => vm.ctx.new_float(n.as_f64().unwrap_or(f64::NAN)).into(),
        },
        Value::String(s) => vm.ctx.new_str(s.as_str()).into(),
        Value::Array(items) => {
            let list = items.iter().map(|v| to_py_at(vm, v, depth + 1, count)).collect::<PyResult<Vec<_>>>()?;
            vm.ctx.new_list(list).into()
        }
        Value::Object(map) => {
            let dict = vm.ctx.new_dict();
            for (k, v) in map {
                dict.set_item(k.as_str(), to_py_at(vm, v, depth + 1, count)?, vm)?;
            }
            dict.into()
        }
    })
}

/// A Python value as a JSON value: `None`, booleans, integers (that fit in
/// 64 bits), finite floats, strings, lists and tuples, dicts with string
/// keys. Nesting and size are bounded (values can be cyclic or huge).
pub(super) fn from_py(vm: &VirtualMachine, value: &PyObjectRef) -> Result<Value, String> {
    let mut count = 0;
    let mut bytes = 0;
    from_py_at(vm, value, 0, &mut count, &mut bytes)
}

fn from_py_at(
    vm: &VirtualMachine,
    value: &PyObjectRef,
    depth: usize,
    count: &mut usize,
    bytes: &mut usize,
) -> Result<Value, String> {
    *count += 1;
    if depth > MAX_DEPTH || *count > MAX_VALUES {
        return Err("the value is too deep or too large (or holds itself)".into());
    }
    if vm.is_none(value) {
        return Ok(Value::Null);
    }
    let class = value.class();
    if class.is(vm.ctx.types.bool_type) {
        return Ok(Value::Bool(value.is(&vm.ctx.true_value)));
    }
    if let Some(i) = value.downcast_ref::<PyInt>() {
        let n: i64 =
            i.as_bigint().try_into().map_err(|_| format!("the integer {} does not fit in 64 bits", i.as_bigint()))?;
        return Ok(Value::Number(n.into()));
    }
    if let Some(f) = value.downcast_ref::<PyFloat>() {
        return Number::from_f64(f.to_f64()).map(Value::Number).ok_or_else(|| "a float that is not finite".into());
    }
    if let Some(s) = value.downcast_ref::<PyStr>() {
        let text = s.to_string_lossy().into_owned();
        *bytes += text.len();
        if *bytes > MAX_BYTES {
            return Err("the text is too large".into());
        }
        return Ok(Value::String(text));
    }
    if let Some(list) = value.downcast_ref::<PyList>() {
        let items: Vec<PyObjectRef> = list.borrow_vec().to_vec();
        return items
            .iter()
            .map(|v| from_py_at(vm, v, depth + 1, count, bytes))
            .collect::<Result<_, _>>()
            .map(Value::Array);
    }
    if let Some(tuple) = value.downcast_ref::<PyTuple>() {
        return tuple
            .as_slice()
            .iter()
            .map(|v| from_py_at(vm, v, depth + 1, count, bytes))
            .collect::<Result<_, _>>()
            .map(Value::Array);
    }
    if let Some(dict) = value.downcast_ref::<PyDict>() {
        let mut map = Map::new();
        let items: Vec<(PyObjectRef, PyObjectRef)> = dict.into_iter().collect();
        for (k, v) in items {
            let Some(key) = k.downcast_ref::<PyStr>() else {
                return Err(format!("a dict key that is a {}, not a string", k.class().name()));
            };
            let key = key.to_string_lossy().into_owned();
            *bytes += key.len();
            map.insert(key, from_py_at(vm, &v, depth + 1, count, bytes)?);
        }
        return Ok(Value::Object(map));
    }
    Err(format!("a {} cannot be passed on (only None, bool, int, float, str, list, tuple and dict)", class.name()))
}
