/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:10.631909
+ Revised: 	2026/12/20 11:59:38.960552
*/

//! What the list tabs filter and order with: a checklist in a dropdown, the order button and the filter by player.

use super::{
    Availability, Button, Choice, Dropdown, Emphasis, Picked, Place, Pressable,
    dropdown::{control_place, toggles},
    look, part,
    popover::{AfterPick, DropList, ListRow, Popup, Rows, letters, width_for},
    tip,
    toggles::tick_box,
};
use crate::{
    Located,
    icons::{Icon, small_icon},
    style::{CONTROL, SMALL, row},
    theme,
};
use bounty_board_check::list_controls::{ListOrder, PlayerFilter};
use bounty_board_core::option_filter::{OptionFilter, Ticked, Toggle};
use bounty_board_i18n::{shared, t, t_with};
use gpui::{
    App, Entity, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use std::{collections::HashMap, rc::Rc};

/// How wide the checklist is, unless its words need more.
const MENU_WIDTH: f32 = 280.0;

/// A filter as one compact button, "Type: All ▾", that opens a checklist with "All" and a row per option. A tick
/// doesn't close it, so several can be picked in one go.
#[derive(IntoElement)]
pub struct CheckMenu {
    id: SharedString,
    title: SharedString,
    summary: String,
    rows: Rc<[CheckRow]>,
    tooltip: Option<SharedString>,
    on_toggle: Option<Picked<str>>,
}

#[derive(Clone)]
struct CheckRow {
    key: String,
    text: SharedString,
    ticked: Ticked,
    count: Option<usize>,
}

impl CheckMenu {
    /// `title` names what is filtered ("Type"), `label` each option. A row is called `<id>-<option>`, "All"
    /// `<id>-*`.
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        filter: &OptionFilter,
        label: impl Fn(&str) -> String,
    ) -> Self {
        let checked = |toggle: Toggle<'_>, text: String| CheckRow {
            key: toggle.key().to_owned(),
            text: text.into(),
            ticked: filter.ticked(toggle),
            count: None,
        };
        let options = filter.options().iter();
        let options = options.map(|option| checked(Toggle::Option(option), label(option)));
        Self {
            id: id.into(),
            title: title.into(),
            summary: filter.summary(shared(), &label),
            rows: std::iter::once(checked(Toggle::All, t("filter.all")))
                .chain(options)
                .collect(),
            tooltip: None,
            on_toggle: None,
        }
    }

    /// How many items each option has, shown on its row.
    #[must_use]
    pub fn counts(mut self, counts: &HashMap<String, usize>) -> Self {
        let counted = self.rows.iter().map(|row| CheckRow {
            count: counts.get(&row.key).copied(),
            ..row.clone()
        });
        self.rows = counted.collect();
        self
    }

    #[must_use]
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// Given the toggle's key, for [`Toggle::of`].
    #[must_use]
    pub fn on_toggle(mut self, act: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(act));
        self
    }

    fn rows(&self) -> Rows {
        let (id, rows, picked) = (self.id.clone(), self.rows.clone(), self.rows.clone());
        let act = self.on_toggle.clone();
        let draw = move |at: usize, cx: &App| rows[at].list_row(&id, cx);
        Rows::new(self.rows.len(), draw, move |at, _, window, cx| {
            if let Some(act) = &act {
                act(&picked[at].key, window, cx);
            }
        })
    }

    fn list(&self, popup: &Entity<Popup>, control: &Place) -> DropList {
        let longest = self.rows.iter().map(|row| letters(&row.text)).max();
        DropList {
            rows: self.rows(),
            after_pick: AfterPick::Stays,
            popup: popup.clone(),
            control: control.clone(),
            head: None,
            empty: None,
            width: width_for(longest.unwrap_or(0)).max(px(MENU_WIDTH)),
        }
    }
}

impl CheckRow {
    /// Its row in the open checklist `id`.
    fn list_row(&self, id: &SharedString, cx: &App) -> ListRow {
        let palette = theme::active(cx);
        let count = self.count.map(|count| {
            let count = div()
                .flex_none()
                .text_size(px(SMALL))
                .child(count.to_string());
            count.text_color(palette.fg_dim)
        });
        let content = row()
            .w_full()
            .gap_2()
            .child(tick_box(self.ticked, Availability::Enabled, palette))
            .child(div().flex_1().min_w_0().truncate().child(self.text.clone()))
            .children(count);
        ListRow {
            name: part(id, &self.key),
            content: content.into_any_element(),
        }
    }
}

impl RenderOnce for CheckMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let popup = Popup::of(&self.id, window, cx);
        let control = control_place(&self.id, window, cx);
        let palette = theme::active(cx);
        let colors = look(Emphasis::Secondary, Availability::Enabled, palette);
        let open = popup.read(cx).open;
        let list = open.then(|| self.list(&popup, &control));
        let edge = if open {
            Some(palette.primary.into())
        } else {
            colors.edge
        };
        let says = [
            ("title", &self.title as &dyn std::fmt::Display),
            ("value", &self.summary),
        ];
        let button = Pressable::new(&self.id, Availability::Enabled)
            .on_click(Some(toggles(&popup, 0)))
            .element(window, cx)
            .flex()
            .items_center()
            .gap(px(6.0))
            .h(px(CONTROL))
            .px(px(10.0))
            .border_1()
            .border_color(edge.unwrap_or(gpui::transparent_black()))
            .whitespace_nowrap()
            .hover(move |style| style.bg(colors.hover))
            .child(small_icon(Icon::FilterList, palette.fg_dim))
            .child(t_with("filter.titled", &says))
            .child(small_icon(Icon::ArrowDropDown, palette.fg_dim))
            .child(control.tracker().inset(px(-1.0))) // with its edge
            .when_some(self.tooltip, |button, text| button.tooltip(tip(text)))
            .located(self.id);
        let list = list.map(|list| list.element(window, cx));
        div().relative().flex_none().child(button).children(list)
    }
}

/// The button that switches a list between its two orders: it shows the one in force, and its hint says which one
/// a click goes to. `section` is the part of the catalog that names them (`events`), `icon` the order's in force.
pub fn order_button(
    id: impl Into<SharedString>,
    section: &str,
    order: ListOrder,
    icon: Icon,
) -> Button {
    let (words, hint) = order_words(section, order);
    Button::new(id, words).icon(icon).tooltip(hint)
}

/// What the order button says, and its hint.
fn order_words(section: &str, order: ListOrder) -> (String, String) {
    let name = |order: &str| t(&format!("{section}.order_{order}"));
    let other = name(order.other());
    let hint = t_with(&format!("{section}.order_switch"), &[("order", &other)]);
    (name(order.current()), hint)
}

/// How a filter by player words its picks.
pub struct PlayerFilterWords {
    pub everything: String,
    pub anyone: String,
    pub tooltip: String,
    /// The hint while there is nobody to pick, when it is greyed out.
    pub needs_players: String,
}

impl PlayerFilterWords {
    /// The hint: what it filters, or why it is greyed out.
    fn hint(self, filter: &PlayerFilter) -> String {
        if filter.has_players() {
            self.tooltip
        } else {
            self.needs_players
        }
    }
}

/// The filter by player: everything, anyone, or one player. Add `.on_pick(…)`, which is given the pick as saved.
pub fn player_filter(
    id: impl Into<SharedString>,
    filter: &PlayerFilter,
    words: PlayerFilterWords,
) -> Dropdown {
    let options = filter.options(&words.everything, &words.anyone);
    let choices = options
        .into_iter()
        .map(|(key, text)| Choice::new(key, text));
    let hint = words.hint(filter);
    Dropdown::new(id, choices.collect(), filter.value().to_owned())
        .enabled(filter.has_players())
        .tooltip(hint)
}

#[cfg(test)]
mod tests {
    use super::{PlayerFilterWords, order_words};
    use bounty_board_check::list_controls::{ListOrder, PlayerFilter};
    use bounty_board_players::Player;

    #[test]
    fn test_the_button_shows_the_order_in_force_and_a_click_goes_to_the_other() {
        bounty_board_i18n::choose("en");
        let mut order = ListOrder::new(["soon", "published"], "published");
        let (words, hint) = order_words("events", order);
        assert_eq!(words, "Recently published");
        assert_eq!(hint, "Click to order by: Soon to happen");
        order.switch();
        let (words, hint) = order_words("events", order);
        assert_eq!(words, "Soon to happen");
        assert_eq!(hint, "Click to order by: Recently published");
    }

    #[test]
    fn test_greyed_out_and_says_why_without_players() {
        let words = || PlayerFilterWords {
            everything: "All".to_owned(),
            anyone: "Anyone".to_owned(),
            tooltip: "Tip".to_owned(),
            needs_players: "Sign someone in".to_owned(),
        };
        let mut filter = PlayerFilter::new("");
        filter.set_players(&[]);
        assert!(!filter.has_players());
        assert_eq!(words().hint(&filter), "Sign someone in");
        let ran = Player {
            id: Some(1),
            username: "ran".to_owned(),
            ..Player::default()
        };
        filter.set_players(&[ran]);
        assert!(filter.has_players());
        assert_eq!(words().hint(&filter), "Tip");
    }
}
