/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:50.682706
+ Revised: 	2026/12/21 01:40:43.056960
*/

//! Alerts: every kind and its words, which ones the settings let through, timed alerts, dispatch to every channel,
//! batching, the per-player channels and the pictures sent with them (the `Notifier` ports and the notification log).
//!
//! - [`alert`]: the kinds and the alert itself; [`text`] with [`page_alerts`], [`tournament_alerts`],
//!   [`store_alerts`] and [`product_alerts`]: every alert's words ([`AlertText`], Python's `domain/alerts.py`).
//! - [`policy`]: which changes the settings let through.
//! - [`notify`] and [`log`]: the channel ports and the notification log.
//! - [`batches`], [`dispatch`], [`player_alerts`], [`pictures`]: logging and sending alerts.
//! - [`delivery_words`]: where an alert went and how a test notification went, as the window says it; [`log_view`]:
//!   the Alerts tab's rules (each kind's mark, the open entries, the delivery chips).
//! - [`timed`]: reminders and registration openings; [`setup`]: the channels' secrets and tests.

pub mod alert;
pub mod batches;
pub mod delivery_words;
pub mod dispatch;
pub mod log;
pub mod log_view;
pub mod notify;
pub mod page_alerts;
pub mod pictures;
pub mod player_alerts;
pub mod policy;
pub mod product_alerts;
pub mod setup;
pub mod store_alerts;
pub mod text;
pub mod timed;
pub mod tournament_alerts;

#[cfg(any(test, feature = "test-support"))]
pub mod testing;

#[cfg(test)]
mod tests;

pub use alert::{Alert, AlertKind, Restored, Timing, Tournament};
pub use batches::BatchDelivery;
pub use dispatch::{
    APP_TITLE, DispatchError, DispatchResult, DispatchSetup, Dispatcher, Outgoing, PictureFinder,
    PlayerDelivery, compose,
};
pub use log::{Delivery, NewNotification, NotificationLog, NotificationRecord, Notifications};
pub use notify::{Batching, ChatFinder, Message, Notifier, NotifyError, PersonalNotifier};
pub use page_alerts::ended_on;
pub use pictures::AlertPictures;
pub use player_alerts::{EntryLookup, PlayerAlerts};
pub use policy::{AlertPolicy, MismatchedIds, TournamentRead, page_wanted};
pub use setup::NotificationSetup;
pub use store_alerts::AutoEntryOutcome;
pub use text::AlertText;
pub use timed::{ChangeLog, DueAlerts, TimedAlerts, opening_pending, sent_since_change};

/// The log target of the alert words.
const TARGET: &str = "bounty_board::alerts";
