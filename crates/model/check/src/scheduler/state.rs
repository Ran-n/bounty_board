/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:07.651257
+ Revised: 	2026/12/21 14:16:46.364088
*/

//! What the scheduler is doing and what is wrong now: the requested checks, what it is reading, and the header's
//! error, each problem kept until the thing that failed works again.

use crate::problem::Problem;
use jiff::Timestamp;

/// The things whose failure the header shows, each until it works again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// A scheduler iteration that failed outright.
    Iteration,
    /// The site check.
    Check,
    /// The store events search.
    Stores,
    /// The product list.
    Products,
}

/// Checks asked for, to run at the next iteration.
#[derive(Debug, Clone, Copy, Default)]
pub struct Forced {
    pub check: bool,
    pub products: bool,
    pub stores: bool,
}

/// What is being read now.
#[derive(Debug, Clone, Copy, Default)]
pub struct Checking {
    /// A full check.
    pub all: bool,
    /// The product list on its own (a full check reads it too, under `all`).
    pub products: bool,
    /// The store events on their own (a full check searches them too, under `all`).
    pub stores: bool,
}

/// The scheduler's state, under one lock.
#[derive(Debug, Default)]
pub struct State {
    pub forced: Forced,
    pub checking: Checking,
    /// What is wrong now, by source, in the order each first went wrong.
    errors: Vec<(Trouble, Problem)>,
    /// When a check last crashed outright: the retry back-off counts from it. The crashed check closes its own run
    /// as failed, which backs off too; this only matters when closing it failed.
    pub failed_check_at: Option<Timestamp>,
}

impl State {
    /// Sets (or, with none, clears) what `source` has wrong; whether the header's text changed.
    pub fn set_error(&mut self, source: Trouble, problem: Option<Problem>) -> bool {
        let before = self.last_error();
        let at = self.errors.iter().position(|(s, _)| *s == source);
        match (at, problem) {
            (Some(at), None) => {
                self.errors.remove(at);
            }
            (Some(at), Some(problem)) => self.errors[at].1 = problem,
            (None, None) => {}
            (None, Some(problem)) => self.errors.push((source, problem)),
        }
        self.last_error() != before
    }

    /// The header's text: every problem, one after the other, in the language in use now.
    pub fn last_error(&self) -> String {
        let shown: Vec<String> = self
            .errors
            .iter()
            .map(|(_, problem)| problem.worded())
            .collect();
        shown.join(" ")
    }
}
