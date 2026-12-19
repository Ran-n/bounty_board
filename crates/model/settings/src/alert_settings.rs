/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:03.149080
+ Revised: 	2026/12/15 12:57:03.149080
*/

//! Which alerts are sent: the kinds of tournament and event news, and the store events (how near, which stores,
//! which types).

use bounty_board_core::{
    events::REGIONAL,
    store_event_kinds::{ALL_STORE_EVENT_KINDS, alert_kind},
};
use serde::{Deserialize, Serialize};

/// TCG+ searches any radius around a point; past this one a search could outgrow the pages read per search.
pub const MAX_STORE_RADIUS_KM: i64 = 500;

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

/// Which alerts are sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one switch per kind of alert, as settings.json has them"
)]
pub struct AlertSettings {
    pub new_events: bool,
    pub new_regionals: bool,
    pub changes: bool,
    /// Events and tournaments gone before their dates were over, and cancelled store events.
    pub removals: bool,
    /// Events and tournaments gone because their dates are over: off by default, as they need nothing done.
    pub ended: bool,
    pub reminders: bool,
    /// Reminders only for the tournaments a saved player is going to and the store events a player signed in to
    /// TCG+ is entered in.
    pub reminders_entered_only: bool,
    pub registration_opening: bool,
    /// Tournament types that alert (Regional, Treasure Cup, ...); the others only show in the app.
    pub tournament_types: Vec<String>,
    pub new_store_events: bool,
    pub new_products: bool,
    /// A reminder before a product comes out, and an alert on its release day.
    pub product_releases: bool,
}

impl Default for AlertSettings {
    fn default() -> Self {
        Self {
            new_events: true,
            new_regionals: true,
            changes: true,
            removals: true,
            ended: false,
            reminders: true,
            reminders_entered_only: false,
            registration_opening: true,
            tournament_types: strings(&[REGIONAL]),
            new_store_events: true,
            new_products: true,
            product_releases: true,
        }
    }
}

/// Store events from Bandai TCG+, searched around the home location.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StoreEventSettings {
    pub enabled: bool,
    /// Events this close to home are tracked and listed; the Stores tab can list another radius for a while.
    pub radius_km: i64,
    /// Events this close to home alert; 0 = only favourite stores alert.
    pub alert_radius_km: i64,
    /// TCG+ organizer IDs whose events alert whatever the distance.
    pub favourite_stores: Vec<i64>,
    pub remind_days_before: i64,
    /// Store event types that alert (Store Tournament, Pre-release, ...), favourite stores included.
    pub alert_kinds: Vec<String>,
    /// The types the app knew when these settings were saved: a type added since then alerted under "Other"
    /// until now, so on loading it is ticked exactly when "Other" is.
    pub known_kinds: Vec<String>,
}

impl Default for StoreEventSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            radius_km: 25,
            alert_radius_km: 10,
            favourite_stores: Vec::new(),
            remind_days_before: 1,
            alert_kinds: strings(&ALL_STORE_EVENT_KINDS),
            known_kinds: strings(&ALL_STORE_EVENT_KINDS),
        }
    }
}

impl StoreEventSettings {
    /// Whether an event of type `kind` at this store, this far from home, alerts.
    pub fn alerts_for(&self, store_id: i64, distance_km: Option<f64>, kind: &str) -> bool {
        self.kind_alerts(kind) && self.near_enough(store_id, distance_km)
    }

    /// Whether events of this type alert; a type named from its own title follows "Other".
    pub fn kind_alerts(&self, kind: &str) -> bool {
        let listed = alert_kind(kind);
        self.alert_kinds.iter().any(|chosen| chosen == listed)
    }

    /// Whether the store is a favourite or within the alert radius, whatever the event type.
    pub fn near_enough(&self, store_id: i64, distance_km: Option<f64>) -> bool {
        if self.favourite_stores.contains(&store_id) {
            return true;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "a radius in km is far below 2^52"
        )]
        let radius = self.alert_radius_km as f64;
        self.alert_radius_km > 0 && distance_km.is_some_and(|distance| distance <= radius)
    }
}
