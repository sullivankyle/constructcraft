# `cc_script` API

{% raw %}
[← API reference](index.md) · Generated from the source by `cargo run -p api_doc`; edit the doc comments, not this page.

ConstructCraft's sandboxed Lua 5.4.
`sandbox` is the restricted state every Lua run uses: no files, no
loading of code, an instruction budget and a memory limit. `convert`
turns JSON values into Lua values and back, bounded in depth and size.
`object` runs the scripts of scripted component pieces. With the
`python` feature, `python` runs Python code in an embedded interpreter
with no access to the computer.
The crate depends only on `cc_core`, so geometry can run scripts without
the engine; `cc_plugins` builds scripts and plugins over engine commands on
top of it.

## Modules

| Module | Items | Summary |
|---|---|---|
| [`cc_script`](#mod-cc_script) | 0 | ConstructCraft's sandboxed Lua 5.4. |
| [`cc_script::convert`](#mod-cc_script-convert) | 5 | JSON values to Lua and back, for command arguments and results. |
| [`cc_script::object`](#mod-cc_script-object) | 11 | Scripted component pieces: running the Lua of a `cc_core::ComponentShape::Script` piece. |
| [`cc_script::patterns`](#mod-cc_script-patterns) | 1 | Lua's pattern matching (`string.find`, `match`, `gmatch` and `gsub`) with every step counted against the run's budget. |
| [`cc_script::python`](#mod-cc_script-python) | 8 | Python scripts and plugins: an embedded interpreter (RustPython, pure Rust) with no access to the computer. |
| [`cc_script::python::worker`](#mod-cc_script-python-worker) | 3 | The interpreter's side: built on its own thread, it runs jobs and sends the code's calls to the host. |
| [`cc_script::sandbox`](#mod-cc_script-sandbox) | 6 | The sandboxed Lua state scripts and plugins run in. |

<a id="mod-cc_script"></a>

## `cc_script`

<sub>`crates/cc_script/src/lib.rs`</sub>

**Re-exports**

- `pub use object::{Declarations, ScriptCache, ScriptError, declare, evaluate, shared}`
- `pub use sandbox::{Limits, Sandbox}`

<a id="mod-cc_script-convert"></a>

## `cc_script::convert`

<sub>`crates/cc_script/src/convert.rs`</sub>

JSON values to Lua and back, for command arguments and results.
Objects become tables with string keys, arrays become sequences marked
with the array metatable (so an empty array stays an array), `null`
becomes `ccad.null`. Back from Lua, a sequence `1..n` (or a table marked
as an array) is an array, any other table an object with string keys;
whole floats become integers (Lua's `/` always gives a float, and ids and
counts are integers). Nesting and size are bounded: tables can be cyclic
or huge.

**Items:** [`MAX_DEPTH`](#cc_script-convert-max_depth) · [`MAX_VALUES`](#cc_script-convert-max_values) · [`MAX_BYTES`](#cc_script-convert-max_bytes) · [`to_lua`](#cc_script-convert-to_lua) · [`from_lua`](#cc_script-convert-from_lua)

<a id="cc_script-convert-max_depth"></a>

### const `MAX_DEPTH`

```rust
pub const MAX_DEPTH: usize
```

Deepest nesting of tables or JSON values converted.

<a id="cc_script-convert-max_values"></a>

### const `MAX_VALUES`

```rust
pub const MAX_VALUES: usize
```

Most values converted at once.

<a id="cc_script-convert-max_bytes"></a>

### const `MAX_BYTES`

```rust
pub const MAX_BYTES: usize
```

Most bytes of text (strings and keys) converted from Lua at once: a
table can hold one large string many times.

<a id="cc_script-convert-to_lua"></a>

### fn `to_lua`

```rust
pub fn to_lua(lua: &Lua, value: &Value) -> mlua::Result<LuaValue>
```

A JSON value as a Lua value.

<a id="cc_script-convert-from_lua"></a>

### fn `from_lua`

```rust
pub fn from_lua(lua: &Lua, value: &LuaValue) -> Result<Value, String>
```

A Lua value as JSON; `Err` says what cannot be converted.

<a id="mod-cc_script-object"></a>

## `cc_script::object`

<sub>`crates/cc_script/src/object.rs`</sub>

Scripted component pieces: running the Lua of a
`cc_core::ComponentShape::Script` piece.
A script declares its parameters and hotspots at its top level and
defines `geometry(p)`, which returns the pieces:
```lua
param.length  { "depth", label = "Depth", default = 0.6 }
param.choice  { "finish", { {"plain", "Plain"}, {"blue", "Blue"} }, default = "plain" }
param.boolean { "doors", default = true, instance = true }
hotspot       { "size", 0.9, 0.6, 0, label = "Size", shape = "diamond", color = "#ffccddee" }
function geometry(p)
  if not p.doors then return {} end
  return { box { 0, 0, 0, p.size.x, p.depth, 0.9, material = "Wood" } }
end
```rust
Scripts are pure: they see the parameter values and nothing else (no
engine commands, files or model), so the same values always give the
same pieces and results can be cached. [`declare`] reads the
declarations, [`evaluate`] runs `geometry`, and [`ScriptCache`] is the
[`ScriptEval`] geometry uses: results by source and values, and the last
pieces that worked for each owner.

**Items:** [`LIMITS`](#cc_script-object-limits) · [`MAX_PIECES`](#cc_script-object-max_pieces) · [`MAX_POINTS`](#cc_script-object-max_points) · [`MAX_PARAMS`](#cc_script-object-max_params) · [`ScriptError`](#cc_script-object-scripterror) · [`Declarations`](#cc_script-object-declarations) · [`declare`](#cc_script-object-declare) · [`evaluate`](#cc_script-object-evaluate) · [`ScriptCache`](#cc_script-object-scriptcache) · [`shared`](#cc_script-object-shared) · [`sync`](#cc_script-object-sync)

<a id="cc_script-object-limits"></a>

### const `LIMITS`

```rust
pub const LIMITS: Limits
```

What one evaluation may use: less than a plugin command, since scripts
come with project files.

<a id="cc_script-object-max_pieces"></a>

### const `MAX_PIECES`

```rust
pub const MAX_PIECES: usize
```

Most pieces a script returns.

<a id="cc_script-object-max_points"></a>

### const `MAX_POINTS`

```rust
pub const MAX_POINTS: usize
```

Most points (outline points and mesh vertices) of all its pieces.

<a id="cc_script-object-max_params"></a>

### const `MAX_PARAMS`

```rust
pub const MAX_PARAMS: usize
```

Most parameters a script declares.

<a id="cc_script-object-scripterror"></a>

### struct `ScriptError`

```rust
pub struct ScriptError
```

Why a script failed, with the line when Lua gave one.

**Traits:** `Debug`, `Clone`, `PartialEq`, `Eq`, `std::fmt::Display`

**Fields**

- `message: String`
- `line: Option<u32>`

<a id="cc_script-object-declarations"></a>

### struct `Declarations`

```rust
pub struct Declarations
```

What a script declares.

**Traits:** `Debug`, `Clone`, `PartialEq`, `Default`

**Fields**

- `params: Vec<ComponentParam>`

  Marked `from_script`.

- `hotspots: Vec<Hotspot>`

<a id="cc_script-object-declare"></a>

### fn `declare`

```rust
pub fn declare(source: &str) -> Result<Declarations, ScriptError>
```

Read what `source` declares (its top level runs; `geometry` does not).

<a id="cc_script-object-evaluate"></a>

### fn `evaluate`

```rust
pub fn evaluate(source: &str, input: &ScriptInput) -> Result<Vec<ComponentItem>, ScriptError>
```

Run `geometry(p)` with the values of `input` and return its pieces.

<a id="cc_script-object-scriptcache"></a>

### struct `ScriptCache`

```rust
pub struct ScriptCache
```

The `ScriptEval` geometry uses: runs a script only for source and
values it has not seen, and keeps the last pieces that worked for each
owner to show while a script fails.

**Traits:** `Default`, `ScriptEval`

*Some fields are private.*

**Methods**

- `pub fn new() -> ScriptCache`
- `pub fn runs(&self) -> u64`

  How many times a script ran (not counting cached results).


<a id="cc_script-object-shared"></a>

### fn `shared`

```rust
pub fn shared() -> &'static ScriptCache
```

The cache shared by everything in the process that resolves components.
Scripts are pure, so sharing it only saves runs; the last pieces that
worked are kept per owner.

<a id="cc_script-object-sync"></a>

### fn `sync`

```rust
pub fn sync(params: &mut Vec<ComponentParam>, hotspots: &mut Vec<Hotspot>, decl: &Declarations) -> Result<(), String>
```

Merge what a script declares into a definition's parameters and
hotspots: new ones are added, those still declared keep their values
when the kind (and, for choices, the value) still fits, and those the
script no longer declares are removed. Parameters made by hand stay.
Fails when a declaration has the name of a parameter made by hand.

<a id="mod-cc_script-patterns"></a>

## `cc_script::patterns`

<sub>`crates/cc_script/src/patterns.rs`</sub>

Lua's pattern matching (`string.find`, `match`, `gmatch` and `gsub`)
with every step counted against the run's budget.
Lua's own matcher runs inside one VM instruction, where the instruction
hook cannot stop it, and backtracking patterns take exponential time
(`("a"):rep(40):find(("a*"):rep(20) .. "b")`). These functions follow
the reference implementation's matcher step for step (same results,
same errors), but charge their steps to the sandbox's `Meter`, which
stops the run when its instructions or its time are spent.

**Items:** [`install`](#cc_script-patterns-install)

<a id="cc_script-patterns-install"></a>

### fn `install`

```rust
pub fn install(lua: &Lua, string: &mlua::Table, meter: &Meter) -> R<()>
```

Put the metered `find`, `match`, `gmatch` and `gsub` in the `string`
table (which strings' methods come from).

<a id="mod-cc_script-python"></a>

## `cc_script::python`

<sub>`crates/cc_script/src/python/mod.rs`</sub>

Python scripts and plugins: an embedded interpreter (RustPython, pure
Rust) with no access to the computer.
The interpreter is built without RustPython's host environment: it has
no `open`, no `os`/`nt`/`posix`, no sockets, processes or `ctypes`. Code
may import `ALLOWED_MODULES` (computation only), `ccad` (the API, see
`prelude.py`) and, in plugins, the plugin's own modules, whose source the
host reads for it. Everything else it does goes through the host's
functions (`Host`): the engine's commands, a plugin's registrations.
Each `Python` runs its interpreter on a thread of its own, so the
caller keeps control: `Python::run` answers the code's calls to the
host on the calling thread, and when the run's time is up it interrupts
the code (a `KeyboardInterrupt` raised at the next bytecode), refuses its
further calls, and gives up on it after `GRACE` if it does not stop
(a loop inside one library call cannot be interrupted): the interpreter
is then left running on its own thread and every later run fails at
once. Threads are reused for later interpreters (each thread keeps the
interpreter's type context, which RustPython never frees).
Python counts time, not instructions: `crate::Limits::time` is the
limit of a run. Memory is not limited beyond what RustPython refuses
(sequences and strings too large raise `MemoryError`).

**Re-exports**

- `pub use crate::sandbox::{BUDGET_SPENT, TIME_SPENT}`

**Items:** [`ALLOWED_MODULES`](#cc_script-python-allowed_modules) · [`GRACE`](#cc_script-python-grace) · [`MAX_SOURCE`](#cc_script-python-max_source) · [`Failure`](#cc_script-python-failure) · [`Finished`](#cc_script-python-finished) · [`Job`](#cc_script-python-job) · [`Host`](#cc_script-python-host) · [`Python`](#cc_script-python-python)

<a id="cc_script-python-allowed_modules"></a>

### const `ALLOWED_MODULES`

```rust
pub const ALLOWED_MODULES: &[&str]
```

The modules of RustPython's standard library Python code may import.

<a id="cc_script-python-grace"></a>

### const `GRACE`

```rust
pub const GRACE: Duration
```

How long a run that ran out of time gets to stop after it is
interrupted, before the interpreter is given up.

<a id="cc_script-python-max_source"></a>

### const `MAX_SOURCE`

```rust
pub const MAX_SOURCE: usize
```

Largest source accepted, in bytes.

<a id="cc_script-python-failure"></a>

### struct `Failure`

```rust
pub struct Failure
```

A failed run or host call: the engine's error code when an engine
command's failure went through uncaught, and the message.

**Traits:** `Debug`, `Clone`, `PartialEq`, `Eq`, `std::fmt::Display`

**Fields**

- `code: Option<String>`
- `message: String`

**Methods**

- `pub fn new(message: impl Into<String>) -> Failure`
- `pub fn with_code(code: impl Into<String>, message: impl Into<String>) -> Failure`

<a id="cc_script-python-finished"></a>

### struct `Finished`

```rust
pub struct Finished
```

What one run did: its result (or failure) and the lines it printed.

**Traits:** `Debug`, `Clone`, `PartialEq`

**Fields**

- `result: Result<Value, Failure>`
- `output: Vec<String>`

<a id="cc_script-python-job"></a>

### enum `Job`

```rust
pub enum Job
```

What to run.

**Traits:** `Debug`, `Clone`, `PartialEq`

**Variants**

- `Exec { source: String, filename: String, args: Value }`

  Run `source` as the module `__main__` (named `filename` in errors),
  with `ccad.args` set to `args`. The result is the value of its global
  `result` (`null` when it sets none).

- `Call { handle: u64, arg: Value }`

  Call the function registered as `handle` (`_ccad.register`, by
  `ccad.command` and `ccad.on`) with `arg`; the result is what it returns.


<a id="cc_script-python-host"></a>

### type alias `Host`

```rust
pub type Host<'a> = dyn FnMut(&str, Value) -> Result<Value, Failure> + 'a
```

The host's functions, called by the code as `(operation, value)`:

- `run` `{name, args}`, `commands`, `describe` name: the engine.
- `plugin`: the plugin's `{id, name, version}`, or `null` in scripts.
- `settings`: the plugin's setting values.
- `command` `{name, title, description, kind, params, handle}` and `on`
  `{event, handle}`: registrations while a plugin loads.
- `module` name: `{source, filename}` of a module to import, or `null`
  when there is none.
An unknown operation should fail.

<a id="cc_script-python-python"></a>

### struct `Python`

```rust
pub struct Python
```

An interpreter on its own thread.

**Traits:** `std::fmt::Debug`

*Some fields are private.*

**Methods**

- `pub fn new(api: u32) -> Result<Python, Failure>`

  Start an interpreter; `ccad.api` is `api`.

- `pub fn is_broken(&self) -> bool`

  Whether it can still run (see the module's notes).

- `pub fn run(&mut self, job: Job, time: Duration, host: &mut Host<'_>) -> Finished`

  Run `job` within `time`, answering its calls with `host`.


<a id="mod-cc_script-python-worker"></a>

## `cc_script::python::worker`

<sub>`crates/cc_script/src/python/worker.rs`</sub>

The interpreter's side: built on its own thread, it runs jobs and sends
the code's calls to the host.

**Items:** [`serve`](#cc_script-python-worker-serve) · [`to_py`](#cc_script-python-worker-to_py) · [`from_py`](#cc_script-python-worker-from_py)

<a id="cc_script-python-worker-serve"></a>

### fn `serve`

```rust
pub(super) fn serve(from_host: Receiver<ToWorker>, to_host: Sender<FromWorker>, signals: UserSignalReceiver, api: u32)
```

Build the interpreter and serve jobs until the host goes.

<a id="cc_script-python-worker-to_py"></a>

### fn `to_py`

```rust
pub(super) fn to_py(vm: &VirtualMachine, value: &Value) -> PyResult
```

A JSON value as a Python value.

<a id="cc_script-python-worker-from_py"></a>

### fn `from_py`

```rust
pub(super) fn from_py(vm: &VirtualMachine, value: &PyObjectRef) -> Result<Value, String>
```

A Python value as a JSON value: `None`, booleans, integers (that fit in
64 bits), finite floats, strings, lists and tuples, dicts with string
keys. Nesting and size are bounded (values can be cyclic or huge).

<a id="mod-cc_script-sandbox"></a>

## `cc_script::sandbox`

<sub>`crates/cc_script/src/sandbox.rs`</sub>

The sandboxed Lua state scripts and plugins run in.
Only the `table`, `string`, `math`, `utf8` and `coroutine` libraries are
loaded, and the base library without the functions that reach files or
load code (`dofile`, `loadfile`, `load`, `require`) or the collector:
a script touches the project only through engine commands, and files only
through the commands that read and write them, when it may. Each run has
an instruction budget and a time limit (a hook checks them in every
coroutine) and the state a memory limit; `pcall`, `xpcall` and
`coroutine.resume` pass their errors on, so a script cannot catch them
and keep going. Library functions whose work grows with their strings
run inside one instruction, so they are charged to the budget by their
size, `string.rep` refuses results past `MAX_STRING`, and the pattern
functions count their steps (`crate::patterns`).

**Items:** [`Limits`](#cc_script-sandbox-limits) · [`BUDGET_SPENT`](#cc_script-sandbox-budget_spent) · [`TIME_SPENT`](#cc_script-sandbox-time_spent) · [`MAX_STRING`](#cc_script-sandbox-max_string) · [`Meter`](#cc_script-sandbox-meter) · [`Sandbox`](#cc_script-sandbox-sandbox)

<a id="cc_script-sandbox-limits"></a>

### struct `Limits`

```rust
pub struct Limits
```

How much a script may use.

**Traits:** `Debug`, `Clone`, `Copy`, `PartialEq`, `Eq`, `Default`

**Fields**

- `instructions: u64`

  Lua instructions per run (a script, or one plugin command).

- `memory: usize`

  Memory of the Lua state, in bytes.

- `time: Duration`

  Wall-clock time per run.


<a id="cc_script-sandbox-budget_spent"></a>

### const `BUDGET_SPENT`

```rust
pub const BUDGET_SPENT: &str
```

The message of the error raised when the instruction budget is spent.

<a id="cc_script-sandbox-time_spent"></a>

### const `TIME_SPENT`

```rust
pub const TIME_SPENT: &str
```

The message of the error raised when the time limit is reached.

<a id="cc_script-sandbox-max_string"></a>

### const `MAX_STRING`

```rust
pub const MAX_STRING: usize
```

Largest string `string.rep` and `string.gsub` make, in bytes.

<a id="cc_script-sandbox-meter"></a>

### struct `Meter`

```rust
pub struct Meter
```

A run's budget: instructions spent against the limit, and the time.

**Traits:** `Debug`, `Clone`

*Some fields are private.*

**Methods**

- `pub fn exceeded(&self) -> Option<&'static str>`

  Why the run must stop, if it must.

- `pub fn charge(&self, n: u64) -> mlua::Result<()>`

  Count `n` instructions' worth of work; an error when the budget or
  the time is spent.

- `pub fn max_string(&self) -> usize`

  Largest string a library function may make.


<a id="cc_script-sandbox-sandbox"></a>

### struct `Sandbox`

```rust
pub struct Sandbox
```

A sandboxed Lua state with its budget and captured output.

**Fields**

- `lua: Lua`

*Some fields are private.*

**Methods**

- `pub fn new(limits: Limits) -> mlua::Result<Sandbox>`
- `pub fn reset_budget(&self)`

  Start a new run: a full instruction budget and time.

- `pub fn reset_budget_within(&self, instructions: u64, time: Duration)`

  Start a new run with a smaller budget: at most `instructions` and
  `time` (never more than the sandbox's limits).

- `pub fn extend_time(&self, waited: Duration)`

  Give the run `waited` more time: what it spent waiting for something
  outside Lua (an external program) does not count against its time
  limit; the instruction budget goes on as it was.

- `pub fn limits(&self) -> Limits`
- `pub fn take_output(&self) -> Vec<String>`

  The lines printed since the last call (a last line notes any dropped).


{% endraw %}
