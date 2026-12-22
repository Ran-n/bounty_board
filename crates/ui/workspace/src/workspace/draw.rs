/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:03:39.012991
+ Revised: 	2026/12/22 18:41:52.353518
*/

//! The frame drawn: the rail at the side, the header, and the open tab under it; or, while the app isn't licensed, the
//! licence screen (or Settings) under the notice of a new version.

use super::{Tray, Workspace};
use crate::{
    parts::{Offer, Progress},
    rail::{name_of, rail},
};
use bounty_board_check::{Tone, header};
use bounty_board_core::words::words;
use bounty_board_i18n::t;
use bounty_board_ui_shared::{
    Icon, Located, Palette, Role,
    controls::{Button, IconButton, Wrapped, spinner, tip},
    style::{CONTROL, ICON, SMALL, TITLE, column, row},
    theme,
};
use gpui::{
    Context, Div, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div, px,
};

impl Workspace {
    /// What the header says of the checks now.
    pub(crate) fn status(&self) -> (String, Tone) {
        let activity = self.services.data.activity();
        header::status(&activity, self.log.as_ref(), &words())
    }

    pub(crate) fn unread(&self) -> i64 {
        self.log.as_ref().map_or(0, |log| log.unread)
    }

    /// What the notice of a new version offers now, over the tabs or over the licence screen.
    pub(crate) fn offer(&self, cx: &gpui::App) -> Option<Offer> {
        self.update_notice()?.offer(cx)
    }

    fn header(&self, cx: &Context<Self>) -> Div {
        let activity = self.services.data.activity();
        let dim = theme::active(cx).fg_dim;
        let title = div()
            .flex_none()
            .text_size(px(TITLE))
            .font_weight(FontWeight::BOLD)
            .whitespace_nowrap()
            .child(name_of(self.open));
        let at_work = activity.busy().then(|| {
            let mark = spinner(ICON, dim, cx);
            div().flex_none().child(mark).located("at-work")
        });
        let check = Button::new("check-now", t("shell.check_now"))
            .primary()
            .icon(Icon::Refresh)
            .enabled(activity.may_check())
            .on_click(cx.listener(|workspace, _, _, cx| workspace.check_now(cx)));
        row()
            .flex_none()
            .w_full()
            .min_h(px(CONTROL))
            .gap(px(10.0))
            .child(title.located("title"))
            .child(div().flex_1())
            .children(at_work)
            .child(self.status_line(cx))
            // Beside Check now, whose width never changes: the status line's words come a moment after the window
            // opens and change with every check, and a notice to their left moved away from under the pointer.
            .children(self.notice(cx))
            .children(self.cancel_button(cx))
            .child(check)
            .children(self.hide_button(cx))
    }

    /// As many lines as it takes, broken between words, as Python's: in a narrow window, beside the notice of a new
    /// version, it is three.
    fn status_line(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (text, tone) = self.status();
        div()
            .id("status")
            .min_w_0()
            .text_size(px(SMALL))
            .line_height(px(SMALL * 1.3))
            .text_right()
            .text_color(tone_color(tone, theme::active(cx)))
            .child(Wrapped::new(text.clone()))
            .tooltip(tip(text))
            .located("status")
    }

    pub(super) fn notice(&self, cx: &Context<Self>) -> Option<Button> {
        let offer = self.offer(cx)?;
        let notice = Button::new("update-notice", offer.label)
            .accent()
            .icon(Icon::SystemUpdate)
            .enabled(offer.progress == Progress::Waiting)
            .on_click(cx.listener(|workspace, _, _, cx| workspace.click_update(cx)));
        Some(notice)
    }

    /// Beside the notice while the new version is downloaded, an icon alone (the header has little room): stops the
    /// download.
    pub(super) fn cancel_button(&self, cx: &Context<Self>) -> Option<IconButton> {
        self.offer(cx)
            .filter(|offer| offer.progress == Progress::Downloading)?;
        let cancel = IconButton::new("update-cancel", Icon::Close, t("common.cancel"))
            .on_click(cx.listener(|workspace, _, _, cx| workspace.cancel_update(cx)));
        Some(cancel)
    }

    /// An icon alone: a secondary action beside the main Check now.
    pub(super) fn hide_button(&self, cx: &Context<Self>) -> Option<IconButton> {
        let hide = cx.listener(|workspace, _, window: &mut Window, cx| workspace.hide(window, cx));
        (self.tray == Tray::Shown).then(|| {
            IconButton::new("hide-to-tray", Icon::SouthEast, t("shell.hide_to_tray_tip"))
                .on_click(hide)
        })
    }

    fn shell(&self, cx: &Context<Self>) -> Div {
        let tabs = self.parts.iter().flat_map(|parts| &parts.tabs);
        let tabs: Vec<_> = tabs.map(|tab| tab.id()).collect();
        let edge = theme::active(cx).outline;
        let open = self.tab().map(|tab| tab.view());
        let content = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .children(open);
        let page = column()
            .flex_1()
            .min_w_0()
            .h_full()
            .p(px(16.0))
            .gap(px(12.0))
            .child(self.header(cx))
            .child(content);
        div()
            .flex()
            .size_full()
            .child(rail(&tabs, self.open, self.unread(), cx))
            .child(div().flex_none().w(px(1.0)).h_full().bg(edge))
            .child(page)
    }
}

pub(super) fn tone_color(tone: Tone, palette: &Palette) -> Hsla {
    match tone {
        Tone::Quiet => palette.fg_dim.into(),
        Tone::Notice => palette.ink(Role::Changed).into(),
        Tone::Wrong => palette.ink(Role::Danger).into(),
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.licensed {
            self.shell(cx)
        } else {
            self.locked_frame(cx)
        }
    }
}
