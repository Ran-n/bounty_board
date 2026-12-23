/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:11.218530
+ Revised: 	2026/12/23 15:00:28.769874
*/

//! Scrolling: an area, a list of rows alike and a list of cards of any height, each with a bar that says how far it
//! is and can be dragged. The lists draw only what is in sight.

use super::{
    part,
    reveal::{Scroller, reveals},
};
use crate::{Located, theme};
use gpui::{
    AnyElement, App, Bounds, DispatchPhase, Hitbox, HitboxBehavior, Hsla, InteractiveElement,
    IntoElement, ListAlignment, ListState, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, RenderOnce, ScrollHandle, SharedString, StatefulInteractiveElement,
    Styled, UniformListScrollHandle, Window, canvas, div, fill, list, point, px, size,
    uniform_list,
};
use std::{cell::Cell, ops::Range, rc::Rc};

/// How wide the bar is, the part that can be grabbed, and the least it is long.
const BAR: f32 = 6.0;
pub(super) const GRIP: f32 = 12.0;
const SHORTEST: f32 = 28.0;
/// How much of a list is drawn past its edges, so a turn of the wheel never shows a gap.
const OVERDRAW: f32 = 400.0;

/// The place of the bar's thumb in `seen`, for content scrolled `down` of at most `most`; none when all is seen.
fn thumb(seen: Bounds<Pixels>, down: Pixels, most: Pixels) -> Option<Bounds<Pixels>> {
    if most <= px(0.5) || seen.size.height <= px(0.) {
        return None;
    }
    let part = seen.size.height / (seen.size.height + most);
    let long = (seen.size.height * part)
        .max(px(SHORTEST))
        .min(seen.size.height);
    let top = (seen.size.height - long) * (down / most).clamp(0.0, 1.0);
    let at = point(seen.right() - px(GRIP), seen.top() + top);
    Some(Bounds::new(at, size(px(GRIP), long)))
}

/// How far down a thumb dragged to `top` (from the top of `seen`) scrolls.
fn dragged_to(top: Pixels, long: Pixels, seen: Bounds<Pixels>, most: Pixels) -> Pixels {
    let room = seen.size.height - long;
    if room <= px(0.) {
        return px(0.);
    }
    most * (top / room).clamp(0.0, 1.0)
}

/// The bar, over the right edge of the area it is in.
pub(super) fn scroll_bar(
    id: &SharedString,
    scroller: Scroller,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    // Where in the thumb it was grabbed, while it is dragged.
    let key = part(id, "bar");
    let grabbed = window.use_keyed_state(key, cx, |_, _| Rc::new(Cell::new(None::<Pixels>)));
    let grabbed = grabbed.read(cx).clone();
    let ink = Hsla::from(theme::active(cx).fg_dim);
    canvas(
        |whole, window, _| window.insert_hitbox(whole, HitboxBehavior::Normal),
        move |whole, place, window, _| {
            let (down, most, mut seen) = scroller.extent();
            // A list leaves its edge free for the bar.
            seen.size.width = whole.right() - seen.left();
            let Some(thumb) = thumb(seen, down, most) else {
                return;
            };
            let hovered = grabbed.get().is_some()
                || (thumb.contains(&window.mouse_position()) && place.is_hovered(window));
            let inner = Bounds::new(
                thumb.origin + point(px((GRIP - BAR) / 2.0), px(2.0)),
                size(px(BAR), thumb.size.height - px(4.0)),
            );
            let shade = if hovered { 0.75 } else { 0.4 };
            window.paint_quad(fill(inner, ink.opacity(shade)).corner_radii(px(BAR / 2.0)));
            drags(&scroller, (thumb, place), &grabbed, window);
        },
    )
    .absolute()
    .inset_0()
}

/// Lets the pointer drag `thumb`, unless something in front of `place` (a menu, a message) is under it.
fn drags(
    scroller: &Scroller,
    (thumb, place): (Bounds<Pixels>, Hitbox),
    grabbed: &Rc<Cell<Option<Pixels>>>,
    window: &mut Window,
) {
    let grab = Rc::clone(grabbed);
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture
            && thumb.contains(&event.position)
            && place.is_hovered(window)
        {
            grab.set(Some(event.position.y - thumb.top()));
            window.prevent_default();
            cx.stop_propagation();
        }
    });
    let (grab, scroller) = (Rc::clone(grabbed), scroller.clone());
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, _| {
        if phase == DispatchPhase::Capture
            && let Some(held) = grab.get()
        {
            if !event.dragging() {
                grab.set(None); // let go outside the window, where nobody said so
                window.refresh();
                return;
            }
            let (_, most, seen) = scroller.extent();
            let top = event.position.y - held - seen.top();
            scroller.scroll_to(dragged_to(top, thumb.size.height, seen, most));
            window.refresh();
        }
    });
    let grab = Rc::clone(grabbed);
    window.on_mouse_event(move |_: &MouseUpEvent, phase, window, _| {
        if phase == DispatchPhase::Capture && grab.take().is_some() {
            window.refresh();
        }
    });
}

/// An area that scrolls its children up and down, taking the room there is. Its handle is the view's.
#[derive(IntoElement)]
pub struct ScrollArea {
    id: SharedString,
    handle: ScrollHandle,
    content: Vec<AnyElement>,
}

impl ScrollArea {
    pub fn new(id: impl Into<SharedString>, handle: &ScrollHandle) -> Self {
        Self {
            id: id.into(),
            handle: handle.clone(),
            content: Vec::new(),
        }
    }
}

impl ParentElement for ScrollArea {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements);
    }
}

impl RenderOnce for ScrollArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scroller = Scroller::Area(self.handle.clone());
        let bar = scroll_bar(&self.id, scroller.clone(), window, cx);
        let area = div()
            .id(self.id.clone())
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.handle)
            .children(self.content);
        let area = reveals(area, &scroller);
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(area)
            .child(bar)
            .located(self.id)
    }
}

type DrawRows = Rc<dyn Fn(Range<usize>, &mut Window, &mut App) -> Vec<AnyElement>>;

/// A list of rows of one height, only those in sight drawn.
#[derive(IntoElement)]
pub struct RowList {
    id: SharedString,
    handle: UniformListScrollHandle,
    count: usize,
    rows: DrawRows,
}

impl RowList {
    /// `rows` draws a range of the `count` rows, every one of the same height.
    pub fn new(
        id: impl Into<SharedString>,
        handle: &UniformListScrollHandle,
        count: usize,
        rows: impl Fn(Range<usize>, &mut Window, &mut App) -> Vec<AnyElement> + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            handle: handle.clone(),
            count,
            rows: Rc::new(rows),
        }
    }
}

impl RenderOnce for RowList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scroller = Scroller::Area(self.handle.0.borrow().base_handle.clone());
        let bar = scroll_bar(&self.id, scroller.clone(), window, cx);
        let rows = self.rows;
        let drawn = uniform_list(self.id.clone(), self.count, move |range, window, cx| {
            rows(range, window, cx)
        });
        let area = reveals(div(), &scroller).size_full().pr(px(GRIP));
        let area = area.child(drawn.track_scroll(self.handle).size_full());
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(area)
            .child(bar)
            .located(self.id)
    }
}

type DrawCard = Rc<dyn Fn(usize, &mut Window, &mut App) -> AnyElement>;

/// A list of cards of any height, only those in sight drawn. The view keeps its state ([`CardList::state`]) and
/// resets it when the cards change.
#[derive(IntoElement)]
pub struct CardList {
    id: SharedString,
    state: ListState,
    card: DrawCard,
}

impl CardList {
    pub fn new(
        id: impl Into<SharedString>,
        state: &ListState,
        card: impl Fn(usize, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            card: Rc::new(card),
        }
    }

    /// The state of a list of `count` cards, from its top. Every card is measured once, so the bar is right from
    /// the start.
    pub fn state(count: usize) -> ListState {
        ListState::new(count, ListAlignment::Top, px(OVERDRAW)).measure_all()
    }
}

impl RenderOnce for CardList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scroller = Scroller::List(self.state.clone());
        let bar = scroll_bar(&self.id, scroller.clone(), window, cx);
        let width = window.use_keyed_state(part(&self.id, "width"), cx, |_, _| Rc::default());
        let measures = measures_again(&self.state, width.read(cx));
        let card = self.card;
        let drawn = list(self.state, move |index, window, cx| card(index, window, cx));
        let area = reveals(div(), &scroller).size_full().pr(px(GRIP));
        let area = area.child(measures).child(drawn.size_full());
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(area)
            .child(bar)
            .located(self.id)
    }
}

/// Before the list is laid out: when it is another width, every card is measured again. gpui forgets their heights
/// then and measures only those in sight, so the bar would say there is less than there is.
fn measures_again(state: &ListState, width: &Rc<Cell<Pixels>>) -> impl IntoElement + use<> {
    let (state, width) = (state.clone(), Rc::clone(width));
    let compare = move |bounds: Bounds<Pixels>, _: &mut Window, _: &mut App| {
        let before = width.replace(bounds.size.width);
        if before != px(0.) && before != bounds.size.width {
            let top = state.logical_scroll_top();
            state.reset(state.item_count());
            state.scroll_to(top);
        }
    };
    canvas(compare, |_, (), _, _| {}).absolute().inset_0()
}

#[cfg(test)]
mod tests {
    use super::{GRIP, SHORTEST, dragged_to, thumb};
    use gpui::{Bounds, Pixels, point, px, size};

    fn seen() -> Bounds<Pixels> {
        Bounds::new(point(px(10.), px(100.)), size(px(200.), px(400.)))
    }

    #[test]
    fn unit_the_bar_shows_only_when_there_is_more_and_says_how_far() {
        assert_eq!(thumb(seen(), px(0.), px(0.)), None);
        let half = thumb(seen(), px(0.), px(400.)).expect("there is more");
        assert_eq!((half.top(), half.size.height), (px(100.), px(200.)));
        assert_eq!(half.right(), seen().right());
        let end = thumb(seen(), px(400.), px(400.)).expect("there is more");
        assert_eq!(end.bottom(), seen().bottom());
        let long = thumb(seen(), px(0.), px(100_000.)).expect("there is more");
        assert_eq!(
            long.size,
            size(px(GRIP), px(SHORTEST)),
            "never too short to grab"
        );
    }

    #[test]
    fn unit_dragging_the_bar_scrolls_from_one_end_to_the_other() {
        let to = |top: f32| dragged_to(px(top), px(200.), seen(), px(400.));
        assert_eq!((to(-50.), to(100.), to(900.)), (px(0.), px(200.), px(400.)));
        assert_eq!(dragged_to(px(5.), px(400.), seen(), px(9.)), px(0.));
    }
}
