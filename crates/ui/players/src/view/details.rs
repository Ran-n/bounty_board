/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:36.745720
+ Revised: 	2026/12/20 15:43:36.961988
*/

//! A player's details: two rows of fields, each with a copy button at its end. A country is picked inside its field,
//! in front of what it is about: the phone's number, or the country's name.

use super::{GAP, grid};
use crate::{
    card::{Card, part},
    tab::PlayersTab,
};
use bounty_board_i18n::{t, t_with};
use bounty_board_players::{CardWidth, FIELD_ROWS, field_hint, player_field_label};
use bounty_board_ui_shared::{
    Icon, clipboard,
    controls::IconButton,
    fields::{SavingField, TextField},
    messages,
    style::{SMALL, column},
    theme,
};
use gpui::{
    AnyElement, App, Context, Div, Entity, InteractiveElement, IntoElement, ParentElement, Styled,
    div, px,
};

/// The line of a field's label, and the room it takes over its box.
const LABEL: f32 = 18.0;
pub(super) const LABEL_ROOM: f32 = LABEL + 4.0;
/// Holds the place of the button at the end of a field.
const BUTTON_ROOM: &str = "\u{2003}";

/// The name of the field called `name`, in the language in use.
pub(crate) fn label_of(name: &str) -> String {
    player_field_label(bounty_board_i18n::shared(), name)
}

/// What an empty field called `name` says.
pub(crate) fn hint_of(name: &str) -> String {
    field_hint(name).map(t).unwrap_or_default()
}

/// `content` under its label.
pub(super) fn labelled(label: &str, content: Div, cx: &App) -> Div {
    let label = div()
        .truncate()
        .text_size(px(SMALL))
        .line_height(px(LABEL))
        .text_color(theme::active(cx).fg_dim)
        .child(label.to_owned());
    column().w_full().gap(px(4.0)).child(label).child(content)
}

/// Over one end of a field's box, and as high. What is pressed there is not the field.
pub(super) fn at_the_start(control: impl IntoElement) -> Div {
    div().absolute().top_0().left_0().occlude().child(control)
}

pub(super) fn at_the_end(button: impl IntoElement) -> Div {
    div().absolute().top_0().right_0().occlude().child(button)
}

/// `field` with what is wrong with it. That it was saved is not said: nothing on a card says so, unlike in the settings.
pub(super) fn drawn(field: &Entity<SavingField>, cx: &App) -> TextField {
    let field = field.read(cx);
    let drawn = TextField::new(field.input());
    match field.error() {
        Some(problem) => drawn.error(problem),
        None => drawn,
    }
}

/// The field called `name` under its label.
pub(super) fn plain_field(name: &str, field: TextField, cx: &App) -> Div {
    labelled(&label_of(name), div().child(field.hint(hint_of(name))), cx)
}

/// The field called `name` under its label, with `button` inside its box at the end.
pub(super) fn field_with(name: &str, field: TextField, button: IconButton, cx: &App) -> Div {
    let field = field.hint(hint_of(name)).suffix(BUTTON_ROOM);
    let field = div()
        .relative()
        .w_full()
        .child(field)
        .child(at_the_end(button));
    labelled(&label_of(name), field, cx)
}

/// Copies what is in `field`, stored or not, and says so; or that there is nothing in it.
fn copy_button(id: i64, name: &'static str, field: &Entity<SavingField>) -> IconButton {
    let label = label_of(name);
    let values: [(&str, &dyn std::fmt::Display); 2] =
        [("what", &label), ("what_lower", &label.to_lowercase())];
    let hint = t_with("common.copy_what", &values);
    let field = field.clone();
    IconButton::new(format!("{}-copy", part(id, name)), Icon::ContentCopy, hint).on_click(
        move |_, _, cx| {
            let text = field.read(cx).input().read(cx).text().trim().to_owned();
            if text.is_empty() {
                let told = t_with("players.empty_field", &[("field", &label)]);
                messages::error(told, cx);
            } else {
                clipboard::copy(text, &label, cx);
            }
        },
    )
}

impl PlayersTab {
    pub(super) fn details(&self, shown: &Card, width: CardWidth, cx: &Context<Self>) -> Div {
        let rows = FIELD_ROWS.map(|names| {
            let cells = names.map(|name| self.detail(shown, name, cx));
            grid(cells.into_iter().flatten().collect(), width.fields())
        });
        column().gap(px(GAP)).children(rows)
    }

    fn detail(&self, shown: &Card, name: &'static str, cx: &Context<Self>) -> Option<AnyElement> {
        let field = shown.field(name)?;
        let copy = copy_button(shown.id, name, field);
        let drawn = match name {
            "phone" => self.phone(shown, copy, cx)?,
            "country" => self.country(shown, copy, cx)?,
            _ => field_with(name, drawn(field, cx), copy, cx),
        };
        Some(drawn.into_any_element())
    }
}
