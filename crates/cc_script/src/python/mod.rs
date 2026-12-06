//! Python scripts and plugins: an embedded interpreter (RustPython, pure
//! Rust) with no access to the computer.
//!
//! The interpreter is built without RustPython's host environment: it has
//! no `open`, no `os`/`nt`/`posix`, no sockets, processes or `ctypes`. Code
//! may import [`ALLOWED_MODULES`] (computation only), `ccad` (the API, see
//! `prelude.py`) and, in plugins, the plugin's own modules, whose source the
//! host reads for it. Everything else it does goes through the host's
//! functions ([`Host`]): the engine's commands, a plugin's registrations.
//!
//! Each [`Python`] runs its interpreter on a thread of its own, so the
//! caller keeps control: [`Python::run`] answers the code's calls to the
//! host on the calling thread, and when the run's time is up it interrupts
//! the code (a `KeyboardInterrupt` raised at the next bytecode), refuses its
//! further calls, and gives up on it after [`GRACE`] if it does not stop
//! (a loop inside one library call cannot be interrupted): the interpreter
//! is then left running on its own thread and every later run fails at
//! once. Threads are reused for later interpreters (each thread keeps the
//! interpreter's type context, which RustPython never frees).
//!
//! Python counts time, not instructions: [`crate::Limits::time`] is the
//! limit of a run. Memory is not limited beyond what RustPython refuses
//! (sequences and strings larger than the address space raise
//! `MemoryError`; a smaller request the system overcommits, as macOS does,
//! runs until the time limit).

mod worker;

use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub use crate::sandbox::{BUDGET_SPENT, TIME_SPENT};

/// The modules of RustPython's standard library Python code may import.
pub const ALLOWED_MODULES: &[&str] = &["math", "cmath", "itertools"];

/// How long a run that ran out of time gets to stop after it is
/// interrupted, before the interpreter is given up.
pub const GRACE: Duration = Duration::from_secs(2);

/// Largest source accepted, in bytes.
pub const MAX_SOURCE: usize = 4 * 1024 * 1024;

/// Stack of an interpreter's thread: RustPython's frames are deep, and
/// `RecursionError` must come before the stack runs out.
const STACK: usize = 256 * 1024 * 1024;

/// Idle threads kept for later interpreters.
const MAX_IDLE: usize = 8;

/// How often an interrupted run is interrupted again (another
/// interpreter's check can take the wake-up meant for it).
const INTERRUPT_STEP: Duration = Duration::from_millis(20);

/// A failed run or host call: the engine's error code when an engine
/// command's failure went through uncaught, and the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub code: Option<String>,
    pub message: String,
}

impl Failure {
    pub fn new(message: impl Into<String>) -> Failure {
        Failure { code: None, message: message.into() }
    }

    pub fn with_code(code: impl Into<String>, message: impl Into<String>) -> Failure {
        Failure { code: Some(code.into()), message: message.into() }
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

/// What one run did: its result (or failure) and the lines it printed.
#[derive(Debug, Clone, PartialEq)]
pub struct Finished {
    pub result: Result<Value, Failure>,
    pub output: Vec<String>,
}

impl Finished {
    fn failed(failure: Failure) -> Finished {
        Finished { result: Err(failure), output: Vec::new() }
    }
}

/// What to run.
#[derive(Debug, Clone, PartialEq)]
pub enum Job {
    /// Run `source` as the module `__main__` (named `filename` in errors),
    /// with `ccad.args` set to `args`. The result is the value of its global
    /// `result` (`null` when it sets none).
    Exec { source: String, filename: String, args: Value },
    /// Call the function registered as `handle` (`_ccad.register`, by
    /// `ccad.command` and `ccad.on`) with `arg`; the result is what it returns.
    Call { handle: u64, arg: Value },
}

/// The host's functions, called by the code as `(operation, value)`:
///
/// - `run` `{name, args}`, `commands`, `describe` name: the engine.
/// - `plugin`: the plugin's `{id, name, version}`, or `null` in scripts.
/// - `settings`: the plugin's setting values.
/// - `command` `{name, title, description, kind, params, handle}` and `on`
///   `{event, handle}`: registrations while a plugin loads.
/// - `module` name: `{source, filename}` of a module to import, or `null`
///   when there is none.
///
/// An unknown operation should fail.
pub type Host<'a> = dyn FnMut(&str, Value) -> Result<Value, Failure> + 'a;

/// Host to interpreter.
enum ToWorker {
    Job(u64, Job),
    Reply(Result<Value, Failure>),
}

/// Interpreter to host.
enum FromWorker {
    Ready(Result<(), Failure>),
    Call(String, Value),
    Done(u64, Finished),
}

/// A function the interpreter's thread runs.
type Task = Box<dyn FnOnce() + Send>;

/// Threads waiting for an interpreter to run.
static IDLE: Mutex<Vec<Sender<Task>>> = Mutex::new(Vec::new());

/// Run `task` on an idle interpreter thread, or a new one.
fn spawn(task: Task) -> Result<(), Failure> {
    let mut task = task;
    loop {
        let idle = IDLE.lock().unwrap_or_else(|e| e.into_inner()).pop();
        let Some(sender) = idle else { break };
        match sender.send(task) {
            Ok(()) => return Ok(()),
            // The thread is gone: try another.
            Err(e) => task = e.0,
        }
    }
    let (sender, receiver) = channel::<Task>();
    std::thread::Builder::new()
        .name("ccad-python".into())
        .stack_size(STACK)
        .spawn(move || {
            let mut next = Some(task);
            while let Some(task) = next.take() {
                // A panic inside RustPython ends this interpreter, and the
                // thread (its interpreter state may be left inconsistent).
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(task)).is_err() {
                    return;
                }
                let mut idle = IDLE.lock().unwrap_or_else(|e| e.into_inner());
                if idle.len() >= MAX_IDLE {
                    return;
                }
                idle.push(sender.clone());
                drop(idle);
                next = receiver.recv().ok();
            }
        })
        .map_err(|e| Failure::new(format!("could not start the Python interpreter: {e}")))?;
    Ok(())
}

/// An interpreter on its own thread.
pub struct Python {
    to: Sender<ToWorker>,
    from: Receiver<FromWorker>,
    interrupt: rustpython_vm::signal::UserSignalSender,
    /// The run under way (the interrupts carry the run they are meant for).
    current: Arc<AtomicU64>,
    runs: u64,
    /// Why it cannot run any more.
    broken: Option<String>,
}

impl std::fmt::Debug for Python {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Python").field("runs", &self.runs).field("broken", &self.broken).finish_non_exhaustive()
    }
}

impl Python {
    /// Start an interpreter; `ccad.api` is `api`.
    pub fn new(api: u32) -> Result<Python, Failure> {
        let (to, to_worker) = channel();
        let (from_worker, from) = channel();
        let (interrupt, signals) = rustpython_vm::signal::user_signal_channel();
        let current = Arc::new(AtomicU64::new(0));
        spawn(Box::new(move || worker::serve(to_worker, from_worker, signals, api)))?;
        match from.recv() {
            Ok(FromWorker::Ready(Ok(()))) => {}
            Ok(FromWorker::Ready(Err(e))) => return Err(e),
            _ => return Err(Failure::new("the Python interpreter could not start")),
        }
        Ok(Python { to, from, interrupt, current, runs: 0, broken: None })
    }

    /// Whether it can still run (see the module's notes).
    pub fn is_broken(&self) -> bool {
        self.broken.is_some()
    }

    /// Run `job` within `time`, answering its calls with `host`.
    pub fn run(&mut self, job: Job, time: Duration, host: &mut Host<'_>) -> Finished {
        if let Some(why) = &self.broken {
            return Finished::failed(Failure::new(why.clone()));
        }
        if let Job::Exec { source, .. } = &job
            && source.len() > MAX_SOURCE
        {
            return Finished::failed(Failure::new(format!("the script is larger than {MAX_SOURCE} bytes")));
        }
        self.runs += 1;
        let run = self.runs;
        self.current.store(run, Ordering::SeqCst);
        if self.to.send(ToWorker::Job(run, job)).is_err() {
            return self.gone();
        }
        let start = Instant::now();
        let far = start.checked_add(Duration::from_secs(86_400 * 365)).unwrap_or(start);
        let deadline = start.checked_add(time).unwrap_or(far);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            match self.from.recv_timeout(left) {
                Ok(FromWorker::Call(op, value)) => {
                    let reply = host(&op, value);
                    if self.to.send(ToWorker::Reply(reply)).is_err() {
                        return self.gone();
                    }
                }
                Ok(FromWorker::Done(id, finished)) if id == run => return finished,
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return self.gone(),
            }
        }
        self.stop(run)
    }

    /// Interrupt the run `run`, out of time, and wait [`GRACE`] for it.
    fn stop(&mut self, run: u64) -> Finished {
        let until = Instant::now() + GRACE;
        loop {
            let current = self.current.clone();
            let _ = self.interrupt.send(Box::new(move |vm| {
                if current.load(Ordering::SeqCst) == run {
                    let kind = vm.ctx.exceptions.keyboard_interrupt.to_owned();
                    Err(vm.new_exception_msg(kind, TIME_SPENT.into()))
                } else {
                    Ok(())
                }
            }));
            match self.from.recv_timeout(INTERRUPT_STEP) {
                // Out of time: no more commands.
                Ok(FromWorker::Call(..)) => {
                    if self.to.send(ToWorker::Reply(Err(Failure::new(TIME_SPENT)))).is_err() {
                        return self.gone();
                    }
                }
                Ok(FromWorker::Done(id, finished)) if id == run => {
                    self.current.store(0, Ordering::SeqCst);
                    return Finished { result: Err(Failure::new(TIME_SPENT)), output: finished.output };
                }
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return self.gone(),
            }
            if Instant::now() > until {
                let why = "the Python code ran too long and did not stop when interrupted: it was given up \
                           (load the plugins again)";
                self.broken = Some(why.into());
                return Finished::failed(Failure::new(TIME_SPENT));
            }
        }
    }

    /// The interpreter's thread is gone (RustPython failed).
    fn gone(&mut self) -> Finished {
        let why = "the Python interpreter stopped (an internal error)";
        self.broken = Some(why.into());
        Finished::failed(Failure::new(why))
    }
}

#[cfg(test)]
mod tests;
