/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:32.470378
+ Revised: 	2026/12/22 18:31:33.375820
*/

//! The updates: whether to look for them, the version in use and what the last check found; Check now, Release notes,
//! Skip this version and Don't skip; and, where a new version can be installed from here, Install, how far it is with
//! Cancel beside it, and Restart to update. A build from source has none of it: the version, and that `git pull` and a
//! build update it.

use crate::{Services, UpdateActions};
use bounty_board_i18n::{t, t_with};
use bounty_board_ui_shared::{
    Icon, Located, Role,
    background::{self, Job},
    controls::{Availability, Button, Switch, actions, section},
    links, messages,
    settings::{Saved, save},
    theme,
};
use bounty_board_update::{Action, Tone, UpdateStatus, notice::words};
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Entity, IntoElement, ParentElement, Render, Styled,
    Window, div,
};
use std::{convert::Infallible, sync::Arc};

const TARGET: &str = "bounty_board::update";
const CHECK_THREAD: &str = "bounty-board-update-check";

pub(crate) struct Updates {
    services: Services,
    actions: Entity<UpdateActions>,
    /// The user asked for a check, and it runs.
    checking: bool,
}

impl Updates {
    pub fn new(services: Services, actions: Entity<UpdateActions>, cx: &mut Context<Self>) -> Self {
        cx.observe(&actions, |_, _, cx| cx.notify()).detach();
        Self {
            services,
            actions,
            checking: false,
        }
    }

    /// What is known of new versions, a check of the user's own included.
    fn status(&self, cx: &App) -> UpdateStatus {
        let mut status = self.actions.read(cx).status();
        status.checking |= self.checking;
        status
    }

    /// Ask for a new version now, switch or no switch: the user asked for this one.
    pub fn check_now(&mut self, cx: &mut Context<Self>) {
        if self.checking {
            return;
        }
        if self.is_source_build(cx) {
            tracing::info!(target: TARGET, "no update check: this copy was built from source");
            return;
        }
        tracing::info!(target: TARGET, "update check requested from Settings");
        self.checking = true;
        cx.notify();
        let checker = Arc::clone(self.actions.read(cx).checker());
        background::run(
            Job::new(CHECK_THREAD),
            cx,
            move || Ok::<_, Infallible>(checker.check()),
            |updates, checked, cx| {
                updates.checking = false;
                if checked.is_err() {
                    messages::error(t("failure.bug"), cx); // why the feeds didn't answer is in the status
                }
                updates.changed(cx);
            },
        );
    }

    /// Have the header follow.
    fn changed(&self, cx: &mut Context<Self>) {
        cx.notify();
        self.actions.update(cx, UpdateActions::look_again);
    }

    /// Say no more of `version`, or of nothing again when it is empty.
    pub fn skip(&mut self, version: &str, cx: &mut Context<Self>) {
        if version.is_empty() {
            tracing::info!(target: TARGET, "skipped version cleared");
        } else {
            tracing::info!(target: TARGET, "version {version} skipped");
        }
        let settings = &*self.services.settings;
        let change = |settings: &mut bounty_board_settings::Settings| {
            version.clone_into(&mut settings.updates.skipped);
        };
        if save(settings, change, cx) == Saved::Yes {
            self.changed(cx);
        }
    }

    pub fn switch(&mut self, on: &bool, cx: &mut Context<Self>) {
        let settings = &*self.services.settings;
        let _told = save(settings, |settings| settings.updates.check = *on, cx);
        cx.notify();
    }

    pub fn act(&mut self, action: Action, cx: &mut Context<Self>) {
        self.actions
            .update(cx, |actions, cx| actions.act(action, cx));
    }

    fn is_source_build(&self, cx: &App) -> bool {
        self.actions.read(cx).is_source_build()
    }

    /// The version in use.
    pub fn running<'a>(&self, cx: &'a App) -> &'a str {
        self.actions.read(cx).checker().current_version()
    }

    fn version(&self, cx: &App) -> String {
        t_with(
            "settings.updates.version",
            &[("version", &self.running(cx))],
        )
    }

    /// The last check's outcome.
    fn result(&self, status: &UpdateStatus, cx: &App) -> (String, Tone) {
        let checker = self.actions.read(cx).checker();
        words().result(status, checker.current_version(), self.services.clock.now())
    }

    fn primary(&self, cx: &Context<Self>) -> Option<Div> {
        let actions = self.actions.read(cx);
        let primary = actions.primary()?;
        let cancel = actions.cancellable().then(|| self.cancel_button(cx));
        let action = primary.action;
        let icon = match action {
            Action::Restart => Icon::RestartAlt,
            Action::Install | Action::Wait => Icon::Download,
        };
        let button = Button::new("updates-primary", primary.label)
            .primary()
            .icon(icon)
            .enabled(action != Action::Wait)
            .on_click(cx.listener(move |this, _, _, cx| this.act(action, cx)));
        Some(div().flex().gap_2().child(button).children(cancel))
    }

    /// Beside the progress while the new version is downloaded: stops the download.
    fn cancel_button(&self, cx: &Context<Self>) -> Button {
        Button::new("updates-cancel", t("common.cancel"))
            .quiet()
            .icon(Icon::Close)
            .on_click(cx.listener(|this, _, _, cx| this.cancel(cx)))
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.actions.update(cx, UpdateActions::cancel);
    }

    fn button(&self, offered: &Offered, cx: &Context<Self>) -> Button {
        let (id, icon) = offered.look();
        let button = Button::new(id, offered.label()).icon(icon);
        match offered {
            Offered::Check(free) => button
                .enabled(*free)
                .on_click(cx.listener(|this, _, _, cx| this.check_now(cx))),
            Offered::Notes(page) => {
                let (browsers, page) = (Arc::clone(&self.services.browsers), page.clone());
                let open = move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                    links::open(&browsers, &page, cx);
                };
                button.quiet().on_click(open)
            }
            Offered::Skip(version) => {
                let version = version.clone();
                let skip = cx.listener(move |this, _, _, cx| this.skip(&version, cx));
                button.quiet().on_click(skip)
            }
        }
    }
}

/// A button of the section's last row.
enum Offered {
    /// Check now, unless a check runs.
    Check(Availability),
    /// The release's page.
    Notes(String),
    /// Say no more of this version; or of the skipped one again, when it names none.
    Skip(String),
}

impl Offered {
    fn all(status: &UpdateStatus) -> Vec<Self> {
        let mut all = vec![Self::Check((!status.checking).into())];
        if let Some(latest) = status.latest.as_ref().filter(|_| status.newer) {
            all.push(Self::Notes(latest.page_url.clone()));
        }
        if let Some(offered) = &status.offered {
            all.push(Self::Skip(offered.version.to_string()));
        } else if status.skipped() {
            all.push(Self::Skip(String::new()));
        }
        all
    }

    fn label(&self) -> String {
        t(match self {
            Self::Check(_) => "settings.updates.check_now",
            Self::Notes(_) => "settings.updates.notes",
            Self::Skip(version) if version.is_empty() => "settings.updates.unskip",
            Self::Skip(_) => "settings.updates.skip",
        })
    }

    fn look(&self) -> (&'static str, Icon) {
        match self {
            Self::Check(_) => ("updates-check", Icon::Refresh),
            Self::Notes(_) => ("updates-notes", Icon::OpenInNew),
            Self::Skip(version) if version.is_empty() => ("updates-unskip", Icon::Undo),
            Self::Skip(_) => ("updates-skip", Icon::SkipNext),
        }
    }
}

fn line(name: &'static str, (text, tone): (String, Tone), cx: &App) -> impl IntoElement + use<> {
    let palette = theme::active(cx);
    let color = match tone {
        Tone::Quiet => palette.fg_dim,
        Tone::News => palette.ink(Role::Accent),
        Tone::Wrong => palette.ink(Role::Danger),
    };
    div().text_color(color).child(text).located(name)
}

/// What a build from source says instead of the controls.
fn how_to_update_from_source() -> String {
    t("settings.updates.from_source")
}

impl Updates {
    fn source_build_drawn(&self, cx: &Context<Self>) -> AnyElement {
        section(&t("settings.updates.title"), None, cx)
            .child(div().child(self.version(cx)))
            .child(
                div()
                    .child(how_to_update_from_source())
                    .located("updates-from-source"),
            )
            .located("settings-updates")
            .into_any_element()
    }
}

impl Render for Updates {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.is_source_build(cx) {
            return self.source_build_drawn(cx);
        }
        let status = self.status(cx);
        let actions_of = self.actions.read(cx);
        let install = words().install_line(&actions_of.state());
        let on = self.services.settings.current().updates.check;
        let switch = Switch::new("updates-switch", t("settings.updates.check"), on)
            .on_change(cx.listener(|this, on, _, cx| this.switch(on, cx)));
        let offered = Offered::all(&status);
        let buttons = offered
            .iter()
            .map(|one| self.button(one, cx).into_any_element());
        let buttons = actions(buttons.collect::<Vec<_>>());
        section(
            &t("settings.updates.title"),
            Some(t("settings.updates.note")),
            cx,
        )
        .child(div().flex().child(switch))
        .child(div().child(self.version(cx)))
        .child(line("updates-result", self.result(&status, cx), cx))
        .children(self.primary(cx))
        .children(install.map(|said| line("updates-install", said, cx)))
        .child(buttons)
        .located("settings-updates")
        .into_any_element()
    }
}

#[cfg(feature = "test-driver")]
impl Updates {
    pub fn told(&self, cx: &App) -> serde_json::Value {
        let status = self.status(cx);
        let actions = self.actions.read(cx);
        if actions.is_source_build() {
            return serde_json::json!({
                "version": self.version(cx), "restarting": false, "buttons": [], "checking": status.checking,
                "result": [how_to_update_from_source(), "Quiet"], "primary": null, "install": null, "from_source": true,
                "cancel": false,
            });
        }
        let said = |(text, tone): (String, Tone)| serde_json::json!([text, format!("{tone:?}")]);
        let primary = actions
            .primary()
            .map(|primary| (primary.label, primary.action));
        serde_json::json!({
            "version": self.version(cx), "restarting": actions.is_restarting(),
            "buttons": Offered::all(&status).iter().map(Offered::label).collect::<Vec<_>>(),
            "result": said(self.result(&status, cx)), "checking": status.checking,
            "primary": primary.map(|(label, action)| (label, format!("{action:?}"))),
            "cancel": actions.cancellable(),
            "install": words().install_line(&actions.state()).map(said), "from_source": false,
        })
    }
}
