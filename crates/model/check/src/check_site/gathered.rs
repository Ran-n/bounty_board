/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:06.650518
+ Revised: 	2026/12/19 22:51:06.650518
*/

//! What a run has stored and found so far, kept outside its result so that a crash can still send it.

use super::Run;
use bounty_board_alerts::Alert;

#[derive(Debug, Default)]
pub(super) struct Gathered {
    pub store_events: i64,
    /// The store events' and the products' alerts, read before the event list.
    pub early: Vec<Alert>,
    pub found: Vec<Alert>,
    /// Pages whose venues the parser couldn't all read.
    pub warnings: Vec<Alert>,
    pub problems: Vec<String>,
    pub regional_count: i64,
    /// Dispatching began: whatever it carried is logged, so it is not sent again.
    pub sent: bool,
}

impl Gathered {
    /// The alerts whose changes are stored but which were not sent (the first run's summary replaces the
    /// per-page ones, so those stay out).
    pub fn unsent(&self, run: Run) -> Vec<Alert> {
        if self.sent {
            return Vec::new();
        }
        let mut unsent = [self.early.clone(), self.warnings.clone()].concat();
        if !run.first_run {
            unsent.extend(self.found.iter().cloned());
        }
        unsent
    }
}
