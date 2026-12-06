"""ConstructCraft's API for Python scripts and plugins (the `ccad` module).

- `ccad.run(name, args=None, /, **kwargs)`: run an engine command (its
  arguments a dict, keywords, or both) and return its result; a failed
  command raises `ccad.CommandError` (`code`, `message`).
- `ccad.try_run(name, args=None, /, **kwargs)`: the same, returning
  `(result, None)` or `(None, {"code": ..., "message": ...})`.
- `ccad.commands()`, `ccad.describe(name)`: the catalog.
- `ccad.json.encode(value)`, `ccad.json.decode(text)`, `ccad.version`,
  `ccad.api`, `ccad.args` (a script's arguments).
- In plugins: `ccad.plugin`, `ccad.command`, `ccad.on`, `ccad.settings`
  and `ccad.data`.

JSON `null` is `None`, objects are dicts, arrays are lists (tuples too).
"""

# `_ccad` (the host's functions) is given to this module only: scripts
# cannot import it.
_host = _ccad.host
_register = _ccad.register
version = _ccad.version
api = _ccad.api
args = {}


class CommandError(Exception):
    """An engine command failed: `code` (as in the command reference) and `message`."""

    def __init__(self, code, message):
        super().__init__(message)
        self.code = code
        self.message = message


_ccad.set_error(CommandError)


def _arguments(name, args, kwargs):
    if args is None:
        args = {}
    elif not isinstance(args, dict):
        raise TypeError(f"{name}: the arguments must be a dict, not {type(args).__name__}")
    if kwargs:
        args = dict(args)
        args.update(kwargs)
    return args


def run(name, args=None, /, **kwargs):
    """Run the engine command `name`; return its result or raise CommandError."""
    return _host("run", {"name": name, "args": _arguments(name, args, kwargs)})


def try_run(name, args=None, /, **kwargs):
    """Run the engine command `name`; return (result, None) or (None, error)."""
    try:
        return run(name, args, **kwargs), None
    except CommandError as e:
        return None, {"code": e.code, "message": e.message}


def commands():
    """The commands: name, kind, group and description of each."""
    return _host("commands", None)


def describe(name):
    """The command `name` with its parameters' `schema`, or None."""
    return _host("describe", name)


class json:
    """JSON text from values and back."""

    encode = staticmethod(_ccad.json_encode)
    decode = staticmethod(_ccad.json_decode)


class _Settings:
    """The plugin's settings, read-only: `ccad.settings["key"]`."""

    __slots__ = ()

    def _values(self):
        return _host("settings", None)

    def __getitem__(self, key):
        return self._values()[key]

    def get(self, key, default=None):
        return self._values().get(key, default)

    def keys(self):
        return self._values().keys()

    def items(self):
        return self._values().items()

    def values(self):
        return self._values().values()

    def __iter__(self):
        return iter(self._values())

    def __len__(self):
        return len(self._values())

    def __contains__(self, key):
        return key in self._values()

    def __setitem__(self, key, value):
        raise TypeError("ccad.settings is read-only")

    def __repr__(self):
        return f"ccad.settings({self._values()!r})"


settings = _Settings()


def _plugin_id():
    info = _host("plugin", None)
    if info is None:
        raise RuntimeError("ccad.data is only available in plugins")
    return info["id"]


class data:
    """The plugin's own data in the project (`element` None: the project's)."""

    @staticmethod
    def get(element=None):
        return run("plugin_data_get", {"plugin": _plugin_id(), "element": element})

    @staticmethod
    def set(element, value):
        return run("plugin_data_set", {"plugin": _plugin_id(), "element": element, "data": value})

    @staticmethod
    def list():
        return run("plugin_data_list", {"plugin": _plugin_id()})


def __getattr__(name):
    if name == "plugin":
        return _host("plugin", None)
    raise AttributeError(f"module 'ccad' has no attribute '{name}'")


def _spec(**fields):
    return {k: v for k, v in fields.items() if v is not None}


def command(name=None, *, run=None, title=None, description=None, kind=None, params=None):
    """Register a plugin command (while the plugin loads).

    As a call, `ccad.command("name", run=fn, ...)`, or as a decorator,
    `@ccad.command` or `@ccad.command("name", kind="query", params={...})`
    (the name defaults to the function's, the description to its docstring).
    """

    def register(fn, name=name):
        if not callable(fn):
            raise TypeError("ccad.command: run must be a function")
        if name is None:
            name = getattr(fn, "__name__", None)
        text = description
        if text is None and getattr(fn, "__doc__", None):
            text = fn.__doc__.strip()
        _host("command", _spec(name=name, title=title, description=text, kind=kind, params=params,
                               handle=_register(fn)))
        return fn

    if run is not None:
        return register(run)
    if callable(name):
        fn, name = name, None
        return register(fn, None)
    return register


def on(event, handler=None):
    """Run `handler(payload)` on a session event (while the plugin loads);
    also a decorator: `@ccad.on("model_changed")`."""

    def register(fn):
        if not callable(fn):
            raise TypeError("ccad.on: the handler must be a function")
        _host("on", {"event": event, "handle": _register(fn)})
        return fn

    if handler is not None:
        return register(handler)
    return register
