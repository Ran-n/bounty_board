/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.162827
+ Revised: 	2026/12/16 03:56:12.480977
*/

//! Where the automatic entries' alerts go: the alerts' dispatcher in the app, a recorder in the tests.

use bounty_board_alerts::{Alert, Dispatcher, Notifications};
use bounty_board_core::store::UnitOfWorkFactory;
use std::error::Error;

/// Why alerts could not be sent (logged by the caller: the entries are done either way).
pub type SinkError = Box<dyn Error + Send + Sync>;

/// Port: sends alerts (Python's `AlertSink`, the dispatcher's `dispatch`).
pub trait AlertSink: Send + Sync {
    fn dispatch(&self, alerts: Vec<Alert>) -> Result<(), SinkError>;
}

impl<F> AlertSink for Dispatcher<F>
where
    F: UnitOfWorkFactory,
    F::Work: Notifications,
    Self: Send + Sync,
{
    fn dispatch(&self, alerts: Vec<Alert>) -> Result<(), SinkError> {
        Dispatcher::dispatch(self, alerts)?;
        Ok(())
    }
}
