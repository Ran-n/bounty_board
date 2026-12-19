/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:05.131100
+ Revised: 	2026/12/15 12:57:05.131100
*/

//! Start at logon kept in step with Windows (`application/startup.py`), the secret names
//! (`application/ports/settings.py`), and the fakes the crates above build their tests on.

use crate::ports::{Autostart, SecretVault, tcg_plus_account, tcg_plus_token};
use crate::repository::{LoadProblem, SettingsLocked, SettingsRepository};
use crate::startup::{StartAtLogon, StartAtLogonError, Switch};
use crate::testing::{FakeAutostart, FakeSettings, FakeVault};
use crate::writer::SaveError;
use std::{
    io,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

fn world() -> (Arc<FakeAutostart>, Arc<FakeSettings>, StartAtLogon) {
    let (autostart, settings) = (
        Arc::new(FakeAutostart::default()),
        Arc::new(FakeSettings::default()),
    );
    let logon = StartAtLogon::new(autostart.clone(), settings.clone());
    (autostart, settings, logon)
}

#[test]
fn unit_turning_start_at_logon_on_and_off_registers_and_saves_it() {
    let (autostart, settings, logon) = world();
    assert!(logon.set(Switch::On).is_ok());
    assert!(autostart.is_enabled().unwrap_or_default() && settings.current().start_at_logon);
    assert!(logon.set(false.into()).is_ok());
    assert!(!autostart.is_enabled().unwrap_or(true) && !settings.current().start_at_logon);
    assert_eq!(Switch::from(true), Switch::On);
}

#[test]
fn unit_a_refused_change_saves_nothing() {
    let (autostart, settings, logon) = world();
    autostart.fail.store(true, Ordering::Relaxed);
    let refused = logon.set(Switch::On);
    assert!(
        matches!(refused, Err(StartAtLogonError::Os(_))),
        "{refused:?}"
    );
    assert!(!settings.current().start_at_logon);
    autostart.fail.store(false, Ordering::Relaxed);
    *settings
        .problem
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some(LoadProblem::Locked);
    let locked = logon.set(Switch::On);
    assert!(
        matches!(locked, Err(StartAtLogonError::Settings(SettingsLocked))),
        "{locked:?}"
    );
    assert!(locked.is_err_and(|error| !error.to_string().is_empty()));
}

#[test]
fn unit_sync_registers_a_missing_entry_and_removes_an_unwanted_one() {
    let (autostart, settings, logon) = world();
    autostart.enabled.store(true, Ordering::Relaxed);
    assert!(logon.sync().is_ok());
    assert!(!autostart.enabled.load(Ordering::Relaxed));
    settings
        .update(&mut |s| s.start_at_logon = true)
        .unwrap_or_else(|error| panic!("{error}"));
    assert!(logon.sync().is_ok());
    assert!(autostart.enabled.load(Ordering::Relaxed));
    assert!(logon.sync().is_ok()); // already in step: nothing to do
    autostart.fail.store(true, Ordering::Relaxed);
    assert!(logon.sync().is_err());
}

#[test]
fn unit_secrets_are_named_as_the_python_app_names_them() {
    assert_eq!(
        (tcg_plus_token(4), tcg_plus_account(4)),
        (
            "tcg_plus_token_4".to_owned(),
            "tcg_plus_account_4".to_owned()
        )
    );
    let vault = FakeVault::default();
    assert_eq!(vault.set("telegram_token", "secret"), Ok(()));
    assert_eq!(vault.get("telegram_token").as_deref(), Ok("secret"));
    assert_eq!(vault.set("telegram_token", ""), Ok(()));
    assert_eq!(vault.get("telegram_token").as_deref(), Ok(""));
    vault.fail.store(true, Ordering::Relaxed);
    assert!(vault.get("x").is_err() && vault.set("x", "y").is_err());
}

#[test]
fn unit_the_fake_settings_tell_their_listeners_and_report_failed_writes() {
    let settings = FakeSettings::default();
    assert!(!settings.current().toast_enabled && settings.load_error().is_empty());
    let (heard, failed) = (
        Arc::new(AtomicBool::new(false)),
        Arc::new(Mutex::new(String::new())),
    );
    let (ears, told) = (Arc::clone(&heard), Arc::clone(&failed));
    settings.subscribe(Box::new(move |_| ears.store(true, Ordering::Relaxed)));
    settings.subscribe_write_failed(Box::new(move |error| {
        *told.lock().unwrap_or_else(PoisonError::into_inner) = error.to_string()
    }));
    settings
        .update(&mut |s| s.theme = "nord".to_owned())
        .unwrap_or_else(|error| panic!("{error}"));
    settings.fail_write(&SaveError::File(io::Error::other("disk gone")));
    assert!(heard.load(Ordering::Relaxed));
    assert_eq!(
        *failed.lock().unwrap_or_else(PoisonError::into_inner),
        "disk gone"
    );
    settings.close();
    assert!(settings.is_closed());
    *settings
        .problem
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some(LoadProblem::Reset {
        backup: "b.bad".into(),
    });
    assert!(settings.load_error().contains("b.bad"));
}
