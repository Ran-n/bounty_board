/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:25:19.880121
+ Revised: 	2026/12/20 23:23:57.339480
*/

//! What runs behind the window: started once the window can be told of it, and ended in the Python app's order.

use super::Services;
use crate::shutdown::Shutdown;
use bounty_board_check::scheduler;
use bounty_board_core::store::StoreError;
use bounty_board_licence::checks;
use bounty_board_settings::SettingsRepository;
use bounty_board_ui_shared::background;
use std::{sync::Arc, time::Duration};

const TARGET: &str = "bounty_board::startup";
const EXIT: &str = "bounty_board::exit";

/// Speak the language the settings name, now and after each change. Asked before anyone else hears of a change, so
/// the window is told when the language is already another.
pub fn follow_language(settings: &Arc<dyn SettingsRepository>) {
    bounty_board_i18n::choose(&settings.current().language);
    settings.subscribe(Box::new(|settings| {
        bounty_board_i18n::choose(&settings.language);
    }));
}

/// Start what runs on its own. A part that can't start is logged and the others do; without the scheduler there would
/// be no checks at all, so that one is an error. What earlier updates left is deleted once the window said how the last
/// one went (`UpdateActions::announce_update`).
pub fn start(services: &Services) -> Result<(), StoreError> {
    let logon = services.start_at_logon.sync();
    logged(
        "the start-at-logon entry couldn't be brought in line with the setting",
        logon,
    );
    services.scheduler.start()?;
    logged(
        "no player will be entered by itself",
        services.auto_entries.start(),
    );
    logged(
        "the licence won't be checked again",
        services.licence_checks.start(),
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

/// Add the steps that end it all to `shutdown`: first what the window was still saving, the settings last, after
/// everything that may still change them.
pub fn hold(services: &Services, shutdown: &Shutdown) {
    shutdown.add("saves under way", || {
        finish_saves(scheduler::STOP_TIMEOUT);
        Ok(())
    });
    let entries = services.entries.clone();
    shutdown.add("sign-in window", move || {
        entries.close_sign_in_window();
        Ok(())
    });
    let scheduler = services.scheduler.clone();
    shutdown.add("scheduler", move || {
        scheduler.stop(scheduler::STOP_TIMEOUT);
        Ok(())
    });
    let auto_entries = services.auto_entries.clone();
    shutdown.add("auto entries", move || {
        auto_entries.stop(scheduler::STOP_TIMEOUT);
        Ok(())
    });
    let licence = services.licence_checks.clone();
    shutdown.add("licence checks", move || {
        licence.stop(checks::STOP_TIMEOUT);
        Ok(())
    });
    let installs = services.installs.clone();
    shutdown.add("update download", move || {
        installs.stop();
        Ok(())
    });
    let settings = services.settings.clone();
    shutdown.add("settings", move || {
        settings.close();
        Ok(())
    });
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
