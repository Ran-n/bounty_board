/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:27.708026
+ Revised: 	2026/12/20 22:50:28.062577
*/

//! The app on this PC: the tray, start at logon, the browser links open in, its folders, the Detailed log switch and
//! Save diagnostics (one zip to attach to a problem report).

mod diagnostics;
mod logon;

use crate::{Services, layout::TEXT};
use bounty_board_core::failures::os_failure_text;
use bounty_board_i18n::{t, t_with};
use bounty_board_settings::{BrowserChoice, InstalledBrowser};
use bounty_board_ui_shared::{
    Icon, Loader, Located,
    background::{self, Failures, Job},
    controls::{Button, Choice, Dropdown, SelectableText, Switch, actions, section},
    messages,
    settings::{refusal_text, save},
    style::{SMALL, column, note, row},
    theme,
};
use gpui::{Context, Div, IntoElement, ParentElement, Render, Styled, Window, div, px};
use std::{convert::Infallible, path::PathBuf, sync::Arc};

const TARGET: &str = "bounty_board::settings";
const FOLDER_THREAD: &str = "bounty-board-open-folder";
/// The browser list's key of the Windows default, which the settings hold as nothing.
pub(crate) const DEFAULT_KEY: &str = "default";

/// One of the app's folders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Folder {
    Data,
    Logs,
}

pub(crate) struct System {
    services: Services,
    /// The browsers installed, by name, as last read.
    installed: Vec<InstalledBrowser>,
    reading: Loader<Self, (), Vec<InstalledBrowser>>,
    /// What start at logon is being changed to.
    logon: Option<bool>,
    /// The diagnostics are being written.
    saving: bool,
    /// The folders Windows was asked to show and hasn't yet.
    opening: Vec<Folder>,
}

impl System {
    pub fn new(services: Services) -> Self {
        let browsers = Arc::clone(&services.browsers);
        let reading = Loader::new(
            "the installed browsers",
            move |()| Ok::<_, Infallible>(browsers.installed()),
            |system: &mut Self, installed, cx| {
                system.installed = installed;
                cx.notify();
            },
        );
        Self {
            services,
            installed: Vec::new(),
            reading,
            logon: None,
            saving: false,
            opening: Vec::new(),
        }
    }

    pub fn show_saved(&mut self, cx: &mut Context<Self>) {
        self.reading.request((), cx);
        cx.notify();
    }

    pub fn close_to_tray(&mut self, on: &bool, cx: &mut Context<Self>) {
        let settings = &*self.services.settings;
        let _told = save(settings, |settings| settings.close_to_tray = *on, cx);
        cx.notify();
    }

    pub fn detailed_log(&mut self, on: &bool, cx: &mut Context<Self>) {
        let settings = &*self.services.settings;
        let _told = save(settings, |settings| settings.debug_log = *on, cx);
        cx.notify();
    }

    /// Links open in the browser of `key` from now on; a pick that can't be saved is told, and the list stays.
    pub fn pick_browser(&mut self, key: &str, cx: &mut Context<Self>) {
        let key = if key == DEFAULT_KEY { "" } else { key };
        if let Err(refused) = self.services.browsers.choose(key) {
            tracing::error!(target: TARGET, "choosing the browser failed: {refused}");
            messages::error(refusal_text(refused), cx);
        }
        cx.notify();
    }

    /// The key of the list's choice in force, and whether the saved browser is gone. Until the browsers are read,
    /// none is said to be.
    pub fn browser(&self) -> (String, bool) {
        let saved = &self.services.settings.current().browser;
        match BrowserChoice::of(saved, &self.installed) {
            BrowserChoice::Default => (DEFAULT_KEY.to_owned(), false),
            BrowserChoice::Picked(key) => (key.to_owned(), false),
            BrowserChoice::Missing => (DEFAULT_KEY.to_owned(), self.reading.loaded()),
        }
    }

    pub fn browsers(&self) -> Vec<Choice> {
        let default = Choice::new(DEFAULT_KEY, t("settings.system.browser_default"));
        let each = self.installed.iter();
        let each = each.map(|browser| Choice::new(browser.key.clone(), browser.name.clone()));
        std::iter::once(default).chain(each).collect()
    }

    /// Show one of the app's folders in the file manager, its button dimmed until Windows answers.
    pub fn open(&mut self, folder: Folder, cx: &mut Context<Self>) {
        if self.opening.contains(&folder) {
            return;
        }
        self.opening.push(folder);
        cx.notify();
        let path = self.folder(folder);
        let opener = Arc::clone(&self.services.opener);
        let what = format!("opening {} in Explorer", path.display());
        background::run(
            Job::new(FOLDER_THREAD).label(what).failures(Failures::Bugs),
            cx,
            move || opener.open(&path),
            move |system, opened, cx| {
                system.opening.retain(|one| *one != folder);
                cx.notify();
                let Err(failed) = opened else { return };
                let told = failed.text(|error| {
                    t_with(
                        "settings.system.folder_failed",
                        &[("error", &os_failure_text(error))],
                    )
                });
                messages::error(told, cx);
            },
        );
    }

    fn folder(&self, folder: Folder) -> PathBuf {
        let folders = &self.services.folders;
        match folder {
            Folder::Data => folders.data.clone(),
            Folder::Logs => folders.logs.clone(),
        }
    }

    fn switches(&self, cx: &Context<Self>) -> Div {
        let settings = self.services.settings.current();
        let tray = Switch::new(
            "system-close-to-tray",
            t("settings.system.close_to_tray"),
            settings.close_to_tray,
        );
        let logon = Switch::new(
            "system-start-at-logon",
            t("settings.system.start_at_logon"),
            self.logon.unwrap_or(settings.start_at_logon),
        );
        let switches = [
            tray.on_change(cx.listener(|this, on, _, cx| this.close_to_tray(on, cx))),
            logon
                .enabled(self.logon.is_none())
                .on_change(cx.listener(|this, on, _, cx| this.start_at_logon(on, cx))),
        ];
        column()
            .gap_1()
            .children(switches.map(|switch| div().flex().child(switch)))
    }

    fn browser_picker(&self, cx: &Context<Self>) -> Div {
        let (picked, missing) = self.browser();
        let pick = cx.listener(|this, key: &str, _, cx| this.pick_browser(key, cx));
        let picker = Dropdown::new("system-browser", self.browsers(), picked)
            .label(t("settings.system.browser"))
            .width(TEXT)
            .on_pick(pick);
        let gone = missing.then(|| {
            note(t("settings.system.browser_missing"), cx).located("system-browser-missing")
        });
        column().gap(px(10.0)).child(picker).children(gone)
    }

    fn data_folder(&self, cx: &Context<Self>) -> Div {
        let path = self.services.folders.data.display().to_string();
        let path = SelectableText::new("system-data-folder", path);
        let open = Button::new("system-open-data", t("settings.system.open_folder"))
            .quiet()
            .icon(Icon::FolderOpen)
            .busy(self.opening.contains(&Folder::Data))
            .on_click(cx.listener(|this, _, _, cx| this.open(Folder::Data, cx)));
        let path = div()
            .text_size(px(SMALL))
            .text_color(theme::active(cx).fg_dim)
            .child(path);
        row().gap_3().child(path.flex_1().min_w_0()).child(open)
    }

    fn detailed_log_drawn(&self, cx: &Context<Self>) -> Div {
        let on = self.services.settings.current().debug_log;
        let set_by = self.services.log_level.as_ref();
        let switch = Switch::new("system-detailed-log", t("settings.system.debug_log"), on)
            .enabled(set_by.is_none())
            .on_change(cx.listener(|this, on, _, cx| this.detailed_log(on, cx)));
        let set_by = set_by.map(|level| {
            let words = t_with("settings.system.debug_log_env", &[("value", level)]);
            note(words, cx).located("system-log-level")
        });
        column()
            .gap_1()
            .child(div().flex().child(switch))
            .children(set_by)
    }

    fn log_buttons(&self, cx: &Context<Self>) -> Div {
        let logs = Button::new("system-open-logs", t("settings.system.open_logs"))
            .quiet()
            .icon(Icon::Description)
            .busy(self.opening.contains(&Folder::Logs))
            .on_click(cx.listener(|this, _, _, cx| this.open(Folder::Logs, cx)));
        let diagnostics = t("settings.system.save_diagnostics");
        let diagnostics = Button::new("system-save-diagnostics", diagnostics)
            .quiet()
            .icon(Icon::Summarize)
            .busy(self.saving)
            .on_click(cx.listener(|this, _, _, cx| this.ask_where_to_save(cx)));
        actions([logs, diagnostics].map(IntoElement::into_any_element))
    }
}

impl Render for System {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        section(
            &t("settings.system.title"),
            Some(t("settings.system.note")),
            cx,
        )
        .child(self.switches(cx))
        .child(self.browser_picker(cx))
        .child(self.data_folder(cx))
        .child(self.detailed_log_drawn(cx))
        .child(self.log_buttons(cx))
        .located("settings-system")
    }
}

#[cfg(feature = "test-driver")]
impl System {
    pub fn told(&self) -> serde_json::Value {
        let (browser, missing) = self.browser();
        let offered: Vec<String> = self
            .browsers()
            .iter()
            .map(|choice| choice.text.to_string())
            .collect();
        serde_json::json!({
            "browser": browser, "browser_missing": missing, "browsers": offered,
            "read": self.reading.loaded(), "changing_logon": self.logon.is_some(),
            "saving_diagnostics": self.saving,
            "data_folder": self.services.folders.data.display().to_string(),
            "opening": self.opening.iter().map(|folder| format!("{folder:?}")).collect::<Vec<_>>(),
        })
    }
}
