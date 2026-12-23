/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:12:48.373515
+ Revised: 	2026/12/22 18:31:10.385791
*/

//! The window's frame served on a real, cloaked window: one page, and the states it can be in, each by its name.

use super::{
    made_up::{Licensed, World, checked, version_out, went_well},
    remembering, setup,
};
use crate::{Progress, Tray, Workspace};
use bounty_board_check::Reading;
use bounty_board_core::store::RunOutcome;
use bounty_board_settings::SettingsRepository;
use bounty_board_ui_shared::driver::{self, serve};
use gpui::{Context, Window};
use std::path::PathBuf;

/// Where the page writes what the settings hold of the Tournaments tab, in its scratch folder.
pub const SAVED: &str = "tournaments.txt";

/// And what they hold of the mail server, which a field of the Settings tab saves.
pub const MAIL_SERVER: &str = "mail-server.txt";

const STATE_ENV: &str = "BOUNTY_BOARD_TEST_SHELL";

/// What the window is found in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// Checked, two alerts unread.
    Quiet,
    /// A full check running, and a new version on its way.
    Busy,
    /// The last check failed at length, and a new version is offered.
    Trouble,
    /// As `Quiet`, in Spanish, its cross putting it into the tray.
    Tray,
    /// Not licensed; [`Found::Quiet`] otherwise.
    Locked,
    /// Not licensed, a new version offered over the licence screen, and Settings beside it.
    LockedOut,
}

impl Found {
    const ALL: [Self; 6] = [
        Self::Quiet,
        Self::Busy,
        Self::Trouble,
        Self::Tray,
        Self::Locked,
        Self::LockedOut,
    ];

    fn asked_for() -> Self {
        let name = std::env::var(STATE_ENV).expect("the state the window is found in");
        let mut all = Self::ALL.into_iter();
        all.find(|found| format!("{found:?}") == name)
            .expect("a state by that name")
    }

    /// The page in this state, in a window of its own.
    #[must_use]
    pub fn open(self) -> bounty_board_ui_shared::harness::App {
        use bounty_board_ui_shared::harness::{App, Launch};
        let launch = Launch::page("workspace::tests::pages::the_page");
        App::drawn(launch.environment(STATE_ENV, format!("{self:?}")))
    }

    fn world(self) -> World {
        let world = remembering(|settings| {
            settings.close_to_tray = self == Self::Tray;
            settings.email.smtp_host.clear();
            let language = if self == Self::Tray { "es" } else { "en" };
            language.clone_into(&mut settings.language);
        });
        let (data, offer) = (&world.data, &world.doors.offer);
        match self {
            Self::Quiet | Self::Tray => {}
            Self::Busy => {
                data.with(|model| model.activity.reading = Reading::Everything);
                *offer.borrow_mut() = Some(version_out(Progress::Downloading));
            }
            Self::Trouble => {
                data.with(|model| model.log = Ok(checked(failed())));
                *offer.borrow_mut() = Some(version_out(Progress::Waiting));
            }
            Self::Locked => data.with(|model| model.licensed = false),
            Self::LockedOut => {
                data.with(|model| model.licensed = false);
                *offer.borrow_mut() = Some(version_out(Progress::Waiting));
            }
        }
        world
    }
}

fn failed() -> RunOutcome {
    RunOutcome {
        ok: false,
        error: "The One Piece Card Game site took too long to answer, so nothing was read; the next check tries again"
            .to_owned(),
        ..went_well()
    }
}

#[test]
#[ignore = "the window the tests of `rendered` start"]
fn the_page() {
    serve("workspace::tests::pages::the_page", |window, cx| {
        let found = Found::asked_for();
        shell(&found.world(), found, window, cx)
    });
}

fn shell(
    world: &World,
    found: Found,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Workspace {
    let repository = &world.settings.0;
    bounty_board_i18n::choose(&repository.current().language);
    // The app follows the setting before the window hears of it, and so does this.
    repository.subscribe(Box::new(|settings| {
        bounty_board_i18n::choose(&settings.language);
    }));
    repository.subscribe(Box::new(|settings| {
        let home = std::env::var_os("BOUNTY_BOARD_HOME").expect("the page's scratch folder");
        let home = PathBuf::from(home);
        let query = &settings.view.regionals.query;
        for (file, saved) in [(SAVED, query), (MAIL_SERVER, &settings.email.smtp_host)] {
            std::fs::write(home.join(file), saved).expect("the folder takes a file");
        }
    }));
    let shown = cx.entity();
    driver::on_show(
        move |asked, window, cx| {
            shown.update(cx, |workspace, cx| workspace.show(asked, window, cx))
        },
        cx,
    );
    if !world.data.is_licensed() {
        license_with_the_theme(world);
    }
    let placement = repository.current().view.window.clone();
    let mut setup = setup(world, Tray::Shown);
    if found == Found::LockedOut {
        setup.make_lock = world.make_lock();
    }
    Workspace::new(setup, placement, window, cx)
}

/// The licence is found good as soon as the theme is another one: the only thing a test can do to a locked window.
fn license_with_the_theme(world: &World) {
    let data = world.data.clone();
    let repository = &world.settings.0;
    repository.subscribe(Box::new(move |settings| {
        let licensed = settings.theme == "nord";
        data.look_at_licence(if licensed {
            Licensed::Yes
        } else {
            Licensed::No
        });
    }));
}
