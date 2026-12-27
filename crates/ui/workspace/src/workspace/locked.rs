/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 15:56:58.022025
+ Revised: 	2026/12/27 12:16:13.106006
*/

//! What stays reachable while the app isn't licensed: the notice of a new version above the licence screen, so a
//! locked copy can still update itself, and Settings (its looks, its language, its updates, the licence), opened from
//! a button beside the notice and left again for the licence screen.

use super::{TARGET, Workspace};
use crate::parts::{AnyTab, UpdateNotice};
use bounty_board_i18n::t;
use bounty_board_ui_shared::{
    Icon, Located,
    controls::Button,
    languages::{Shown, language_picker},
    style::{CONTROL, column, row},
    tab::Request,
};
use gpui::{
    AnyElement, AnyView, Context, Div, IntoElement, ParentElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};
use std::rc::Rc;

/// What the window shows while the app isn't licensed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum LockedPage {
    #[default]
    Licence,
    Settings,
}

impl Workspace {
    /// The notice of a new version as it is now: the tabs' header's, or the licence screen's while locked.
    pub(super) fn update_notice(&self) -> Option<Rc<dyn UpdateNotice>> {
        if self.licensed {
            self.parts.as_ref().map(|parts| Rc::clone(&parts.updates))
        } else {
            self.lock.notice()
        }
    }

    /// The Settings reachable from the licence screen.
    pub(super) fn locked_settings(&self) -> Option<&dyn AnyTab> {
        self.lock.settings()
    }

    /// Have the window act on what the Settings of the licence screen ask, as on what the tabs ask.
    pub(super) fn hear_locked_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(settings) = self.lock.settings() {
            let heard = settings.heard_by(window, cx);
            self.heard.push(heard);
        }
    }

    /// Settings, over the licence screen; read again as the tabs' one is when it is opened.
    pub(crate) fn open_locked_settings(&mut self, cx: &mut Context<Self>) {
        let Some(settings) = self.locked_settings() else {
            tracing::warn!(target: TARGET, "no Settings to open from the licence screen");
            return;
        };
        tracing::info!(target: TARGET, "Settings opened from the licence screen");
        settings.refresh(cx);
        self.locked_page = LockedPage::Settings;
        cx.notify();
    }

    /// Back to the licence screen, what was typed in Settings saved first; the keyboard goes to its key field.
    pub(crate) fn back_to_licence(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        bounty_board_ui_shared::fields::finish_editing(cx);
        self.locked_page = LockedPage::Licence;
        self.lock.focus(window, cx);
        cx.notify();
    }

    /// A key nothing took goes to the Settings shown over the licence screen; the licence screen takes its own.
    pub(super) fn hear_locked_key(&mut self, key: &gpui::Keystroke, cx: &mut Context<Self>) {
        if self.locked_page != LockedPage::Settings {
            return;
        }
        if let Some(settings) = self.locked_settings() {
            settings.on_key(key, cx);
        }
    }

    /// The new version's notice was clicked on the licence screen: install it, or the Updates section says why not.
    pub(super) fn reveal_locked_updates(&mut self, cx: &mut Context<Self>) {
        if let Some(notice) = self.lock.notice() {
            notice.reveal(cx);
        }
        self.open_locked_settings(cx);
    }

    /// What is drawn while locked: the bar of what stays reachable, over the licence screen or Settings.
    pub(super) fn locked_frame(&self, cx: &Context<Self>) -> Div {
        let shown: Option<AnyView> = match self.locked_page {
            LockedPage::Licence => Some(self.lock.view()),
            LockedPage::Settings => self.locked_settings().map(AnyTab::view),
        };
        let content = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            // Settings has the room the tabs' page gives it; the licence screen keeps its own round its card.
            .when(self.locked_page == LockedPage::Settings, |content| {
                content.p(px(16.0))
            })
            .children(shown);
        column()
            .size_full()
            .children(self.locked_bar(cx))
            .child(content)
    }

    /// The notice of a new version, the way to Settings and back, and in the corner the language, which someone may
    /// have to change to read the licence screen; nothing when none is there.
    fn locked_bar(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let notice = self.notice(cx);
        let door = self.locked_door(cx);
        // Settings, opened over the licence screen, has the language itself.
        let on_licence = self.locked_page == LockedPage::Licence;
        let language = on_licence.then(|| language_picker(&self.services.settings, Shown::Alone));
        if notice.is_none() && door.is_none() && language.is_none() {
            return None;
        }
        let bar = row()
            .flex_none()
            .w_full()
            .min_h(px(CONTROL))
            .px(px(16.0))
            .pt(px(16.0))
            .gap(px(10.0))
            .child(div().flex_1())
            .children(notice)
            .children(self.cancel_button(cx))
            .children(door)
            .children(language);
        Some(bar.located("locked-bar").into_any_element())
    }

    fn locked_door(&self, cx: &Context<Self>) -> Option<Button> {
        self.locked_settings()?;
        let door = match self.locked_page {
            LockedPage::Licence => Button::new("locked-settings", t("tab.settings"))
                .icon(Icon::SettingsOutlined)
                .on_click(cx.listener(|workspace, _, _, cx| workspace.open_locked_settings(cx))),
            LockedPage::Settings => Button::new("locked-back", t("licence.back"))
                .icon(Icon::ArrowBack)
                .on_click(
                    cx.listener(|workspace, _, window, cx| workspace.back_to_licence(window, cx)),
                ),
        };
        Some(door)
    }
}

/// What the Settings of the licence screen may ask of the window: its updates, and to follow the licence. The map and
/// the checks wait behind the licence screen with the tabs.
pub(super) fn may_ask(asked: &Request) -> bool {
    matches!(
        asked,
        Request::OpenUpdates | Request::FollowLicence | Request::RefreshHeader
    )
}
