/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:18.730043
+ Revised: 	2026/12/15 20:57:15.650176
*/

//! `tests/application/test_player_alerts.py`: each player gets, at their own address, the alerts about the
//! tournaments they're going to and the store events they're entered in; nobody else's, and nothing about events
//! nobody is in. [`routing`]: who gets what, where; [`failures`]: what a failure leaves and logs; [`tests`]: a test
//! sent to one player.

mod failures;
mod ghost;
mod routing;
mod tests;
mod transaction;

use super::world::{Contacts, Uow, World};
use crate::dispatch::Outgoing;
use crate::notify::PersonalNotifier;
use crate::player_alerts::PlayerAlerts;
use crate::text::AlertText;
use crate::{Alert, compose};
use bounty_board_core::events::Regional;
use bounty_board_core::testing::EVENTS_URL;
use bounty_board_core::testing::regional;
use bounty_board_settings::SettingsRepository;
use bounty_board_stores::testing::store_event;
use std::collections::BTreeSet;
use std::sync::Arc;

pub(super) const BUG: &str = "Something went wrong inside the app. The details are in the log.";

pub(super) fn addresses(sent: &[(String, crate::Message)]) -> Vec<String> {
    sent.iter().map(|(address, _)| address.clone()).collect()
}

pub(super) fn email(address: &str) -> Contacts<'_> {
    Contacts {
        email: address,
        email_alerts: true,
        ..Contacts::default()
    }
}

pub(super) fn chat(id: &str) -> Contacts<'_> {
    Contacts {
        chat: id,
        ..Contacts::default()
    }
}

pub(super) fn labels(result: &crate::DispatchResult) -> BTreeSet<String> {
    result
        .deliveries
        .iter()
        .map(|d| d.channel.clone())
        .collect()
}

pub(super) fn store_reminder(event_id: i64) -> Alert {
    AlertText::shared().store_reminder(&store_event(event_id), 1)
}

/// A second tracked tournament (organizer "B"), beside the first.
pub(super) fn second_tournament(world: &World) -> i64 {
    let other = Regional {
        organizer: "B".to_owned(),
        date_text: "November 7, 2026".to_owned(),
        ..regional()
    };
    world.check(&[regional(), other]);
    world
        .tournaments()
        .iter()
        .find(|t| t.regional.organizer == "B")
        .unwrap()
        .id
}

/// The players' alerts with only `notifiers` as their channels.
pub(super) fn with_only(
    world: &World,
    notifiers: Vec<Arc<dyn PersonalNotifier>>,
) -> PlayerAlerts<Uow> {
    PlayerAlerts::new(world.uow.clone(), notifiers, world.entries.clone())
}

/// `alerts` going out with the world's settings, to `deliver`.
pub(super) fn sending<R>(
    world: &World,
    alerts: &[Alert],
    deliver: impl FnOnce(&Outgoing<'_>) -> R,
) -> R {
    let settings = world.settings.current();
    let compose = |batch: &[Alert]| compose(batch, EVENTS_URL);
    deliver(&Outgoing {
        alerts,
        compose: &compose,
        settings: &settings,
    })
}
