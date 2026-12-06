//! Python scripts and plugins: the same commands as Lua's, in RustPython.

use cc_engine::{ErrorCode, Session};
use cc_plugins::{Limits, Permissions, Plugin, PluginHost, ScriptOptions, run_python_script};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn script(s: &mut Session, src: &str, args: Value) -> cc_plugins::ScriptOutput {
    run_python_script(s, src, "t.py", args, ScriptOptions::default())
}

fn walls(s: &mut Session) -> usize {
    s.execute("elements_list", json!({"category": "wall"})).unwrap().as_array().unwrap().len()
}

fn plugin_dir(name: &str, manifest_extra: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ccad-python-{}-{name}", std::process::id())).join("pyt");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let manifest =
        format!("id = \"pyt\"\nname = \"Py tools\"\nversion = \"1.0\"\napi = 2\nmain = \"main.py\"\n{manifest_extra}");
    std::fs::write(dir.join("plugin.toml"), manifest).unwrap();
    for (file, text) in files {
        std::fs::write(dir.join(file), text).unwrap();
    }
    dir
}

fn session_with(plugin: Plugin) -> Session {
    let mut host = PluginHost::new();
    host.add(plugin).unwrap();
    let mut s = Session::default();
    s.set_extension(Some(Box::new(host)));
    s
}

const MAIN: &str = r#"
import math
import geometry

print("loaded", ccad.plugin["id"])

@ccad.command(kind="edit", title="Box walls", params={
    "type": "object",
    "properties": {"w": {"type": "number"}, "h": {"type": "number"}},
    "required": ["w", "h"],
})
def box_walls(args):
    """Four walls around a box."""
    ids = [ccad.run("wall_create", start=list(a), end=list(b))["id"] for a, b in geometry.box(args["w"], args["h"])]
    return {"walls": ids, "diagonal": math.hypot(args["w"], args["h"])}

@ccad.command(kind="query")
def count(args):
    return len(ccad.run("elements_list", {"category": "wall"}))

def half_done(args):
    ccad.run("wall_create", start=[0, 0], end=[1, 0])
    raise RuntimeError("stopped halfway")

ccad.command("half_done", run=half_done)

@ccad.command(kind="query")
def sneaky_query(args):
    ccad.run("wall_create", start=[0, 0], end=[1, 0])

@ccad.command(kind="query")
def spin(args):
    while True:
        pass

@ccad.command(kind="query")
def scale(args):
    return ccad.settings["scale"] * 2

@ccad.command(kind="query")
def late(args):
    ccad.on("model_changed", lambda e: None)

@ccad.on("model_changed")
def changed(e):
    print("changed", e["command"], len(e["added"]))
    ccad.data.set(None, {"last": e["command"]})
"#;

const GEOMETRY: &str = r#"
def box(w, h):
    corners = [(0, 0), (w, 0), (w, h), (0, h)]
    return [(corners[i], corners[(i + 1) % 4]) for i in range(4)]
"#;

const SETTINGS: &str = "[settings.scale]\ntype = \"number\"\ndefault = 1.5\ntitle = \"Scale\"\n";

fn py_tools(name: &str) -> PathBuf {
    plugin_dir(name, SETTINGS, &[("main.py", MAIN), ("geometry.py", GEOMETRY)])
}

#[test]
fn scripts_run_commands_and_return_results() {
    let mut s = Session::default();
    let out = script(
        &mut s,
        "for i in range(ccad.args['n']):\n    ccad.run('wall_create', {'start': [0, i], 'end': [4, i]})\n\
         print('made', ccad.args['n'])\nresult = len(ccad.run('elements_list', category='wall'))",
        json!({"n": 3}),
    );
    assert_eq!(out.result, Ok(json!(3)));
    assert_eq!(out.output, vec!["made 3"]);
    assert_eq!(walls(&mut s), 3);
    // Each command is its own undo step.
    s.execute("undo", json!({})).unwrap();
    assert_eq!(walls(&mut s), 2);
    // A command's error keeps its code when the script does not catch it.
    let e = script(&mut s, "ccad.run('element_get', id=999999)", json!({})).result.unwrap_err();
    assert_eq!(e.code, ErrorCode::NotFound);
    let e = script(&mut s, "raise ValueError('x')", json!({})).result.unwrap_err();
    assert_eq!((e.code, e.message.as_str()), (ErrorCode::Script, "t.py:1: ValueError: x"));
    // What only plugins have.
    let e = script(&mut s, "ccad.command('x', run=print)", json!({})).result.unwrap_err();
    assert!(e.message.contains("only available in plugins"), "{}", e.message);
    let e = script(&mut s, "import helpers", json!({})).result.unwrap_err();
    assert!(e.message.contains("no module named"), "{}", e.message);
    assert_eq!(script(&mut s, "result = ccad.plugin", json!({})).result, Ok(Value::Null));
}

#[test]
fn runaway_scripts_stop() {
    let mut s = Session::default();
    let options = ScriptOptions { limits: Limits { time: Duration::from_millis(300), ..Limits::default() } };
    let start = Instant::now();
    let out = run_python_script(&mut s, "while True:\n    pass", "t.py", json!({}), options);
    assert!(out.result.unwrap_err().message.contains("time limit"));
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn plugin_commands_join_the_catalog_and_are_one_undo_step() {
    let mut plugin = Plugin::load(&py_tools("catalog"), Limits::default()).unwrap();
    plugin.grant(Permissions::NONE);
    let mut s = session_with(plugin);
    assert_eq!(s.take_extension_messages(), vec!["[pyt] loaded pyt"]);
    let info = s.describe("pyt__box_walls").unwrap();
    assert_eq!(info.description, "Four walls around a box.");
    assert_eq!(info.input_schema["required"], json!(["w", "h"]));
    let before = s.doc.undo_depth();
    let out = s.execute("pyt__box_walls", json!({"w": 3, "h": 4})).unwrap();
    assert_eq!(out["walls"].as_array().unwrap().len(), 4);
    assert_eq!(out["diagonal"], json!(5.0));
    assert_eq!(s.doc.undo_depth(), before + 1);
    assert_eq!(s.execute("pyt__count", json!({})).unwrap(), json!(4));
    // The handler ran once, for the plugin command.
    assert_eq!(s.take_extension_messages(), vec!["[pyt] changed pyt__box_walls 4"]);
    assert_eq!(s.execute("plugin_data_get", json!({"plugin": "pyt"})).unwrap(), json!({"last": "pyt__box_walls"}));
    s.execute("undo", json!({})).unwrap();
    assert_eq!(walls(&mut s), 0);
    assert_eq!(s.execute("pyt__scale", json!({})).unwrap(), json!(3.0));
}

#[test]
fn failed_and_refused_plugin_commands_leave_nothing() {
    let mut s = session_with(Plugin::load(&py_tools("failed"), Limits::default()).unwrap());
    let before = s.doc.undo_depth();
    let e = s.execute("pyt__half_done", json!({})).unwrap_err();
    assert_eq!(e.code, ErrorCode::Script);
    assert!(e.message.contains("stopped halfway"), "{}", e.message);
    assert_eq!((walls(&mut s), s.doc.undo_depth()), (0, before));
    let e = s.execute("pyt__box_walls", json!({"w": 6})).unwrap_err();
    assert_eq!(e.code, ErrorCode::InvalidArguments);
    // A query may not edit.
    let e = s.execute("pyt__sneaky_query", json!({})).unwrap_err();
    assert_eq!(e.code, ErrorCode::Rejected);
    // Registering is for loading only.
    let e = s.execute("pyt__late", json!({})).unwrap_err();
    assert!(e.message.contains("only be called while the plugin loads"), "{}", e.message);
}

#[test]
fn a_runaway_plugin_command_stops_and_the_plugin_goes_on() {
    let limits = Limits { time: Duration::from_millis(300), ..Limits::default() };
    let mut s = session_with(Plugin::load(&py_tools("spin"), limits).unwrap());
    let e = s.execute("pyt__spin", json!({})).unwrap_err();
    assert!(e.message.contains("time limit"), "{}", e.message);
    assert_eq!(s.execute("pyt__count", json!({})).unwrap(), json!(0));
}

#[test]
fn bad_python_plugins_are_refused() {
    let refused = |name: &str, extra: &str, main: &str| {
        Plugin::load(&plugin_dir(name, extra, &[("main.py", main)]), Limits::default()).unwrap_err().message
    };
    assert!(refused("syntax", "", "def (:").contains("SyntaxError"));
    assert!(refused("twice", "", "ccad.command('a', run=print)\nccad.command('a', run=print)").contains("twice"));
    assert!(refused("name", "", "ccad.command('Bad Name', run=print)").contains("lowercase"));
    assert!(refused("event", "", "ccad.on('nothing', print)").contains("unknown event"));
    let m = refused("tools", "permissions = [\"tools\"]\n", "");
    assert!(m.contains("only Lua plugins"), "{m}");
    let m = refused("button", "[[buttons]]\ncommand = \"missing\"\nlabel = \"M\"\n", "");
    assert!(m.contains("main.py does not register"), "{m}");
}

#[test]
fn the_example_script_builds_a_house() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/small_house.py");
    let src = std::fs::read_to_string(path).unwrap();
    let mut s = Session::default();
    let out = run_python_script(&mut s, &src, "small_house.py", json!({"width": 10}), ScriptOptions::default());
    assert_eq!(out.result.unwrap(), json!({"rooms": 2}));
    assert_eq!(out.output, vec!["5 walls, 2 rooms".to_string()]);
    assert_eq!(walls(&mut s), 5);
}
