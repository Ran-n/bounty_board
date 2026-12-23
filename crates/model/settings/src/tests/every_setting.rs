/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 21:09:14.467114
+ Revised: 	2026/12/21 21:09:14.467114
*/

//! The parity sign-off's proof that every setting of `domain/preferences.py` is written to `settings.json` and read
//! back by the next start (docs/parity.md, "Settings"). The settings are written out whole, field by field, so a field
//! added to them fails to compile here until it has a value of its own; each value differs from its default, so none
//! passes by staying as it was, but the types known when they were saved, which every
//! load sets to all the types there are.

use super::golden::fixed;
use super::json_file::{WAIT, scratch};
use crate::format::to_value;
use crate::json_file::JsonSettingsRepository;
use crate::repository::SettingsRepository;
use crate::{
    AlertSettings, EmailSettings, HomeLocation, Settings, StoreEventSettings, TelegramSettings,
    UpdateSettings,
};
use serde_json::Value;

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|one| (*one).to_owned()).collect()
}

fn alerts() -> AlertSettings {
    AlertSettings {
        new_events: false,
        new_regionals: false,
        changes: false,
        removals: false,
        ended: true,
        reminders: false,
        reminders_entered_only: true,
        registration_opening: false,
        tournament_types: strings(&["Treasure Cup"]),
        new_store_events: false,
        new_products: false,
        product_releases: false,
    }
}

fn stores() -> StoreEventSettings {
    StoreEventSettings {
        enabled: false,
        radius_km: 120,
        alert_radius_km: 0,
        favourite_stores: vec![7, 31],
        remind_days_before: 3,
        alert_kinds: strings(&["Store Championship"]),
        // not a choice: what the app knew when it saved, set to every type at each load (`format::upgraded`)
        known_kinds: StoreEventSettings::default().known_kinds,
    }
}

/// Every setting away from its default; the view state is the golden's.
fn every_one_changed() -> Settings {
    Settings {
        regions: strings(&["Oceania", "Middle East"]),
        event_keywords: strings(&["lyon"]),
        remind_days_before: 5,
        release_remind_days_before: 0,
        check_interval_hours: 6,
        registration_lead_minutes: 90,
        toast_enabled: false,
        alerts: alerts(),
        email: EmailSettings {
            enabled: true,
            sender: "me@mail.test".to_owned(),
            recipient: "you@mail.test".to_owned(),
            smtp_host: "smtp.mail.test".to_owned(),
            smtp_port: 587,
        },
        telegram: TelegramSettings {
            enabled: true,
            chat_id: "4242".to_owned(),
        },
        home: HomeLocation {
            label: "Vigo".to_owned(),
            latitude: Some(42.24),
            longitude: Some(-8.72),
        },
        stores: stores(),
        start_at_logon: true,
        close_to_tray: true,
        theme: "nord".to_owned(),
        language: "gl".to_owned(),
        browser: "FIREFOX.EXE".to_owned(),
        debug_log: true,
        updates: UpdateSettings {
            check: false,
            skipped: "0.19.0".to_owned(),
        },
        view: fixed().view,
    }
}

/// Every leaf of `changed` that is the same in `default`, by its path.
fn unchanged(path: &str, changed: &Value, default: &Value, found: &mut Vec<String>) {
    match (changed, default) {
        (Value::Object(changed), Value::Object(default)) => {
            for (key, value) in changed {
                let path = format!("{path}.{key}");
                unchanged(&path, value, &default[key], found);
            }
        }
        _ if changed == default => found.push(path.to_owned()),
        _ => {}
    }
}

#[test]
fn test_every_setting_in_the_proof_is_away_from_its_default() {
    let (mut changed, mut default) = (
        to_value(&every_one_changed()),
        to_value(&Settings::default()),
    );
    for value in [&mut changed, &mut default] {
        value.as_object_mut().expect("an object").remove("view");
    }
    let mut same = Vec::new();
    unchanged("settings", &changed, &default, &mut same);
    assert_eq!(
        same,
        ["settings.stores.known_kinds"],
        "still at their defaults"
    );
}

#[test]
fn test_every_setting_survives_a_restart() {
    let (_folder, path) = scratch();
    let written = every_one_changed();
    let repo = JsonSettingsRepository::open(&path);
    repo.update(&mut |settings| *settings = written.clone())
        .expect("the settings saved");
    assert!(repo.flush(WAIT), "written to the file");
    repo.close();
    let reopened = JsonSettingsRepository::open(&path);
    assert_eq!(reopened.load_error(), "");
    assert_eq!(*reopened.current(), written);
}
