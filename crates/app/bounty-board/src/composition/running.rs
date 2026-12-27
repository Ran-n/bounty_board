/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:25:19.880121
+ Revised: 	2026/12/27 12:27:42.632244
*/

//! What runs behind the window: started once the window can be told of it, and ended in the Python app's order.

use super::Services;
use crate::shutdown::{Release, Shutdown, Work, release_all};
use bounty_board_check::scheduler;
use bounty_board_core::store::StoreError;
use bounty_board_licence::checks;
use bounty_board_settings::SettingsRepository;
use bounty_board_ui_shared::background;
use bounty_board_update::UpdateWatch;
use std::{sync::Arc, time::Duration};

const TARGET: &str = "bounty_board::startup";
const EXIT: &str = "bounty_board::exit";

/// Speak the language the settings name, now and after each change; the setting "System" is the language of
/// `system` (a locale tag, `es_ES`), when given. Asked before anyone else hears of a change, so the window is told
/// when the language is already another.
pub fn follow_language(settings: &Arc<dyn SettingsRepository>, system: Option<&str>) {
    if let Some(tag) = system {
        bounty_board_i18n::configure(Some(tag).filter(|tag| !tag.is_empty()));
    }
    bounty_board_i18n::choose(&settings.current().language);
    settings.subscribe(Box::new(|settings| {
        bounty_board_i18n::choose(&settings.language);
    }));
}

/// What [`start`] starts, each part on its own: the app's use cases, or a test's stand-ins.
pub trait Starting {
    /// Bring the start-at-logon entry in line with the setting.
    fn sync_logon(&self) -> std::io::Result<()>;
    fn start_update_watch(&self) -> std::io::Result<()>;
    fn start_scheduler(&self) -> Result<(), StoreError>;
    fn start_auto_entries(&self) -> std::io::Result<()>;
    fn start_licence_checks(&self) -> std::io::Result<()>;
}

impl Starting for Services {
    fn sync_logon(&self) -> std::io::Result<()> {
        self.start_at_logon.sync()
    }
    fn start_update_watch(&self) -> std::io::Result<()> {
        self.update_watch
            .as_ref()
            .map_or(Ok(()), UpdateWatch::start)
    }
    fn start_scheduler(&self) -> Result<(), StoreError> {
        self.scheduler.start()
    }
    fn start_auto_entries(&self) -> std::io::Result<()> {
        self.auto_entries.start()
    }
    fn start_licence_checks(&self) -> std::io::Result<()> {
        self.licence_checks.start()
    }
}

/// Start what runs on its own: the logon entry, the checks for new versions, the scheduler, automatic entries, the
/// licence checks. A part that can't start is logged and the others do; without the scheduler nothing would be watched
/// at all, so that one is an error. What earlier updates left is deleted once the window said how the last one went
/// (`UpdateActions::announce_update`).
pub fn start(parts: &dyn Starting) -> Result<(), StoreError> {
    logged(
        "the start-at-logon entry could not be brought in line with the setting",
        parts.sync_logon(),
    );
    logged(
        "new versions are only looked for with Check now",
        parts.start_update_watch(),
    );
    parts.start_scheduler()?;
    logged(
        "no player will be entered by itself",
        parts.start_auto_entries(),
    );
    logged(
        "the licence won't be checked again",
        parts.start_licence_checks(),
    );
    Ok(())
}

/// Wait up to `timeout` for the saves the window started (to the vault, the database): what was typed before a quit is
/// kept. Said in the log when one is still under way after it.
pub fn finish_saves(timeout: Duration) {
    let under_way = background::saves_under_way();
    if under_way == 0 {
        return;
    }
    tracing::info!(target: EXIT, "waiting for {under_way} save(s) under way");
    if !background::finish_saves(timeout) {
        let left = background::saves_under_way();
        tracing::warn!(target: EXIT, "{left} save(s) still under way after {timeout:?}: what they were saving may be lost");
    }
}

fn logged(what: &str, outcome: std::io::Result<()>) {
    if let Err(error) = outcome {
        tracing::error!(target: TARGET, "{what}: {error}");
    }
}

/// Add the end of `services` to `shutdown`: one step, as the Python app's `Container.close` is one of its shutdown's.
pub fn hold(services: &Services, shutdown: &Shutdown) {
    let services = services.clone();
    shutdown.add("services", move || {
        close(&services);
        Ok(())
    });
}

/// Stop what works behind the window and let every resource go, in the Python app's order, each step even when one
/// before it failed (logged): first what the window was still saving, then what a lookup may be waiting on, before the
/// scheduler, and the settings last, after everything that may still change them. Safe to run more than once.
pub fn close(services: &Services) {
    let mut releases: Vec<Release<'_>> = vec![
        (
            "saves under way",
            done(|| finish_saves(scheduler::STOP_TIMEOUT)),
        ),
        (
            "sign-in window",
            done(|| services.entries.close_sign_in_window()),
        ),
    ];
    let halts = services.halts.iter();
    releases.extend(halts.map(|halt| (halt.name, done(|| (halt.run)()))));
    releases.extend([
        (
            "update checks",
            done(|| services.update_watch.iter().for_each(|watch| watch.stop())),
        ),
        (
            "scheduler",
            done(|| services.scheduler.stop(scheduler::STOP_TIMEOUT)),
        ),
        (
            "auto entries",
            done(|| services.auto_entries.stop(scheduler::STOP_TIMEOUT)),
        ),
        (
            "licence checks",
            done(|| services.licence_checks.stop(checks::STOP_TIMEOUT)),
        ),
        ("update download", done(|| services.installs.stop())),
        ("settings", done(|| services.settings.close())),
    ]);
    release_all(&releases);
}

/// `work`, as a release that can't fail.
fn done<'a>(work: impl Fn() + 'a) -> Work<'a> {
    Box::new(move || {
        work();
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::finish_saves;
    use bounty_board_core::log_capture::logs_at;
    use bounty_board_ui_shared::background::SaveUnderWay;
    use std::time::Duration;

    /// The only test of this binary that counts saves.
    #[test]
    fn lifecycle_a_save_still_under_way_when_the_wait_runs_out_is_a_warning() {
        let ((), quiet) = logs_at(tracing::Level::INFO, || finish_saves(Duration::ZERO));
        assert_eq!(quiet, "", "nothing to wait for, nothing said");
        let held = SaveUnderWay::begin();
        let ((), log) = logs_at(tracing::Level::INFO, || {
            finish_saves(Duration::from_millis(50))
        });
        assert!(log.contains("waiting for 1 save(s) under way"), "{log}");
        assert!(
            log.contains("WARN") && log.contains("1 save(s) still under way after 50ms"),
            "{log}"
        );
        let ended = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            drop(held);
        });
        let ((), log) = logs_at(tracing::Level::WARN, || {
            finish_saves(Duration::from_secs(10))
        });
        assert_eq!(log, "", "ended in time");
        ended.join().expect("no panic");
    }
}
