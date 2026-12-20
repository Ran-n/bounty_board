/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:10.918464
+ Revised: 	2026/12/20 11:59:38.987051
*/

//! Menus: behind a button (⋮ on a card), or under the pointer with a right click.

use super::{
    Availability, Click, Emphasis, Place, Pressable,
    dropdown::{control_place, toggles},
    look, part,
    popover::{AfterPick, DropList, ListRow, Popup, Rows, letters, width_for},
    tip,
};
use crate::{
    Located,
    icons::{Icon, small_icon},
    style::{CONTROL, row},
    theme,
};
use gpui::{
    AnyElement, App, ClickEvent, Entity, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, RenderOnce, SharedString, StatefulInteractiveElement, Styled,
    Window, div, px,
};
use std::rc::Rc;

/// How wide a menu is, unless its words need more.
const WIDTH: f32 = 240.0;

/// One thing a menu does.
pub struct MenuItem {
    key: SharedString,
    text: SharedString,
    icon: Option<Icon>,
    act: Click,
}

impl MenuItem {
    /// In the open menu it is called `<menu>-<key>`.
    pub fn new(
        key: impl Into<SharedString>,
        text: impl Into<SharedString>,
        act: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            text: text.into(),
            icon: None,
            act: Rc::new(act),
        }
    }

    #[must_use]
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
}

/// The open menu `id`.
fn list(
    id: &SharedString,
    items: Vec<MenuItem>,
    (popup, control): (&Entity<Popup>, Place),
) -> DropList {
    let (id, items): (_, Rc<[MenuItem]>) = (id.clone(), items.into());
    let longest = items.iter().map(|item| letters(&item.text)).max();
    let (count, drawn) = (items.len(), Rc::clone(&items));
    let draw = move |at: usize, cx: &App| {
        let (item, dim) = (&drawn[at], theme::active(cx).fg_dim);
        let content = row()
            .gap_2()
            .children(item.icon.map(|icon| small_icon(icon, dim)))
            .child(div().min_w_0().truncate().child(item.text.clone()));
        ListRow {
            name: part(&id, &item.key),
            content: content.into_any_element(),
        }
    };
    let pick = move |at: usize, click: &ClickEvent, window: &mut Window, cx: &mut App| {
        (items[at].act)(click, window, cx);
    };
    DropList {
        rows: Rows::new(count, draw, pick),
        after_pick: AfterPick::Closes,
        popup: popup.clone(),
        control,
        head: None,
        empty: None,
        width: width_for(longest.unwrap_or(0)).max(px(WIDTH)),
    }
}

/// An icon that opens a menu.
#[derive(IntoElement)]
pub struct MenuButton {
    id: SharedString,
    tooltip: SharedString,
    items: Vec<MenuItem>,
}

impl MenuButton {
    pub fn new(
        id: impl Into<SharedString>,
        tooltip: impl Into<SharedString>,
        items: Vec<MenuItem>,
    ) -> Self {
        Self {
            id: id.into(),
            tooltip: tooltip.into(),
            items,
        }
    }
}

impl RenderOnce for MenuButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let popup = Popup::of(&self.id, window, cx);
        let control = control_place(&self.id, window, cx);
        let open = popup.read(cx).open;
        let whole = (&popup, control.clone());
        let list = open.then(|| list(&self.id, self.items, whole).element(window, cx));
        let colors = look(Emphasis::Quiet, Availability::Enabled, theme::active(cx));
        let button = Pressable::new(&self.id, Availability::Enabled)
            .round(CONTROL / 2.0)
            .on_click(Some(toggles(&popup, 0)))
            .element(window, cx)
            .flex()
            .items_center()
            .justify_center()
            .size(px(CONTROL))
            .hover(move |style| style.bg(colors.hover))
            .child(small_icon(Icon::MoreVert, colors.text))
            .child(control.tracker())
            .tooltip(tip(self.tooltip))
            .located(self.id);
        div().relative().flex_none().child(button).children(list)
    }
}

/// `content` with a menu that opens under the pointer with a right click. What it offers is also reachable some
/// other way: the keyboard can't open this one.
pub fn right_click_menu(
    id: impl Into<SharedString>,
    content: impl IntoElement,
    items: Vec<MenuItem>,
) -> impl IntoElement {
    RightClick {
        id: id.into(),
        content: content.into_any_element(),
        items,
    }
}

#[derive(IntoElement)]
struct RightClick {
    id: SharedString,
    content: AnyElement,
    items: Vec<MenuItem>,
}

impl RenderOnce for RightClick {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let popup = Popup::of(&self.id, window, cx);
        let open = popup.read(cx).open;
        // No control of its own: any click outside the menu closes it.
        let whole = (&popup, Place::default());
        let list = open.then(|| list(&self.id, self.items, whole).element(window, cx));
        div()
            .relative()
            .child(self.content)
            .children(list)
            .on_mouse_down(
                MouseButton::Right,
                move |event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    popup.update(cx, |popup, cx| {
                        popup.at = Some(event.position);
                        popup.open(0, window, cx);
                    });
                },
            )
            .located(self.id)
    }
}
