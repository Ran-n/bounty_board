/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:17.853801
+ Revised: 	2026/12/20 17:50:18.927781
*/

//! The details of a store event as drawn. Each event's parts are called `details-<event>-…`.

use super::{
    EventDetails,
    details_parts::{changes_title, entrants, facts, heading, working},
};
use crate::{
    Located,
    cards::badges_on_panel,
    controls::{Button, SelectableText, Tile, panel},
    history::history_panel,
    icons::{Icon, icon},
    pictures::{Picture, Stage},
    style::{SMALL, TINY, column, note, row},
    theme,
};
use bounty_board_check::StoreEventView;
use bounty_board_core::pictures::ImageSource;
use bounty_board_i18n::{t, t_with};
use bounty_board_stores::{ReadProblem, StoreEventDetails, page_words};
use gpui::{AnyElement, Context, Div, IntoElement, ParentElement, Styled, div, px};

const BANNER_HEIGHT: f32 = 96.0;

impl EventDetails {
    /// What the button of the first step says now.
    fn first_step(&self, id: i64) -> (String, Icon) {
        if self.is_open(id) {
            (t("details.hide"), Icon::ExpandLess)
        } else {
            (t("details.show"), Icon::InfoOutline)
        }
    }

    /// What the button of the second step says now.
    fn second_step(&self, id: i64) -> (String, Icon) {
        if self.shows_more(id) {
            (t("details.less"), Icon::UnfoldLess)
        } else {
            (t("details.more"), Icon::UnfoldMore)
        }
    }

    /// Whether the event is being read with nothing of it to show yet.
    fn waits(&self, id: i64) -> bool {
        self.reads.is_reading(id) && self.count(id).is_none()
    }

    /// "Details", or "Hide details" once they are open.
    pub fn button(&self, view: &StoreEventView, cx: &Context<Self>) -> Button {
        let id = view.event.id;
        let (words, icon) = self.first_step(id);
        Button::new(format!("details-{id}"), words)
            .quiet()
            .icon(icon)
            .tooltip(t("details.tip"))
            .enabled(view.removed_at.is_none())
            .on_click(cx.listener(move |this, _, _, cx| this.toggle(id, cx)))
    }

    /// The open details of a card, `first` (the tab's [`habits`](super::EntryActions::habits)) at their top; nothing
    /// when they are closed.
    pub fn panel(
        &self,
        view: &StoreEventView,
        first: Option<AnyElement>,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let id = view.event.id;
        if !self.is_open(id) {
            return None;
        }
        let page = self.count(id);
        let problem = self.problem(id).map(|problem| failed(id, problem, cx));
        let read = page.map(|page| self.page(view, &page, cx));
        let drawn = panel(cx)
            .mt(px(4.0))
            .gap_2()
            .text_size(px(SMALL))
            .children(first)
            .children(problem)
            .children(self.waits(id).then(|| working(cx)))
            .children(read.into_iter().flatten());
        let drawn = drawn.located(format!("details-{id}-panel"));
        Some(drawn.into_any_element())
    }

    /// What was read: the first step, the buttons, and the second step once it is open.
    fn page(
        &self,
        view: &StoreEventView,
        page: &StoreEventDetails,
        cx: &Context<Self>,
    ) -> Vec<Div> {
        let id = view.event.id;
        let summary = page_words().summary(page);
        let standing = badges_on_panel(&format!("details-{id}-badge"), &summary.badges, cx);
        let standing = row().flex_wrap().gap(px(6.0)).children(standing);
        let head = row()
            .flex_wrap()
            .gap_x(px(16.0))
            .gap_y(px(8.0))
            .child(entrants(&summary.entrants, cx))
            .child(standing);
        let mut parts = vec![head];
        parts.extend(facts(&format!("details-{id}-fact"), &summary.facts, cx));
        parts.push(self.footer(id, page, cx));
        if self.shows_more(id) {
            parts.extend(self.more(view, page, cx));
        }
        parts
    }

    /// "More details" and "Refresh", with when it was read below them.
    fn footer(&self, id: i64, page: &StoreEventDetails, cx: &Context<Self>) -> Div {
        let (words, mark) = self.second_step(id);
        let more = Button::new(format!("details-{id}-more"), words)
            .quiet()
            .icon(mark)
            .tooltip(t("details.more_tip"))
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_more(id, cx)));
        let refresh = Button::new(format!("details-{id}-refresh"), t("details.refresh"))
            .quiet()
            .icon(Icon::Refresh)
            .tooltip(t("details.refresh_tip"))
            .busy(self.reads.is_reading(id))
            .on_click(cx.listener(move |this, _, _, cx| this.refresh(id, cx)));
        let buttons = row()
            .flex_wrap()
            .gap(px(6.0))
            .child(more)
            .child(div().flex_1())
            .child(refresh);
        // a page without a time has nothing to say under the buttons
        let read = page_words().read_at(page).map(|when| {
            let when = note(when, cx).text_size(px(TINY));
            when.located(format!("details-{id}-read"))
        });
        column().child(buttons).children(read)
    }

    /// The second step: everything else TCG+ shows.
    fn more(
        &self,
        view: &StoreEventView,
        page: &StoreEventDetails,
        cx: &Context<Self>,
    ) -> Vec<Div> {
        let id = view.event.id;
        let more = page_words().more(page);
        let mut parts = vec![div().h(px(1.0)).w_full().bg(theme::active(cx).outline)];
        if !page.banner_url.is_empty() {
            parts.push(self.banner(id, (&page.banner_url, &view.event.series), cx));
        }
        parts.extend(facts(&format!("details-{id}-more-fact"), &more.facts, cx));
        for (at, text) in more.texts.iter().enumerate() {
            let words = SelectableText::new(format!("details-{id}-text-{at}"), text.value.clone());
            parts.push(
                column()
                    .gap(px(2.0))
                    .child(heading(&text.name))
                    .child(words),
            );
        }
        if !more.changes.is_empty() {
            let logged = history_panel(format!("details-{id}-change"), &more.changes, cx);
            let title = heading(&changes_title());
            parts.push(column().child(title).child(logged));
        }
        parts
    }

    /// The event's banner: small, and enlarged in place on a click; a click on it makes it small again.
    fn banner(&self, id: i64, (url, series): (&str, &str), cx: &Context<Self>) -> Div {
        let label = t_with("picture.banner_of", &[("name", &series)]);
        let name = format!("details-{id}-banner");
        let source = |url: &str| ImageSource::Url(url.to_owned());
        if let Some(showing) = self.banner.showing(&id) {
            let close = cx.listener(|this, (): &(), _, cx| {
                this.banner.close();
                cx.notify();
            });
            let stage = Stage::new((name, label), showing, source, &self.services.browsers);
            return div().child(stage.on_close(move |window, cx| close(&(), window, cx)));
        }
        let small = Picture::new(format!("{name}-image"), &source(url), label)
            .tall(BANNER_HEIGHT)
            .labelled_outside();
        let url = url.to_owned();
        let open = cx.listener(move |this, _, _, cx| {
            this.banner.open(id, vec![url.clone()], 0);
            cx.notify();
        });
        let small = Tile::new(name, small)
            .plain()
            .tooltip(t("prizes.view_bigger"))
            .on_click(open);
        div().flex().child(small)
    }
}

/// Why the event could not be read, and "Try again".
fn failed(id: i64, problem: &ReadProblem, cx: &Context<EventDetails>) -> Div {
    let danger = theme::active(cx).red;
    let retry = Button::new(format!("details-{id}-retry"), t("details.retry"))
        .quiet()
        .icon(Icon::Refresh)
        .on_click(cx.listener(move |this, _, _, cx| this.refresh(id, cx)));
    let words = page_words().failed(problem);
    let words = SelectableText::new(format!("details-{id}-problem"), words);
    row()
        .gap(px(6.0))
        .child(icon(Icon::ErrorOutline, 16.0, danger))
        .child(div().flex_1().min_w_0().child(words))
        .child(retry)
}

/// What the details show, for the UI tests.
#[cfg(feature = "test-driver")]
impl EventDetails {
    /// The badges of the card and the open details of `view`, as a person reads them.
    pub fn told(&self, view: &StoreEventView) -> serde_json::Value {
        use serde_json::json;
        let id = view.event.id;
        let (page, words) = (self.count(id), page_words());
        let card = words.card_badges(&view.event, page.as_ref(), self.problem(id));
        let card = super::told::badges(&card);
        let reading = self.reads.is_reading(id);
        if !self.is_open(id) {
            return json!({
                "open": false, "button": self.first_step(id).0, "badges": card, "reading": reading,
            });
        }
        let more = page.as_ref().filter(|_| self.shows_more(id));
        json!({
            "open": true, "button": self.first_step(id).0, "badges": card, "reading": reading,
            "more_button": page.as_ref().map(|_| self.second_step(id).0),
            "waiting": self.waits(id).then(super::details_parts::waiting_words),
            "problem": self.problem(id).map(|problem| words.failed(problem)),
            "summary": page.as_ref().map(super::told::summary), "more": more.map(super::told::more),
            "banner": self.banner.showing(&id).is_some(),
        })
    }
}
