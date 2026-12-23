/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:09.291773
+ Revised: 	2026/12/20 15:58:09.291773
*/

//! What the Settings tab offers and what a pick does to the settings (the rules inside `ui/views/settings/` of the
//! Python app): which alerts have a switch, which regions and types are followed, the language, the browser, the home.

use crate::{
    alert_settings::AlertSettings, home::HomeLocation, ports::InstalledBrowser,
    preferences::ALL_REGIONS,
};
use bounty_board_i18n::{LANGUAGES, SYSTEM, Translator};
use jiff::civil::DateTime;

/// The region followed when the last one is taken away: none at all would mean no alert ever.
const HOME_REGION: &str = "Europe";

/// A switch of the Alerts section, in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AlertSwitch {
    NewEvents,
    NewRegionals,
    NewProducts,
    ProductReleases,
    NewStoreEvents,
    Changes,
    Removals,
    Ended,
    Reminders,
    RemindersEnteredOnly,
    RegistrationOpening,
}

impl AlertSwitch {
    pub const ALL: [Self; 11] = [
        Self::NewEvents,
        Self::NewRegionals,
        Self::NewProducts,
        Self::ProductReleases,
        Self::NewStoreEvents,
        Self::Changes,
        Self::Removals,
        Self::Ended,
        Self::Reminders,
        Self::RemindersEnteredOnly,
        Self::RegistrationOpening,
    ];

    /// Its name in `settings.json`, and in the catalog under `settings.alerts`.
    pub fn name(self) -> &'static str {
        match self {
            Self::NewEvents => "new_events",
            Self::NewRegionals => "new_regionals",
            Self::NewProducts => "new_products",
            Self::ProductReleases => "product_releases",
            Self::NewStoreEvents => "new_store_events",
            Self::Changes => "changes",
            Self::Removals => "removals",
            Self::Ended => "ended",
            Self::Reminders => "reminders",
            Self::RemindersEnteredOnly => "reminders_entered_only",
            Self::RegistrationOpening => "registration_opening",
        }
    }

    pub fn is_on(self, alerts: &AlertSettings) -> bool {
        match self {
            Self::NewEvents => alerts.new_events,
            Self::NewRegionals => alerts.new_regionals,
            Self::NewProducts => alerts.new_products,
            Self::ProductReleases => alerts.product_releases,
            Self::NewStoreEvents => alerts.new_store_events,
            Self::Changes => alerts.changes,
            Self::Removals => alerts.removals,
            Self::Ended => alerts.ended,
            Self::Reminders => alerts.reminders,
            Self::RemindersEnteredOnly => alerts.reminders_entered_only,
            Self::RegistrationOpening => alerts.registration_opening,
        }
    }

    /// The setting it turns on and off.
    pub fn setting(self, alerts: &mut AlertSettings) -> &mut bool {
        match self {
            Self::NewEvents => &mut alerts.new_events,
            Self::NewRegionals => &mut alerts.new_regionals,
            Self::NewProducts => &mut alerts.new_products,
            Self::ProductReleases => &mut alerts.product_releases,
            Self::NewStoreEvents => &mut alerts.new_store_events,
            Self::Changes => &mut alerts.changes,
            Self::Removals => &mut alerts.removals,
            Self::Ended => &mut alerts.ended,
            Self::Reminders => &mut alerts.reminders,
            Self::RemindersEnteredOnly => &mut alerts.reminders_entered_only,
            Self::RegistrationOpening => &mut alerts.registration_opening,
        }
    }
}

/// Every region is followed, whatever else is listed.
pub fn follows_every_region(regions: &[String]) -> bool {
    regions.iter().any(|region| region == ALL_REGIONS)
}

/// A click on the chip of `region` ([`ALL_REGIONS`] for the one of them all): followed when it wasn't, and the other
/// way round. Taking away the last one, or "every region", leaves Europe.
pub fn toggle_region(regions: &mut Vec<String>, region: &str) {
    if region == ALL_REGIONS {
        let next = if follows_every_region(regions) {
            HOME_REGION
        } else {
            ALL_REGIONS
        };
        *regions = vec![next.to_owned()];
        return;
    }
    toggle_choice(regions, region);
    if regions.is_empty() {
        regions.push(HOME_REGION.to_owned());
    }
}

/// A click on a chip: `option` is chosen, after the others, or no longer.
pub fn toggle_choice(chosen: &mut Vec<String>, option: &str) {
    if chosen.iter().any(|one| one == option) {
        chosen.retain(|one| one != option);
    } else {
        chosen.push(option.to_owned());
    }
}

/// The language the picker shows as chosen: [`SYSTEM`] too when the saved one isn't one the app speaks.
pub fn language_choice(saved: &str) -> &'static str {
    let known = LANGUAGES.iter().find(|(code, _)| *code == saved);
    known.map_or(SYSTEM, |(code, _)| code)
}

/// Where links open, given what is saved and what is installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserChoice<'a> {
    /// The Windows default.
    Default,
    /// This one, by its key.
    Picked(&'a str),
    /// The saved one isn't installed any more: the Windows default, until it is back.
    Missing,
}

impl<'a> BrowserChoice<'a> {
    pub fn of(saved: &'a str, installed: &[InstalledBrowser]) -> Self {
        if saved.is_empty() {
            Self::Default
        } else if installed.iter().any(|browser| browser.key == saved) {
            Self::Picked(saved)
        } else {
            Self::Missing
        }
    }
}

/// The home and its coordinates, or that there is none.
pub fn home_text(home: &HomeLocation, translator: &Translator) -> String {
    let Some((latitude, longitude)) = home.point() else {
        return translator.t("settings.home.not_set", &[]);
    };
    let decimal = |value| translator.decimal(value, 4);
    format!(
        "{} ({}; {})",
        home.label,
        decimal(latitude),
        decimal(longitude)
    )
}

/// The name the diagnostics zip is offered under, saved at `now` on the user's clock.
pub fn diagnostics_name(now: DateTime) -> String {
    let stamp = now.strftime("%Y-%m-%d_%H%M");
    format!("bounty_board-diagnostics-{stamp}.zip")
}
