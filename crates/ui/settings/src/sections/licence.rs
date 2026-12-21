/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:24.194236
+ Revised: 	2026/12/20 15:58:24.194236
*/

//! The licence as Settings shows it: whether it holds and until when, and how long it works without internet.

use crate::Services;
use bounty_board_i18n::t;
use bounty_board_licence::{LicenceStatus, Standing, Tone, words::words};
use bounty_board_ui_shared::{
    Icon, Located, Role,
    controls::section,
    icons::small_icon,
    style::{SMALL, row},
    theme,
};
use gpui::{App, Div, IntoElement, ParentElement, Styled, div, px};
use jiff::Timestamp;

/// Where the licence stood when the tab was opened.
pub(crate) struct Stood {
    status: LicenceStatus,
    /// The licence server's time.
    now: Timestamp,
}

impl Stood {
    pub fn now(services: &Services) -> Self {
        Self {
            status: services.licence.status(),
            now: services.licence.server_time(),
        }
    }

    pub fn standing(&self) -> Standing {
        words().standing(&self.status, self.now)
    }
}

pub(crate) fn drawn(stood: &Stood, cx: &App) -> impl IntoElement + use<> {
    let standing = stood.standing();
    let palette = theme::active(cx);
    let headline = div().min_w_0().child(standing.headline);
    let headline = match standing.tone {
        Tone::Plain => row()
            .gap_2()
            .child(small_icon(Icon::Verified, palette.ink(Role::New)).located("licence-icon"))
            .child(headline),
        Tone::Problem => headline.text_color(palette.ink(Role::Danger)),
    };
    let offline = standing.offline.map(|(text, tone)| -> Div {
        let color = match tone {
            Tone::Plain => palette.fg_dim,
            Tone::Problem => palette.ink(Role::Danger),
        };
        div().text_size(px(SMALL)).text_color(color).child(text)
    });
    section(&t("licence.settings.title"), None, cx)
        .child(headline.located("licence-standing"))
        .children(offline)
        .located("settings-licence")
}
