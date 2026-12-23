/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:12.338447
+ Revised: 	2026/12/21 12:30:08.905127
*/

//! A one-line text being typed: what the keyboard, an input method, the clipboard and the pointer do to it. The
//! editing itself is `bounty_board_core::line_edit`'s.

use super::element::Drawn;
use crate::{controls::Availability, motion};
use bounty_board_core::line_edit::{LineEdit, Mask, Reach, Selecting, Step};
use gpui::{
    App, Bounds, Context, EntityInputHandler, EventEmitter, FocusHandle, Global, MouseDownEvent,
    MouseMoveEvent, Pixels, Point, SharedString, Task, UTF16Selection, WeakEntity, Window, px,
};
use std::{ops::Range, time::Duration};

/// How long a caret shows, and how long it doesn't.
const BLINK: Duration = Duration::from_millis(530);
/// How often a selection pulled past the field's end goes on.
const PULL: Duration = Duration::from_millis(50);

/// What a field says of itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputEvent {
    /// The text is another.
    Changed,
    /// Enter was pressed in it.
    Submitted,
    /// The keyboard went elsewhere, or the window is no longer the one in use.
    Left,
}

/// Whether a field takes the keyboard by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Keyboard {
    /// Only when it is given it.
    Given,
    /// The first time it is drawn, unless another field is being typed in then.
    OnceSeen,
}

/// A field's text and where it is drawn. Its view holds it for as long as the field exists.
pub struct TextInput {
    pub(crate) id: SharedString,
    pub(super) line: LineEdit,
    pub(super) focus: FocusHandle,
    keyboard: Keyboard,
    pub(super) availability: Availability,
    /// It had the keyboard when it was last drawn.
    focused: bool,
    pub(super) caret_shows: bool,
    blinking: Option<Task<()>>,
    /// The button was pressed in it and is still down: the selection follows the pointer.
    pub(super) dragging: bool,
    /// Selects on while the pointer rests past an end of the field.
    pulling: Option<Task<()>>,
    pub(super) drawn: Option<Drawn>,
    /// How far a text longer than its field is moved left.
    pub(super) scrolled: Pixels,
    writing: Writing,
}

/// Whether the text may be changed, or only read, selected and copied.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Writing {
    #[default]
    Free,
    ReadOnly,
}

impl EventEmitter<InputEvent> for TextInput {}

/// The field being typed in.
struct Editing(WeakEntity<TextInput>);

impl Global for Editing {}

/// Whether a field has the keyboard, as it was last drawn.
fn is_typing(cx: &App) -> bool {
    let editing = cx.try_global::<Editing>();
    let field = editing.and_then(|editing| editing.0.upgrade());
    field.is_some_and(|field| field.read(cx).focused)
}

/// Tell the field in use that it is left, so what was typed is saved: before its tab is hidden, or the window.
pub fn finish_editing(cx: &mut App) {
    let editing = cx.try_global::<Editing>().map(|editing| editing.0.clone());
    if let Some(field) = editing.and_then(|field| field.upgrade()) {
        field.update(cx, |field, cx| field.leave(cx));
    }
}

impl TextInput {
    /// A field holding `text`; `id` is unique in the window, and the name the tests find it by.
    pub fn new(
        id: impl Into<SharedString>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_window_activation(window, |field, window, cx| {
            if field.focused && !window.is_window_active() {
                cx.emit(InputEvent::Left);
            }
        })
        .detach();
        Self {
            id: id.into(),
            line: LineEdit::new(text, Mask::Plain),
            focus: cx.focus_handle().tab_stop(true),
            keyboard: Keyboard::Given,
            availability: Availability::Enabled,
            focused: false,
            caret_shows: true,
            blinking: None,
            dragging: false,
            pulling: None,
            drawn: None,
            scrolled: px(0.0),
            writing: Writing::Free,
        }
    }

    /// Its text can be selected and copied, never changed: what a person reads rather than types.
    #[must_use]
    pub fn read_only(mut self) -> Self {
        self.writing = Writing::ReadOnly;
        self
    }

    pub fn is_read_only(&self) -> bool {
        self.writing == Writing::ReadOnly
    }

    /// A field for a secret: bullets, which a button of the field turns into its text.
    #[must_use]
    pub fn masked(mut self) -> Self {
        self.line = LineEdit::new(self.line.text(), Mask::Bullets);
        self
    }

    /// Take the keyboard the first time the field is drawn, so one made for a tab out of sight takes it from nobody; and
    /// not while another field is being typed in.
    #[must_use]
    pub fn focused_once_seen(mut self) -> Self {
        self.keyboard = Keyboard::OnceSeen;
        self
    }

    pub fn text(&self) -> &str {
        self.line.text()
    }

    /// The part of its text that is selected; empty when none is.
    pub fn selected(&self) -> &str {
        self.line
            .text()
            .get(self.line.selection())
            .unwrap_or_default()
    }

    /// What an input method is composing in it, not yet part of the text it was given.
    pub fn composing(&self) -> Option<&str> {
        self.line
            .marked()
            .and_then(|marked| self.line.text().get(marked))
    }

    /// What the field shows: its text, or a secret's bullets.
    pub fn shown(&self) -> String {
        self.line.shown().into_owned()
    }

    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }

    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// Put `text` in the field from outside; nobody is told, as whoever does it knows.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.line.text() != text {
            self.line.set_text(text);
            cx.notify();
        }
    }

    pub fn set_availability(
        &mut self,
        availability: impl Into<Availability>,
        cx: &mut Context<Self>,
    ) {
        let availability = availability.into();
        if self.availability != availability {
            self.availability = availability;
            cx.notify();
        }
    }

    /// Show a secret's text, or its bullets again.
    pub(super) fn reveal_or_hide(&mut self, cx: &mut Context<Self>) {
        let other = match self.line.mask() {
            Mask::Bullets => Mask::Revealed,
            Mask::Revealed | Mask::Plain => Mask::Bullets,
        };
        self.line.reveal(other);
        cx.notify();
    }

    /// Change the line, and tell when its text is another.
    pub(crate) fn edit(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut LineEdit)) {
        let before = self.line.text().to_owned();
        change(&mut self.line);
        if self.line.text() != before && self.is_read_only() {
            self.line.set_text(&before); // what was typed is undone, and nobody is told of a change
        } else if self.line.text() != before {
            cx.emit(InputEvent::Changed);
        }
        self.show_caret(cx);
        cx.notify();
    }

    /// The caret shows at once after a key, then blinks.
    fn show_caret(&mut self, cx: &mut Context<Self>) {
        self.caret_shows = true;
        if !self.focused || motion::still(cx) {
            self.blinking = None;
            return;
        }
        self.blinking = Some(cx.spawn(async move |field, cx| {
            loop {
                cx.background_executor().timer(BLINK).await;
                let blinked = field.update(cx, |field, cx| {
                    field.caret_shows = !field.caret_shows;
                    cx.notify();
                });
                if blinked.is_err() {
                    return; // the field is gone
                }
            }
        }));
    }

    /// As it is about to be drawn, so this very frame takes letters: see [`Self::focused_once_seen`].
    pub(super) fn seen(&mut self, window: &mut Window, cx: &App) {
        if std::mem::replace(&mut self.keyboard, Keyboard::Given) == Keyboard::OnceSeen
            && !is_typing(cx)
        {
            window.focus(&self.focus);
        }
    }

    /// As it is drawn: whether the keyboard came or went. gpui's own focus events never reach a window that isn't
    /// the active one, as the UI tests' is.
    pub(super) fn focus_seen(&mut self, window: &Window, cx: &mut Context<Self>) {
        let focused = self.focus.is_focused(window);
        if focused == self.focused {
            return;
        }
        if focused {
            self.focused = true;
            self.take_over(cx);
            self.show_caret(cx);
            cx.notify();
        } else {
            self.leave(cx);
        }
    }

    /// Become the field being typed in. The one before is told that it is left: scrolled out of sight, it isn't drawn
    /// and would never notice.
    fn take_over(&self, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        let before = cx.try_global::<Editing>().map(|editing| editing.0.clone());
        let before = before.filter(|before| *before != this);
        cx.set_global(Editing(this));
        if let Some(before) = before.and_then(|before| before.upgrade()) {
            before.update(cx, |before, cx| before.leave(cx));
        }
    }

    fn leave(&mut self, cx: &mut Context<Self>) {
        if self.focused {
            self.focused = false;
            self.let_go();
            self.line.unmark();
            self.show_caret(cx);
            cx.emit(InputEvent::Left);
            cx.notify();
        }
    }

    /// The place in the text under `point`.
    fn place_at(&self, point: Point<Pixels>) -> usize {
        let Some(drawn) = &self.drawn else {
            return 0;
        };
        let x = (point.x - drawn.bounds.left() + self.scrolled).max(px(0.0));
        self.line.to_text(drawn.line.closest_index_for_x(x))
    }

    pub(super) fn pressed(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus);
        let at = self.place_at(event.position);
        match event.click_count {
            2 => self.line.select_word(at),
            3.. => self.line.select_all(),
            _ if event.modifiers.shift => self.line.place(at, Selecting::Extends),
            _ => self.line.place(at, Selecting::Moves),
        }
        self.dragging = event.click_count < 2;
        self.show_caret(cx);
        cx.notify();
    }

    pub(super) fn dragged(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !event.dragging() {
            return self.let_go(); // outside the window, where nobody said so
        }
        self.select_to(event.position, cx);
        self.pull(event.position, cx);
    }

    pub(super) fn let_go(&mut self) {
        self.dragging = false;
        self.pulling = None;
    }

    fn select_to(&mut self, point: Point<Pixels>, cx: &mut Context<Self>) {
        let at = self.place_at(point);
        self.line.place(at, Selecting::Extends);
        cx.notify();
    }

    /// While the pointer rests at `point`, past an end of the field, the selection goes on that way by itself.
    fn pull(&mut self, point: Point<Pixels>, cx: &mut Context<Self>) {
        let seen = self.drawn.as_ref().map(|drawn| drawn.bounds);
        let way = seen.and_then(|seen| past(point.x, seen));
        self.pulling = way.map(|way| {
            cx.spawn(async move |field, cx| {
                let pause = || cx.background_executor().timer(PULL);
                pause().await;
                let mut on = cx.clone();
                // Until the end of the text, or the field is gone.
                while let Ok(Pulled::On) =
                    field.update(&mut on, |field, cx| field.pulled(point, way, cx))
                {
                    pause().await;
                }
            })
        });
    }

    /// One step of [`pull`](Self::pull): as far as the pointer is, a letter at least.
    fn pulled(&mut self, point: Point<Pixels>, way: Step, cx: &mut Context<Self>) -> Pulled {
        let before = self.line.caret();
        self.select_to(point, cx);
        if self.line.caret() == before {
            self.line.step(way, Selecting::Extends);
        }
        if self.line.caret() == before {
            Pulled::Enough
        } else {
            Pulled::On
        }
    }

    /// `range`, or else what is composed or selected.
    fn over(&self, range: Option<Range<usize>>) -> Range<usize> {
        match range {
            Some(range) => self.line.from_utf16(&range),
            None => self.line.marked().unwrap_or_else(|| self.line.selection()),
        }
    }
}

/// Whether a selection being pulled goes on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pulled {
    On,
    Enough,
}

/// The way the text goes on from `x`, when that is past an end of `seen`.
fn past(x: Pixels, seen: Bounds<Pixels>) -> Option<Step> {
    if x < seen.left() {
        Some(Step::Back(Reach::Grapheme))
    } else if x > seen.right() {
        Some(Step::Forward(Reach::Grapheme))
    } else {
        None
    }
}

/// What Windows' text services ask and do: typed characters, dead keys, an input method's composition.
impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let (text, range) = self.line.shown_in_utf16(&range);
        *adjusted = Some(range);
        Some(text)
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.line.to_utf16(&self.line.selection()),
            reversed: self.line.is_reversed(),
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.line.marked().map(|marked| self.line.to_utf16(&marked))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.line.unmark();
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let over = self.over(range);
        self.edit(cx, |line| line.replace(over, text));
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let over = self.over(range);
        self.edit(cx, |line| {
            let composed = line.compose(over, text);
            if let Some(selected) = selected {
                let start = line.to_utf16(&(composed.start..composed.start)).start;
                let chosen = line.from_utf16(&(start + selected.start..start + selected.end));
                line.place(chosen.start, Selecting::Moves);
                line.place(chosen.end, Selecting::Extends);
            }
        });
    }

    /// Where `range` is drawn, so an input method's candidates open beside it.
    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let drawn = self.drawn.as_ref()?;
        let range = self.line.from_utf16(&range);
        let x = |offset: usize| {
            let shown = self.line.to_shown(offset);
            bounds.left() + drawn.line.x_for_index(shown) - self.scrolled
        };
        let (from, to) = (x(range.start), x(range.end));
        Some(Bounds::from_corners(
            gpui::point(from, bounds.top()),
            gpui::point(to, bounds.bottom()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let at = self.place_at(point);
        Some(self.line.to_utf16(&(at..at)).start)
    }
}
