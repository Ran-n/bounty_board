/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:10.546888
+ Revised: 	2026/12/27 12:16:12.440528
*/

//! One of several choices, in a list that opens; a long list can be searched.

use super::{
    Availability, BoxLook, Click, Picked, Place, Pressable, box_look, part,
    popover::{AfterPick, DropList, ListRow, Popup, Rows, is_cut, letters, width_for},
    tip,
};
use crate::{
    Located,
    fields::TextField,
    flags::flag_image,
    icons::{Icon, small_icon},
    languages::language_flag,
    style::{CONTROL, ICON, SMALL, column, row},
    theme,
};
use bounty_board_core::text::casefold;
use gpui::{
    AnyElement, App, Entity, Hsla, InteractiveElement, IntoElement, ParentElement, Pixels,
    RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};
use std::rc::Rc;

/// What can be picked: the key it is saved by and what it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub key: SharedString,
    pub text: SharedString,
    /// Said beside it, dimmer (a dialling code, a count).
    pub note: Option<SharedString>,
    pub mark: Option<Mark>,
}

/// What is drawn before a choice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mark {
    Icon(Icon),
    /// A country's code.
    Flag(SharedString),
    /// A language's code: its flag.
    Language(SharedString),
}

impl Choice {
    pub fn new(key: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            text: text.into(),
            note: None,
            mark: None,
        }
    }

    #[must_use]
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: Icon) -> Self {
        self.mark = Some(Mark::Icon(icon));
        self
    }

    /// The flag of the country `code`.
    #[must_use]
    pub fn flag(mut self, code: impl Into<SharedString>) -> Self {
        self.mark = Some(Mark::Flag(code.into()));
        self
    }

    /// The flag of the language `code`.
    #[must_use]
    pub fn language(mut self, code: impl Into<SharedString>) -> Self {
        self.mark = Some(Mark::Language(code.into()));
        self
    }

    /// How much room it takes in an open list, in letters.
    fn letters(&self) -> usize {
        letters(&self.text) + self.note.as_ref().map_or(0, |note| letters(note))
    }

    fn drawn_mark(&self, color: Hsla, cx: &App) -> Option<AnyElement> {
        Some(match self.mark.as_ref()? {
            Mark::Icon(icon) => small_icon(*icon, color).into_any_element(),
            Mark::Flag(code) => flag_image(code, cx).into_any_element(),
            Mark::Language(code) => language_flag(code, cx).into_any_element(),
        })
    }
}

impl Choice {
    /// Its row in the open list of the dropdown `id`, where `picked` is in force.
    fn list_row(&self, (id, picked): (&SharedString, &SharedString), cx: &App) -> ListRow {
        let palette = theme::active(cx);
        let name = part(id, &self.key);
        let check = if self.key == *picked {
            Some(small_icon(Icon::Check, palette.primary))
        } else {
            // Its room, or the notes of the other rows would stand further right than the picked one's.
            self.note
                .is_some()
                .then(|| div().flex_none().size(px(ICON)))
        };
        let note = self.note.clone().map(|note| {
            let dim = palette.fg_dim;
            div()
                .flex_none()
                .text_size(px(SMALL))
                .text_color(dim)
                .child(note)
                .located(part(&name, "note"))
        });
        let text = div()
            .id("text")
            .flex_1()
            .min_w_0()
            .truncate()
            .child(self.text.clone())
            .when(is_cut(self.letters()), |text| {
                text.tooltip(tip(self.text.clone()))
            });
        let content = row()
            .w_full()
            .gap_2()
            .children(self.drawn_mark(palette.fg_dim.into(), cx))
            .child(text)
            .children(note)
            .children(check);
        ListRow {
            name,
            content: content.into_any_element(),
        }
    }
}

/// Whether a search finds a choice.
type Finds = Rc<dyn Fn(&str, &Choice) -> bool>;

#[derive(IntoElement)]
pub struct Dropdown {
    id: SharedString,
    choices: Vec<Choice>,
    picked: SharedString,
    label: Option<SharedString>,
    availability: Availability,
    tooltip: Option<SharedString>,
    width: Option<f32>,
    search: Option<(SharedString, Finds)>,
    search_hint: SharedString,
    face: Face,
    on_pick: Option<Picked<str>>,
}

/// How big the closed control is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Face {
    /// As tall as a field, beside fields and buttons.
    #[default]
    Full,
    /// As tall as a chip, in small print: among chips, or in a card's row.
    Compact,
    /// As tall as a field, with the mark of what is picked and nothing else.
    Mark,
}

impl Dropdown {
    /// `picked` is the key of the choice in force; in the open list each is called `<id>-<key>`.
    pub fn new(
        id: impl Into<SharedString>,
        choices: Vec<Choice>,
        picked: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            choices,
            picked: picked.into(),
            label: None,
            availability: Availability::Enabled,
            tooltip: None,
            width: None,
            search: None,
            search_hint: SharedString::default(),
            face: Face::Full,
            on_pick: None,
        }
    }

    /// As tall as a chip, in small print: for a row of chips or a card.
    #[must_use]
    pub fn compact(mut self) -> Self {
        self.face = Face::Compact;
        self
    }

    /// Only the mark of what is picked, without its words or the arrow; the tooltip has to say them.
    #[must_use]
    pub fn mark_alone(mut self) -> Self {
        self.face = Face::Mark;
        self
    }

    /// What it is about, over it.
    #[must_use]
    pub fn label(mut self, text: impl Into<SharedString>) -> Self {
        self.label = Some(text.into());
        self
    }

    #[must_use]
    pub fn enabled(mut self, availability: impl Into<Availability>) -> Self {
        self.availability = availability.into();
        self
    }

    #[must_use]
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// This wide, whatever it says; else as wide as what is picked.
    #[must_use]
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Search the list by what its choices say; `empty` is said when nothing matches.
    #[must_use]
    pub fn searchable(self, empty: impl Into<SharedString>) -> Self {
        self.searched_by(empty, |query, choice| {
            let query = casefold(query.trim());
            let note = choice.note.as_ref().map_or("", AsRef::as_ref);
            let texts = [choice.text.as_ref(), note];
            texts.iter().any(|text| casefold(text).contains(&query))
        })
    }

    /// Search the list by a rule of its own (a country by its name in another language).
    #[must_use]
    pub fn searched_by(
        mut self,
        empty: impl Into<SharedString>,
        finds: impl Fn(&str, &Choice) -> bool + 'static,
    ) -> Self {
        self.search = Some((empty.into(), Rc::new(finds)));
        self
    }

    /// Shown in the search box while it is empty: what the list can be searched by.
    #[must_use]
    pub fn search_hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.search_hint = hint.into();
        self
    }

    /// Given the key picked.
    #[must_use]
    pub fn on_pick(mut self, act: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(act));
        self
    }

    /// The choices the search lets through.
    fn found(&self, popup: &Entity<Popup>, cx: &App) -> Vec<Choice> {
        let search = popup.read(cx).search.as_ref();
        let query = search.map_or("", |input| input.read(cx).text());
        let lets = |choice: &&Choice| {
            let finds = self.search.as_ref().filter(|_| !query.trim().is_empty());
            finds.is_none_or(|(_, finds)| finds(query, choice))
        };
        self.choices.iter().filter(lets).cloned().collect()
    }

    /// What was `found`, as the rows of the open list.
    fn rows(&self, found: Vec<Choice>) -> Rows {
        let found: Rc<[Choice]> = found.into();
        let (id, picked, act) = (self.id.clone(), self.picked.clone(), self.on_pick.clone());
        let choices = Rc::clone(&found);
        let draw = move |at: usize, cx: &App| choices[at].list_row((&id, &picked), cx);
        Rows::new(found.len(), draw, move |at, _, window, cx| {
            if let Some(act) = &act {
                act(&found[at].key, window, cx);
            }
        })
    }

    /// The open list, under `control`.
    fn list(&self, popup: &Entity<Popup>, control: Place, cx: &App) -> DropList {
        let search = popup.read(cx).search.as_ref();
        let head = search.map(|input| {
            let field = TextField::new(input).icon(Icon::Search);
            field.hint(self.search_hint.clone()).into_any_element()
        });
        DropList {
            rows: self.rows(self.found(popup, cx)),
            after_pick: AfterPick::Closes,
            empty: self.search.as_ref().map(|(empty, _)| empty.clone()),
            head,
            width: self.list_width(&control),
            popup: popup.clone(),
            control,
        }
    }

    /// At least as wide as the control, and as the longest choice needs.
    fn list_width(&self, control: &Place) -> Pixels {
        let longest = self.choices.iter().map(Choice::letters).max();
        width_for(longest.unwrap_or(0)).max(control.get().size.width)
    }

    /// What the closed control shows within its edge.
    fn shown(&self, ink: Hsla, cx: &App) -> Vec<AnyElement> {
        let picked = self.choices.iter().find(|choice| choice.key == self.picked);
        let mark = picked.and_then(|choice| choice.drawn_mark(ink, cx));
        if self.face == Face::Mark {
            return mark.into_iter().collect();
        }
        let text = picked.map(|choice| choice.text.clone()).unwrap_or_default();
        let text = div().flex_1().min_w_0().truncate().child(text);
        let arrow = small_icon(Icon::ArrowDropDown, ink);
        let words = [text.into_any_element(), arrow.into_any_element()];
        mark.into_iter().chain(words).collect()
    }
}

impl RenderOnce for Dropdown {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let popup = Popup::of(&self.id, window, cx);
        if self.search.is_some() && popup.read(cx).search.is_none() {
            popup.update(cx, |popup, cx| popup.search_in(window, cx));
        }
        let control = control_place(&self.id, window, cx);
        let enabled = self.availability.is_enabled();
        if !enabled {
            Popup::close_dimmed(&popup, window, cx);
        }
        let open = popup.read(cx).open && enabled;
        let list = open.then(|| {
            let list = self.list(&popup, control.clone(), cx);
            list.element(window, cx)
        });
        let palette = theme::active(cx);
        let colors = box_look(self.availability, open.then_some(palette.primary), palette);
        let label = self.label.clone().map(|text| {
            let label = div().text_size(px(SMALL)).text_color(colors.dim);
            label.child(text)
        });
        let button = self.button((&popup, &control), &colors, window, cx);
        let button = div().relative().flex().child(button).children(list);
        column()
            .flex_none()
            .gap(px(4.0))
            .children(label)
            .child(button)
    }
}

impl Dropdown {
    /// The closed control, which opens and closes its list.
    #[expect(
        clippy::too_many_arguments,
        reason = "the window and the app are gpui's own pair"
    )]
    fn button(
        self,
        (popup, control): (&Entity<Popup>, &Place),
        colors: &BoxLook,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement + use<> {
        let mut choices = self.choices.iter();
        let current = choices.position(|choice| choice.key == self.picked);
        let (height, left, right) = match self.face {
            Face::Full => (CONTROL, 10.0, 6.0),
            Face::Compact => (super::chips::HEIGHT, 8.0, 6.0),
            Face::Mark => (CONTROL, 8.0, 8.0),
        };
        // Under the pointer still, it would lie over the open list's first row.
        let hint = self.tooltip.clone().filter(|_| !popup.read(cx).open);
        Pressable::new(&self.id, self.availability)
            .on_click(Some(toggles(popup, current.unwrap_or(0))))
            .element(window, cx)
            .flex()
            .items_center()
            .gap_2()
            .h(px(height))
            .pl(px(left))
            .pr(px(right))
            .when(self.face == Face::Compact, |button| {
                button.text_size(px(SMALL))
            })
            .border_1()
            .border_color(colors.edge)
            .bg(colors.fill)
            .text_color(colors.text)
            .when_some(self.width, |button, width| button.w(px(width)))
            .children(self.shown(colors.dim, cx))
            .child(control.tracker().inset(px(-1.0))) // with its edge
            .when_some(hint, |button, text| button.tooltip(tip(text)))
            .located(self.id)
    }
}

/// Where the control `id` is, as last drawn: kept from frame to frame, since its list is laid out before it.
pub(super) fn control_place(id: &SharedString, window: &mut Window, cx: &mut App) -> Place {
    let key = part(id, "place");
    let place = window.use_keyed_state(key, cx, |_, _| Place::default());
    place.read(cx).clone()
}

/// A click that opens the popup on `row`, or closes it.
pub(super) fn toggles(popup: &Entity<Popup>, row: usize) -> Click {
    let popup = popup.clone();
    Rc::new(move |_, window, cx| {
        popup.update(cx, |popup, cx| {
            if popup.open {
                popup.close(window, cx);
            } else {
                popup.open(row, window, cx);
            }
        });
    })
}
