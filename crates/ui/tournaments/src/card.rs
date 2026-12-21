/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:09.330813
+ Revised: 	2026/12/21 03:23:05.505448
*/

//! One tournament in the list: its date, place and badges, who of the saved players is going, its buttons, and the
//! panels it opens in place (the players' strip, the prizes, the change history).

use crate::{TournamentsTab, badges::role_of};
use bounty_board_check::{
    RegionalBadge, RegionalView, date_block_words, is_faded, regional_badges,
};
use bounty_board_core::words::words;
use bounty_board_i18n::{label, t};
use bounty_board_ui_shared::{
    Icon, Located,
    cards::{date_block, event_card, faded},
    controls::{Button, SelectableText, badge, hinted, role_badge, tag},
    history::history_panel,
    links,
    style::{SMALL, TEXT, column, row},
    tab::{MapTarget, Request},
    theme,
    tournament::{TournamentPanels, distance_badge, event_page_button, price_badge},
};
use gpui::{AnyElement, App, Div, Entity, FontWeight, IntoElement, ParentElement, Styled, div, px};

/// How big a card's title is.
const CITY: f32 = 16.0;

impl TournamentsTab {
    /// The card of `view`, called `tournament-<id>`; gone or over, it is faded.
    pub(crate) fn card(&self, tab: &Entity<Self>, view: &RegionalView, cx: &App) -> AnyElement {
        let name = format!("tournament-{}", view.id);
        let parts = TournamentPanels::of(&self.panels, view);
        let history = self.history_of(view.id).map(|history| {
            let panel = format!("{name}-history-panel");
            history_panel(panel.clone(), history, cx).located(panel)
        });
        let badges = row()
            .flex_wrap()
            .gap(px(6.0))
            .children(self.badges(&name, view, cx));
        let body = place(&name, view, cx)
            .child(badges)
            .children(parts.going_line(&self.players, cx))
            .child(self.actions(tab, view, cx))
            .children(parts.player_strip(&self.players, cx))
            .children(parts.prize_table(cx))
            .children(history);
        let (day, month) = date_block_words(bounty_board_i18n::shared(), view);
        let card = event_card(date_block(day, month, cx), body, cx);
        let gone = is_faded(view, self.today());
        let card = if gone { faded(card) } else { card };
        card.located(name).into_any_element()
    }

    /// The history read for the card, while it is open.
    pub(crate) fn history_of(
        &self,
        regional_id: i64,
    ) -> Option<&[bounty_board_check::board::DatedChange]> {
        let open = self.open.history.contains(&regional_id);
        self.history
            .get(&regional_id)
            .filter(|_| open)
            .map(Vec::as_slice)
    }

    fn badges(&self, name: &str, view: &RegionalView, cx: &App) -> Vec<AnyElement> {
        let now = self.services.clock.now();
        let remind = self.services.settings.current().remind_days_before;
        let said = words();
        let shown = regional_badges(view, (now, self.today()), remind)
            .into_iter()
            .enumerate();
        let mut badges: Vec<AnyElement> = shown
            .map(|(at, shown)| {
                let (text, hint) = shown.words(&said);
                let drawn = match (&shown, role_of(&shown)) {
                    (RegionalBadge::Type(_), _) => tag(text, cx),
                    (_, Some(role)) => role_badge(text, role, cx),
                    (_, None) => badge(text, cx),
                };
                let id = format!("{name}-badge-{at}");
                match hint {
                    Some(hint) => hinted(id.clone(), drawn, hint)
                        .located(id)
                        .into_any_element(),
                    None => drawn.located(id).into_any_element(),
                }
            })
            .collect();
        badges.extend(price_badge(
            &format!("{name}-price"),
            view.price.as_ref(),
            cx,
        ));
        badges.extend(distance_badge(
            &format!("{name}-distance"),
            view.distance_km,
            cx,
        ));
        badges
    }

    /// Register, who's going, the map, the prizes, the calendar, the event page, and the history once it changed.
    fn actions(&self, tab: &Entity<Self>, view: &RegionalView, cx: &App) -> AnyElement {
        let (id, name) = (view.id, format!("tournament-{}", view.id));
        let parts = TournamentPanels::of(&self.panels, view);
        let browsers = &self.services.panels.browsers;
        let on_map = MapTarget::Tournament {
            id,
            located: view.coordinates.is_some(),
            address: view.regional.venue.clone(),
        };
        let map = Button::new(format!("{name}-map"), t("card.map"))
            .quiet()
            .icon(Icon::MapOutlined);
        let asks = tab.clone();
        let map = map.on_click(move |_, _, cx| {
            asks.update(cx, |_, cx| cx.emit(Request::ShowOnMap(on_map.clone())))
        });
        let calendar = Button::new(format!("{name}-calendar"), t("card.add_to_calendar"))
            .quiet()
            .icon(Icon::EventOutlined)
            .enabled(view.span.is_some());
        let (exports, one) = (tab.clone(), view.clone());
        let calendar = calendar.on_click(move |_, _, cx| {
            exports.update(cx, |tab, cx| tab.export(vec![one.clone()], cx))
        });
        row()
            .flex_wrap()
            .gap(px(2.0))
            .child(self.register_button(view, cx))
            .child(parts.going_button(cx))
            .child(map)
            .child(parts.prizes_button(cx))
            .child(calendar)
            .child(event_page_button(
                format!("{name}-page"),
                &view.regional.page_url,
                browsers,
            ))
            .children(self.history_button(tab, view))
            .into_any_element()
    }

    /// Opens the registration form, and the players' strip to copy their details from.
    fn register_button(&self, view: &RegionalView, _: &App) -> Button {
        let (id, link) = (view.id, view.regional.link.clone());
        let (browsers, panels) = (self.services.panels.browsers.clone(), self.panels.clone());
        Button::new(format!("tournament-{id}-register"), t("card.register"))
            .primary()
            .icon(Icon::OpenInNew)
            .enabled(view.removed_at.is_none())
            .tooltip(t("card.register_tip"))
            .on_click(move |_, _, cx| {
                links::open(&browsers, &link, cx);
                panels.update(cx, |panels, cx| panels.show_players(id, cx));
            })
    }

    /// "History" once the tournament changed, "Hide history" while it is shown.
    fn history_button(&self, tab: &Entity<Self>, view: &RegionalView) -> Option<Button> {
        view.last_changed_at?;
        let id = view.id;
        let words = if self.history_of(id).is_some() {
            "card.hide_history"
        } else {
            "card.history"
        };
        let toggles = tab.clone();
        let button = Button::new(format!("tournament-{id}-history"), t(words))
            .quiet()
            .icon(Icon::History);
        Some(
            button
                .on_click(move |_, _, cx| toggles.update(cx, |tab, cx| tab.toggle_history(id, cx))),
        )
    }
}

/// The city, struck through once it is gone; the date, organizer and region; the venue, to copy; and what the page
/// says of registering.
fn place(name: &str, view: &RegionalView, cx: &App) -> Div {
    let r = &view.regional;
    let dim = theme::active(cx).fg_dim;
    let city = div()
        .text_size(px(CITY))
        .font_weight(FontWeight::SEMIBOLD)
        .child(view.city());
    let city = if view.removed_at.is_some() {
        city.line_through()
    } else {
        city
    };
    let line = format!(
        "{} · {} · {}",
        r.date_text,
        r.organizer,
        label("region", &r.region)
    );
    let venue = SelectableText::new(format!("{name}-venue"), r.venue.clone());
    let note = (!r.registration_note.is_empty()).then(|| {
        div()
            .text_size(px(SMALL))
            .italic()
            .text_color(dim)
            .child(r.registration_note.clone())
    });
    column()
        .gap(px(3.0))
        .child(city)
        .child(div().text_size(px(TEXT)).text_color(dim).child(line))
        .child(div().text_size(px(TEXT)).text_color(dim).child(venue))
        .children(note)
}
