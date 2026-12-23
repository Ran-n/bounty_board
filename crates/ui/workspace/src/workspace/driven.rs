/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:19.731751
+ Revised: 	2026/12/22 18:30:59.433553
*/

//! The window under the UI tests: it answers their driver with what it shows, and shows what they ask for through its
//! own settings, so nothing it does later puts another theme or language back.

use super::{TARGET, Tray, Workspace};
use crate::{parts::Progress, rail::name_of, window::Opened};
use bounty_board_i18n::LANGUAGES;
use bounty_board_settings::SettingsRepository;
use bounty_board_ui_shared::{
    driver::{self, Inspect, Show},
    settings,
    tab::TabId,
    theme::{Brightness, THEMES},
};
use gpui::{App, Context, Window, px, size};
use serde_json::{Value, json};

impl Inspect for Workspace {
    fn inspect(&self, window: &Window, cx: &App) -> Value {
        let (status, tone) = self.status();
        let activity = self.services.data.activity();
        let offer = self.offer(cx);
        let busy = offer
            .as_ref()
            .map(|offer| offer.progress != Progress::Waiting);
        let offer = offer.map(|offer| offer.label);
        let dark = self.brightness(window) == Brightness::Dark;
        let tabs = self.parts.iter().flat_map(|parts| &parts.tabs);
        let tabs: Vec<_> = tabs.map(|tab| name_of(tab.id())).collect();
        json!({
            "locked": !self.licensed,
            "tab": self.open.key(),
            "tabs": tabs,
            "title": name_of(self.open),
            // what is on screen: the tabs kept out of sight behind the licence screen say nothing
            "shown": self.tab().filter(|_| self.licensed).map(|tab| tab.told(window, cx)),
            "lock": (!self.licensed).then(|| self.lock.told(window, cx)),
            "locked_page": (!self.licensed).then(|| format!("{:?}", self.locked_page)),
            "locked_settings": self.locked_settings().filter(|_| !self.licensed).map(|settings| settings.told(window, cx)),
            "header": {
                "status": status,
                "tone": format!("{tone:?}"),
                "at_work": activity.busy(),
                "may_check": activity.may_check(),
                "update": offer.as_ref().map(AsRef::<str>::as_ref),
                "update_busy": busy,
                "hides": self.tray == Tray::Shown,
            },
            "unread": self.unread(),
            "theme": self.theme_id,
            "appearance": if dark { "dark" } else { "light" },
            "language": self.language,
        })
    }
}

impl Workspace {
    /// Show what a test asks for.
    pub fn show(
        &mut self,
        asked: &Show,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let tab = asked.tab.as_deref().map(tab_called).transpose()?;
        self.pick_look(asked)?;
        if let Some(appearance) = asked.appearance {
            self.forced = Some(appearance.into());
            self.apply_theme(window, cx);
        }
        if let Some(tab) = tab {
            self.go_to(tab, cx);
        }
        if let Some(width) = asked.width {
            window.resize(size(px(width), window.viewport_size().height));
        }
        window.refresh();
        Ok(())
    }

    /// The theme and language, as the Settings tab picks them.
    fn pick_look(&self, asked: &Show) -> Result<(), String> {
        let (theme, language) = (asked.theme.as_deref(), asked.language.as_deref());
        if let Some(id) = theme.filter(|id| !THEMES.iter().any(|theme| theme.id == *id)) {
            return Err(format!("no theme is called {id}"));
        }
        if let Some(code) = language.filter(|code| !LANGUAGES.iter().any(|(it, _)| it == code)) {
            return Err(format!("no language is called {code}"));
        }
        if theme.is_none() && language.is_none() {
            return Ok(());
        }
        let repository: &dyn SettingsRepository = &*self.services.settings;
        let picked = settings::update(repository, |settings| {
            if let Some(id) = theme {
                id.clone_into(&mut settings.theme);
            }
            if let Some(code) = language {
                code.clone_into(&mut settings.language);
            }
        });
        picked.map_err(settings::refusal_text)
    }
}

fn tab_called(key: &str) -> Result<TabId, String> {
    TabId::from_key(key).ok_or_else(|| format!("no tab is called {key}"))
}

pub fn attach(opened: &Opened, cx: &mut App) {
    let shown = opened.workspace.clone();
    driver::on_show(
        move |asked, window, cx| {
            shown.update(cx, |workspace, cx| workspace.show(asked, window, cx))
        },
        cx,
    );
    let workspace = opened.workspace.clone();
    tracing::debug!(target: TARGET, "the window is driven by the tests");
    let inspect = move |window: &Window, cx: &App| workspace.read(cx).inspect(window, cx);
    driver::attach(opened.window, inspect, cx);
}
