/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:24.194236
+ Revised: 	2026/12/22 20:18:05.607510
*/

//! The licence as Settings shows it: whether it holds and until when, how long it works without internet, and Check
//! now, which asks the licence server off the window's thread. What it shows is read as it is drawn, so a check that
//! ends while the tab is open, the daily one or this one, shows at once.

use crate::{Services, SettingsTab};
use bounty_board_i18n::t;
use bounty_board_licence::{LicenceKind, LicenceStatus, Standing, Tone, words::words};
use bounty_board_ui_shared::{
    Icon, Located, Role,
    background::{self, Job, JobError},
    controls::{Button, section},
    icons::small_icon,
    messages,
    style::{SMALL, row},
    tab::Request,
    theme,
};
use gpui::{App, Context, Div, IntoElement, ParentElement, Styled, div, px};
use jiff::Timestamp;
use std::sync::Arc;

const TARGET: &str = "bounty_board::licence";
const CHECK_THREAD: &str = "bounty-board-licence-check";

/// Where the licence stands now.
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

    /// Whether Check now has something to confirm: a copy never activated, or whose activation was revoked (the
    /// revocation drops it), has no licence to ask about, and `Licence::check` answers without asking; the licence
    /// screen offers Check now only when it is needed too.
    pub fn checkable(&self) -> bool {
        !matches!(
            self.status.kind,
            LicenceKind::NeedsActivation | LicenceKind::Revoked
        )
    }
}

/// Whether the licence server is being asked from this section.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Asking {
    #[default]
    Nothing,
    Check,
}

impl SettingsTab {
    /// Ask the licence server whether the licence still holds; the window then follows what it says.
    pub(crate) fn check_licence(&mut self, cx: &mut Context<Self>) {
        if self.asking == Asking::Check {
            return;
        }
        tracing::info!(target: TARGET, "licence check requested from Settings");
        self.asking = Asking::Check;
        cx.notify();
        let licence = Arc::clone(&self.services.licence);
        background::run(
            Job::new(CHECK_THREAD).label("licence check"),
            cx,
            move || licence.check(),
            |tab, answer, cx| {
                tab.asking = Asking::Nothing;
                match answer {
                    Ok(status) => {
                        tracing::info!(target: TARGET, "licence checked from Settings: {}", status.kind.as_str())
                    }
                    Err(JobError::Expected(_)) => messages::error(t("licence.check_failed"), cx),
                    Err(JobError::Bug) => messages::error(t("failure.bug"), cx),
                }
                cx.emit(Request::FollowLicence);
                cx.notify();
            },
        );
    }

    /// Check now, dimmed while the server is asked; none when there is no activation to ask about.
    fn licence_button(&self, cx: &Context<Self>) -> Button {
        Button::new("licence-check", t("licence.check_now"))
            .icon(Icon::Refresh)
            .enabled(self.asking == Asking::Nothing)
            .on_click(cx.listener(|tab, _, _, cx| tab.check_licence(cx)))
    }

    pub(crate) fn licence_section(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let stood = Stood::now(&self.services);
        let check = stood
            .checkable()
            .then(|| div().flex().child(self.licence_button(cx)));
        drawn(&stood, cx)
            .children(check)
            .located("settings-licence")
    }
}

fn drawn(stood: &Stood, cx: &App) -> Div {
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
}
