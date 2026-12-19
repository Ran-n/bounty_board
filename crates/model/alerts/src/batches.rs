/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:15.118999
+ Revised: 	2026/12/15 20:24:15.118999
*/

//! Splitting a batch of alerts into the messages a channel gets: one for the whole batch, or one per alert when
//! the channel sends per alert (Telegram). Shared by the main channels (`Dispatcher`) and the players' own
//! addresses (`PlayerAlerts`).

use crate::alert::Alert;
use crate::log::Delivery;
use crate::notify::{Batching, Message, NotifyError};
use bounty_board_core::panics::panic_text;
use std::panic::{AssertUnwindSafe, catch_unwind};

const TARGET: &str = "bounty_board::batches";

/// Makes the message for some alerts of a batch.
pub type Compose<'a> = dyn Fn(&[Alert]) -> Message + Sync + 'a;

/// Sends one message on one channel.
pub type Send<'a> = dyn Fn(&Message) -> Result<(), NotifyError> + Sync + 'a;

/// One message's delivery on one channel, covering the alerts at `indexes` of the batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchDelivery {
    pub indexes: Vec<usize>,
    pub delivery: Delivery,
}

/// Where a batch goes: how to send a message there, whether alerts go one by one, and the name of its
/// deliveries.
pub struct Outlet<'a> {
    pub send: &'a Send<'a>,
    pub batching: Batching,
    pub label: &'a str,
}

/// The alerts of a batch to send: those at `indexes`, made into messages by `compose`.
pub struct Batch<'a> {
    pub alerts: &'a [Alert],
    pub indexes: &'a [usize],
    pub compose: &'a Compose<'a>,
}

/// Sends the batch through the outlet, as one message or one each. A failed message (a bug included) is logged
/// and recorded; the others are still sent.
pub fn deliver(outlet: &Outlet<'_>, batch: &Batch<'_>) -> Vec<BatchDelivery> {
    let groups: Vec<Vec<usize>> = match outlet.batching {
        Batching::PerAlert => batch.indexes.iter().map(|i| vec![*i]).collect(),
        Batching::Together => vec![batch.indexes.to_vec()],
    };
    groups
        .into_iter()
        .map(|group| {
            let delivery = send_one(outlet, batch, &group);
            BatchDelivery {
                indexes: group,
                delivery,
            }
        })
        .collect()
}

fn send_one(outlet: &Outlet<'_>, batch: &Batch<'_>, group: &[usize]) -> Delivery {
    let label = outlet.label;
    let alerts: Vec<Alert> = group.iter().map(|i| batch.alerts[*i].clone()).collect();
    let sent = catch_unwind(AssertUnwindSafe(|| {
        (outlet.send)(&(batch.compose)(&alerts))
    }));
    match sent {
        Ok(Ok(())) => {
            tracing::info!(target: TARGET, "{label} delivery sent");
            Delivery::sent(label)
        }
        Ok(Err(error)) => {
            tracing::error!(target: TARGET, "{label} delivery failed: {error}");
            Delivery::failed(label, error.0)
        }
        // a bug in a notifier: recorded like a failure, the other messages still go out
        Err(bug) => {
            let text = panic_text(bug.as_ref());
            tracing::error!(target: TARGET, "{label} delivery failed (a bug): {text}");
            Delivery::failed(label, bounty_board_i18n::t("failure.bug"))
        }
    }
}
