/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:06.574671
+ Revised: 	2026/12/19 23:21:44.812881
*/

//! A bug, as the check meets one: a panic in a source, a lookup or a listener (Python's unexpected exception),
//! caught so that what was already found still goes out, then worded for the user like any other failure.

use bounty_board_core::panics::panic_text;
use bounty_board_core::store::StoreError;
use std::any::Any;
use std::panic::{AssertUnwindSafe, Location, catch_unwind};

const TARGET: &str = "bounty_board::check";

/// A failure no source explains: what the panic said, for the log. Its words for the user are the bug's
/// (`failure_text` reads anything that isn't a source's failure as one).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct Bug(pub String);

impl Bug {
    /// The bug a panic's payload describes.
    pub fn from_panic(payload: &(dyn Any + Send)) -> Self {
        Self(panic_text(payload).to_owned())
    }
}

/// Runs `work`, turning a panic into the [`Bug`] it says (the panic is not raised again).
pub fn caught<T>(work: impl FnOnce() -> T) -> Result<T, Bug> {
    catch_unwind(AssertUnwindSafe(work)).map_err(|payload| Bug::from_panic(payload.as_ref()))
}

/// `result`, a database failure logged with what was being done and where in the code (the part of Python's
/// traceback an error value doesn't carry; the app's panic hook logs the place of a panic).
#[track_caller]
pub(crate) fn traced<T>(doing: &str, result: Result<T, StoreError>) -> Result<T, StoreError> {
    let place = Location::caller();
    result.inspect_err(|error| {
        tracing::error!(target: TARGET, "{doing} ({}:{}): {error}", place.file(), place.line());
    })
}
