/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:13.239158
+ Revised: 	2026/12/20 11:59:39.386695
*/

//! Reading what a view shows, off the UI thread. Asking again while a read runs does not start a second one: one
//! more follows the first, with the newest arguments, and the first's result, older than that request, is dropped.
//! A failed read is logged and told as a message; what is on screen stays.

use crate::{
    background::{self, Failures, Job, JobError},
    messages,
};
use bounty_board_core::failures::unexpected_failure_text;
use gpui::Context;
use std::{cell::RefCell, error::Error, fmt, rc::Rc, sync::Arc};

/// The thread name of every read a view makes.
pub const LOAD_THREAD: &str = "bounty-board-load";

/// Why a read came to nothing. Written with `{:#}` it names every cause.
struct Failure(Box<dyn Error + Send + Sync>);

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)?;
        let mut cause = self.0.source().filter(|_| f.alternate());
        while let Some(error) = cause {
            write!(f, ": {error}")?;
            cause = error.source();
        }
        Ok(())
    }
}

type Load<A, T> = Arc<dyn Fn(A) -> Result<T, Failure> + Send + Sync>;
type Show<V, T> = Rc<dyn Fn(&mut V, T, &mut Context<V>)>;

/// What a view reads, and where the reading is. `V` is the view, `A` what it asks with, `T` what it shows.
pub struct Loader<V, A, T> {
    what: &'static str,
    load: Load<A, T>,
    show: Show<V, T>,
    reading: Rc<RefCell<Reading<A>>>,
}

impl<V, A, T> Clone for Loader<V, A, T> {
    fn clone(&self) -> Self {
        Self {
            what: self.what,
            load: Arc::clone(&self.load),
            show: Rc::clone(&self.show),
            reading: Rc::clone(&self.reading),
        }
    }
}

struct Reading<A> {
    running: bool,
    /// What was asked while a read was running, the newest alone.
    pending: Option<A>,
    loaded: bool,
}

impl<V: 'static, A: Send + 'static, T: Send + 'static> Loader<V, A, T> {
    /// `what` names what is read, for the log; `load` runs on a worker, `show` on the view with its result (and
    /// calls `cx.notify()`).
    pub fn new<E: Error + Send + Sync + 'static>(
        what: &'static str,
        load: impl Fn(A) -> Result<T, E> + Send + Sync + 'static,
        show: impl Fn(&mut V, T, &mut Context<V>) + 'static,
    ) -> Self {
        Self {
            what,
            load: Arc::new(move |args| load(args).map_err(|error| Failure(error.into()))),
            show: Rc::new(show),
            reading: Rc::new(RefCell::new(Reading {
                running: false,
                pending: None,
                loaded: false,
            })),
        }
    }

    /// Whether something was shown: until then the view says it is loading.
    pub fn loaded(&self) -> bool {
        self.reading.borrow().loaded
    }

    /// Whether a read is running, or asked for.
    pub fn busy(&self) -> bool {
        self.reading.borrow().running
    }

    /// Read again, with `args`. Never more than one read at a time.
    pub fn request(&self, args: A, cx: &mut Context<V>) {
        {
            let mut reading = self.reading.borrow_mut();
            if reading.running {
                reading.pending = Some(args);
                return;
            }
            reading.running = true;
        }
        let job = Job::new(LOAD_THREAD).label(format!("reading {}", self.what));
        // Reading the app's own data has no failure of its own to foresee.
        let job = job.failures(Failures::Bugs);
        let (loader, load) = (self.clone(), Arc::clone(&self.load));
        background::run(
            job,
            cx,
            move || load(args),
            move |view, result, cx| loader.done(view, result, cx),
        );
    }

    fn done(&self, view: &mut V, result: Result<T, JobError<Failure>>, cx: &mut Context<V>) {
        let pending = {
            let mut reading = self.reading.borrow_mut();
            reading.running = false;
            reading.pending.take()
        };
        if let Some(args) = pending {
            self.request(args, cx);
            return;
        }
        match result {
            Ok(read) => {
                self.reading.borrow_mut().loaded = true;
                (self.show)(view, read, cx);
            }
            Err(error) => {
                messages::error(error.text(|error| unexpected_failure_text(&*error.0)), cx);
            }
        }
    }
}
