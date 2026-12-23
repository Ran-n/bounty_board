/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:07.174425
+ Revised: 	2026/12/19 22:51:07.174425
*/

//! Where the check's and the scheduler's alerts go: the dispatcher in the app (Python's `Dispatcher`), anything
//! a test puts in its place; and where the clock-driven alerts come from (Python's `TimedAlerts`).

use bounty_board_alerts::{Alert, Dispatcher, Notifications, TimedAlerts};
use bounty_board_core::store::{StoreError, UnitOfWorkFactory};
use bounty_board_events::Events;
use bounty_board_players::Attendance;

/// Port: logs alerts and sends them, or only logs them.
pub trait AlertOutlet: Send + Sync {
    /// Logs the alerts and sends them on every channel.
    fn dispatch(&self, alerts: Vec<Alert>) -> Result<(), StoreError>;

    /// Logs the alerts without sending them (what the first check's summary already covers).
    fn record(&self, alerts: &[Alert]) -> Result<(), StoreError>;
}

impl<F> AlertOutlet for Dispatcher<F>
where
    F: UnitOfWorkFactory,
    F::Work: Notifications,
    Self: Send + Sync,
{
    fn dispatch(&self, alerts: Vec<Alert>) -> Result<(), StoreError> {
        Dispatcher::dispatch(self, alerts).map(drop)
    }

    fn record(&self, alerts: &[Alert]) -> Result<(), StoreError> {
        Dispatcher::record(self, alerts).map(drop)
    }
}

/// Port: the alerts the clock makes due now (reminders, registration openings, releases).
pub trait TimedSource: Send + Sync {
    fn due(&self) -> Result<Vec<Alert>, StoreError>;
}

impl<F> TimedSource for TimedAlerts<F>
where
    F: UnitOfWorkFactory,
    F::Work: Events + Attendance + Notifications,
    Self: Send + Sync,
{
    fn due(&self) -> Result<Vec<Alert>, StoreError> {
        TimedAlerts::due(self)
    }
}
