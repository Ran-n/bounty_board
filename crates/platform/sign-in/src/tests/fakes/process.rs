/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.400764
+ Revised: 	2026/12/16 03:56:14.240541
*/

//! Fakes of a window's child process (the Python `process_fakes.py`): the test plays the window's side.

use crate::process::{Spawner, WindowChild};
use serde_json::Value;
use std::fs::File;
use std::io::{self, PipeWriter, Read, Write};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

pub(crate) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a fake child went through.
#[derive(Debug, Default)]
pub(crate) struct ChildState {
    pub exit: Option<i32>,
    pub killed: bool,
    /// What came on its standard input.
    pub input: Vec<u8>,
}

/// One fake child, as the test sees it: what it was given, and its side of the answer pipe.
pub(crate) struct Started {
    pub args: Vec<String>,
    state: Arc<(Mutex<ChildState>, Condvar)>,
    answers: Mutex<Option<PipeWriter>>,
}

impl Started {
    /// The settings it was started with (its first input line).
    pub(crate) fn config(&self) -> Value {
        let state = locked(&self.state.0);
        let line = String::from_utf8_lossy(&state.input);
        serde_json::from_str(line.lines().next().unwrap_or_default())
            .expect("the settings are JSON")
    }

    /// Writes `bytes` to its standard output, as the window's answer.
    pub(crate) fn write(&self, bytes: &[u8]) {
        if let Some(pipe) = locked(&self.answers).as_mut() {
            pipe.write_all(bytes).expect("the answer pipe");
        }
    }

    /// Answers with `message`, as the window does.
    pub(crate) fn send(&self, message: &Value) {
        self.write(format!("{message}\n").as_bytes());
    }

    /// The window ends with `code` (its output closes).
    pub(crate) fn end(&self, code: i32) {
        locked(&self.answers).take();
        let (state, ended) = &*self.state;
        locked(state).exit.get_or_insert(code);
        ended.notify_all();
    }

    pub(crate) fn killed(&self) -> bool {
        locked(&self.state.0).killed
    }

    pub(crate) fn exit_code(&self) -> Option<i32> {
        locked(&self.state.0).exit
    }
}

/// The app's side of a fake child.
struct FakeChild {
    started: Arc<Started>,
    input: Option<Box<dyn Write + Send>>,
    output: Option<Box<dyn Read + Send>>,
}

/// Its standard input: kept, and the spawner told once a whole line came.
struct Input {
    state: Arc<(Mutex<ChildState>, Condvar)>,
}

impl Write for Input {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        locked(&self.state.0).input.extend_from_slice(bytes);
        self.state.1.notify_all();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl WindowChild for FakeChild {
    fn take_input(&mut self) -> Option<Box<dyn Write + Send>> {
        self.input.take()
    }

    fn take_output(&mut self) -> Option<Box<dyn Read + Send>> {
        self.output.take()
    }

    fn poll(&mut self) -> io::Result<Option<i32>> {
        Ok(self.started.exit_code())
    }

    fn wait_for(&mut self, timeout: Duration) -> io::Result<Option<i32>> {
        let (state, ended) = &*self.started.state;
        let guard = locked(state);
        let (guard, _) = ended
            .wait_timeout_while(guard, timeout, |s| s.exit.is_none())
            .unwrap_or_else(PoisonError::into_inner);
        Ok(guard.exit)
    }

    fn kill(&mut self) -> io::Result<()> {
        locked(&self.started.state.0).killed = true;
        self.started.end(1);
        Ok(())
    }
}

/// What a fake window does once started with its settings.
pub(crate) type Script = Arc<dyn Fn(&Started) + Send + Sync>;

/// Starts fake children, each playing `script` on a thread of its own once its settings came.
#[derive(Default)]
pub(crate) struct FakeSpawner {
    script: Option<Script>,
    refuse: Option<String>,
    children: Mutex<Vec<Arc<Started>>>,
    started: Condvar,
}

impl FakeSpawner {
    pub(crate) fn playing(script: impl Fn(&Started) + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            script: Some(Arc::new(script)),
            ..Self::default()
        })
    }

    /// Children that do nothing until the test acts.
    pub(crate) fn idle() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// A spawner whose children never start: `error` instead.
    pub(crate) fn broken(error: &str) -> Arc<Self> {
        Arc::new(Self {
            refuse: Some(error.to_owned()),
            ..Self::default()
        })
    }

    pub(crate) fn starts(&self) -> usize {
        locked(&self.children).len()
    }

    /// The last child started.
    pub(crate) fn last(&self) -> Arc<Started> {
        Arc::clone(locked(&self.children).last().expect("a child was started"))
    }

    /// Waits until `count` children were started and the last one has its settings.
    pub(crate) fn wait_started(&self, count: usize) -> Arc<Started> {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if self.starts() >= count && !locked(&self.last().state.0).input.is_empty() {
                return self.last();
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("no window started");
    }
}

impl Spawner for FakeSpawner {
    fn spawn(&self, command: &[String], _log: File) -> io::Result<Box<dyn WindowChild>> {
        if let Some(error) = &self.refuse {
            return Err(io::Error::other(error.clone()));
        }
        let (reader, writer) = io::pipe()?;
        let state = Arc::new((Mutex::new(ChildState::default()), Condvar::new()));
        let started = Arc::new(Started {
            args: command.to_vec(),
            state: Arc::clone(&state),
            answers: Mutex::new(Some(writer)),
        });
        locked(&self.children).push(Arc::clone(&started));
        self.started.notify_all();
        if let Some(script) = self.script.clone() {
            let playing = Arc::clone(&started);
            std::thread::spawn(move || {
                let (input, came) = &*playing.state;
                let guard = locked(input);
                let ready = |s: &mut ChildState| !s.input.contains(&b'\n');
                drop(came.wait_timeout_while(guard, Duration::from_secs(5), ready));
                script(&playing);
            });
        }
        Ok(Box::new(FakeChild {
            started,
            input: Some(Box::new(Input { state })),
            output: Some(Box::new(reader)),
        }))
    }
}
