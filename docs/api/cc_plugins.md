# `cc_plugins` API

{% raw %}
[← API reference](index.md) · Generated from the source by `cargo run -p api_doc`; edit the doc comments, not this page.

Lua scripts and plugins for ConstructCraft.
Lua 5.4 runs sandboxed (`sandbox`, from `cc_script`): no files, no loading of code, an
instruction budget and a memory limit. Lua code reaches the project only
through the engine's commands (`ccad.run`, see `api`), the same ones the
GUI, the command line and the MCP server use.

- `run_script` runs a script once (`ccad lua file.lua`).
- `plugin` loads plugins (a folder with `plugin.toml` and `main.lua`)
  whose commands join the session's catalog through `PluginHost`, an
  engine `cc_engine::Extension`: each plugin command is one undo step
  and leaves nothing behind when it fails.
- Plugins written for API 2 also declare ribbon buttons and settings in
  their manifest (`contributions`), translate their text
  (`locales`), give command parameters UI hints, and keep their own
  data in the project (`ccad.data`).
- Plugins react to the session's events with `ccad.on` (`project_opened`,
  `project_saving`, `project_saved`, `model_changed`): handlers that may
  query and keep their own data, run by `PluginHost` as the
  extension's `cc_engine::Extension::on_event`.
- `store` installs plugins from the community index and keeps the
  values of their settings.
- Plugins with the `tools` permission run external programs the user
  chose (`tools`) with `ccad.process.run`, on a background thread
  (`process`); the command waits without holding the session
  (`cc_engine::Outcome::Pending`).
- `testing` runs a plugin's own tests (`tests/*_test.lua`, `ccad
  plugins test`), each over a fresh session with the plugin loaded.

## Modules

| Module | Items | Summary |
|---|---|---|
| [`cc_plugins`](#mod-cc_plugins) | 0 | Lua scripts and plugins for ConstructCraft. |
| [`cc_plugins::api`](#mod-cc_plugins-api) | 11 | The `ccad` table scripts and plugins see. |
| [`cc_plugins::contributions`](#mod-cc_plugins-contributions) | 27 | What a plugin declares in its `plugin.toml` besides commands (plugin API 2): ribbon buttons with their availability conditions (`When`), settings (`Setting`), exporters and importers (`FileAction`), and the UI hints of command parameters. |
| [`cc_plugins::http`](#mod-cc_plugins-http) | 15 | Scoped HTTPS client and per-plugin file cache for Plugin API 3 (`permissions = ["network"]` and `allowed_hosts`). |
| [`cc_plugins::locales`](#mod-cc_plugins-locales) | 4 | A plugin's translations (plugin API 2): `locales/<code>.toml` in its folder, `<code>` a ConstructCraft language code (`en`, `pt-BR`, `zh-CN`…; files with other names are ignored). |
| [`cc_plugins::plugin`](#mod-cc_plugins-plugin) | 16 | Plugins: a folder with a `plugin.toml` manifest and Lua code that adds commands to the session. |
| [`cc_plugins::process`](#mod-cc_plugins-process) | 12 | Running an external program for a plugin (`ccad.process.run`), on a background thread. |
| [`cc_plugins::python`](#mod-cc_plugins-python) | 5 | Python scripts and plugins over the engine, in `cc_script`'s Python interpreter (`cc_script::python`): no files, OS or network; the code reaches the project only through the engine's commands. |
| [`cc_plugins::script`](#mod-cc_plugins-script) | 4 | Lua scripts: a file of Lua code run once over a session (`ccad lua`). |
| [`cc_plugins::store`](#mod-cc_plugins-store) | 18 | Installing plugins: the community index (`index.json` of [constructcraft-plugins](https://github.com/francisreboucas/constructcraft-plugins)), the version to offer, and checked installs from a downloaded archive. |
| [`cc_plugins::testing`](#mod-cc_plugins-testing) | 8 | Plugin tests (`ccad plugins test <folder>`): the Lua files `tests/*_test.lua` of a plugin's folder, each run like a user's script (full access, unrestricted) over a fresh session from the default metric template with the plugin loaded, granted what its manifest asks for. |
| [`cc_plugins::tools`](#mod-cc_plugins-tools) | 12 | External programs a plugin may run (`[[tools]]` in its manifest, the `tools` permission, `ccad.process.run`). |

<a id="mod-cc_plugins"></a>

## `cc_plugins`

<sub>`crates/cc_plugins/src/lib.rs`</sub>

**Re-exports**

- `pub use cc_script::{convert, sandbox}`
- `pub use api::{API_VERSION, CommandRun, FileRun, HttpRun, ProcessRun}`
- `pub use contributions::{Button, ButtonSize, Catalog, CatalogSpec, FileAction, Setting, SettingKind, When}`
- `pub use locales::Locales`
- `pub use plugin::{Manifest, Permissions, Plugin, PluginError, PluginHost}`
- `pub use python::run_python_script`
- `pub use sandbox::Limits`
- `pub use script::{ScriptOptions, ScriptOutput, run_script}`
- `pub use tools::{Tool, ToolSpec}`

<a id="mod-cc_plugins-api"></a>

## `cc_plugins::api`

<sub>`crates/cc_plugins/src/api.rs`</sub>

The `ccad` table scripts and plugins see.

- `ccad.run(name, args)`: run an engine command; returns its result, or
  raises an error.
- `ccad.try(name, args)`: the same, returning `result` or `nil, err`
  (`err.code`, `err.message`) instead of raising.
- `ccad.commands()`: the commands (name, kind, group, description);
  `ccad.describe(name)` one of them with its parameters' `schema`.
- `ccad.null` (JSON null), `ccad.array(t)` (marks `t`, even empty, as a
  list), `ccad.json.encode(v)` / `ccad.json.decode(s)`, `ccad.version`,
  `ccad.api` (the plugin API version).
- In plugins only (see `crate::plugin`): `ccad.plugin`, `ccad.command`
  and `ccad.on` (while the plugin loads), `ccad.settings`, `ccad.data`,
  `ccad.file` and `ccad.process`.
What a plugin command may do is not decided here: it runs inside a
`cc_engine::PluginScope`, which `Session::execute` checks for every
command run during it (also by graphs, scripts or macros it starts). The
user's scripts run unrestricted.
`ccad.file.read(path)` and `ccad.file.write(path, data)` (plugins only,
while a command runs) read and write the files the command's arguments
grant (`FileRun`): an `open_path` parameter's file to read, a
`save_path` parameter's file to write.
`ccad.process.run(tool, options)` (plugins only, in a command's own
coroutine, with the `tools` permission) checks the request
(`ProcessRun`) and yields; the plugin host runs the program on a
background thread (`crate::process`) and resumes the command with its
result table, or with an error raised at the call.
The functions that reach the session exist only while a script or a
plugin command runs: the Lua wrappers stay (a plugin may keep them in
locals when it loads) and call the session's functions through a private
table filled for the run.

**Items:** [`API_VERSION`](#cc_plugins-api-api_version) · [`MAX_FILE_READ`](#cc_plugins-api-max_file_read) · [`MAX_FILE_WRITTEN`](#cc_plugins-api-max_file_written) · [`FileRun`](#cc_plugins-api-filerun) · [`ProcessRun`](#cc_plugins-api-processrun) · [`HttpRun`](#cc_plugins-api-httprun) · [`CommandRun`](#cc_plugins-api-commandrun) · [`finished_table`](#cc_plugins-api-finished_table) · [`Api`](#cc_plugins-api-api) · [`code_name`](#cc_plugins-api-code_name) · [`engine_error`](#cc_plugins-api-engine_error)

<a id="cc_plugins-api-api_version"></a>

### const `API_VERSION`

```rust
pub const API_VERSION: u32
```

The plugin API version this build provides (`api` in `plugin.toml`).

<a id="cc_plugins-api-max_file_read"></a>

### const `MAX_FILE_READ`

```rust
pub const MAX_FILE_READ: u64
```

Largest file `ccad.file.read` reads, in bytes.

<a id="cc_plugins-api-max_file_written"></a>

### const `MAX_FILE_WRITTEN`

```rust
pub const MAX_FILE_WRITTEN: u64
```

Most bytes `ccad.file.write` takes in one command run, all files together.

<a id="cc_plugins-api-filerun"></a>

### struct `FileRun`

```rust
pub struct FileRun
```

The files a plugin command's arguments grant, and what `ccad.file.write`
gave for them: kept in memory and written (`FileRun::commit`) only
when the command succeeds.

**Traits:** `Debug`, `Default`

*Some fields are private.*

**Methods**

- `pub fn new(grants: Grants) -> FileRun`
- `pub(crate) fn may_read(&self, path: &Path) -> bool`

  Whether `path` is a file to read given to the command.

- `pub fn commit(self) -> Result<(), EngineError>`

  Write the files kept: each to a temporary file in its folder first,
  then all renamed into place, so a failure while writing changes none
  of them.


<a id="cc_plugins-api-processrun"></a>

### struct `ProcessRun`

```rust
pub struct ProcessRun
```

What `ccad.process.run` knows of the plugin command running.

**Traits:** `Debug`, `Default`

**Fields**

- `plugin: String`

  The plugin's id.

- `allowed: bool`

  It was granted the `tools` permission.

- `tools: Vec<Tool>`

  Its tools, with the paths the user chose.

- `thread: Option<mlua::Thread>`

  The coroutine the command runs in: the only one that may wait.

- `request: Option<(Table, String, Request)>`

  The program asked for: the token its yield carries, the tool's name
  and the request.


<a id="cc_plugins-api-httprun"></a>

### struct `HttpRun`

```rust
pub struct HttpRun
```

Network access granted to a plugin run (`ccad.http`).

**Traits:** `Debug`, `Clone`, `Default`

**Fields**

- `allowed: bool`
- `allowed_hosts: Vec<String>`
- `cache_root: PathBuf`

<a id="cc_plugins-api-commandrun"></a>

### struct `CommandRun`

```rust
pub struct CommandRun
```

What a plugin command's run has besides the session: its granted files,
external process state, and scoped HTTP access.

**Traits:** `Debug`, `Default`

**Fields**

- `files: RefCell<FileRun>`
- `process: RefCell<ProcessRun>`
- `http: HttpRun`

<a id="cc_plugins-api-finished_table"></a>

### fn `finished_table`

```rust
pub(crate) fn finished_table(lua: &Lua, done: &Finished) -> mlua::Result<Table>
```

What `ccad.process.run` returns: `{ code, stdout, stderr, truncated,
timed_out, files = { name = content } }` (`code` nil when there is none).

<a id="cc_plugins-api-api"></a>

### struct `Api`

```rust
pub struct Api
```

The `ccad` table and the private table of the run's functions.

**Fields**

- `ccad: Table`

*Some fields are private.*

**Methods**

- `pub fn install_for_plugin(lua: &Lua) -> mlua::Result<Api>`

  Make the `ccad` global in `lua` for a plugin: also `ccad.file`,
  `ccad.process` and `ccad.http`.

- `pub fn install(lua: &Lua) -> mlua::Result<Api>`

  Make the `ccad` global in `lua`.

- `pub fn with_session<R>(&self, lua: &Lua, session: &mut Session, command: Option<&CommandRun>, f: impl FnOnce(&Lua) -> mlua::Result<R>) -> mlua::Result<R>`

  Run `f` with the session's functions available to the Lua code, and
  `ccad.file` and `ccad.process` working for `command` (a plugin command's;
  `None` for scripts and event handlers).

- `pub fn with_http<R>(&self, lua: &Lua, http: &HttpRun, f: impl FnOnce(&Lua) -> mlua::Result<R>) -> mlua::Result<R>`

  Run `f` with `ccad.http` bound (for catalog provider callbacks that do
  not touch a `Session`).


<a id="cc_plugins-api-code_name"></a>

### fn `code_name`

```rust
pub fn code_name(code: ErrorCode) -> String
```

An error code as its JSON name.

<a id="cc_plugins-api-engine_error"></a>

### fn `engine_error`

```rust
pub fn engine_error(e: &mlua::Error) -> EngineError
```

A Lua error as an engine error: a command's error raised through
`ccad.run` keeps its code; anything else is a script error.

<a id="mod-cc_plugins-contributions"></a>

## `cc_plugins::contributions`

<sub>`crates/cc_plugins/src/contributions.rs`</sub>

What a plugin declares in its `plugin.toml` besides commands (plugin API
2): ribbon buttons with their availability conditions (`When`), settings
(`Setting`), exporters and importers (`FileAction`), and the UI hints
of command parameters.
The manifest's own text may be a `%key%` looked up in the plugin's
locales (see `crate::locales`) when it is shown; the types here keep the
text as written, and `crate::Plugin` resolves it.

**Items:** [`MAX_BUTTONS`](#cc_plugins-contributions-max_buttons) · [`MAX_SETTINGS`](#cc_plugins-contributions-max_settings) · [`MAX_LABEL`](#cc_plugins-contributions-max_label) · [`MAX_ICON`](#cc_plugins-contributions-max_icon) · [`VIEW_KINDS`](#cc_plugins-contributions-view_kinds) · [`MAX_FILE_ACTIONS`](#cc_plugins-contributions-max_file_actions) · [`MAX_EXTENSIONS`](#cc_plugins-contributions-max_extensions) · [`PARAM_UI`](#cc_plugins-contributions-param_ui) · [`PATH_UI`](#cc_plugins-contributions-path_ui) · [`ButtonSpec`](#cc_plugins-contributions-buttonspec) · [`ButtonSize`](#cc_plugins-contributions-buttonsize) · [`When`](#cc_plugins-contributions-when) · [`category_name`](#cc_plugins-contributions-category_name) · [`Button`](#cc_plugins-contributions-button) · [`SettingSpec`](#cc_plugins-contributions-settingspec) · [`SettingKind`](#cc_plugins-contributions-settingkind) · [`Setting`](#cc_plugins-contributions-setting) · [`current_values`](#cc_plugins-contributions-current_values) · [`settings_json`](#cc_plugins-contributions-settings_json) · [`check_param_hints`](#cc_plugins-contributions-check_param_hints) · [`path_params`](#cc_plugins-contributions-path_params) · [`FileActionSpec`](#cc_plugins-contributions-fileactionspec) · [`FileAction`](#cc_plugins-contributions-fileaction) · [`MAX_CATALOGS`](#cc_plugins-contributions-max_catalogs) · [`CatalogSpec`](#cc_plugins-contributions-catalogspec) · [`Catalog`](#cc_plugins-contributions-catalog) · [`resolve_schema`](#cc_plugins-contributions-resolve_schema)

<a id="cc_plugins-contributions-max_buttons"></a>

### const `MAX_BUTTONS`

```rust
pub const MAX_BUTTONS: usize
```

Most buttons and settings of one plugin.

<a id="cc_plugins-contributions-max_settings"></a>

### const `MAX_SETTINGS`

```rust
pub const MAX_SETTINGS: usize
```

<a id="cc_plugins-contributions-max_label"></a>

### const `MAX_LABEL`

```rust
pub const MAX_LABEL: usize
```

Longest button label and panel name, in characters (as written).

<a id="cc_plugins-contributions-max_icon"></a>

### const `MAX_ICON`

```rust
pub const MAX_ICON: u64
```

Largest button icon, in bytes.

<a id="cc_plugins-contributions-view_kinds"></a>

### const `VIEW_KINDS`

```rust
pub const VIEW_KINDS: [&str; 10]
```

The view kinds a `view:<kind>` condition names.

<a id="cc_plugins-contributions-max_file_actions"></a>

### const `MAX_FILE_ACTIONS`

```rust
pub const MAX_FILE_ACTIONS: usize
```

Most exporters, and most importers, of one plugin.

<a id="cc_plugins-contributions-max_extensions"></a>

### const `MAX_EXTENSIONS`

```rust
pub const MAX_EXTENSIONS: usize
```

Most `extensions` of a path parameter, and longest one.

<a id="cc_plugins-contributions-param_ui"></a>

### const `PARAM_UI`

```rust
pub const PARAM_UI: [(&str, &str); 10]
```

The `ui` hints of command parameters and the JSON type each needs.

<a id="cc_plugins-contributions-path_ui"></a>

### const `PATH_UI`

```rust
pub const PATH_UI: [&str; 2]
```

The `ui` hints of a file the command writes (`save_path`) or reads
(`open_path`): granted to the command when it runs.

<a id="cc_plugins-contributions-buttonspec"></a>

### struct `ButtonSpec`

```rust
pub struct ButtonSpec
```

A `[[buttons]]` entry of the manifest, as written.

**Traits:** `Debug`, `Clone`, `PartialEq`, `Deserialize`, `Serialize`

**Fields**

- `command: String`

  A command the plugin registers (its short name).

- `label: String`
- `icon: Option<String>`

  An `.svg` file inside the plugin's folder.

- `panel: Option<String>`

  The ribbon panel (default: the plugin's name).

- `size: Option<String>`

  `large` (default) or `small`.

- `when: Option<String>`

  When the button is available: comma-separated `When` terms.


**Methods**

- `pub(crate) fn check(&self) -> Result<(ButtonSize, Vec<When>), String>`

  Check what does not need the plugin's folder; returns the size and
  the parsed `when`.


<a id="cc_plugins-contributions-buttonsize"></a>

### enum `ButtonSize`

```rust
pub enum ButtonSize
```

A button's size on the ribbon.

**Traits:** `Debug`, `Clone`, `Copy`, `Default`, `PartialEq`, `Eq`, `Serialize`

**Variants**

- `Large`
- `Small`

<a id="cc_plugins-contributions-when"></a>

### enum `When`

```rust
pub enum When
```

One term of a button's `when`; a button is available when all hold.

**Traits:** `Debug`, `Clone`, `PartialEq`, `Eq`, `Hash`, `std::fmt::Display`

**Variants**

- `Selection`

  `selection`: at least one element selected.

- `SelectionOne`

  `selection:one`: exactly one element selected.

- `SelectionOf(String)`

  `selection:<category>`: at least one element selected, all of this
  category (its engine name, lowercase: `wall`, `door`…).

- `View(String)`

  `view:<kind>`: the active view is of this kind (one of `VIEW_KINDS`).


**Methods**

- `pub fn parse_list(text: &str) -> Result<Vec<When>, String>`

  Read a `when` text: comma-separated terms, all of which must hold.

- `pub fn parse(term: &str) -> Result<When, String>`

  Read one term.


<a id="cc_plugins-contributions-category_name"></a>

### fn `category_name`

```rust
pub fn category_name(name: &str) -> Option<String>
```

An element category's engine name (as `categories_list` and
`elements_list category=` write it), from a name in any case.

<a id="cc_plugins-contributions-button"></a>

### struct `Button`

```rust
pub struct Button
```

A plugin's button, ready to show (text in the current language).

**Traits:** `Debug`, `Clone`, `PartialEq`, `Serialize`

**Fields**

- `command: String`

  The command it runs, full name (`<id>__<command>`).

- `label: String`
- `panel: String`
- `icon: Option<PathBuf>`

  The icon's absolute path (inside the plugin's folder), if any.

- `size: ButtonSize`
- `when: Vec<When>`

  All must hold for the button to be available (empty: always).


<a id="cc_plugins-contributions-settingspec"></a>

### struct `SettingSpec`

```rust
pub struct SettingSpec
```

A `[settings.<key>]` entry of the manifest, as written.

**Traits:** `Debug`, `Clone`, `PartialEq`, `Deserialize`, `Serialize`

**Fields**

- `kind: String`

  `boolean`, `number`, `integer` or `string`.

- `default: Value`
- `title: Option<String>`
- `description: Option<String>`
- `ui: Option<String>`

  `length` (numbers only): shown and typed in the project's units.

- `options: Option<Vec<String>>`

  The allowed values (strings only).

- `enum_labels: Option<Vec<String>>`

  What each of `enum` is called, same length.

- `minimum: Option<f64>`
- `maximum: Option<f64>`

**Methods**

- `pub(crate) fn setting(&self, key: &str) -> Result<Setting, String>`

  Check the entry `key` and make its `Setting` (text as written).


<a id="cc_plugins-contributions-settingkind"></a>

### enum `SettingKind`

```rust
pub enum SettingKind
```

The type of a setting's value.

**Traits:** `Debug`, `Clone`, `Copy`, `PartialEq`, `Eq`, `Serialize`

**Variants**

- `Boolean`
- `Number`
- `Integer`
- `String`

<a id="cc_plugins-contributions-setting"></a>

### struct `Setting`

```rust
pub struct Setting
```

A plugin's setting: its schema (text in the current language when it
comes from `crate::Plugin::settings`).

**Traits:** `Debug`, `Clone`, `PartialEq`, `Serialize`

**Fields**

- `key: String`
- `kind: SettingKind`
- `default: Value`
- `title: String`

  The manifest's `title`, or the key made readable (`default_height`
  → `Default height`).

- `description: String`
- `ui: Option<String>`

  `length` for a number shown in the project's units.

- `enum_values: Vec<String>`

  The allowed values of a string setting (empty: any).

- `enum_labels: Vec<String>`

  What each allowed value is called (the values themselves when the
  manifest gives no labels).

- `minimum: Option<f64>`
- `maximum: Option<f64>`

**Methods**

- `pub fn validate(&self, value: &Value) -> Result<Value, String>`

  `value` if it fits this setting (type, `enum`, `minimum`, `maximum`),
  as stored (a whole number for an integer, a number for a number).

- `pub(crate) fn resolved(&self, resolve: impl Fn(&str) -> String) -> Setting`

  The same setting with its text passed through `resolve`.


<a id="cc_plugins-contributions-current_values"></a>

### fn `current_values`

```rust
pub fn current_values(settings: &[Setting], stored: &Map<String, Value>) -> Map<String, Value>
```

The value of each setting: the stored one when it fits, else the default
(unknown keys and values that do not fit are dropped).

<a id="cc_plugins-contributions-settings_json"></a>

### fn `settings_json`

```rust
pub fn settings_json(settings: &[Setting], values: &Map<String, Value>) -> Value
```

Settings with their values, as JSON (`ccad plugins`, `ccad plugins
settings`): each setting's fields and its `value`.

<a id="cc_plugins-contributions-check_param_hints"></a>

### fn `check_param_hints`

```rust
pub(crate) fn check_param_hints(schema: &Value) -> Result<(), String>
```

Check the UI hints of a command's parameters (`params.properties.*`):
`ui` (one of `PARAM_UI`, with its JSON type), `category` (with
`element`, `elements` or `type`), `enum_labels` (as many strings as
`enum`) and `title` (a string).

<a id="cc_plugins-contributions-path_params"></a>

### fn `path_params`

```rust
pub fn path_params(schema: &Value) -> Vec<(String, String, Vec<String>)>
```

The path parameters of a command's schema: `(name, ui, extensions)` of
each property with `ui = "save_path"` or `"open_path"`, in name order.

<a id="cc_plugins-contributions-fileactionspec"></a>

### struct `FileActionSpec`

```rust
pub struct FileActionSpec
```

An `[[exporters]]` or `[[importers]]` entry of the manifest, as written.

**Traits:** `Debug`, `Clone`, `PartialEq`, `Eq`, `Deserialize`, `Serialize`

**Fields**

- `command: String`

  A command the plugin registers (its short name), with exactly one
  `save_path` parameter (an exporter) or `open_path` one (an importer).

- `label: String`

  What the app's Export or Import entry says; may be `%key%`.


**Methods**

- `pub(crate) fn check(&self) -> Result<(), String>`

  Check what does not need the plugin's commands.


<a id="cc_plugins-contributions-fileaction"></a>

### struct `FileAction`

```rust
pub struct FileAction
```

A plugin's exporter or importer, ready to show (label in the current
language).

**Traits:** `Debug`, `Clone`, `PartialEq`, `Eq`, `Serialize`

**Fields**

- `command: String`

  The command it runs, full name (`<id>__<command>`).

- `label: String`
- `param: String`

  The command's parameter that takes the path.

- `extensions: Vec<String>`

  The extensions the file may have (empty: any), lowercase without the dot.


<a id="cc_plugins-contributions-max_catalogs"></a>

### const `MAX_CATALOGS`

```rust
pub const MAX_CATALOGS: usize
```

Most component catalog sources one plugin may declare (api 3).

<a id="cc_plugins-contributions-catalogspec"></a>

### struct `CatalogSpec`

```rust
pub struct CatalogSpec
```

A `[[catalogs]]` entry of the manifest, as written (api 3).

**Traits:** `Debug`, `Clone`, `PartialEq`, `Eq`, `Deserialize`, `Serialize`

**Fields**

- `id: String`

  Short identifier unique within the plugin (same rule as a plugin id).

- `label: String`

  Tab label in the Component Library window; may be `%key%`.

- `description: String`

  Optional description or attribution shown in the sidebar; may be `%key%`.


**Methods**

- `pub(crate) fn check(&self) -> Result<(), String>`

<a id="cc_plugins-contributions-catalog"></a>

### struct `Catalog`

```rust
pub struct Catalog
```

A plugin's catalog source, ready to show in the Component Library (text
resolved in the current language).

**Traits:** `Debug`, `Clone`, `PartialEq`, `Eq`, `Serialize`

**Fields**

- `plugin_id: String`
- `plugin_name: String`
- `id: String`
- `label: String`
- `description: String`

<a id="cc_plugins-contributions-resolve_schema"></a>

### fn `resolve_schema`

```rust
pub(crate) fn resolve_schema(schema: &Value, resolve: impl Fn(&str) -> String) -> Value
```

The schema with each property's `title`, `description` and
`enum_labels` passed through `resolve`.

<a id="mod-cc_plugins-http"></a>

## `cc_plugins::http`

<sub>`crates/cc_plugins/src/http.rs`</sub>

Scoped HTTPS client and per-plugin file cache for Plugin API 3
(`permissions = ["network"]` and `allowed_hosts`).
Every request is restricted to `https://`, checked against the plugin's
declared `allowed_hosts` on the initial URL and on every redirect, bounded
in response size and time, and optionally verified against an expected
SHA-256 digest before writing into the plugin's isolated cache folder.

**Items:** [`MAX_HOSTS`](#cc_plugins-http-max_hosts) · [`MAX_RESPONSE_BYTES`](#cc_plugins-http-max_response_bytes) · [`DEFAULT_GET_BYTES`](#cc_plugins-http-default_get_bytes) · [`DEFAULT_TIMEOUT_SECS`](#cc_plugins-http-default_timeout_secs) · [`MAX_TIMEOUT_SECS`](#cc_plugins-http-max_timeout_secs) · [`valid_host`](#cc_plugins-http-valid_host) · [`extract_https_host`](#cc_plugins-http-extract_https_host) · [`check_url_allowed`](#cc_plugins-http-check_url_allowed) · [`validate_cache_key`](#cc_plugins-http-validate_cache_key) · [`sha256_hex`](#cc_plugins-http-sha256_hex) · [`normalize_sha256`](#cc_plugins-http-normalize_sha256) · [`cached_file`](#cc_plugins-http-cached_file) · [`read_cached_bytes`](#cc_plugins-http-read_cached_bytes) · [`fetch_bytes`](#cc_plugins-http-fetch_bytes) · [`download_cached`](#cc_plugins-http-download_cached)

<a id="cc_plugins-http-max_hosts"></a>

### const `MAX_HOSTS`

```rust
pub const MAX_HOSTS: usize
```

Most host patterns a plugin manifest may declare in `allowed_hosts`.

<a id="cc_plugins-http-max_response_bytes"></a>

### const `MAX_RESPONSE_BYTES`

```rust
pub const MAX_RESPONSE_BYTES: usize
```

Hard ceiling on a single HTTP response or cached download (64 MiB).

<a id="cc_plugins-http-default_get_bytes"></a>

### const `DEFAULT_GET_BYTES`

```rust
pub const DEFAULT_GET_BYTES: usize
```

Default size cap for `ccad.http.get` (16 MiB).

<a id="cc_plugins-http-default_timeout_secs"></a>

### const `DEFAULT_TIMEOUT_SECS`

```rust
pub const DEFAULT_TIMEOUT_SECS: u64
```

Default and maximum request timeout, in seconds.

<a id="cc_plugins-http-max_timeout_secs"></a>

### const `MAX_TIMEOUT_SECS`

```rust
pub const MAX_TIMEOUT_SECS: u64
```

<a id="cc_plugins-http-valid_host"></a>

### fn `valid_host`

```rust
pub fn valid_host(host: &str) -> bool
```

Validate an `allowed_hosts` entry from `plugin.toml`.
Accepts lowercase ASCII hostnames (e.g. `huggingface.co`) or single-prefix
wildcards (`*.hf.co`), with at least one dot and no scheme, port, path,
whitespace, `localhost`, or IP-literal-only labels.

<a id="cc_plugins-http-extract_https_host"></a>

### fn `extract_https_host`

```rust
pub fn extract_https_host(url: &str) -> Result<String, String>
```

Extract the lowercase hostname from an `https://` URL, rejecting non-HTTPS
schemes, userinfo (`@`), explicit ports, whitespace, or control characters.

<a id="cc_plugins-http-check_url_allowed"></a>

### fn `check_url_allowed`

```rust
pub fn check_url_allowed(url: &str, allowed_hosts: &[String]) -> Result<(), String>
```

Check whether `url` is `https://` and its hostname matches one of `allowed_hosts`.

<a id="cc_plugins-http-validate_cache_key"></a>

### fn `validate_cache_key`

```rust
pub fn validate_cache_key(key: &str) -> Result<PathBuf, String>
```

Validate a relative plugin cache key (e.g. `data/manifest.json` or
`models/<sha256>.glb`) so it can never escape the plugin's cache folder.

<a id="cc_plugins-http-sha256_hex"></a>

### fn `sha256_hex`

```rust
pub fn sha256_hex(bytes: &[u8]) -> String
```

Compute lowercase hex SHA-256 of `bytes`.

<a id="cc_plugins-http-normalize_sha256"></a>

### fn `normalize_sha256`

```rust
pub fn normalize_sha256(hash: &str) -> Result<String, String>
```

Validate a 64-character lowercase/uppercase hex SHA-256 string.

<a id="cc_plugins-http-cached_file"></a>

### fn `cached_file`

```rust
pub fn cached_file(cache_root: &Path, cache_key: &str, expected_sha256: Option<&str>) -> Result<Option<PathBuf>, String>
```

Return the path of an already-cached file if it exists (and matches
`expected_sha256`, when given). Does not touch the network.

<a id="cc_plugins-http-read_cached_bytes"></a>

### fn `read_cached_bytes`

```rust
pub fn read_cached_bytes(cache_root: &Path, cache_key: &str, max_bytes: usize, expected_sha256: Option<&str>) -> Result<Option<Vec<u8>>, String>
```

Read the bytes of an already-cached file (up to `max_bytes`), verifying
`expected_sha256` when provided. Never touches the network.

<a id="cc_plugins-http-fetch_bytes"></a>

### fn `fetch_bytes`

```rust
pub fn fetch_bytes(url: &str, allowed_hosts: &[String], max_bytes: usize, timeout_secs: u64) -> Result<(Vec<u8>, u16), String>
```

Fetch `url` over HTTPS, checking `allowed_hosts` on the initial request and
on every redirect, capped at `max_bytes` and `timeout_secs`.

<a id="cc_plugins-http-download_cached"></a>

### fn `download_cached`

```rust
pub fn download_cached(url: &str, allowed_hosts: &[String], cache_root: &Path, cache_key: &str, max_bytes: usize, timeout_secs: u64, expected_sha256: Option<&str>) -> Result<PathBuf, String>
```

Download `url` into `cache_root/<cache_key>` (reusing an existing valid
cached file when present), verifying `expected_sha256` if provided.

<a id="mod-cc_plugins-locales"></a>

## `cc_plugins::locales`

<sub>`crates/cc_plugins/src/locales.rs`</sub>

A plugin's translations (plugin API 2): `locales/<code>.toml` in its
folder, `<code>` a ConstructCraft language code (`en`, `pt-BR`, `zh-CN`…;
files with other names are ignored). Each holds `key = "text"` lines, or
tables whose keys join with `.`:
```toml
name = "Quick rooms"
[settings]
height = "Default height"   # the key settings.height
```rust
A text shown to the user that is exactly `%key%` is looked up when it is
shown, in the current language ([`cc_engine::i18n::language`]): the file
of that exact code, then one of the same base language (`pt` for `pt-BR`),
then `en`; a key found nowhere shows as the key itself.

**Items:** [`LOCALES_DIR`](#cc_plugins-locales-locales_dir) · [`MAX_LOCALE`](#cc_plugins-locales-max_locale) · [`Locales`](#cc_plugins-locales-locales) · [`key_of`](#cc_plugins-locales-key_of)

<a id="cc_plugins-locales-locales_dir"></a>

### const `LOCALES_DIR`

```rust
pub const LOCALES_DIR: &str
```

The folder of the locale files, inside the plugin's folder.

<a id="cc_plugins-locales-max_locale"></a>

### const `MAX_LOCALE`

```rust
pub const MAX_LOCALE: u64
```

Largest locale file, in bytes.

<a id="cc_plugins-locales-locales"></a>

### struct `Locales`

```rust
pub struct Locales
```

A plugin's translations, by language code.

**Traits:** `Debug`, `Clone`, `Default`, `PartialEq`

*Some fields are private.*

**Methods**

- `pub fn load(dir: &Path) -> Result<Locales, String>`

  Read the locale files of the plugin in `dir` (none when it has no
  `locales` folder). A file that is too large, outside the folder
  (through a link) or not TOML of strings is an error.

- `pub fn codes(&self) -> impl Iterator<Item = &str>`

  The language codes it has files for.

- `pub fn lookup(&self, key: &str, code: &str) -> Option<&str>`

  The translation of `key` for the language `code`: that code, then
  its base language, then English.

- `pub fn resolve_for(&self, text: &str, code: &str) -> String`

  `text`, or its translation in the language `code` when it is a
  `%key%` (the key itself when no file has it).

- `pub fn resolve(&self, text: &str) -> String`

  `Locales::resolve_for` in the current language.


<a id="cc_plugins-locales-key_of"></a>

### fn `key_of`

```rust
pub fn key_of(text: &str) -> Option<&str>
```

The key of a text that is exactly `%key%`.

<a id="mod-cc_plugins-plugin"></a>

## `cc_plugins::plugin`

<sub>`crates/cc_plugins/src/plugin.rs`</sub>

Plugins: a folder with a `plugin.toml` manifest and Lua code that adds
commands to the session.
```toml
id = "room_tools"        # lowercase letters, digits and _, no "__"
name = "Room tools"      # may be "%key%" (api 2, see the locales)
version = "0.1.0"
api = 2                  # the plugin API it was written for (1 or 2)
description = "…"
authors = ["…"]
license = "MIT"
homepage = "https://…"
main = "main.lua"        # the default
permissions = ["files"]  # optional: run commands that read or write files;
                         # "tools" (api 2): run the external programs below
[[buttons]]              # api 2: a ribbon button (at most 64)
command = "walls"        # a command main.lua registers
label = "Walls"          # at most 64 characters, may be "%key%"
icon = "icons/walls.svg" # optional, an SVG inside the folder, at most 64 KiB
panel = "Rooms"          # optional (default: the plugin's name), may be "%key%"
size = "large"           # or "small"
when = "selection:wall"  # optional: selection, selection:one,
                         # selection:<category>, view:<kind>; comma-separated, all hold
[settings.height]        # api 2: a setting (at most 64), key like a command name
type = "number"          # boolean, number, integer or string
default = 2.8
title = "%settings.height%"
ui = "length"            # numbers only
minimum = 0.5            # numbers and integers; also maximum
# enum = ["a", "b"] and enum_labels = […] for strings
[[exporters]]            # api 2: an entry of the app's Export list (at most 16)
command = "export_idf"   # a command with exactly one ui = "save_path" parameter
label = "%export.idf%"   # at most 64 characters, may be "%key%"
[[importers]]            # api 2: an entry of the app's Import list (at most 16)
command = "import_epw"   # a command with exactly one ui = "open_path" parameter
label = "EnergyPlus weather (.epw)"
[[tools]]                # api 2, with the "tools" permission: an external program
id = "energyplus"        # (at most 8; see crate::tools)
name = "EnergyPlus"
executables = ["energyplus.exe", "energyplus"]
```rust
`main.lua` registers commands with `ccad.command { name, title,
description, kind, params, run }` while it loads; `require("a.b")` loads
`a/b.lua` from the plugin's folder. A command `walls` of the plugin
`room_tools` is `room_tools__walls` in the catalog. Each plugin has its
own sandboxed Lua state.
Every plugin gets `ccad.settings`, the current values of its settings
(stored over defaults; read-only, present while `main.lua` runs and
refreshed before each command), and `ccad.data.get(element)`,
`ccad.data.set(element, value)` and `ccad.data.list()`, its own data in
the project (`element` nil: the project's) through
`plugin_data_get`/`set`/`list`; a plugin command cannot run those
commands for another plugin's id. With api 2 a plugin also has:
- buttons and settings in its manifest (refused under api 1, so the index
  never offers such a plugin to an older build);
- translations in `locales/<code>.toml` ([`crate::locales`]) of its name,
  description, buttons, settings and commands (`title`, `description`,
  and the parameters' `title`, `description` and `enum_labels`), looked
  up in the current language each time they are listed;
- UI hints on command parameters, checked when a command registers: `ui`
  (`length` on a number, `element`/`level`/`view`/`type` on an integer,
  `elements`/`point` on an array, `material`, `save_path` and
  `open_path` on a string), `category` (with `element`, `elements` or
  `type`), `extensions` (with `save_path` or `open_path`), `enum_labels`
  (one per `enum` value) and `title`;
- files without the `files` permission: the path a command's
  `save_path` argument names may be written, and an `open_path` one read,
  during that run only (by `ccad.file` or by the engine's own exports and
  imports), after its extension is checked against `extensions`; see
  [`cc_engine::files`]. Files `ccad.file.write` writes are kept in memory
  and written (each to a temporary file renamed into place) only when the
  command succeeds; a file an engine command (`ifc_export`…) wrote during
  a command that then fails stays.
A command's `run` function runs in a coroutine, so `ccad.process.run`
(with the `tools` permission and a program the user chose for the tool,
see [`crate::tools`]) can wait for an external program without holding
the session: the command is left pending ([`Outcome::Pending`]) and goes
on, in its scope, when the program ended ([`crate::process`]). The time
spent waiting does not count against the run's time limit; its
instruction budget goes on.
Every command a plugin command runs, also through `graph_run`, scripts
or macros, is checked by the engine against the command's
[`cc_engine::PluginScope`]: only its own plugin data, no `project_new`,
`project_open`, `undo`, `redo` or `language_set`, no edits from a query
command, and only its granted files (all files with `files`).
`ccad.on(event, handler)`, also only while `main.lua` loads (at most
[`MAX_HANDLERS`] per plugin; an unknown event name fails the load), makes
`handler(e)` run on the session's events ([`cc_engine::Event`]):
`project_opened` `{ path, new }`, `project_saving` and `project_saved`
`{ path }`, and `model_changed` `{ command, added, modified, removed,
truncated, other }`. Handlers run in plugin load order, then
registration order, each with a smaller budget ([`EVENT_INSTRUCTIONS`],
[`EVENT_TIME`]), inside [`Session::with_event_scope`]: queries and
`ccad.data.set` for the plugin's own data (part of the command's undo
step after `model_changed`, one undo step of its own per plugin after the
other events), no files. A handler's error never fails the command that fired
it: it becomes a message (`[id] …`), the handler's own edits are dropped,
and after [`MAX_FAILURES`] failures in a row the handler is turned off for
the session.
Settings are kept per plugin in `<plugins folder>/.settings/<id>.json`
([`crate::store::read_settings`]), read by [`PluginHost::load_folder`];
a plugin loaded from its own folder (not a folder of plugins) starts
with the defaults.

**Items:** [`MANIFEST`](#cc_plugins-plugin-manifest) · [`MAX_HANDLERS`](#cc_plugins-plugin-max_handlers) · [`EVENT_INSTRUCTIONS`](#cc_plugins-plugin-event_instructions) · [`EVENT_TIME`](#cc_plugins-plugin-event_time) · [`MAX_FAILURES`](#cc_plugins-plugin-max_failures) · [`Manifest`](#cc_plugins-plugin-manifest) · [`Permissions`](#cc_plugins-plugin-permissions) · [`PluginError`](#cc_plugins-plugin-pluginerror) · [`valid_command_name`](#cc_plugins-plugin-valid_command_name) · [`valid_id`](#cc_plugins-plugin-valid_id) · [`settings_schema`](#cc_plugins-plugin-settings_schema) · [`tools_schema`](#cc_plugins-plugin-tools_schema) · [`plain_path`](#cc_plugins-plugin-plain_path) · [`read_inside`](#cc_plugins-plugin-read_inside) · [`Plugin`](#cc_plugins-plugin-plugin) · [`PluginHost`](#cc_plugins-plugin-pluginhost)

<a id="cc_plugins-plugin-manifest"></a>

### const `MANIFEST`

```rust
pub const MANIFEST: &str
```

The manifest's file name.

<a id="cc_plugins-plugin-max_handlers"></a>

### const `MAX_HANDLERS`

```rust
pub const MAX_HANDLERS: usize
```

Most event handlers one plugin registers (`ccad.on`).

<a id="cc_plugins-plugin-event_instructions"></a>

### const `EVENT_INSTRUCTIONS`

```rust
pub const EVENT_INSTRUCTIONS: u64
```

Lua instructions one event handler call may take (and `EVENT_TIME`).

<a id="cc_plugins-plugin-event_time"></a>

### const `EVENT_TIME`

```rust
pub const EVENT_TIME: std::time::Duration
```

Time one event handler call may take.

<a id="cc_plugins-plugin-max_failures"></a>

### const `MAX_FAILURES`

```rust
pub const MAX_FAILURES: u32
```

Failures in a row after which a handler is turned off for the session.

<a id="cc_plugins-plugin-manifest"></a>

### struct `Manifest`

```rust
pub struct Manifest
```

A plugin's `plugin.toml`.

**Traits:** `Debug`, `Clone`, `PartialEq`, `Deserialize`, `Serialize`

**Fields**

- `id: String`
- `name: String`
- `version: String`
- `api: u32`
- `description: String`
- `authors: Vec<String>`
- `license: String`
- `homepage: String`
- `main: String`
- `permissions: Vec<String>`
- `buttons: Vec<ButtonSpec>`

  Ribbon buttons (api 2).

- `settings: Vec<(String, SettingSpec)>`

  Settings (api 2): the `[settings.<key>]` tables, in the manifest's
  order.

- `exporters: Vec<FileActionSpec>`

  Entries of the app's Export list (api 2).

- `importers: Vec<FileActionSpec>`

  Entries of the app's Import list (api 2).

- `tools: Vec<ToolSpec>`

  External programs it may run (api 2, with the `tools` permission).

- `allowed_hosts: Vec<String>`

  HTTPS hosts the plugin may contact (api 3, with the `network` permission).

- `catalogs: Vec<CatalogSpec>`

  Component Library catalog sources (api 3).


**Methods**

- `pub fn parse(text: &str) -> Result<Manifest, String>`

  Read and check a manifest.

- `pub fn read(dir: &Path) -> Result<Manifest, String>`

  Read and check the manifest of the plugin in `dir`.

- `pub fn is_python(&self) -> bool`

  Whether its code is Python (its main file is a `.py` file).

- `pub fn requested(&self) -> Permissions`

  The permissions it asks for.

- `pub fn setting_list(&self) -> Result<Vec<Setting>, String>`

  Its settings, checked, with their text as written (`%key%` not
  looked up).


<a id="cc_plugins-plugin-permissions"></a>

### struct `Permissions`

```rust
pub struct Permissions
```

What a plugin may do beyond querying and editing the model.

**Traits:** `Debug`, `Clone`, `Copy`, `Default`, `PartialEq`, `Eq`, `Serialize`

**Fields**

- `files: bool`

  Run commands that read or write files (import, export, save).

- `tools: bool`

  Run the external programs of its `[[tools]]` (`ccad.process.run`).

- `network: bool`

  Make HTTPS requests to `allowed_hosts` (`ccad.http`).


**Methods**

- `pub const NONE: Permissions`

<a id="cc_plugins-plugin-pluginerror"></a>

### struct `PluginError`

```rust
pub struct PluginError
```

A plugin that could not be loaded, or a plugin command refused.

**Traits:** `Debug`, `Clone`, `PartialEq`, `Eq`, `std::fmt::Display`, `std::error::Error`

**Fields**

- `dir: PathBuf`

  The plugin's folder.

- `message: String`

<a id="cc_plugins-plugin-valid_command_name"></a>

### fn `valid_command_name`

```rust
pub(crate) fn valid_command_name(s: &str) -> bool
```

Whether `s` is a valid command name: a lowercase letter, then lowercase
letters, digits and single underscores, not ending in one (the rule of
`cc_core::plugin_data::valid_plugin_name`).

<a id="cc_plugins-plugin-valid_id"></a>

### fn `valid_id`

```rust
pub fn valid_id(s: &str) -> bool
```

Whether `s` is a valid plugin id (see `Manifest`): the rule of
`cc_core::plugin_data::valid_plugin_id`, which keys plugin data.

<a id="cc_plugins-plugin-settings_schema"></a>

### fn `settings_schema`

```rust
pub fn settings_schema(dir: &Path) -> Result<(Manifest, Vec<Setting>), String>
```

The manifest and settings of the plugin in `dir`, the settings' text in
the current language, without running its code (to show or change
settings of a plugin that is not loaded).

<a id="cc_plugins-plugin-tools_schema"></a>

### fn `tools_schema`

```rust
pub fn tools_schema(dir: &Path, folder: &Path) -> Result<(Manifest, Vec<Tool>), String>
```

The manifest and external programs of the plugin in `dir`, their names
in the current language, with the paths stored for them in the plugins
folder `folder` (`crate::tools::read_tool_paths`), without running its
code (to show or change them for a plugin that is not loaded).

<a id="cc_plugins-plugin-plain_path"></a>

### fn `plain_path`

```rust
pub(crate) fn plain_path(rel: &str, ext: &str) -> Option<PathBuf>
```

A relative path made of plain names (letters, digits, `_`, `-`) joined
by `/`, ending in `.<ext>`.

<a id="cc_plugins-plugin-read_inside"></a>

### fn `read_inside`

```rust
pub(crate) fn read_inside(dir: &Path, rel: &Path, max: u64) -> Result<String, String>
```

Read a file of the plugin, refusing large ones and ones outside its folder
(through links).

<a id="cc_plugins-plugin-plugin"></a>

### struct `Plugin`

```rust
pub struct Plugin
```

A loaded plugin.

**Traits:** `std::fmt::Debug`

**Fields**

- `manifest: Manifest`
- `dir: PathBuf`

*Some fields are private.*

**Methods**

- `pub fn load(dir: &Path, limits: Limits) -> Result<Plugin, PluginError>`

  Load the plugin in `dir`: read its manifest, run its main file and
  keep the commands it registers. It is granted no permission yet, and
  its settings have their defaults.

- `pub fn load_with_settings(dir: &Path, limits: Limits, stored: &Map<String, Value>) -> Result<Plugin, PluginError>`

  `Plugin::load` with stored setting values (see
  `crate::store::read_settings`): those that fit their setting are
  kept, the others (and unknown keys) dropped.

- `pub fn grant(&mut self, permissions: Permissions)`

  Grant permissions (only those the manifest asks for are kept).

- `pub fn granted(&self) -> Permissions`
- `pub fn resolve(&self, text: &str) -> String`

  `text` in the current language when it is a `%key%` of its locales
  (api 2); as written otherwise.

- `pub fn display_name(&self) -> String`

  Its name, in the current language.

- `pub fn display_description(&self) -> String`

  Its description, in the current language.

- `pub fn commands(&self) -> impl Iterator<Item = CommandInfo> + '_`

  Its commands' catalog entries (full names), text in the current
  language.

- `pub fn command_title(&self, short: &str) -> Option<String>`

  The title of its command `short` (without the plugin's id), in the
  current language; `None` when it has no such command or no title.

- `pub fn buttons(&self) -> Vec<Button>`

  Its buttons, text in the current language.

- `pub fn exporters(&self) -> Vec<FileAction>`

  Its exporters (the app's Export list), labels in the current language.

- `pub fn importers(&self) -> Vec<FileAction>`

  Its importers (the app's Import list), labels in the current language.

- `pub fn tools(&self) -> Vec<Tool>`

  Its external programs, names in the current language, with the paths
  chosen for them.

- `pub fn set_tool_paths(&mut self, paths: BTreeMap<String, PathBuf>)`

  Set the paths chosen for its tools (stored ones, checked when used);
  unknown tool ids are left out.

- `pub fn set_tool_path(&mut self, tool: &str, path: Option<PathBuf>) -> Result<(), String>`

  Set the path of its tool `tool` (checked: an existing file named one
  of the tool's executables), or forget it with `None`.

- `pub fn settings(&self) -> Vec<Setting>`

  Its settings, text in the current language.

- `pub fn setting_values(&self) -> Map<String, Value>`

  The current value of each of its settings (defaults included).

- `pub fn set_setting(&mut self, key: &str, value: &Value) -> Result<(), String>`

  Change the current value of its setting `key` (not stored; see
  `crate::store::write_settings`).

- `pub fn set_cache_root(&mut self, root: PathBuf)`

  Override the folder where `ccad.http.download` caches files for this plugin.

- `pub fn http_run(&self) -> HttpRun`

  The `HttpRun` context for this plugin's current network permission and cache folder.

- `pub fn catalogs(&self) -> Vec<Catalog>`

  The catalog sources declared by this plugin (text resolved in the current language).

- `pub fn catalog_load(&mut self, catalog_id: &str) -> cc_engine::Result<Value>`

  Call a catalog provider's `load()` callback.

- `pub fn catalog_search(&mut self, catalog_id: &str, query: Value) -> cc_engine::Result<Value>`

  Call a catalog provider's `search(query)` callback.

- `pub fn catalog_thumbnail(&mut self, catalog_id: &str, item_id: &str) -> cc_engine::Result<Option<PathBuf>>`

  Call a catalog provider's optional `thumbnail(item_id)` callback.

- `pub fn cache_root(&self) -> &Path`

  The folder where `ccad.http.download` caches files for this plugin.

- `pub fn catalog_prepare(&mut self, catalog_id: &str, item_id: &str) -> cc_engine::Result<Value>`

  Call a catalog provider's `prepare(item_id)` callback (downloads and
  verifies the asset into the plugin's cache and returns the load
  descriptor `{ command, args }`).


<a id="cc_plugins-plugin-pluginhost"></a>

### struct `PluginHost`

```rust
pub struct PluginHost
```

The loaded plugins, as the session's `Extension`.

**Traits:** `Debug`, `Default`, `Extension`

*Some fields are private.*

**Methods**

- `pub fn new() -> PluginHost`
- `pub fn add(&mut self, plugin: Plugin) -> Result<(), PluginError>`

  Add a loaded plugin; refused if one with its id is already there.

- `pub fn load_folder(&mut self, folder: &Path, limits: Limits, grant: impl Fn(&Manifest) -> Option<Permissions>) -> Vec<PluginError>`

  Load the plugins of `folder`: the folder itself when it holds a
  manifest, else each of its subfolders that does (in name order),
  skipping hidden ones (an install's `.<id>.installing` and `.<id>.old`,
  the `.settings` and `.tools` folders) and refusing one whose name is not its
  plugin's id (installs are named so; permissions are granted by id).
  `grant` decides the permissions of each, or `None` to leave it out
  (turned off). In a folder of plugins, each starts with the settings
  stored in `.settings/<id>.json` (`crate::store::read_settings`) and
  the tool paths stored in `.tools/<id>.json`
  (`crate::tools::read_tool_paths`); a single plugin's folder gives
  the defaults and no tool paths. Returns the plugins that could not be
  loaded.

- `pub fn plugins(&self) -> &[Plugin]`
- `pub fn plugin(&self, id: &str) -> Option<&Plugin>`

  The plugin `id`, if loaded.

- `pub fn set_setting(&mut self, id: &str, key: &str, value: Value) -> Result<(), String>`

  Change the current value of the setting `key` of the plugin `id`
  (checked against its schema; not stored, see
  `crate::store::write_settings`).

- `pub fn set_tool_path(&mut self, id: &str, tool: &str, path: Option<PathBuf>) -> Result<(), String>`

  Set the path of the tool `tool` of the plugin `id` (checked; see
  `Plugin::set_tool_path`).

- `pub fn command_title(&self, full_name: &str) -> Option<String>`

  The title of the plugin command `full_name` (`<id>__<name>`) in the
  current language; `None` when there is no such command or it has no
  title.

- `pub fn summary(&self) -> Value`

  A summary of the plugins for listings (`ccad plugins`), text in the
  current language.

- `pub fn catalogs(&self) -> Vec<Catalog>`

  All catalog sources registered by loaded plugins, in load then manifest order.

- `pub fn set_cache_dir(&mut self, base: &Path)`

  Set the base cache directory for all loaded plugins (`<base>/<plugin_id>`).


<a id="mod-cc_plugins-process"></a>

## `cc_plugins::process`

<sub>`crates/cc_plugins/src/process.rs`</sub>

Running an external program for a plugin (`ccad.process.run`), on a
background thread.
Each run gets a fresh folder under the system's temporary folder
(`constructcraft-<plugin>-<random>`), created only for it: the input files
are written and copied there, the program runs there (its working
folder), the outputs are read back from there, and the folder is deleted
afterwards, also when the run fails, times out or is cancelled.

- **No shell:** the program is started directly with its arguments, each
  passed as it is (`&`, `;`, `$(…)` and quotes mean nothing).
- **Environment:** only `PATH`, `SystemRoot`, `TEMP`, `TMP`, `HOME`,
  `USERPROFILE`, `LANG` and `LC_*` are passed on (`ENV_ALLOWED`); the
  rest of the app's environment is not.
- **Names** of input and output files are relative, `/`-separated plain
  names inside the run folder (`check_name`): no `..`, no absolute
  paths or drives, no device names such as `CON`.
- **Limits:** inputs at most `MAX_INPUTS` in all; each output at most
  `MAX_OUTPUT`, all together `MAX_OUTPUTS`; standard output and error
  kept up to `MAX_STREAM` each (`truncated` beyond); a timeout of at
  most `MAX_TIMEOUT`.
- **Stopping:** on timeout or cancel the program is killed
  (`std::process::Child::kill`); programs it started itself may go on
  running (no job objects or process groups are used).

**Items:** [`MAX_INPUTS`](#cc_plugins-process-max_inputs) · [`MAX_OUTPUT`](#cc_plugins-process-max_output) · [`MAX_OUTPUTS`](#cc_plugins-process-max_outputs) · [`MAX_STREAM`](#cc_plugins-process-max_stream) · [`DEFAULT_TIMEOUT`](#cc_plugins-process-default_timeout) · [`MAX_TIMEOUT`](#cc_plugins-process-max_timeout) · [`ENV_ALLOWED`](#cc_plugins-process-env_allowed) · [`Request`](#cc_plugins-process-request) · [`Finished`](#cc_plugins-process-finished) · [`Running`](#cc_plugins-process-running) · [`run_now`](#cc_plugins-process-run_now) · [`check_name`](#cc_plugins-process-check_name)

<a id="cc_plugins-process-max_inputs"></a>

### const `MAX_INPUTS`

```rust
pub const MAX_INPUTS: u64
```

Most bytes written and copied into the run folder, all inputs together.

<a id="cc_plugins-process-max_output"></a>

### const `MAX_OUTPUT`

```rust
pub const MAX_OUTPUT: u64
```

Most bytes of one output file read back.

<a id="cc_plugins-process-max_outputs"></a>

### const `MAX_OUTPUTS`

```rust
pub const MAX_OUTPUTS: u64
```

Most bytes of all output files read back.

<a id="cc_plugins-process-max_stream"></a>

### const `MAX_STREAM`

```rust
pub const MAX_STREAM: usize
```

Bytes of standard output, and of standard error, kept.

<a id="cc_plugins-process-default_timeout"></a>

### const `DEFAULT_TIMEOUT`

```rust
pub const DEFAULT_TIMEOUT: Duration
```

The timeout when the plugin gives none.

<a id="cc_plugins-process-max_timeout"></a>

### const `MAX_TIMEOUT`

```rust
pub const MAX_TIMEOUT: Duration
```

The longest timeout.

<a id="cc_plugins-process-env_allowed"></a>

### const `ENV_ALLOWED`

```rust
pub const ENV_ALLOWED: [&str; 7]
```

The environment variables passed on to the program (`LC_*` too).

<a id="cc_plugins-process-request"></a>

### struct `Request`

```rust
pub struct Request
```

A program to run, checked (`check_name`, sizes) by the caller.

**Traits:** `Debug`, `Clone`, `Default`

**Fields**

- `plugin: String`

  The plugin's id (names the run folder).

- `program: PathBuf`

  The program's absolute path.

- `args: Vec<String>`
- `files: Vec<(String, Vec<u8>)>`

  Files to write into the run folder first: name, content.

- `copies: Vec<(String, PathBuf)>`

  Files to copy into the run folder: name, source.

- `outputs: Vec<String>`

  Names of files to read back, with `*` wildcards.

- `timeout: Duration`

<a id="cc_plugins-process-finished"></a>

### struct `Finished`

```rust
pub struct Finished
```

How a run ended.

**Traits:** `Debug`, `Clone`, `Default`, `PartialEq`, `Eq`

**Fields**

- `code: Option<i32>`

  The exit code (`None` when the program was killed or ended by a signal).

- `stdout: Vec<u8>`
- `stderr: Vec<u8>`
- `truncated: bool`

  Standard output or error went past `MAX_STREAM`.

- `timed_out: bool`

  The timeout ended it.

- `files: Vec<(String, Vec<u8>)>`

  The output files found: name (`/`-separated), content.


<a id="cc_plugins-process-running"></a>

### struct `Running`

```rust
pub struct Running
```

A program running on a background thread. Dropping it stops the program.

**Traits:** `Debug`, `Drop`

*Some fields are private.*

**Methods**

- `pub fn start(request: Request) -> Running`

  Start `request` on a background thread (an error that keeps it from
  starting comes back from `Running::wait`).

- `pub fn wait(&self, wait: Duration) -> Option<Result<Finished, String>>`

  How it ended, waiting at most `wait`; `None` while it runs.

- `pub fn cancel(self)`

  Stop the program and wait (a few seconds at most) until its run
  folder is deleted.

- `pub fn last_line(&self) -> String`

  The last line the program wrote (standard output or error).


<a id="cc_plugins-process-run_now"></a>

### fn `run_now`

```rust
pub fn run_now(plugin: &str, program: &Path, args: &[String], timeout: Duration) -> Result<Finished, String>
```

Run `program` with `args` (no files), waiting at most `timeout`: for a
version check.

<a id="cc_plugins-process-check_name"></a>

### fn `check_name`

```rust
pub fn check_name(name: &str, wildcard: bool) -> Result<Vec<String>, String>
```

Check the name of a file in the run folder: relative, made of plain
names joined by `/` (no `.` or `..`, no `\`, `:`, `<`, `>`, `"`, `|`, `?`
or control characters, not ending in a dot or space, no Windows device
name), at most `MAX_DEPTH` deep; `*` only when `wildcard`. Returns its
parts.

<a id="mod-cc_plugins-python"></a>

## `cc_plugins::python`

<sub>`crates/cc_plugins/src/python.rs`</sub>

Python scripts and plugins over the engine, in `cc_script`'s Python
interpreter (`cc_script::python`): no files, OS or network; the code
reaches the project only through the engine's commands.

- `run_python_script` runs a script once (`ccad python file.py`): its
  arguments are `ccad.args`, and its result the value of its global
  `result`.
- A plugin whose `main` is a `.py` file is a Python plugin
  (`crate::plugin`): `main.py` registers commands with `ccad.command`
  (also a decorator) and event handlers with `ccad.on`, reads
  `ccad.settings` and keeps data with `ccad.data`; `import name` loads
  `name.py` from the plugin's folder. `ccad.file`, `ccad.process`,
  `ccad.http` and catalogs are Lua's only, for now.
Python runs on its own thread: a run's time limit always gives control
back, even when the code is stuck inside one library call.

**Re-exports**

- `pub use cc_script::python::{ALLOWED_MODULES, MAX_SOURCE}`

**Items:** [`failure_of`](#cc_plugins-python-failure_of) · [`engine_error_of`](#cc_plugins-python-engine_error_of) · [`engine_call`](#cc_plugins-python-engine_call) · [`interpreter`](#cc_plugins-python-interpreter) · [`run_python_script`](#cc_plugins-python-run_python_script)

<a id="cc_plugins-python-failure_of"></a>

### fn `failure_of`

```rust
pub(crate) fn failure_of(e: EngineError) -> Failure
```

An engine error for Python code (`ccad.CommandError`, which keeps the code).

<a id="cc_plugins-python-engine_error_of"></a>

### fn `engine_error_of`

```rust
pub(crate) fn engine_error_of(f: Failure) -> EngineError
```

A failed Python run as an engine error: an engine command's error that
went through uncaught keeps its code; anything else is a script error.

<a id="cc_plugins-python-engine_call"></a>

### fn `engine_call`

```rust
pub(crate) fn engine_call(session: Option<&mut Session>, op: &str, value: &Value) -> Option<Result<Value, Failure>>
```

The engine's functions for Python code: `run`, `commands`, `describe`;
`None` for other operations.

<a id="cc_plugins-python-interpreter"></a>

### fn `interpreter`

```rust
pub(crate) fn interpreter() -> Result<Python, EngineError>
```

Start an interpreter for scripts and plugins.

<a id="cc_plugins-python-run_python_script"></a>

### fn `run_python_script`

```rust
pub fn run_python_script(session: &mut Session, source: &str, name: &str, args: Value, options: ScriptOptions) -> ScriptOutput
```

Run the Python `source` (named `name` in errors) over `session` with
`args`. Each command it runs is its own undo step; the commands are not
restricted (scripts are the user's own).

<a id="mod-cc_plugins-script"></a>

## `cc_plugins::script`

<sub>`crates/cc_plugins/src/script.rs`</sub>

Lua scripts: a file of Lua code run once over a session (`ccad lua`).
The script gets its arguments as `ccad.args` (and as `...`), and what it
returns is its result.

**Items:** [`MAX_SCRIPT`](#cc_plugins-script-max_script) · [`ScriptOptions`](#cc_plugins-script-scriptoptions) · [`ScriptOutput`](#cc_plugins-script-scriptoutput) · [`run_script`](#cc_plugins-script-run_script)

<a id="cc_plugins-script-max_script"></a>

### const `MAX_SCRIPT`

```rust
pub const MAX_SCRIPT: usize
```

Largest script accepted, in bytes.

<a id="cc_plugins-script-scriptoptions"></a>

### struct `ScriptOptions`

```rust
pub struct ScriptOptions
```

How a script runs. Scripts are the user's own: the commands they run
are not restricted (unlike a plugin command's, see
`cc_engine::PluginScope`).

**Traits:** `Debug`, `Clone`, `Copy`, `PartialEq`, `Eq`, `Default`

**Fields**

- `limits: Limits`

<a id="cc_plugins-script-scriptoutput"></a>

### struct `ScriptOutput`

```rust
pub struct ScriptOutput
```

What a script did: its result (or error) and the lines it printed.

**Traits:** `Debug`, `Clone`, `PartialEq`

**Fields**

- `result: Result<Value, EngineError>`
- `output: Vec<String>`

<a id="cc_plugins-script-run_script"></a>

### fn `run_script`

```rust
pub fn run_script(session: &mut Session, source: &str, name: &str, args: Value, options: ScriptOptions) -> ScriptOutput
```

Run the Lua `source` (named `name` in errors) over `session` with `args`.
Each command it runs is its own undo step.

<a id="mod-cc_plugins-store"></a>

## `cc_plugins::store`

<sub>`crates/cc_plugins/src/store.rs`</sub>

Installing plugins: the community index (`index.json` of
[constructcraft-plugins](https://github.com/francisreboucas/constructcraft-plugins)),
the version to offer, and checked installs from a downloaded archive.
Nothing here reaches the network: callers download the index and the
archives (the app does it in a background thread) and pass the bytes.
Archives are hostile input: the checksum must match the index, the zip is
read in memory with bounded sizes, entries with unsafe paths or links are
refused, and the plugin must load (in the sandbox) before it replaces an
installed one.
The values of plugin settings are kept here too, one JSON object per
plugin in `<plugins folder>/.settings/<id>.json` (`read_settings`,
`write_settings`); the loader skips the hidden folder.

**Items:** [`INDEX_URL`](#cc_plugins-store-index_url) · [`INDEX_FORMAT`](#cc_plugins-store-index_format) · [`MAX_INDEX`](#cc_plugins-store-max_index) · [`MAX_ARCHIVE`](#cc_plugins-store-max_archive) · [`SETTINGS_DIR`](#cc_plugins-store-settings_dir) · [`MAX_SETTINGS_FILE`](#cc_plugins-store-max_settings_file) · [`Index`](#cc_plugins-store-index) · [`IndexPlugin`](#cc_plugins-store-indexplugin) · [`IndexVersion`](#cc_plugins-store-indexversion) · [`parse_version`](#cc_plugins-store-parse_version) · [`Installed`](#cc_plugins-store-installed) · [`installed`](#cc_plugins-store-installed) · [`install`](#cc_plugins-store-install) · [`install_archive`](#cc_plugins-store-install_archive) · [`uninstall`](#cc_plugins-store-uninstall) · [`settings_path`](#cc_plugins-store-settings_path) · [`read_settings`](#cc_plugins-store-read_settings) · [`write_settings`](#cc_plugins-store-write_settings)

<a id="cc_plugins-store-index_url"></a>

### const `INDEX_URL`

```rust
pub const INDEX_URL: &str
```

Where the app reads the index.

<a id="cc_plugins-store-index_format"></a>

### const `INDEX_FORMAT`

```rust
pub const INDEX_FORMAT: u32
```

The index format this build reads.

<a id="cc_plugins-store-max_index"></a>

### const `MAX_INDEX`

```rust
pub const MAX_INDEX: usize
```

Largest index, archive, unpacked plugin and number of files accepted.

<a id="cc_plugins-store-max_archive"></a>

### const `MAX_ARCHIVE`

```rust
pub const MAX_ARCHIVE: usize
```

<a id="cc_plugins-store-settings_dir"></a>

### const `SETTINGS_DIR`

```rust
pub const SETTINGS_DIR: &str
```

The folder of stored settings, inside a plugins folder.

<a id="cc_plugins-store-max_settings_file"></a>

### const `MAX_SETTINGS_FILE`

```rust
pub const MAX_SETTINGS_FILE: u64
```

Largest settings file, in bytes.

<a id="cc_plugins-store-index"></a>

### struct `Index`

```rust
pub struct Index
```

The plugin index.

**Traits:** `Debug`, `Clone`, `PartialEq`, `Deserialize`

**Fields**

- `format: u32`
- `plugins: Vec<IndexPlugin>`

**Methods**

- `pub fn parse(json: &[u8]) -> Result<Index, String>`

  Read an index; plugins with bad ids or no usable version are left out.


<a id="cc_plugins-store-indexplugin"></a>

### struct `IndexPlugin`

```rust
pub struct IndexPlugin
```

A plugin in the index.

**Traits:** `Debug`, `Clone`, `PartialEq`, `Deserialize`

**Fields**

- `id: String`
- `name: String`
- `description: String`
- `authors: Vec<String>`
- `license: String`
- `homepage: Option<String>`
- `repository: Option<String>`
- `tags: Vec<String>`
- `versions: Vec<IndexVersion>`

**Methods**

- `pub fn newest(&self) -> Option<&IndexVersion>`

  The newest version, whether this build can run it or not.

- `pub fn best(&self, app: (u64, u64, u64)) -> Option<&IndexVersion>`

  The newest version this build can run: plugin API at most
  `API_VERSION`, `min_app` at most `app`, an https archive.


<a id="cc_plugins-store-indexversion"></a>

### struct `IndexVersion`

```rust
pub struct IndexVersion
```

One downloadable version of a plugin.

**Traits:** `Debug`, `Clone`, `PartialEq`, `Deserialize`

**Fields**

- `version: String`
- `api: u32`
- `url: String`
- `sha256: String`
- `permissions: Vec<String>`
- `path: Option<String>`

  The folder of `plugin.toml` inside the archive.

- `min_app: Option<String>`

  The oldest ConstructCraft version it works with.

- `notes: Option<String>`

<a id="cc_plugins-store-parse_version"></a>

### fn `parse_version`

```rust
pub fn parse_version(text: &str) -> Option<(u64, u64, u64)>
```

A version `major.minor.patch`, ignoring any pre-release or build suffix.

<a id="cc_plugins-store-installed"></a>

### struct `Installed`

```rust
pub struct Installed
```

A plugin found in a plugins folder (loaded or not).

**Traits:** `Debug`, `Clone`, `PartialEq`

**Fields**

- `dir: PathBuf`
- `manifest: Result<Manifest, String>`

  Its manifest, or why it cannot be read.


<a id="cc_plugins-store-installed"></a>

### fn `installed`

```rust
pub fn installed(folder: &Path) -> Vec<Installed>
```

The plugins of `folder`: each subfolder with a manifest, in name order.

<a id="cc_plugins-store-install"></a>

### fn `install`

```rust
pub fn install(archive: &[u8], plugin: &IndexPlugin, version: &IndexVersion, folder: &Path) -> Result<PathBuf, String>
```

Install `version` of `plugin` from its downloaded `archive` into
`folder` (as `folder/<id>`, replacing an installed one). Returns the
plugin's folder.

<a id="cc_plugins-store-install_archive"></a>

### fn `install_archive`

```rust
pub fn install_archive(archive: &[u8], folder: &Path) -> Result<PathBuf, String>
```

Install a plugin archive that is not in the index (a local `.zip`):
the same checks, except the checksum and the index's own fields.

<a id="cc_plugins-store-uninstall"></a>

### fn `uninstall`

```rust
pub fn uninstall(folder: &Path, id: &str) -> Result<(), String>
```

Remove the installed plugin `id` from `folder` (only a folder whose
manifest has that id), with its stored settings and tool paths.

<a id="cc_plugins-store-settings_path"></a>

### fn `settings_path`

```rust
pub fn settings_path(folder: &Path, id: &str) -> PathBuf
```

Where the settings of the plugin `id` of the plugins folder `folder` are
kept: `<folder>/.settings/<id>.json`.

<a id="cc_plugins-store-read_settings"></a>

### fn `read_settings`

```rust
pub fn read_settings(folder: &Path, id: &str) -> Map<String, Value>
```

The stored settings of the plugin `id` (a JSON object), checked only for
being one: a missing, unreadable, too large or invalid file (or a bad
id) gives an empty map. Values are checked against the plugin's schema
when it loads.

<a id="cc_plugins-store-write_settings"></a>

### fn `write_settings`

```rust
pub fn write_settings(folder: &Path, id: &str, values: &Map<String, Value>) -> Result<(), String>
```

Store the settings of the plugin `id` (creating `.settings`), replacing
the file at once (a temporary file renamed over it).

<a id="mod-cc_plugins-testing"></a>

## `cc_plugins::testing`

<sub>`crates/cc_plugins/src/testing.rs`</sub>

Plugin tests (`ccad plugins test <folder>`): the Lua files
`tests/*_test.lua` of a plugin's folder, each run like a user's script
(full access, unrestricted) over a fresh session from the default metric
template with the plugin loaded, granted what its manifest asks for.
The scripts get `ccad.test` (`install_helpers`): `eq(a, b, msg)` (deep
equality of tables), `near(a, b, tol, msg)`, `fails(fn, pattern)` and
`ok(v, msg)`, which raise an error naming what differed. A file that
defines global functions named `test_*` is a set of tests: each runs in
a fresh session of its own, after the file's top level (its setup) ran
there; a file without them is one test, its top level.

**Items:** [`TESTS_DIR`](#cc_plugins-testing-tests_dir) · [`TEST_SUFFIX`](#cc_plugins-testing-test_suffix) · [`install_helpers`](#cc_plugins-testing-install_helpers) · [`TestOptions`](#cc_plugins-testing-testoptions) · [`TestResult`](#cc_plugins-testing-testresult) · [`test_files`](#cc_plugins-testing-test_files) · [`run_tests`](#cc_plugins-testing-run_tests) · [`session_with_plugin`](#cc_plugins-testing-session_with_plugin)

<a id="cc_plugins-testing-tests_dir"></a>

### const `TESTS_DIR`

```rust
pub const TESTS_DIR: &str
```

The folder of a plugin's tests, and the end of their file names.

<a id="cc_plugins-testing-test_suffix"></a>

### const `TEST_SUFFIX`

```rust
pub const TEST_SUFFIX: &str
```

<a id="cc_plugins-testing-install_helpers"></a>

### fn `install_helpers`

```rust
pub fn install_helpers(lua: &Lua, ccad: &Table) -> mlua::Result<()>
```

Add `ccad.test` to the `ccad` table `ccad` of `lua`.

<a id="cc_plugins-testing-testoptions"></a>

### struct `TestOptions`

```rust
pub struct TestOptions
```

How the tests run.

**Traits:** `Debug`, `Clone`, `Default`

**Fields**

- `filter: Option<String>`

  Run only the tests whose name holds this text.

- `tools: Vec<(String, String, PathBuf)>`

  The programs of the plugin's tools: plugin id, tool id, path.

- `limits: Limits`

<a id="cc_plugins-testing-testresult"></a>

### struct `TestResult`

```rust
pub struct TestResult
```

One test: its name (`<file>` or `<file>::<function>`), how it ended and
what it (and the plugin) printed.

**Traits:** `Debug`, `Clone`, `PartialEq`

**Fields**

- `name: String`
- `result: Result<(), String>`
- `output: Vec<String>`

<a id="cc_plugins-testing-test_files"></a>

### fn `test_files`

```rust
pub fn test_files(dir: &Path) -> Result<Vec<PathBuf>, String>
```

The test files of the plugin in `dir`: `tests/*_test.lua`, by name.

<a id="cc_plugins-testing-run_tests"></a>

### fn `run_tests`

```rust
pub fn run_tests(dir: &Path, options: &TestOptions) -> Result<Vec<TestResult>, String>
```

Run the tests of the plugin in `dir`. `Err` when they cannot start (no
plugin, no tests, a tool that does not fit); a plugin that does not load
fails each test.

<a id="cc_plugins-testing-session_with_plugin"></a>

### fn `session_with_plugin`

```rust
pub fn session_with_plugin(dir: &Path, options: &TestOptions) -> Result<Session, String>
```

A fresh session from the default metric template with the plugin in
`dir` loaded, granted what its manifest asks for, with the tools of
`options`.

<a id="mod-cc_plugins-tools"></a>

## `cc_plugins::tools`

<sub>`crates/cc_plugins/src/tools.rs`</sub>

External programs a plugin may run (`[[tools]]` in its manifest, the
`tools` permission, `ccad.process.run`).
```toml
permissions = ["tools"]
[[tools]]                                        # at most 8
id = "energyplus"                                # like a plugin id
name = "EnergyPlus"                              # may be "%key%"
executables = ["energyplus.exe", "energyplus"]   # the program's accepted file names
homepage = "https://energyplus.net"              # optional
version_args = ["--version"]                     # optional: what "Test" runs
```rust
Which program runs is the user's choice, never the plugin's: the path of
each tool is kept per plugin in `<plugins folder>/.tools/<id>.json`
(`{ "<tool id>": "<absolute path>" }`, [`read_tool_paths`],
[`write_tool_paths`]), or given for one run (`ccad --tool`). A path is
valid only when it is an existing file whose name is one of the tool's
`executables` ([`check_path`]; without regard to case on Windows).

**Items:** [`MAX_TOOLS`](#cc_plugins-tools-max_tools) · [`TOOLS_DIR`](#cc_plugins-tools-tools_dir) · [`MAX_TOOLS_FILE`](#cc_plugins-tools-max_tools_file) · [`TEST_TIMEOUT`](#cc_plugins-tools-test_timeout) · [`ToolSpec`](#cc_plugins-tools-toolspec) · [`Tool`](#cc_plugins-tools-tool) · [`check_path`](#cc_plugins-tools-check_path) · [`find_on_path`](#cc_plugins-tools-find_on_path) · [`test`](#cc_plugins-tools-test) · [`tools_path`](#cc_plugins-tools-tools_path) · [`read_tool_paths`](#cc_plugins-tools-read_tool_paths) · [`write_tool_paths`](#cc_plugins-tools-write_tool_paths)

<a id="cc_plugins-tools-max_tools"></a>

### const `MAX_TOOLS`

```rust
pub const MAX_TOOLS: usize
```

Most `[[tools]]` of a manifest.

<a id="cc_plugins-tools-tools_dir"></a>

### const `TOOLS_DIR`

```rust
pub const TOOLS_DIR: &str
```

The folder of stored tool paths, inside a plugins folder.

<a id="cc_plugins-tools-max_tools_file"></a>

### const `MAX_TOOLS_FILE`

```rust
pub const MAX_TOOLS_FILE: u64
```

Largest file of stored tool paths, in bytes.

<a id="cc_plugins-tools-test_timeout"></a>

### const `TEST_TIMEOUT`

```rust
pub const TEST_TIMEOUT: Duration
```

How long "Test" waits for the program.

<a id="cc_plugins-tools-toolspec"></a>

### struct `ToolSpec`

```rust
pub struct ToolSpec
```

A `[[tools]]` entry of the manifest, as written.

**Traits:** `Debug`, `Clone`, `PartialEq`, `Eq`, `Deserialize`, `Serialize`

**Fields**

- `id: String`

  Its id (the rule of plugin ids), which `ccad.process.run` names.

- `name: String`

  Its name for people; may be `%key%`.

- `executables: Vec<String>`

  The program's accepted file names.

- `homepage: String`

  Where to get it (an `https://` link).

- `version_args: Vec<String>`

  The arguments that make it tell its version.


**Methods**

- `pub(crate) fn check(&self) -> Result<(), String>`

  Check the entry.


<a id="cc_plugins-tools-tool"></a>

### struct `Tool`

```rust
pub struct Tool
```

A plugin's external program, ready to show: name in the current
language, and the path the user chose for it.

**Traits:** `Debug`, `Clone`, `PartialEq`, `Eq`, `Serialize`

**Fields**

- `id: String`
- `name: String`
- `executables: Vec<String>`
- `homepage: String`
- `version_args: Vec<String>`
- `path: Option<PathBuf>`

  The path chosen for it, if any.


**Methods**

- `pub fn of(spec: &ToolSpec, resolve: impl Fn(&str) -> String, path: Option<PathBuf>) -> Tool`

  The tool of `spec`, its name resolved with `resolve`, with `path`.

- `pub fn problem(&self) -> Option<String>`

  Why its path cannot run (none chosen, not a file, a name not in
  `executables`); `None` when it can.


<a id="cc_plugins-tools-check_path"></a>

### fn `check_path`

```rust
pub fn check_path(executables: &[String], path: &Path) -> Result<(), String>
```

Check a program's path: absolute, an existing file, named one of
`executables`.

<a id="cc_plugins-tools-find_on_path"></a>

### fn `find_on_path`

```rust
pub fn find_on_path(executables: &[String]) -> Option<PathBuf>
```

The first program on `PATH` named one of `executables` (a suggestion
for the user; never used without them choosing it).

<a id="cc_plugins-tools-test"></a>

### fn `test`

```rust
pub fn test(plugin: &str, tool: &Tool, path: &Path) -> Result<String, String>
```

Run `tool`'s `version_args` with the program at `path` (at most
`TEST_TIMEOUT`); the first lines it wrote, or why it failed.

<a id="cc_plugins-tools-tools_path"></a>

### fn `tools_path`

```rust
pub fn tools_path(folder: &Path, id: &str) -> PathBuf
```

Where the tool paths of the plugin `id` of the plugins folder `folder`
are kept: `<folder>/.tools/<id>.json`.

<a id="cc_plugins-tools-read_tool_paths"></a>

### fn `read_tool_paths`

```rust
pub fn read_tool_paths(folder: &Path, id: &str) -> BTreeMap<String, PathBuf>
```

The stored tool paths of the plugin `id`: a missing, unreadable, too
large or invalid file (or a bad id) gives none; entries whose key is not
a tool id or whose value is not an absolute path are left out. The paths
are checked against the tools when used.

<a id="cc_plugins-tools-write_tool_paths"></a>

### fn `write_tool_paths`

```rust
pub fn write_tool_paths(folder: &Path, id: &str, paths: &BTreeMap<String, PathBuf>) -> Result<(), String>
```

Store the tool paths of the plugin `id` (creating `.tools`), replacing the
file at once (a temporary file renamed over it); no paths removes it.

{% endraw %}
