/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:11.142150
+ Revised: 	2026/12/20 11:59:39.039791
*/

//! Bringing the control Tab reached into sight. gpui scrolls only for the wheel, so without this the keyboard could
//! be on a control past the edge of its scrolling area.
//!
//! Tab sends [`RevealFocused`] to the control that got the keyboard. It answers with where it is, and each scrolling
//! area around it, innermost first, scrolls just enough to show it. A click never sends it: what was clicked is in
//! sight, and the page must not move under the pointer.

use gpui::{
    App, Bounds, Global, InteractiveElement, IntoElement, ListState, Pixels, ScrollHandle, Styled,
    Window, actions, canvas, point, px,
};
use std::{cell::Cell, rc::Rc};

actions!(bounty_board_controls, [RevealFocused]);

/// The room kept between a revealed control and the edge of its area.
const MARGIN: f32 = 8.0;

/// Where the control being revealed is, once it has answered.
#[derive(Default)]
struct Revealing(Option<Bounds<Pixels>>);

impl Global for Revealing {}

/// Ask the control that has just got the keyboard to come into sight.
pub(super) fn reveal_focused(window: &mut Window, cx: &mut App) {
    // A control that doesn't answer must not be taken to be where the last one was.
    cx.set_global(Revealing::default());
    window.dispatch_action(Box::new(RevealFocused), cx);
}

/// Where a control was last drawn.
#[derive(Clone, Default)]
pub(crate) struct Place(Rc<Cell<Bounds<Pixels>>>);

impl Place {
    pub(crate) fn get(&self) -> Bounds<Pixels> {
        self.0.get()
    }

    /// An invisible child that keeps this the place of the element it is in, less its border.
    pub(crate) fn tracker(&self) -> impl IntoElement + Styled + use<> {
        let place = self.0.clone();
        canvas(move |bounds, _, _| place.set(bounds), |_, (), _, _| {})
            .absolute()
            .inset_0()
    }

    /// Make `control`, which holds the [`tracker`](Self::tracker), answer Tab with this place.
    pub(crate) fn answers<E: InteractiveElement>(&self, control: E) -> E {
        let place = self.clone();
        control.on_action(move |_: &RevealFocused, _, cx| {
            cx.propagate();
            let revealing = cx.default_global::<Revealing>();
            revealing.0 = revealing.0.or(Some(place.get()));
        })
    }
}

/// What a scrolling area scrolls with.
#[derive(Clone)]
pub(super) enum Scroller {
    Area(ScrollHandle),
    List(ListState),
}

impl Scroller {
    /// How far down the content is scrolled, how far it can be, and the place it is seen through.
    pub(super) fn extent(&self) -> (Pixels, Pixels, Bounds<Pixels>) {
        match self {
            Self::Area(handle) => (
                -handle.offset().y,
                handle.max_offset().height,
                handle.bounds(),
            ),
            Self::List(state) => (
                -state.scroll_px_offset_for_scrollbar().y,
                state.max_offset_for_scrollbar().height,
                state.viewport_bounds(),
            ),
        }
    }

    /// Scroll to `down` pixels from the top, as far as it goes.
    pub(super) fn scroll_to(&self, down: Pixels) {
        let (now, most, _) = self.extent();
        let down = down.min(most).max(px(0.));
        match self {
            Self::Area(handle) => handle.set_offset(point(handle.offset().x, -down)),
            Self::List(state) => state.scroll_by(down - now),
        }
    }
}

/// Makes `area` scroll to show a control inside it that Tab reaches.
pub(super) fn reveals<E: InteractiveElement>(area: E, scroller: &Scroller) -> E {
    let scroller = scroller.clone();
    area.on_action(move |_: &RevealFocused, window, cx| {
        cx.propagate();
        let Some(control) = cx.try_global::<Revealing>().and_then(|asked| asked.0) else {
            return;
        };
        let (before, _, seen) = scroller.extent();
        scroller.scroll_to(before - distance(control, seen));
        let moved = before - scroller.extent().0;
        if moved != px(0.) {
            // An area around this one finds the control where it is about to be.
            cx.set_global(Revealing(Some(control + point(px(0.), moved))));
            window.refresh();
        }
    })
}

/// How far down `control` must move to lie inside `area`; its top comes first when it is the taller of the two.
fn distance(control: Bounds<Pixels>, area: Bounds<Pixels>) -> Pixels {
    let to_top = area.top() - (control.top() - px(MARGIN));
    let to_bottom = area.bottom() - (control.bottom() + px(MARGIN));
    if to_top > px(0.) {
        to_top
    } else {
        to_bottom.min(px(0.)).max(to_top)
    }
}

#[cfg(test)]
mod tests {
    use super::distance;
    use gpui::{Bounds, point, px, size};

    fn at(top: f32, height: f32) -> Bounds<gpui::Pixels> {
        Bounds::new(point(px(0.), px(top)), size(px(10.), px(height)))
    }

    #[test]
    fn unit_a_control_moves_only_as_far_as_needed() {
        let area = at(100., 200.);
        assert_eq!(distance(at(150., 20.), area), px(0.), "already in sight");
        assert_eq!(distance(at(50., 20.), area), px(58.), "above");
        assert_eq!(distance(at(300., 20.), area), px(-28.), "below");
        assert_eq!(distance(at(290., 400.), area), px(-182.), "too tall");
    }
}
