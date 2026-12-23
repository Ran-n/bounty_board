/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:20.356130
+ Revised: 	2026/12/23 15:00:27.398159
*/

//! The map's place on screen and what the pointer does there: a drag moves the map, the wheel and a double click
//! zoom it at the pointer, and a click without a drag is a click on the map (it sets home while picking). The place
//! is measured as it is drawn; the tab hears of a new size after the frame.

use crate::MapTab;
use bounty_board_map::{GUESS_VIEW, Size};
use gpui::{
    App, Bounds, Context, DispatchPhase, Entity, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, ScrollDelta, ScrollWheelEvent, Window,
};
use std::{cell::Cell, rc::Rc};

/// A press moves this far before it is a drag, not a click.
const DRAG_FROM: f32 = 4.0;
/// Zoom levels per line the wheel turns: half a level for a notch of Windows' three lines, as Flet's map zoomed.
const ZOOM_PER_LINE: f64 = 1.0 / 6.0;
/// The height of a line of a wheel that turns by pixels.
const LINE: f32 = 20.0;

/// The map on screen.
pub(crate) struct Stage {
    /// Its size, as last drawn (a guess until then).
    pub(crate) size: Size,
    /// Where it was drawn, in the window.
    pub(crate) place: Rc<Cell<Bounds<Pixels>>>,
    press: Rc<Cell<Option<Press>>>,
}

impl Default for Stage {
    fn default() -> Self {
        Self {
            size: GUESS_VIEW,
            place: Rc::default(),
            press: Rc::default(),
        }
    }
}

/// The left button held down on the map.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Press {
    from: Point<Pixels>,
    last: Point<Pixels>,
    dragged: bool,
}

impl Stage {
    /// The left button went down on the map at `event`.
    pub(crate) fn pressed(&self, event: &MouseDownEvent) {
        self.press.set(Some(Press {
            from: event.position,
            last: event.position,
            dragged: false,
        }));
    }

    /// `at`, in the window, from the map's top left corner.
    pub(crate) fn local(&self, at: Point<Pixels>) -> (f64, f64) {
        let origin = self.place.get().origin;
        (f64::from(at.x - origin.x), f64::from(at.y - origin.y))
    }
}

/// While the button is held: drags move the map; let go without a drag, it is a click on the map. Called as the map
/// is painted, so the window hears the pointer wherever it goes.
pub(crate) fn follow(tab: &Entity<MapTab>, press: &Rc<Cell<Option<Press>>>, window: &mut Window) {
    let (moved, held) = (tab.downgrade(), Rc::clone(press));
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        let Some(mut press) = held.get().filter(|_| phase == DispatchPhase::Capture) else {
            return;
        };
        if !event.dragging() {
            held.set(None); // let go outside the window, where nobody said so
            return;
        }
        let gone = event.position - press.from;
        let far = f32::from(gone.x).hypot(f32::from(gone.y)) >= DRAG_FROM;
        press.dragged |= far;
        if press.dragged {
            let step = event.position - press.last;
            press.last = event.position;
            let by = (f64::from(step.x), f64::from(step.y));
            told(moved.update(cx, |tab, cx| tab.pan(by, cx)));
        }
        held.set(Some(press));
    });
    let (clicked, held) = (tab.downgrade(), Rc::clone(press));
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
            return;
        }
        if let Some(press) = held.take()
            && !press.dragged
        {
            told(clicked.update(cx, |tab, cx| tab.map_clicked(event.position, cx)));
        }
    });
}

/// Whether the tab was still there to be told; when the window is gone, there is nothing to do.
pub(crate) fn told(update: gpui::Result<()>) {
    if let Err(gone) = update {
        tracing::debug!(target: crate::TARGET, "the map is gone: {gone}");
    }
}

impl MapTab {
    pub(crate) fn press(&self) -> &Rc<Cell<Option<Press>>> {
        &self.stage.press
    }

    /// The left button went down on the map: a drag or a click begins; two quick ones zoom in there.
    pub(crate) fn mouse_down(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        if event.click_count >= 2 {
            let at = self.stage.local(event.position);
            self.wheel(1.0, at, cx);
            return;
        }
        self.stage.pressed(event);
    }

    /// The wheel turned over the map.
    pub(crate) fn scrolled(&mut self, event: &ScrollWheelEvent, cx: &mut Context<Self>) {
        let lines = match event.delta {
            ScrollDelta::Lines(lines) => f64::from(lines.y),
            ScrollDelta::Pixels(pixels) => f64::from(pixels.y / LINE),
        };
        if lines != 0.0 {
            let at = self.stage.local(event.position);
            self.wheel(lines * ZOOM_PER_LINE, at, cx);
        }
    }
}

/// The map was drawn at `bounds`: a new size is laid out again after the frame.
pub(crate) fn measured(
    tab: &Entity<MapTab>,
    place: &Rc<Cell<Bounds<Pixels>>>,
    bounds: Bounds<Pixels>,
    (window, cx): (&mut Window, &mut App),
) {
    if place.get() == bounds {
        return;
    }
    place.set(bounds);
    let size = Size::new(f64::from(bounds.size.width), f64::from(bounds.size.height));
    let tab = tab.downgrade();
    window.defer(cx, move |_, cx| {
        told(tab.update(cx, |tab, cx| tab.resized(size, cx)));
    });
}
