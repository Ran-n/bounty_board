/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 12:54:42.346066
+ Revised: 	2026/12/23 17:52:38.439991
*/

//! Text that can be selected and copied: a change, an address, an alert's words. Dragging selects, a double click a
//! word, a triple one everything; Tab gives it the keyboard with nothing selected; Shift and the arrows extend it, Ctrl+A and Ctrl+C do what they do everywhere. A click
//! elsewhere lets go of it, so there is one selection in the window at most.

use super::{Place, focus_of, part, ring};
use crate::{
    Located, clipboard,
    fields::{Command, command},
    theme,
};
use bounty_board_core::{line_edit::Selecting, selection::Selection};
use gpui::{
    App, Context, DispatchPhase, Entity, FocusHandle, HighlightStyle, Hsla, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, Point, RenderOnce, SharedString, Styled, StyledText, TextLayout, Window,
    canvas, div, point, px,
};

/// A text in the style of what holds it, on as many lines as it takes.
#[derive(IntoElement)]
pub struct SelectableText {
    id: SharedString,
    text: SharedString,
}

impl SelectableText {
    /// `id` keeps its selection between frames and is unique in the window.
    pub fn new(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
        }
    }
}

/// What is selected of one text, kept by its ID.
struct Selected {
    selection: Selection,
    /// The button was pressed in it and is still down: the selection follows the pointer.
    dragging: bool,
}

impl Selected {
    fn pressed(&mut self, at: usize, event: &MouseDownEvent) {
        match event.click_count {
            2 => self.selection.select_word(at),
            3.. => self.selection.select_all(),
            _ if event.modifiers.shift => self.selection.place(at, Selecting::Extends),
            _ => self.selection.place(at, Selecting::Moves),
        }
        self.dragging = event.click_count < 2;
    }

    fn dragged(&mut self, event: &MouseMoveEvent, text: &TextLayout, cx: &mut Context<Self>) {
        if event.dragging() {
            let at = place_at(text, event.position);
            self.selection.place(at, Selecting::Extends);
            cx.notify();
        } else {
            self.dragging = false; // let go outside the window, where nobody said so
        }
    }

    /// The keys of a field that change nothing; any other is the page's.
    fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        match command(&event.keystroke) {
            Some(Command::Move(step, Selecting::Extends)) => self.selection.extend(step),
            Some(Command::SelectAll) => self.selection.select_all(),
            Some(Command::Copy) => {
                if let Some(text) = self.selection.copied() {
                    clipboard::write(text.to_owned(), cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

/// The place in `text` closest to `point`, its first or last line's when that is over or under it.
fn place_at(text: &TextLayout, point_at: Point<Pixels>) -> usize {
    // Between two lines gpui finds neither: half a pixel on there is always one.
    let inside = text.bounds().bottom() - px(0.5);
    let at = point(point_at.x, (point_at.y + px(0.25)).min(inside));
    let near = text.index_for_position(at).unwrap_or_else(|near| near);
    let words = text.text();
    let start = words[..near].rfind('\n').map_or(0, |end| end + 1);
    let (Some(line), Some(origin)) = (
        text.line_layout_for_index(start),
        text.position_for_index(start),
    ) else {
        return near;
    };
    let closest = line.closest_index_for_position(at - origin, text.line_height());
    closest.map_or(near, |within| start + within)
}

impl RenderOnce for SelectableText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = part(&self.id, "selection");
        let selected = window.use_keyed_state(key, cx, |_, _| Selected {
            selection: Selection::default(),
            dragging: false,
        });
        selected.update(cx, |selected, _| selected.selection.show(&self.text));
        let focus = focus_of(&self.id, window, cx);
        let range = selected.read(cx).selection.range();
        // The selection shows while the text has the keyboard.
        let shows = focus.is_focused(window) && !range.is_empty();
        let ground = Hsla::from(theme::active(cx).primary).opacity(0.35);
        let marked = HighlightStyle {
            background_color: Some(ground),
            ..HighlightStyle::default()
        };
        let text = StyledText::new(self.text).with_highlights(shows.then_some((range, marked)));
        let layout = text.layout().clone();
        let follows = follows(&selected, layout.clone());
        let place = Place::default();
        let element = div().id(self.id.clone()).relative().min_w_0().cursor_text();
        let element = place.answers(element).child(place.tracker());
        answers(element, (&selected, &focus), layout)
            .child(text)
            .child(follows)
            .children(ring(&focus, 2.0, window, cx))
            .located(self.id)
    }
}

/// Gives the text the keyboard and the pointer.
fn answers<E: InteractiveElement>(
    element: E,
    (selected, focus): (&Entity<Selected>, &FocusHandle),
    text: TextLayout,
) -> E {
    let (pressed, keys) = (selected.clone(), selected.clone());
    let (taken, left) = (focus.clone(), focus.clone());
    element
        .track_focus(focus)
        .tab_index(0)
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            window.prevent_default(); // it takes the keyboard itself
            cx.stop_propagation(); // selecting is no click on what the text lies on
            window.focus(&taken);
            let at = place_at(&text, event.position);
            pressed.update(cx, |selected, cx| {
                selected.pressed(at, event);
                cx.notify();
            });
        })
        .on_mouse_down_out(move |_, window, _| {
            if left.is_focused(window) {
                window.blur();
            }
        })
        .on_key_down(move |event, _, cx| keys.update(cx, |selected, cx| selected.key(event, cx)))
}

/// Once pressed, the selection follows the pointer wherever it goes until the button is let go: the text's own element
/// hears only of what happens over it.
fn follows(selected: &Entity<Selected>, text: TextLayout) -> impl IntoElement + use<> {
    let selected = selected.clone();
    let follow = move |_, (), window: &mut Window, _: &mut App| {
        let dragged = selected.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture && dragged.read(cx).dragging {
                dragged.update(cx, |selected, cx| selected.dragged(event, &text, cx));
            }
        });
        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture && selected.read(cx).dragging {
                selected.update(cx, |selected, _| selected.dragging = false);
            }
        });
    };
    canvas(|_, _, _| {}, follow).absolute().inset_0()
}
