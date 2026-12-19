/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.376114
+ Revised: 	2026/12/16 04:26:14.568159
*/

//! Fakes of the page in a window and of the browser engine, and the buffer a child's messages go to.

use super::process::locked;
use crate::child::site::Site;
use crate::child::view::{Engine, EngineError, Flags, View, WindowSpec, Work};
use bounty_board_entries::Area;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::{self, Write};
use std::sync::{Arc, Mutex};

/// Runs before each token read.
pub(crate) type OnRead = Box<dyn Fn(&FakeView) + Send + Sync>;

/// A page in a window (the Python `FakeWebView`): `tokens` are what each token read finds, `forget` answers clearing
/// the session (the last one again once used up), `clean` what each look for the clean page finds (then it is
/// there), `sign_in` answers signing in, `on_read` runs before each token read. A token read given as
/// `{"threw": text}` is one the page throws on.
pub(crate) struct FakeView {
    pub site: Site,
    pub tokens: Mutex<VecDeque<Value>>,
    pub forget: Mutex<VecDeque<Value>>,
    pub clean: Mutex<VecDeque<Value>>,
    pub sign_in: Value,
    pub recorded: Mutex<VecDeque<Value>>,
    pub on_read: Mutex<Option<OnRead>>,
    pub calls: Mutex<Vec<String>>,
    /// Every script run, in order.
    pub scripts: Mutex<Vec<String>>,
}

impl FakeView {
    pub(crate) fn new(tokens: Vec<Value>) -> Self {
        Self {
            site: Site::default(),
            tokens: Mutex::new(tokens.into()),
            forget: Mutex::new(VecDeque::from([json!("forgotten")])),
            clean: Mutex::new(VecDeque::from([json!(true)])),
            sign_in: json!("signed in"),
            recorded: Mutex::default(),
            on_read: Mutex::default(),
            calls: Mutex::default(),
            scripts: Mutex::default(),
        }
    }

    pub(crate) fn calls(&self) -> Vec<String> {
        locked(&self.calls).clone()
    }

    pub(crate) fn tokens_left(&self) -> usize {
        locked(&self.tokens).len()
    }

    fn call(&self, name: &str) {
        locked(&self.calls).push(name.to_owned());
    }

    fn next(queue: &Mutex<VecDeque<Value>>, otherwise: Value) -> Value {
        let mut queue = locked(queue);
        if queue.len() > 1 {
            return queue.pop_front().unwrap_or(otherwise);
        }
        queue.front().cloned().unwrap_or(otherwise)
    }

    fn read(&self) -> Value {
        if let Some(hook) = locked(&self.on_read).as_ref() {
            hook(self);
        }
        self.call("read");
        let found = locked(&self.tokens).pop_front().unwrap_or(Value::Null);
        match found.get(THREW).and_then(Value::as_str) {
            Some(raised) => engine_value(raised),
            None => found,
        }
    }
}

/// The key of a token read the page throws on, as `{"threw": "navigating"}` (Python's `RuntimeError("navigating")`).
pub(crate) const THREW: &str = "threw";

/// What the engine makes of a script the page threw on (Python's `evaluate` catching the error): `Null`, logged.
#[cfg(windows)]
fn engine_value(raised: &str) -> Value {
    crate::engine::proxy::script_value(Ok(raised.to_owned()))
}

/// Off Windows there is no engine: a throw is `Null`, as on Windows.
#[cfg(not(windows))]
fn engine_value(_raised: &str) -> Value {
    Value::Null
}

impl View for FakeView {
    fn evaluate(&self, script: &str) -> Value {
        locked(&self.scripts).push(script.to_owned());
        if script == self.site.record() {
            self.call("record");
            return locked(&self.recorded).pop_front().unwrap_or(json!("[]"));
        }
        if script == self.site.on_clean_page() {
            self.call("clean?");
            let mut clean = locked(&self.clean);
            return if clean.len() > 1 {
                clean.pop_front()
            } else {
                clean.front().cloned()
            }
            .unwrap_or(json!(true));
        }
        if script.contains("localStorage.setItem(") {
            self.call("sign in");
            return self.sign_in.clone();
        }
        if script == self.site.read() {
            return self.read();
        }
        if script == self.site.forget() {
            self.call("forget");
            return Self::next(&self.forget, json!("forgotten"));
        }
        self.call("dress");
        Value::Null
    }

    fn clear_cookies(&self) {
        self.call("cookies");
    }

    fn load_url(&self, url: &str) {
        self.call(&format!("load {url}"));
    }

    fn destroy(&self) {
        self.call("destroy");
    }
}

/// The browser engine (the Python `_FakeEngine`): one screen, the window asked for, its flags and its work recorded,
/// `start` failing with `error` when given; the work is not run (a test runs it with [`FakeEngine::run_work`]).
#[derive(Default)]
pub(crate) struct FakeEngine {
    pub error: Option<EngineError>,
    pub created: Mutex<Option<WindowSpec>>,
    pub flags: Mutex<Option<Flags>>,
    pub work: Mutex<Option<Work>>,
}

impl FakeEngine {
    pub(crate) fn failing(kind: &str, message: &str) -> Self {
        Self {
            error: Some(EngineError::new(kind, message)),
            ..Self::default()
        }
    }

    pub(crate) fn created(&self) -> WindowSpec {
        locked(&self.created)
            .clone()
            .expect("a window was asked for")
    }

    pub(crate) fn flags(&self) -> Flags {
        locked(&self.flags).clone().expect("the window was started")
    }

    /// Runs the work the window was started with on `view`.
    pub(crate) fn run_work(&self, view: &dyn View) {
        let work = locked(&self.work).take().expect("the window was started");
        work(view);
    }
}

impl Engine for FakeEngine {
    fn screens(&self) -> Vec<Area> {
        vec![Area::new(0, 0, 1920, 1080)]
    }

    fn start(&self, window: &WindowSpec, flags: &Flags, work: Work) -> Result<(), EngineError> {
        *locked(&self.created) = Some(window.clone());
        *locked(&self.flags) = Some(flags.clone());
        *locked(&self.work) = Some(work);
        self.error.clone().map_or(Ok(()), Err)
    }
}

/// Where a child's messages go in the tests: a buffer the test reads back as JSON lines.
#[derive(Clone, Default)]
pub(crate) struct Lines(pub Arc<Mutex<Vec<u8>>>);

impl Lines {
    pub(crate) fn messages(&self) -> Vec<Value> {
        String::from_utf8_lossy(&locked(&self.0))
            .lines()
            .map(|line| serde_json::from_str(line).expect("a JSON line"))
            .collect()
    }
}

impl Write for Lines {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        locked(&self.0).extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
