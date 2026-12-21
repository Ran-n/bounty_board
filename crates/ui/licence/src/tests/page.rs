/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:14.128047
+ Revised: 	2026/12/20 17:09:13.057528
*/

//! The screen served on a real, cloaked window, and the states it can be found in, each by its name.

use super::made_up::{Answers, MadeUp};
use crate::LicenceScreen;
use bounty_board_licence::testing::{CANONICAL, KEY};
use bounty_board_ui_shared::{
    driver::serve,
    harness::{App, Launch},
};
use jiff::ToSpan;
use std::sync::Arc;

const STATE_ENV: &str = "BOUNTY_BOARD_TEST_LICENCE";

/// What the window is found in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// The first start on this computer.
    New,
    /// Thirty days offline.
    ToConfirm,
    /// Thirty days offline, the server holding its answer back.
    Asked,
    /// Thirty days offline, and still no internet.
    Offline,
    /// Its key is in use on another computer.
    Elsewhere,
}

impl Found {
    const ALL: [Self; 5] = [
        Self::New,
        Self::ToConfirm,
        Self::Asked,
        Self::Offline,
        Self::Elsewhere,
    ];

    fn asked_for() -> Self {
        let name = std::env::var(STATE_ENV).expect("the state the window is found in");
        let mut all = Self::ALL.into_iter();
        all.find(|found| format!("{found:?}") == name)
            .expect("a state by that name")
    }

    /// The screen in this state, in a window of its own.
    #[must_use]
    pub fn open(self) -> App {
        let launch = Launch::page("tests::page::the_page");
        App::drawn(launch.environment(STATE_ENV, format!("{self:?}")))
    }

    fn made_up(self) -> Arc<MadeUp> {
        let made_up = MadeUp::new();
        match self {
            Self::New => {}
            Self::ToConfirm | Self::Asked | Self::Offline => {
                made_up.licence.activate(KEY).expect("activates");
                made_up.world.clock.advance((31 * 24).hours());
            }
            Self::Elsewhere => made_up.world.server.update_licence(CANONICAL, |licence| {
                licence.device = Some("another".to_owned());
            }),
        }
        if self == Self::Offline {
            made_up.world.server.go_down();
        }
        if self == Self::Asked {
            made_up.answer(Answers::Held);
        }
        made_up
    }
}

#[test]
#[ignore = "the window the tests of `rendered` start"]
fn the_page() {
    serve("tests::page::the_page", |window, cx| {
        LicenceScreen::new(Found::asked_for().made_up().services(), window, cx)
    });
}
