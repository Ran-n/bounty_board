/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 11:55:46.823199
+ Revised: 	2026/12/21 12:30:09.596862
*/

//! A licence revoked while the app runs ([`Twist::RevokedLater`](super::Twist::RevokedLater)): the test puts
//! [`REVOKE`] in the data folder, the licence server revokes the licence, and a day goes by, so the daily check is due
//! and finds it so. The checks look whether one is due every [`LOOK_EVERY`] instead of every ten minutes: the clock
//! stands still, and a test can't wait that long.

use bounty_board_core::{StopSignal, testing::FakeClock};
use bounty_board_licence::{
    Licence, LicenceChecks,
    testing::{CANONICAL, FakeClavren},
};
use jiff::ToSpan;
use std::{path::PathBuf, sync::Arc, time::Duration};

/// The file that has the licence revoked.
pub const REVOKE: &str = "revoke_licence";
/// How often the checks look whether one is due.
const LOOK_EVERY: Duration = Duration::from_millis(200);
/// How often the folder is looked at for [`REVOKE`].
const WATCH_EVERY: Duration = Duration::from_millis(100);

/// The daily checks of `licence`, looking whether one is due every [`LOOK_EVERY`]; stopped as the app's are.
pub fn checks(licence: &Arc<Licence>) -> Arc<LicenceChecks> {
    let stop = StopSignal::new();
    let sleeper = stop.clone();
    let wait = Box::new(move |wait: Duration| {
        sleeper.wait(wait.min(LOOK_EVERY));
    });
    Arc::new(LicenceChecks::with_wait(licence.clone(), stop, wait))
}

/// Once `asked` is there, the server revokes the licence and the clock moves a day on.
pub fn once_asked(asked: PathBuf, (server, clock): (Arc<FakeClavren>, FakeClock)) {
    let watching = std::thread::Builder::new()
        .name("bounty-board-demo-revoking".to_owned())
        .spawn(move || {
            while !asked.exists() {
                std::thread::sleep(WATCH_EVERY);
            }
            server.update_licence(CANONICAL, |licence| licence.revoked = true);
            clock.advance(25.hours());
            tracing::info!(target: "bounty_board::demo", "the licence is revoked; a day has gone by");
        });
    if let Err(error) = watching {
        tracing::error!(target: "bounty_board::demo", "the demo can't wait to revoke the licence: {error}");
    }
}
