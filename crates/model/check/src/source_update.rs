/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:07.919471
+ Revised: 	2026/12/21 14:16:46.414278
*/

//! What reading one source (the store events near home, the product list) gave a check: the alerts it raised,
//! how many things it listed, and what went wrong.

use crate::problem::Problem;
use bounty_board_alerts::Alert;
use bounty_board_core::store::StoreError;

/// One read of a source: Python's `StoreUpdate` and `ProductUpdate`, which have the same shape.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceUpdate {
    pub alerts: Vec<Alert>,
    pub found: i64,
    /// What went wrong, worded when it is shown (none when nothing did).
    pub problem: Option<Problem>,
}

impl SourceUpdate {
    /// A read that found nothing because of `problem`.
    pub fn problem(problem: Problem) -> Self {
        Self {
            problem: Some(problem),
            ..Self::default()
        }
    }

    /// What went wrong, in words for the user ("" when nothing did).
    pub fn problem_text(&self) -> String {
        crate::problem::said(self.problem.as_ref())
    }
}

/// A source a check reads, and the scheduler on its own when asked. A source that can't be read says so in
/// [`SourceUpdate::problem`]; an `Err` is the database failing, and a panic a bug.
pub trait SourceRefresh: Send + Sync {
    fn update(&self) -> Result<SourceUpdate, StoreError>;
}
