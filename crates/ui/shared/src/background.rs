/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:10.090419
+ Revised: 	2026/12/20 22:50:26.486744
*/

//! Slow work (the network, the database, the vault, files) away from the UI thread. A handler never waits: it hands
//! the work to [`run`], which does it on a thread of its own and brings the outcome back to the view.

use bounty_board_core::panics::panic_text;
use bounty_board_i18n::t;
use gpui::Context;
use std::{
    fmt::Display,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Condvar, Mutex, PoisonError},
    thread,
    time::Duration,
};

const TARGET: &str = "bounty_board::background";

/// Why work came to nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JobError<E> {
    /// The use case's own error, already logged ([`Job::failures`]).
    Expected(E),
    /// It panicked, or its thread couldn't start: logged in full.
    Bug,
}

impl<E> JobError<E> {
    /// What to tell the user: `words` for the use case's own error, else that something went wrong.
    pub fn text(&self, words: impl FnOnce(&E) -> String) -> String {
        match self {
            Self::Expected(error) => words(error),
            Self::Bug => t("failure.bug"),
        }
    }
}

/// What an error the work ends in is to the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failures {
    /// One of its own kinds, in words already (the network is down, a wrong password): a warning.
    Foreseen,
    /// None was foreseen, so any is a bug: logged as an error, with what caused it.
    Bugs,
}

/// Whether the app, quitting, waits for the work to end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtQuit {
    /// A read, or what can be done again: the app quits without it.
    Left,
    /// A save that is to be kept (to the vault, the database, the network): counted as [`SaveUnderWay`] until its work
    /// ends, so the shutdown waits for it ([`finish_saves`]).
    Awaited,
}

/// What the work is called, and how many of its kind run at once.
pub struct Job {
    /// The thread's name.
    pub name: &'static str,
    /// What the log calls the work when the thread's name isn't enough, such as which event is read.
    pub label: Option<String>,
    /// Shared by the jobs that take turns.
    pub gate: Option<Gate>,
    /// What its errors are to the log; foreseen unless told.
    pub failures: Failures,
    /// Left behind at quit unless told.
    pub at_quit: AtQuit,
}

impl Job {
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            label: None,
            gate: None,
            failures: Failures::Foreseen,
            at_quit: AtQuit::Left,
        }
    }

    /// A save the app is not to quit before: it waits for its work to end ([`finish_saves`]).
    #[must_use]
    pub fn awaited_at_quit(mut self) -> Self {
        self.at_quit = AtQuit::Awaited;
        self
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[must_use]
    pub fn gate(mut self, gate: &Gate) -> Self {
        self.gate = Some(gate.clone());
        self
    }

    #[must_use]
    pub fn failures(mut self, failures: Failures) -> Self {
        self.failures = failures;
        self
    }
}

/// Lets so many jobs through at once; the rest wait on their own threads.
#[derive(Clone)]
pub struct Gate(Arc<(Mutex<usize>, Condvar)>);

impl Gate {
    pub fn new(at_once: usize) -> Self {
        Self(Arc::new((Mutex::new(at_once.max(1)), Condvar::new())))
    }

    fn enter(&self) -> Inside {
        let (free, freed) = &*self.0;
        let free = free.lock().unwrap_or_else(PoisonError::into_inner);
        let mut free = freed
            .wait_while(free, |free| *free == 0)
            .unwrap_or_else(PoisonError::into_inner);
        *free -= 1;
        Inside(self.clone())
    }
}

/// One of the gate's places, given back when dropped, after a panic too.
struct Inside(Gate);

impl Drop for Inside {
    fn drop(&mut self) {
        let (free, freed) = &*self.0.0;
        *free.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        freed.notify_one();
    }
}

/// `work` on a thread called `job.name`; then `done` on the view, unless it or the window is gone (logged).
/// Whatever happens `done` runs, so the control that started the work can always be switched back on.
pub fn run<V: 'static, T: Send + 'static, E: Display + Send + 'static>(
    job: Job,
    cx: &mut Context<V>,
    work: impl FnOnce() -> Result<T, E> + Send + 'static,
    done: impl FnOnce(&mut V, Result<T, JobError<E>>, &mut Context<V>) + 'static,
) {
    let Job {
        name,
        label,
        gate,
        failures,
        at_quit,
    } = job;
    let what = label.unwrap_or_else(|| name.to_owned());
    let (sender, outcome) = async_channel::bounded(1);
    // Counted from here, on the UI thread, so a quit that comes before the thread starts still waits for it.
    let counted = (at_quit == AtQuit::Awaited).then(SaveUnderWay::begin);
    let worker = {
        let what = what.clone();
        // A test listens to its own thread's log: the work's is part of it.
        let log = tracing::dispatcher::get_default(Clone::clone);
        move || {
            let _log = tracing::dispatcher::set_default(&log);
            let inside = gate.as_ref().map(Gate::enter);
            let result = attempt(&what, failures, work);
            drop(inside);
            drop(counted); // the save is over, whether the view hears of it or not
            if sender.send_blocking(result).is_err() {
                tracing::debug!(target: TARGET, "nobody waits for {what} any more");
            }
        }
    };
    if let Err(error) = thread::Builder::new().name(name.to_owned()).spawn(worker) {
        tracing::error!(target: TARGET, "{what} could not start: {error}");
    }
    cx.spawn(async move |view, cx| {
        // No answer: the thread never started.
        let result = outcome.recv().await.unwrap_or(Err(JobError::Bug));
        if view.update(cx, |view, cx| done(view, result, cx)).is_err() {
            tracing::info!(target: TARGET, "outcome of {what} not shown: its window is closed");
        }
    })
    .detach();
}

/// What `work` gives; its failure is logged as `what`'s.
fn attempt<T, E: Display>(
    what: &str,
    failures: Failures,
    work: impl FnOnce() -> Result<T, E>,
) -> Result<T, JobError<E>> {
    match catch_unwind(AssertUnwindSafe(work)) {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(error)) => {
            match failures {
                Failures::Foreseen => tracing::warn!(target: TARGET, "{what} failed: {error}"),
                Failures::Bugs => tracing::error!(target: TARGET, "{what} failed: {error:#}"),
            }
            Err(JobError::Expected(error))
        }
        Err(panic) => {
            tracing::error!(target: TARGET, "{what} failed: {}", panic_text(&*panic));
            Err(JobError::Bug)
        }
    }
}

/// How many saves are under way, and the word that one ended.
static SAVES: Mutex<usize> = Mutex::new(0);
static SAVE_ENDED: Condvar = Condvar::new();

/// One save under way, from when it is made until it is dropped; the app's shutdown waits for all of them
/// ([`finish_saves`]).
pub struct SaveUnderWay(());

impl SaveUnderWay {
    pub fn begin() -> Self {
        *SAVES.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        Self(())
    }
}

impl Drop for SaveUnderWay {
    fn drop(&mut self) {
        let mut saves = SAVES.lock().unwrap_or_else(PoisonError::into_inner);
        *saves = saves.saturating_sub(1);
        SAVE_ENDED.notify_all();
    }
}

/// How many saves are under way now.
pub fn saves_under_way() -> usize {
    *SAVES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Wait up to `timeout` for every save under way to end; whether they all did.
pub fn finish_saves(timeout: Duration) -> bool {
    let saves = SAVES.lock().unwrap_or_else(PoisonError::into_inner);
    let (saves, _) = SAVE_ENDED
        .wait_timeout_while(saves, timeout, |saves| *saves > 0)
        .unwrap_or_else(PoisonError::into_inner);
    *saves == 0
}
