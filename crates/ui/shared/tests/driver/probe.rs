/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:19.547403
+ Revised: 	2026/12/23 01:37:55.316632
*/

//! The page the driver is proven on: something to click, the least field that takes typed text, and a list to
//! scroll. It stands for no control of the app (those have pages of their own); its words are never shown to a
//! user, so they are in no catalog.

use bounty_board_ui_shared::{
    Located,
    driver::{Inspect, serve},
    harness::{App as Harness, Launch},
    native::app_area,
    theme,
};
use gpui::{
    App, Bounds, Context, ElementInputHandler, EntityInputHandler, FocusHandle, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, ParentElement, Pixels, Point, Render, ScrollHandle,
    StatefulInteractiveElement, Styled, UTF16Selection, Window, canvas, div, px, rgb,
};
use serde_json::{Value, json};
use std::{ops::Range, task::Poll, time::Duration};

const LINES: usize = 60;
/// The ground once it is heavy.
pub const HEAVY: u32 = 0x0033_66cc;
/// For how many tenths of a second it is busy.
const BUSY: u32 = 12;

/// Lets the rest of the window's work go first, without ever leaving it without any.
async fn after_what_waits() {
    let mut waited = false;
    std::future::poll_fn(|cx| {
        if std::mem::replace(&mut waited, true) {
            return Poll::Ready(());
        }
        cx.waker().wake_by_ref();
        Poll::Pending
    })
    .await;
}

/// Serves the page to the tests of this binary.
#[test]
#[ignore = "the window the other tests start"]
fn page() {
    serve("probe::page", Probe::new);
}

/// A page that fails as it opens.
#[test]
#[ignore = "started by the test of how a failure is told"]
fn broken_page() {
    serve("probe::broken_page", |_, _| -> Probe {
        panic!("the page has a bug")
    });
}

/// The page in a window of its own.
pub fn open() -> Harness {
    Harness::page("probe::page")
}

/// The page in a window of its own that the pointer gpui sees has not come into yet: [`Harness::drawn`] rests it in a
/// corner, which already sends the skittish button elsewhere.
pub fn untouched() -> Harness {
    let app = Harness::start(Launch::page("probe::page"));
    app.wait_for("the first frame", |state| state.frame() > 0);
    app
}

struct Probe {
    clicks: u32,
    /// Whether the pointer has come into the window: the skittish button is elsewhere from then on.
    pointer_came: bool,
    skittish_clicks: u32,
    /// Asking for a frame in every frame, as an animation does, once the spin button is clicked.
    spinning: bool,
    /// Drawn in another colour, and then so busy that the system waits for the frame.
    heavy: bool,
    text: String,
    keys: Vec<String>,
    focus: FocusHandle,
    scroll: ScrollHandle,
}

impl Probe {
    fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            clicks: 0,
            pointer_came: false,
            skittish_clicks: 0,
            spinning: false,
            heavy: false,
            text: String::new(),
            keys: Vec::new(),
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
        }
    }

    fn field(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (probe, focus) = (cx.entity(), self.focus.clone());
        let input = canvas(
            |_, _, _| {},
            move |bounds, (), window, cx| {
                window.handle_input(&focus, ElementInputHandler::new(bounds, probe), cx);
            },
        );
        div()
            .id("field")
            .track_focus(&self.focus)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|probe, _, window, _| window.focus(&probe.focus)),
            )
            .on_key_down(cx.listener(|probe, event: &KeyDownEvent, _, cx| {
                probe.keys.push(event.keystroke.unparse());
                cx.notify();
            }))
            .h(px(30.0))
            .bg(rgb(0x00dd_dddd))
            .child(self.text.clone())
            .child(input.absolute().size_full())
            .located("field")
    }

    /// A button that goes elsewhere as soon as the pointer comes into the window, as the header's notice did when the
    /// status line beside it got its words: in the frame after the one its place was read in.
    fn skittish(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let away = if self.pointer_came { 400.0 } else { 0.0 };
        div()
            .id("skittish")
            .ml(px(away))
            .w(px(160.0))
            .h(px(30.0))
            .bg(rgb(0x00cc_6600))
            .on_click(cx.listener(|probe, _, _, cx| {
                probe.skittish_clicks += 1;
                cx.notify();
            }))
            .child("catch me")
            .located("skittish")
    }

    fn list(&self) -> impl IntoElement + use<> {
        let line = |index: usize| {
            div()
                .h(px(24.0))
                .child(format!("line {index}"))
                .located(format!("line-{index}"))
        };
        div()
            .id("list")
            .h(px(200.0))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .children((0..LINES).map(line))
            .located("list")
    }
}

impl Probe {
    /// Once clicked, the page asks for a frame in every frame it draws.
    fn spin(cx: &Context<Self>) -> impl IntoElement + use<> {
        div()
            .id("spin")
            .h(px(20.0))
            .on_click(cx.listener(|probe, _, _, cx| {
                probe.spinning = true;
                cx.notify();
            }))
            .child("spin")
            .located("spin")
    }

    fn button(cx: &Context<Self>) -> impl IntoElement + use<> {
        div()
            .id("button")
            .h(px(40.0))
            .bg(rgb(0x0000_9966))
            .on_click(cx.listener(|probe, _, _, cx| {
                probe.clicks += 1;
                cx.notify();
            }))
            .child("click here")
            .located("button")
    }

    fn heavy(cx: &Context<Self>) -> impl IntoElement + use<> {
        div()
            .id("heavy")
            .h(px(20.0))
            .on_click(cx.listener(|probe, _, _, cx| {
                probe.heavy = true;
                cx.notify();
                cx.spawn(async |_, _| {
                    for _ in 0..BUSY {
                        std::thread::sleep(Duration::from_millis(100));
                        after_what_waits().await;
                    }
                })
                .detach();
            }))
            .child("be heavy")
            .located("heavy")
    }
}

impl Render for Probe {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.spinning {
            window.request_animation_frame();
        }
        let ground = if self.heavy { HEAVY } else { 0x00ff_ffff };
        div()
            .id("probe")
            .size_full()
            .flex()
            .flex_col()
            .gap_4()
            .p_4()
            .bg(rgb(ground))
            .on_mouse_move(cx.listener(|probe, _, _, cx| {
                if !probe.pointer_came {
                    probe.pointer_came = true;
                    cx.notify();
                }
            }))
            .child(Self::button(cx))
            .child(self.field(cx))
            .child(self.list())
            .child(Self::heavy(cx))
            .child(self.skittish(cx))
            .child(Self::spin(cx))
    }
}

impl Inspect for Probe {
    fn inspect(&self, window: &Window, cx: &App) -> Value {
        json!({
            "clicks": self.clicks,
            "skittish_clicks": self.skittish_clicks,
            "dark": theme::active(cx).dark,
            "heavy": self.heavy,
            "text": self.text,
            "keys": self.keys,
            "focused": self.focus.is_focused(window),
            "scrolled": -f32::from(self.scroll.offset().y),
            "area": app_area(window).map(|area| [area.left, area.top, area.width, area.height]),
        })
    }
}

/// The least that takes typed characters: they are added at the end.
impl EntityInputHandler for Probe {
    fn text_for_range(
        &mut self,
        _: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        None
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        None
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        None
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {}

    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.text.push_str(text);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace_text_in_range(range, text, window, cx);
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        None
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}
