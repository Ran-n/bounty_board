/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:15.200709
+ Revised: 	2026/12/23 15:00:13.109074
*/

//! Use case: record alerts in the notification log and deliver them on every enabled channel, batched into one
//! message per channel so a busy check doesn't fire a dozen toasts; a per-alert channel (Telegram) gets one
//! message per alert instead, alerts about a tournament page carrying its prize picture (`AlertPictures`).
//! Players with their own contacts also get the alerts about their events (`PlayerAlerts`). The channels and the
//! players' contacts are sent to side by side, each channel's own messages still in order, so a slow mail server
//! holds back no Telegram message.

use crate::alert::Alert;
use crate::batches::{Batch, BatchDelivery, Compose, Outlet, deliver};
use crate::log::{Delivery, NewNotification, Notifications};
use crate::notify::{Message, Notifier};
use crate::text::AlertText;
use bounty_board_core::clock::Clock;
use bounty_board_core::fan_out::{Plan, fan_out_all};
use bounty_board_core::store::{StoreError, UnitOfWork, UnitOfWorkFactory};
use bounty_board_settings::{Settings, SettingsRepository};
use std::convert::Infallible;
use std::sync::Arc;

const TARGET: &str = "bounty_board::dispatch";

/// What every message title starts with.
pub const APP_TITLE: &str = "Bounty Board";

/// The logged alerts and how each message went.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DispatchResult {
    pub notification_ids: Vec<i64>,
    pub deliveries: Vec<Delivery>,
}

impl DispatchResult {
    pub fn failures(&self) -> Vec<&Delivery> {
        self.deliveries.iter().filter(|d| !d.ok).collect()
    }
}

/// A test could not be sent to a player.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DispatchError {
    /// No player has that ID (deleted meanwhile): nothing was sent or logged.
    #[error("no player {0}")]
    UnknownPlayer(i64),
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Some alerts on their way out: made into messages by `compose`, with the settings in use.
pub struct Outgoing<'a> {
    pub alerts: &'a [Alert],
    pub compose: &'a Compose<'a>,
    pub settings: &'a Settings,
}

/// The players' own addresses (`PlayerAlerts`).
pub trait PlayerDelivery: Send + Sync {
    /// Delivers to every player with a contact the alerts about their events.
    fn send(&self, outgoing: &Outgoing<'_>) -> Vec<BatchDelivery>;

    /// Delivers the alerts (a test) to every contact of one player.
    fn send_test(
        &self,
        player_id: i64,
        outgoing: &Outgoing<'_>,
    ) -> Result<Vec<BatchDelivery>, DispatchError>;
}

/// Gives alerts the pictures channels show (`AlertPictures`).
pub trait PictureFinder: Send + Sync {
    fn add(&self, alerts: Vec<Alert>) -> Result<Vec<Alert>, StoreError>;
}

/// The channels and what every message needs.
pub struct DispatchSetup {
    pub notifiers: Vec<Arc<dyn Notifier>>,
    pub settings: Arc<dyn SettingsRepository>,
    pub clock: Arc<dyn Clock>,
    /// Where a message about several alerts, or one with no link of its own, points.
    pub fallback_link: String,
}

/// Logs alerts and sends them out.
pub struct Dispatcher<F> {
    uow: F,
    setup: DispatchSetup,
    players: Option<Arc<dyn PlayerDelivery>>,
    pictures: Option<Arc<dyn PictureFinder>>,
}

/// One side-by-side job: a channel, or the players' addresses.
enum Job {
    Channel(Arc<dyn Notifier>),
    Players,
}

impl<F> Dispatcher<F>
where
    F: UnitOfWorkFactory,
    F::Work: Notifications,
{
    pub fn new(uow: F, setup: DispatchSetup) -> Self {
        Self {
            uow,
            setup,
            players: None,
            pictures: None,
        }
    }

    /// The same dispatcher, sending players the alerts about their events.
    pub fn with_players(self, players: Arc<dyn PlayerDelivery>) -> Self {
        Self {
            players: Some(players),
            ..self
        }
    }

    /// The same dispatcher, giving alerts about tournament pages their prize picture.
    pub fn with_pictures(self, pictures: Arc<dyn PictureFinder>) -> Self {
        Self {
            pictures: Some(pictures),
            ..self
        }
    }

    pub fn dispatch(&self, alerts: Vec<Alert>) -> Result<DispatchResult, StoreError> {
        if alerts.is_empty() {
            return Ok(DispatchResult::default());
        }
        let ids = self.record(&alerts)?;
        let alerts = match &self.pictures {
            // They are recorded and won't be found again: without pictures is better than not at all.
            Some(pictures) => pictures.add(alerts.clone()).unwrap_or_else(|error| {
                tracing::warn!(target: TARGET, "the alerts go without pictures: {error}");
                alerts
            }),
            None => alerts,
        };
        let settings = self.setup.settings.current();
        let mut jobs: Vec<Job> = self
            .setup
            .notifiers
            .iter()
            .filter(|n| n.is_enabled(&settings))
            .map(|n| Job::Channel(Arc::clone(n)))
            .collect();
        if jobs.is_empty() {
            tracing::warn!(
                target: TARGET,
                "{} alert(s) logged but no notification channel is enabled",
                alerts.len()
            );
        }
        if self.players.is_some() {
            jobs.push(Job::Players);
        }
        let sent = self.run(jobs, &alerts, &settings);
        self.keep(&ids, &sent)
    }

    /// Runs the jobs side by side; a job that failed with a bug is logged and the others' deliveries are kept.
    fn run(&self, jobs: Vec<Job>, alerts: &[Alert], settings: &Settings) -> Vec<BatchDelivery> {
        let compose = |batch: &[Alert]| self.compose(batch);
        let outgoing = Outgoing {
            alerts,
            compose: &compose,
            settings,
        };
        let work = |job: &Job| -> Result<Vec<BatchDelivery>, Infallible> {
            Ok(match job {
                Job::Channel(notifier) => to_channel(notifier.as_ref(), &outgoing),
                Job::Players => self
                    .players
                    .as_ref()
                    .map_or_else(Vec::new, |players| players.send(&outgoing)),
            })
        };
        let plan = Plan::new(jobs.len(), "alert-channel");
        let mut sent = Vec::new();
        for outcome in fan_out_all(jobs, work, &plan) {
            match outcome.result {
                Ok(deliveries) => sent.extend(deliveries),
                // the others' messages are out already: they still get their delivery rows
                Err(failure) => tracing::error!(
                    target: TARGET,
                    "sending alerts on one channel failed: {failure:?}"
                ),
            }
        }
        sent
    }

    /// Logs a test alert and sends it to one player's own contacts only.
    pub fn test_player(&self, player_id: i64) -> Result<DispatchResult, DispatchError> {
        let test = [AlertText::shared().test()];
        let settings = self.setup.settings.current();
        let compose = |batch: &[Alert]| self.compose(batch);
        let outgoing = Outgoing {
            alerts: &test,
            compose: &compose,
            settings: &settings,
        };
        // sent before it is logged: an unknown player fails before a test with no delivery is left in the log
        let sent = match &self.players {
            Some(players) => players.send_test(player_id, &outgoing)?,
            None => Vec::new(),
        };
        let ids = self.record(&test)?;
        Ok(self.keep(&ids, &sent)?)
    }

    /// Records each delivery on the alerts it carried.
    fn keep(&self, ids: &[i64], sent: &[BatchDelivery]) -> Result<DispatchResult, StoreError> {
        let now = self.setup.clock.now();
        let mut work = self.uow.begin()?;
        for done in sent {
            for i in &done.indexes {
                work.notifications()
                    .add_delivery(ids[*i], &done.delivery, now)?;
            }
        }
        work.commit()?;
        Ok(DispatchResult {
            notification_ids: ids.to_vec(),
            deliveries: sent.iter().map(|d| d.delivery.clone()).collect(),
        })
    }

    /// Logs alerts without delivering them (used for what the first-run summary already covers).
    pub fn record(&self, alerts: &[Alert]) -> Result<Vec<i64>, StoreError> {
        if alerts.is_empty() {
            return Ok(Vec::new());
        }
        let now = self.setup.clock.now();
        let mut work = self.uow.begin()?;
        let ids = alerts
            .iter()
            .map(|alert| work.notifications().add(&to_notification(alert), now))
            .collect::<Result<Vec<_>, _>>()?;
        work.commit()?;
        // Their kinds, not their headlines: those name the shops near home, and the logs go into diagnostics.
        let kinds: Vec<&str> = alerts.iter().map(|a| a.kind.value()).collect();
        tracing::info!(
            target: TARGET,
            "logged {} alert(s): {}",
            alerts.len(),
            kinds.join(", ")
        );
        Ok(ids)
    }

    fn compose(&self, alerts: &[Alert]) -> Message {
        compose(alerts, &self.setup.fallback_link)
    }
}

fn to_channel(notifier: &dyn Notifier, outgoing: &Outgoing<'_>) -> Vec<BatchDelivery> {
    let send = |message: &Message| notifier.send(message, outgoing.settings);
    let indexes: Vec<usize> = (0..outgoing.alerts.len()).collect();
    let outlet = Outlet {
        send: &send,
        batching: notifier.batching(),
        label: notifier.channel(),
    };
    let batch = Batch {
        alerts: outgoing.alerts,
        indexes: &indexes,
        compose: outgoing.compose,
    };
    deliver(&outlet, &batch)
}

/// The message for `alerts`: one alert's own words and link, or every alert's details pointing at
/// `fallback_link`.
pub fn compose(alerts: &[Alert], fallback_link: &str) -> Message {
    if let [alert] = alerts {
        let link = if alert.link.is_empty() {
            fallback_link
        } else {
            &alert.link
        };
        return Message {
            title: format!("{APP_TITLE}: {}", alert.headline),
            headlines: vec![alert.headline.clone()],
            body: alert.detail.clone(),
            link: link.to_owned(),
            image: alert.image.clone(),
        };
    }
    let count = i64::try_from(alerts.len()).unwrap_or(i64::MAX);
    let updates = bounty_board_i18n::tn("dispatch.updates", count, &[]);
    let details: Vec<&str> = alerts.iter().map(|a| a.detail.as_str()).collect();
    let all = bounty_board_i18n::t_with("dispatch.all_events", &[("link", &fallback_link)]);
    Message {
        title: format!("{APP_TITLE}: {updates}"),
        headlines: alerts.iter().map(|a| a.headline.clone()).collect(),
        body: details.join("\n\n") + "\n\n" + &all,
        link: fallback_link.to_owned(),
        image: String::new(),
    }
}

fn to_notification(alert: &Alert) -> NewNotification {
    NewNotification {
        kind: alert.kind.value().to_owned(),
        title: alert.headline.clone(),
        body: alert.detail.clone(),
        link: alert.link.clone(),
        regional_id: alert.regional_id,
        page_url: alert.page_url.clone(),
        store_event_id: alert.store_event_id,
        product_id: alert.product_id,
    }
}
