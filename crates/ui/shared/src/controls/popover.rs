/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:10.997015
+ Revised: 	2026/12/20 13:05:18.933774
*/

//! A list that opens under a control or where the pointer is, over everything: what dropdowns, checklists and menus
//! share. The arrow keys go through it, Enter picks, Escape, Tab or a click elsewhere closes it.

use super::{
    Place, part,
    reveal::Scroller,
    scroll::{GRIP, scroll_bar},
};
use crate::{
    Located,
    fields::TextInput,
    style::{FONT, ROUND, TEXT, column, row},
    theme::{self, Palette, mix},
};
use gpui::{
    AnyElement, App, AppContext, ClickEvent, Context, Div, Entity, FocusHandle, InteractiveElement,
    IntoElement, KeyDownEvent, KeyUpEvent, MouseDownEvent, ParentElement, Pixels, Point,
    ScrollStrategy, SharedString, StatefulInteractiveElement, Styled, UniformListScrollHandle,
    Window, anchored, deferred, div, point, prelude::FluentBuilder, px, uniform_list,
};
use std::rc::Rc;

/// The height of a row: every one's, so that only those in sight are made.
const ROW: f32 = 31.0;
/// How many rows are in sight at most; the half one says that the list goes on.
const SEEN: f32 = 10.5;
/// The room between the control and its list, and between the list and the window's edge.
const GAP: f32 = 4.0;
const MARGIN: f32 = 8.0;
/// How many letters of a row have room.
const LONGEST: usize = 44;

/// How much room `text` takes, in letters of about 7 px: the wide ones (Japanese) count as two.
pub(super) fn letters(text: &str) -> usize {
    let wide = |letter| usize::from(letter >= '\u{1100}');
    text.chars().map(|letter| 1 + wide(letter)).sum()
}

/// Whether a row saying so many letters is cut, and so says them in a hint.
pub(super) fn is_cut(letters: usize) -> bool {
    letters > LONGEST
}

/// The width of a list whose longest row says so many letters, with room for its marks.
pub(super) fn width_for(longest: usize) -> Pixels {
    px(longest.min(LONGEST) as f32 * 7.5 + 84.0)
}

/// Whether a control's list is open, and where the keyboard is in it. Kept by the control's ID.
pub(crate) struct Popup {
    /// The control's.
    id: SharedString,
    pub(crate) open: bool,
    /// Where it was opened with the pointer, for a menu.
    pub(crate) at: Option<Point<Pixels>>,
    /// The row the arrow keys are on.
    pub(crate) row: usize,
    pub(crate) search: Option<Entity<TextInput>>,
    focus: FocusHandle,
    /// Enter or Space, while it is down. A key that ends an input method's composition only comes up here, and picks
    /// nothing.
    pressed: Option<String>,
    /// Who had the keyboard before, and gets it back.
    before: Option<FocusHandle>,
    scroll: UniformListScrollHandle,
}

impl Popup {
    /// The popup of the control `id`.
    pub(crate) fn of(id: &SharedString, window: &mut Window, cx: &mut App) -> Entity<Self> {
        let (key, id) = (part(id, "popup"), id.clone());
        window.use_keyed_state(key, cx, |_, cx| Self {
            id,
            open: false,
            at: None,
            row: 0,
            search: None,
            focus: cx.focus_handle(),
            pressed: None,
            before: None,
            scroll: UniformListScrollHandle::new(),
        })
    }

    /// Have a search field over the list.
    pub(crate) fn search_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = part(&self.id, "search");
        let input = cx.new(|cx| TextInput::new(name, "", window, cx));
        cx.subscribe(&input, |popup, _, event, cx| {
            if *event == crate::fields::InputEvent::Changed {
                // What was found is another list.
                popup.go_to(0, ScrollStrategy::Top);
            }
            cx.notify();
        })
        .detach();
        self.search = Some(input);
    }

    /// Open with the keyboard on `row`.
    pub(crate) fn open(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.open = true;
        self.before = window.focused(cx);
        self.pressed = None;
        let top = point(px(0.0), px(0.0));
        self.scroll.0.borrow().base_handle.set_offset(top);
        self.go_to(row, ScrollStrategy::Center);
        match &self.search {
            Some(search) => {
                search.update(cx, |input, cx| input.set_text("", cx));
                window.focus(&search.read(cx).focus_handle());
            }
            None => window.focus(&self.focus),
        }
        cx.notify();
    }

    pub(crate) fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = false;
        self.at = None;
        if let Some(before) = self.before.take() {
            window.focus(&before);
        }
        cx.notify();
    }

    /// Close the open list of a control that is drawn dimmed, once the frame is drawn: left open, it would come back
    /// by itself over the page when the control is enabled again.
    pub(crate) fn close_dimmed(popup: &Entity<Self>, window: &Window, cx: &mut App) {
        if popup.read(cx).open {
            let popup = popup.clone();
            window.defer(cx, move |window, cx| {
                popup.update(cx, |popup, cx| popup.close(window, cx));
            });
        }
    }

    /// Put the keyboard on `row`, which comes into sight as `place` says when it isn't.
    fn go_to(&mut self, row: usize, place: ScrollStrategy) {
        self.row = row;
        self.scroll.scroll_to_item(row, place);
    }

    /// Where `key` takes the keyboard among `rows` rows; `None` when the key isn't the list's.
    fn after(&self, key: &str, rows: usize) -> Option<usize> {
        let last = rows.saturating_sub(1);
        let typing = self.search.is_some();
        Some(match key {
            "down" if self.row >= last => 0,
            "down" => self.row + 1,
            "up" => self.row.checked_sub(1).unwrap_or(last),
            "home" if !typing => 0,
            "end" if !typing => last,
            _ => return None,
        })
    }
}

/// One row of an open list, as drawn.
pub(crate) struct ListRow {
    pub(crate) name: SharedString,
    pub(crate) content: AnyElement,
}

type DrawRow = Rc<dyn Fn(usize, &App) -> ListRow>;
type PickRow = Rc<dyn Fn(usize, &ClickEvent, &mut Window, &mut App)>;

/// The rows of an open list, each made only while it is in sight.
#[derive(Clone)]
pub(crate) struct Rows {
    count: usize,
    draw: DrawRow,
    pick: PickRow,
}

impl Rows {
    /// `draw` makes a row, on one line; `pick` does what picking it does.
    pub(crate) fn new(
        count: usize,
        draw: impl Fn(usize, &App) -> ListRow + 'static,
        pick: impl Fn(usize, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            count,
            draw: Rc::new(draw),
            pick: Rc::new(pick),
        }
    }
}

/// Whether the list goes on after a pick: a checklist's does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AfterPick {
    Closes,
    Stays,
}

/// The open list of a control.
pub(crate) struct DropList {
    pub(crate) popup: Entity<Popup>,
    /// The control it belongs to: a click there is the control's own.
    pub(crate) control: Place,
    pub(crate) rows: Rows,
    pub(crate) after_pick: AfterPick,
    /// Said for a search that finds nothing.
    pub(crate) empty: Option<SharedString>,
    /// What is over the rows.
    pub(crate) head: Option<AnyElement>,
    pub(crate) width: Pixels,
}

/// What picking a row does to the list and beyond it.
#[derive(Clone)]
struct Picks {
    popup: Entity<Popup>,
    rows: Rows,
    after: AfterPick,
}

impl Picks {
    fn pick(&self, (at, click): (usize, &ClickEvent), window: &mut Window, cx: &mut App) {
        if at >= self.rows.count {
            return; // a search that found nothing
        }
        if self.after == AfterPick::Closes {
            self.popup.update(cx, |popup, cx| popup.close(window, cx));
        }
        (self.rows.pick)(at, click, window, cx);
    }
}

impl DropList {
    /// The list, to be a child of its control: it takes no room there and is drawn over everything.
    pub(crate) fn element(self, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
        let at = self.popup.read(cx).at;
        let list = anchored().snap_to_window_with_margin(px(MARGIN));
        let list = match at {
            Some(at) => list.position(at),
            None => list,
        };
        let panel = self.panel(window, cx);
        div()
            .absolute()
            .left_0()
            .top_full()
            .pt(px(GAP))
            .child(deferred(list.child(panel)).with_priority(1))
    }

    fn panel(self, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
        let picks = Picks {
            popup: self.popup.clone(),
            rows: self.rows,
            after: self.after_pick,
        };
        let name = part(&self.popup.read(cx).id, "list");
        let rows = (picks.rows.count > 0).then(|| drawn_rows(&name, &picks, window, cx));
        let empty = self.empty.filter(|_| rows.is_none());
        let palette = theme::active(cx);
        let panel = raised(palette)
            .track_focus(&self.popup.read(cx).focus)
            .w(self.width)
            .children(self.head)
            .children(rows)
            .children(empty.map(|text| div().p_2().text_color(palette.fg_dim).child(text)));
        takes_keys(leaves(panel, &self.popup, self.control), picks).located(name)
    }
}

/// The rows in sight, and a bar when there are more.
fn drawn_rows(
    name: &SharedString,
    picks: &Picks,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let (count, scroll) = (picks.rows.count, picks.popup.read(cx).scroll.clone());
    let more = count as f32 > SEEN;
    let bar = more.then(|| {
        let scroller = Scroller::Area(scroll.0.borrow().base_handle.clone());
        scroll_bar(name, scroller, window, cx)
    });
    let picks = picks.clone();
    let rows = uniform_list("rows", count, move |range, _, cx| {
        range.map(|at| drawn_row(at, &picks, cx)).collect()
    });
    let rows = rows
        .track_scroll(scroll)
        .w_full()
        .h(px(SEEN.min(count as f32) * ROW));
    div()
        .relative()
        .when(more, |list| list.pr(px(GRIP)))
        .child(rows)
        .children(bar)
}

/// What a list lies on, over the page.
fn raised(palette: &Palette) -> Div {
    column()
        .occlude()
        .p(px(4.0))
        .gap(px(4.0))
        .rounded(px(ROUND))
        .bg(palette.surface_high)
        .border_1()
        .border_color(palette.outline)
        .shadow_lg()
        .font_family(FONT)
        .text_size(px(TEXT))
        .text_color(palette.fg)
}

/// Closes the list with a click outside it and outside its control, whose own click closes it.
fn leaves(panel: Div, popup: &Entity<Popup>, control: Place) -> Div {
    let popup = popup.clone();
    panel.on_mouse_down_out(move |event: &MouseDownEvent, window, cx| {
        if !control.get().contains(&event.position) {
            popup.update(cx, |popup, cx| {
                popup.before = None; // the click says who gets the keyboard
                popup.close(window, cx);
            });
        }
    })
}

fn takes_keys(panel: Div, picks: Picks) -> Div {
    let (pressed, keyed) = (picks.popup.clone(), picks.popup.clone());
    let rows = picks.rows.count;
    panel
        // Before the search field, which keeps Enter to itself.
        .capture_key_down(move |event: &KeyDownEvent, _, cx| {
            let key = event.keystroke.key.as_str();
            let picks = matches!(key, "enter" | "space").then(|| key.to_owned());
            pressed.update(cx, |popup, _| popup.pressed = picks);
        })
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            let key = event.keystroke.key.as_str();
            keyed.update(cx, |popup, cx| {
                if matches!(key, "escape" | "tab") {
                    popup.close(window, cx);
                    if key == "escape" {
                        cx.stop_propagation();
                    }
                } else if let Some(row) = popup.after(key, rows) {
                    let end = if key == "down" {
                        ScrollStrategy::Bottom
                    } else {
                        ScrollStrategy::Top
                    };
                    popup.go_to(row, end);
                    cx.stop_propagation();
                    cx.notify();
                }
            });
        })
        // As the key comes up, like any control's press, or it would press whoever gets the keyboard back.
        .on_key_up(move |event: &KeyUpEvent, window, cx| {
            let key = event.keystroke.key.as_str();
            let picked = picks.popup.update(cx, |popup, _| {
                let typing = popup.search.is_some() && key == "space";
                let pressed = popup.pressed.take().is_some_and(|down| down == key);
                (pressed && !typing).then_some(popup.row)
            });
            if let Some(row) = picked {
                cx.stop_propagation();
                picks.pick((row, &ClickEvent::default()), window, cx);
            }
        })
}

fn drawn_row(at: usize, picks: &Picks, cx: &App) -> gpui::Stateful<Div> {
    let palette = theme::active(cx);
    let ground = mix(palette.primary, palette.surface_high, 0.18);
    let shown = (picks.rows.draw)(at, cx);
    let picks = picks.clone();
    row()
        .id(("row", at))
        .w_full()
        .h(px(ROW))
        .px_2()
        .rounded(px(ROUND - 2.0))
        .cursor_pointer()
        .when(at == picks.popup.read(cx).row, |row| row.bg(ground))
        .hover(move |style| style.bg(ground))
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            picks.popup.update(cx, |popup, _| popup.row = at);
            picks.pick((at, event), window, cx);
        })
        .child(div().w_full().child(shown.content).located(shown.name))
}

#[cfg(test)]
mod tests {
    use super::{is_cut, letters, width_for};
    use gpui::px;

    #[test]
    fn unit_a_list_is_as_wide_as_its_longest_row_up_to_a_point() {
        assert_eq!((letters("España"), letters("日本語")), (6, 6));
        assert_eq!(width_for(10), px(159.0));
        assert_eq!(width_for(44), width_for(90), "longer ones are cut");
        assert_eq!((is_cut(44), is_cut(45)), (false, true));
    }
}
