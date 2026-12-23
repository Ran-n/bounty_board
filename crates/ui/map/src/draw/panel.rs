/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:20.151021
+ Revised: 	2026/12/21 05:08:37.583965
*/

//! The side panel: the venues of a shared pin to pick from, a store's events (`store_panel`), or a tournament venue's
//! tournaments, each with its badges, who is going, Register and its prize table.

use crate::{MapTab, draw::PANEL_WIDTH};
use bounty_board_check::RegionalView;
use bounty_board_core::{clock::local_date, words::maps_link};
use bounty_board_i18n::{label, t, tn};
use bounty_board_map::{Entry, Ident, Marks, entries, pins::soonest_first};
use bounty_board_ui_shared::{
    Icon, Located,
    controls::{Button, IconButton, ScrollArea, SelectableText, Tile, hinted, tag},
    icon,
    style::{SMALL, TEXT, column, row},
    theme,
    tournament::{
        TournamentPanels, countdown_badge, distance_badge, event_page_button, price_badge,
    },
};
use gpui::{
    AnyElement, App, Context, Div, FontWeight, IntoElement, ParentElement, Styled, Window, div, px,
};

/// The title of a panel.
pub(super) const TITLE: f32 = 17.0;

impl MapTab {
    /// The panel open, if any: a shared pin's list first, then a store's, then a tournament venue's.
    pub(crate) fn panel(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let body = if let Some(venues) = self.chooser_venues() {
            self.chooser(&venues, cx)
        } else if let Some(store) = self.open_store().cloned() {
            self.store_panel(&store, window, cx)
        } else {
            let place = self
                .choices
                .selected
                .and_then(|id| self.shown.place_of(id))?;
            self.tournament_panel(&place.clone(), cx)
        };
        let palette = theme::active(cx);
        let scroll =
            ScrollArea::new("map-panel-scroll", &self.panel_scroll).child(body.p(px(14.0)));
        let panel = column()
            .flex_none()
            .w(px(PANEL_WIDTH))
            .h_full()
            .rounded(px(12.0))
            .bg(palette.surface)
            .border_1()
            .border_color(palette.outline)
            .overflow_hidden()
            .child(scroll)
            .located("map-panel");
        Some(panel.into_any_element())
    }

    /// The venues of the shared pin's list that are on the map, the soonest first; `None` without two of them.
    pub(crate) fn chooser_venues(&self) -> Option<Vec<Entry>> {
        let wanted = self.choices.chooser.as_ref()?;
        let marks = Marks {
            today: local_date(self.services.clock.now()),
            remind_days: self.services.settings.current().remind_days_before,
            selected: self.choices.selected,
            selected_store: self.choices.selected_store,
        };
        let all = entries(&self.shown.places, &self.shown.stores, &marks).ok()?;
        let venues: Vec<Entry> = all
            .into_iter()
            .filter(|entry| wanted.contains(&entry.ident))
            .collect();
        (venues.len() >= 2).then(|| soonest_first(venues))
    }

    fn chooser(&self, venues: &[Entry], cx: &Context<Self>) -> Div {
        let title = tn(
            "map.shared_title",
            i64::try_from(venues.len()).unwrap_or(i64::MAX),
            &[],
        );
        let close = cx.listener(|tab, _, _, cx| tab.close_chooser(cx));
        column()
            .gap(px(6.0))
            .child(header(title, close))
            .child(divider(cx))
            .children(venues.iter().map(|venue| chooser_row(venue, cx)))
    }

    fn tournament_panel(&self, place: &[RegionalView], cx: &mut Context<Self>) -> Div {
        let close = cx.listener(|tab, _, _, cx| tab.select(None, cx));
        let mut body = column().gap(px(6.0)).child(header(place[0].city(), close));
        for view in place {
            body = body.child(divider(cx)).children(self.event_block(view, cx));
        }
        body
    }

    /// One tournament of the venue.
    fn event_block(&self, view: &RegionalView, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let panels = TournamentPanels::of(&self.panels, view);
        let mut block = about(view, cx);
        block.extend(self.badges(view, cx));
        block.extend(panels.going_line(&self.players, cx));
        block.push(self.register_button(view, cx).into_any_element());
        block.push(self.tournament_buttons(view, cx).into_any_element());
        block.extend(panels.player_strip(&self.players, cx));
        block.extend(panels.prize_table(cx));
        block
    }

    /// The tournament's price, countdown and distance, in a row; `None` without any.
    fn badges(&self, view: &RegionalView, cx: &App) -> Option<AnyElement> {
        let (id, today) = (view.id, local_date(self.services.clock.now()));
        let badges: Vec<AnyElement> = [
            price_badge(&format!("tournament-{id}-price"), view.price.as_ref(), cx),
            countdown_badge(
                &format!("tournament-{id}-countdown"),
                view.days_until(today),
                cx,
            ),
            distance_badge(&format!("tournament-{id}-distance"), view.distance_km, cx),
        ]
        .into_iter()
        .flatten()
        .collect();
        (!badges.is_empty()).then(|| {
            row()
                .flex_wrap()
                .gap(px(6.0))
                .children(badges)
                .into_any_element()
        })
    }

    fn register_button(&self, view: &RegionalView, cx: &Context<Self>) -> Div {
        let (id, link) = (view.id, view.regional.link.clone());
        let register = Button::new(format!("tournament-{id}-register"), t("card.register"))
            .primary()
            .icon(Icon::OpenInNew)
            .tooltip(t("card.register_tip"))
            .on_click(cx.listener(move |tab, _, _, cx| tab.register(id, &link, cx)));
        row().child(register)
    }

    fn tournament_buttons(&self, view: &RegionalView, cx: &Context<Self>) -> Div {
        let panels = TournamentPanels::of(&self.panels, view);
        let directions = maps_link(&view.regional.venue);
        let directions = Button::new(
            format!("tournament-{}-directions", view.id),
            t("card.directions"),
        )
        .quiet()
        .icon(Icon::Directions)
        .on_click(cx.listener(move |tab, _, _, cx| tab.open(&directions, cx)));
        let page = event_page_button(
            format!("tournament-{}-page", view.id),
            &view.regional.page_url,
            &self.services.browsers,
        );
        row()
            .flex_wrap()
            .child(panels.going_button(cx))
            .child(panels.prizes_button(cx))
            .child(directions)
            .child(page)
    }
}

/// A row of the shared pin's list: the venue's glyph and words; a click opens its panel.
fn chooser_row(venue: &Entry, cx: &Context<MapTab>) -> AnyElement {
    let ident = venue.ident;
    let glyph = if venue.is_store() {
        Icon::Storefront
    } else {
        Icon::EmojiEventsOutlined
    };
    let name = match ident {
        Ident::Event(id) => format!("map-chooser-event-{id}"),
        Ident::Store(id) => format!("map-chooser-store-{id}"),
    };
    let content = row()
        .gap(px(12.0))
        .px(px(8.0))
        .py(px(8.0))
        .child(icon(glyph, 20.0, theme::active(cx).fg_dim))
        .child(
            div()
                .min_w_0()
                .text_size(px(TEXT))
                .child(venue.summary.clone()),
        );
    // A button as a whole, as Python's list tile: the keyboard reaches it too.
    Tile::new(name, content)
        .plain()
        .on_click(cx.listener(move |tab, _, _, cx| tab.select(Some(ident), cx)))
        .into_any_element()
}

/// The tournament's type, day and region, organizer and venue.
fn about(view: &RegionalView, cx: &App) -> Vec<AnyElement> {
    let (palette, id, regional) = (theme::active(cx), view.id, &view.regional);
    let kind = hinted(
        format!("tournament-{id}-type"),
        tag(view.tournament.to_uppercase(), cx),
        t("badge.tournament_type"),
    )
    .located(format!("tournament-{id}-type"));
    let when = format!(
        "{} · {}",
        regional.date_text,
        label("region", &regional.region)
    );
    let venue = SelectableText::new(format!("tournament-{id}-venue"), regional.venue.clone());
    vec![
        row().child(kind).into_any_element(),
        div()
            .text_size(px(14.0))
            .font_weight(FontWeight::SEMIBOLD)
            .child(when)
            .into_any_element(),
        div()
            .text_size(px(TEXT))
            .text_color(palette.fg_dim)
            .child(regional.organizer.clone())
            .into_any_element(),
        div()
            .text_size(px(SMALL))
            .text_color(palette.fg_dim)
            .child(venue)
            .into_any_element(),
    ]
}

/// A panel's title with its close button.
pub(super) fn header(
    title: impl Into<gpui::SharedString>,
    close: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> Div {
    let title = div()
        .flex_1()
        .min_w_0()
        .text_size(px(TITLE))
        .font_weight(FontWeight::SEMIBOLD)
        .child(title.into());
    let close = IconButton::new("map-panel-close", Icon::Close, t("common.close")).on_click(close);
    row()
        .gap(px(6.0))
        .child(title.located("map-panel-title"))
        .child(close)
}

/// The thin line between a panel's parts.
pub(super) fn divider(cx: &gpui::App) -> Div {
    div().h(px(1.0)).w_full().bg(theme::active(cx).outline)
}
