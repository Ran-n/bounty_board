/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:10.702346
+ Revised: 	2026/12/23 15:00:28.574322
*/

//! Using the controls from the keyboard: Tab and Shift+Tab go round them in the order drawn, Enter or Space presses
//! the one that has the keyboard, and a ring shows which that is. The ring shows once the keyboard is used and
//! leaves with the next click, which says where the keyboard is by itself.

use super::{Availability, Click, reveal};
use crate::{style::ROUND, theme};
use gpui::{
    App, Div, FocusHandle, Global, InteractiveElement, IntoElement, Keystroke, ParentElement,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};

/// How far outside its control the ring is, and how thick.
const RING: f32 = 2.0;

/// Whether the keyboard was used last.
#[derive(Default)]
struct KeyboardUsed(bool);

impl Global for KeyboardUsed {}

fn ring_shows(cx: &App) -> bool {
    cx.try_global::<KeyboardUsed>().is_some_and(|used| used.0)
}

/// Say whether the keyboard is in use, and so whether the ring shows.
fn show_ring(used: Availability, window: &mut Window, cx: &mut App) {
    if ring_shows(cx) != used.is_enabled() {
        cx.set_global(KeyboardUsed(used.is_enabled()));
        window.refresh();
    }
}

/// Makes Tab and Shift+Tab go round the controls of a window; once, for the whole app. It hears a key nothing else
/// took, wherever the keyboard is: also when it is nowhere, or on a control that has gone.
pub(crate) fn hear_tab(cx: &mut App) {
    cx.observe_keystrokes(|event, window, cx| move_focus(&event.keystroke, window, cx))
        .detach();
}

/// Makes the ring leave with a click anywhere in `root`, the element that holds the whole window.
pub(crate) fn ring_leaves_with_a_click(root: Div) -> Div {
    root.capture_any_mouse_down(|_, window, cx| show_ring(Availability::Disabled, window, cx))
}

fn move_focus(keystroke: &Keystroke, window: &mut Window, cx: &mut App) {
    let modifiers = keystroke.modifiers;
    // With another modifier it may be a shortcut's (Ctrl+Tab).
    let plain = !(modifiers.control || modifiers.alt || modifiers.platform);
    if keystroke.key != "tab" || !plain {
        return;
    }
    if modifiers.shift {
        window.focus_prev();
    } else {
        window.focus_next();
    }
    show_ring(Availability::Enabled, window, cx);
    reveal::reveal_focused(window, cx);
}

/// The keyboard's handle on the control `id`, the same for as long as it is drawn.
pub(crate) fn focus_of(id: &SharedString, window: &mut Window, cx: &mut App) -> FocusHandle {
    let key = super::part(id, "focus");
    let kept = window.use_keyed_state(key, cx, |_, cx| cx.focus_handle());
    kept.read(cx).clone().tab_stop(true)
}

/// The ring of a control that has the keyboard, with corners of `round`; nothing around any other.
pub(crate) fn ring(
    focus: &FocusHandle,
    round: f32,
    window: &Window,
    cx: &App,
) -> Option<impl IntoElement + use<>> {
    let shows = focus.is_focused(window) && ring_shows(cx);
    shows.then(|| {
        div()
            .absolute()
            .inset(px(-2.0 * RING))
            .border_2()
            .border_color(theme::active(cx).primary)
            .rounded(px(round + 2.0 * RING))
    })
}

/// Something to press: a tab stop with the ring, pressed by a click, Enter or Space. A disabled one is neither.
pub(crate) struct Pressable {
    id: SharedString,
    availability: Availability,
    round: f32,
    on_click: Option<Click>,
}

impl Pressable {
    pub(crate) fn new(id: &SharedString, availability: Availability) -> Self {
        Self {
            id: id.clone(),
            availability,
            round: ROUND,
            on_click: None,
        }
    }

    pub(crate) fn round(mut self, round: f32) -> Self {
        self.round = round;
        self
    }

    pub(crate) fn on_click(mut self, on_click: Option<Click>) -> Self {
        self.on_click = on_click;
        self
    }

    /// The element, for the control to fill and dress.
    pub(crate) fn element(self, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let base = div().id(self.id.clone()).relative().rounded(px(self.round));
        let focus = focus_of(&self.id, window, cx);
        if !self.availability.is_enabled() {
            // Pressed with the keyboard, a control often switches itself off while it works: it keeps the keyboard, so
            // the next Tab goes on from it. It isn't a stop, and a click doesn't bring the keyboard to it.
            let focus = focus.tab_stop(false);
            return base
                .when(focus.is_focused(window), |control| {
                    control
                        .track_focus(&focus)
                        .children(ring(&focus, self.round, window, cx))
                })
                // Takes the click, so nothing behind it does.
                .on_click(|_, _, cx| cx.stop_propagation());
        }
        let place = super::Place::default();
        let on_click = self.on_click;
        place
            .answers(base)
            .track_focus(&focus)
            .tab_index(0)
            .cursor_pointer()
            .child(place.tracker())
            .children(ring(&focus, self.round, window, cx))
            .when_some(on_click, |control, on_click| {
                control.on_click(move |event, window, cx| {
                    // A card that can be clicked doesn't hear of its buttons.
                    cx.stop_propagation();
                    on_click(event, window, cx);
                })
            })
    }
}
