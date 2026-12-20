/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:25:19.880121
+ Revised: 	2026/12/20 11:52:09.879625
*/

//! What runs behind the window: started once the window can be told of it, and ended in the Python app's order.

use super::Services;
use crate::shutdown::Shutdown;
use bounty_board_check::scheduler;
use bounty_board_core::store::StoreError;
use bounty_board_licence::checks;
use bounty_board_settings::SettingsRepository;
use std::sync::Arc;

const TARGET: &str = "bounty_board::startup";

/// Speak the language the settings name, now and after each change. Asked before anyone else hears of a change, so
/// the window is told when the language is already another.
pub fn follow_language(settings: &Arc<dyn SettingsRepository>) {
    bounty_board_i18n::choose(&settings.current().language);
    settings.subscribe(Box::new(|settings| {
        bounty_board_i18n::choose(&settings.language);
    }));
}

/// Start what runs on its own. A part that can't start is logged and the others do; without the scheduler there would
/// be no checks at all, so that one is an error.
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
    let cleaning = services.installs.clean_up().map(drop); // a thread that ends by itself
    logged("what earlier updates left stays", cleaning);
    Ok(())
}

fn logged(what: &str, outcome: std::io::Result<()>) {
    if let Err(error) = outcome {
        tracing::error!(target: TARGET, "{what}: {error}");
    }
}

/// Add the steps that end it all to `shutdown`: the settings last, after everything that may still change them.
pub fn hold(services: &Services, shutdown: &Shutdown) {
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
