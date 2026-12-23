/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:09.407728
+ Revised: 	2026/12/21 05:08:37.422021
*/

//! How the tab looks: the filters, the count, and under them the cards by month.

use crate::TournamentsTab;
use bounty_board_check::{MonthRow, month_title};
use bounty_board_core::option_filter::Toggle;
use bounty_board_events::tournament_list::DISTANCES;
use bounty_board_i18n::{label, t, t_with, tn};
use bounty_board_settings::home_of;
use bounty_board_ui_shared::{
    Icon, Located,
    controls::{
        Button, CardList, Chip, ChipFilter, Choice, Dropdown, PlayerFilterWords, Switch,
        empty_state, loading_state, player_filter, section_title,
    },
    fields::search_field,
    style::{column, note, row},
};
use gpui::{
    AnyElement, App, Context, Div, Entity, IntoElement, ParentElement, Render, Styled, Window, div,
    px,
};

/// The room between the filters, and between cards.
const GAP: f32 = 10.0;
/// The least the search box is wide; what is beside it goes to another line before it gets smaller.
const SEARCH: f32 = 220.0;
const DISTANCE_WIDTH: f32 = 170.0;
const GOING_WIDTH: f32 = 240.0;

impl TournamentsTab {
    fn first_row(&self, cx: &Context<Self>) -> Div {
        let export = Button::new("tournaments-export", t("tournaments.export"))
            .quiet()
            .icon(Icon::CalendarMonth)
            .on_click(cx.listener(|tab, _, _, cx| tab.export(tab.shown.to_vec(), cx)));
        row()
            .flex_wrap()
            .gap(px(8.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(SEARCH))
                    .child(search_field(&self.search, t("tournaments.search"))),
            )
            .child(self.distance(cx))
            .child(self.going(cx))
            .child(export)
    }

    /// Within how many km of home; greyed out, and saying why, while there is no home. As in Python, neither is
    /// decided before the first read: until then it works and says nothing.
    fn distance(&self, cx: &Context<Self>) -> Dropdown {
        let choices = DISTANCES.iter().map(|&km| {
            let text = if km == 0 {
                t("filter.any_distance")
            } else {
                t_with("filter.within_km", &[("km", &km)])
            };
            Choice::new(km.to_string(), text)
        });
        let home = self.distance_works();
        let dropdown = Dropdown::new(
            "tournaments-distance",
            choices.collect(),
            self.filters.distance.to_string(),
        )
        .width(DISTANCE_WIDTH)
        .enabled(home);
        let dropdown = if home {
            dropdown
        } else {
            dropdown.tooltip(t("tournaments.distance_needs_home"))
        };
        dropdown.on_pick(cx.listener(|tab, key: &str, _, cx| {
            let km = key.parse().unwrap_or(0);
            tab.change(|filters| filters.distance = km, cx);
        }))
    }

    /// Whether the distance can be picked: there is a home, or the first read hasn't told yet.
    pub(crate) fn distance_works(&self) -> bool {
        !self.loader.loaded() || home_of(&self.services.settings.current()).is_some()
    }

    /// Only the tournaments somebody, or one player, is going to. Greyed out, and saying why, when nobody is saved;
    /// as in Python, not before the first read tells who is.
    fn going(&self, cx: &Context<Self>) -> Dropdown {
        let words = PlayerFilterWords {
            everything: t("going.filter.all"),
            anyone: t("going.filter.anyone"),
            tooltip: t("going.filter.tip"),
            needs_players: t("going.filter.needs_players"),
        };
        let filter = &self.filters.going;
        let dropdown = if self.loader.loaded() {
            player_filter("tournaments-going", filter, words)
        } else {
            let options = filter.options(&words.everything, &words.anyone);
            let choices = options
                .into_iter()
                .map(|(key, text)| Choice::new(key, text));
            Dropdown::new(
                "tournaments-going",
                choices.collect(),
                filter.value().to_owned(),
            )
        };
        dropdown
            .width(GOING_WIDTH)
            .on_pick(cx.listener(|tab, key: &str, _, cx| {
                let key = key.to_owned();
                tab.change(|filters| filters.going.pick(&key), cx);
            }))
    }

    /// The types' and the regions' chips, once the first read tells which there are. Until then both rows are empty,
    /// as in Python, so no "All" can be clicked on an empty choice and saved over the regions followed.
    fn chip_rows(&self, cx: &Context<Self>) -> [AnyElement; 2] {
        if !self.loader.loaded() {
            return [div().into_any_element(), div().into_any_element()];
        }
        [
            self.types(cx).into_any_element(),
            self.regions(cx).into_any_element(),
        ]
    }

    fn types(&self, cx: &Context<Self>) -> ChipFilter {
        ChipFilter::new("tournaments-type", &self.filters.types, str::to_owned).on_toggle(
            cx.listener(|tab, key: &str, _, cx| {
                tab.change(|filters| filters.types.toggle(Toggle::of(key)), cx);
            }),
        )
    }

    /// "All" and a chip per region the tournaments are in.
    fn regions(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let regions = &self.filters.regions;
        let toggles = [Toggle::All].into_iter().chain(
            regions
                .offered()
                .iter()
                .map(|region| Toggle::Option(region)),
        );
        let chips = toggles.map(|toggle| {
            let text = match toggle {
                Toggle::All => t("filter.all"),
                Toggle::Option(region) => label("region", region),
            };
            let key = toggle.key().to_owned();
            Chip::new(format!("tournaments-region-{key}"), text)
                .picked(regions.is_on(toggle))
                .on_click(cx.listener(move |tab, _, _, cx| {
                    tab.change(|filters| filters.regions.toggle(Toggle::of(&key)), cx);
                }))
        });
        row()
            .flex_wrap()
            .gap(px(6.0))
            .children(chips)
            .located("tournaments-regions")
    }

    /// Past and removed ones, and how many of how many are shown.
    fn switches(&self, cx: &Context<Self>) -> Div {
        let past = Switch::new(
            "tournaments-past",
            t("filter.show_past"),
            self.filters.show_past,
        )
        .on_change(cx.listener(|tab, on: &bool, _, cx| {
            let on = *on;
            tab.change(|filters| filters.show_past = on, cx);
        }));
        let removed = Switch::new(
            "tournaments-removed",
            t("filter.show_removed"),
            self.filters.show_removed,
        )
        .on_change(cx.listener(|tab, on: &bool, _, cx| {
            let on = *on;
            tab.change(|filters| filters.show_removed = on, cx);
        }));
        let count = self
            .loader
            .loaded()
            .then(|| note(self.count_text(), cx).located("tournaments-count"));
        row()
            .flex_wrap()
            .gap(px(16.0))
            .child(past)
            .child(removed)
            .child(div().flex_1())
            .children(count)
    }

    /// "17 of 94 tournaments".
    pub(crate) fn count_text(&self) -> String {
        let total = tn(
            "count.tournaments",
            i64::try_from(self.views.len()).unwrap_or(i64::MAX),
            &[],
        );
        t_with(
            "count.of",
            &[("shown", &self.shown.len()), ("total", &total)],
        )
    }

    fn cards(&self, cx: &Context<Self>) -> AnyElement {
        if !self.loader.loaded() {
            return loading_state(cx).into_any_element();
        }
        if self.rows.is_empty() {
            let nothing = empty_state(self.nothing_shown(), Icon::InboxOutlined, cx);
            return nothing.located("tournaments-nothing").into_any_element();
        }
        let tab = cx.entity();
        let list = CardList::new("tournaments-list", &self.scroll, move |at, _, cx| {
            let shown = tab.read(cx);
            let drawn = match shown.rows.get(at) {
                Some(row) => shown.row(&tab, *row, cx),
                None => div().into_any_element(), // the list is about to be laid out anew
            };
            div().pb(px(GAP)).child(drawn).into_any_element()
        });
        list.into_any_element()
    }

    fn row(&self, tab: &Entity<Self>, row: MonthRow, cx: &App) -> AnyElement {
        match row {
            MonthRow::Title(at) => {
                let title = self.shown.get(at).map(month_title).unwrap_or_default();
                div()
                    .pt(px(8.0))
                    .child(section_title(&title, cx))
                    .into_any_element()
            }
            MonthRow::Card(at) => match self.shown.get(at) {
                Some(view) => self.card(tab, view, cx),
                None => div().into_any_element(),
            },
        }
    }

    /// What stands in for the list when no card is shown.
    pub(crate) fn nothing_shown(&self) -> String {
        if self.views.is_empty() {
            t("tournaments.empty")
        } else {
            t("tournaments.no_match")
        }
    }
}

impl Render for TournamentsTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        column()
            .size_full()
            .gap(px(GAP))
            .child(self.first_row(cx))
            .children(self.chip_rows(cx))
            .child(self.switches(cx))
            .child(self.cards(cx))
    }
}
