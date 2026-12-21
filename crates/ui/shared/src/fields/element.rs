/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:12.253544
+ Revised: 	2026/12/20 17:50:17.712542
*/

//! Drawing a field's line: the text or its bullets, the selection, what is being composed, and the caret. While the
//! field is in use the line is moved left as far as it takes to keep the caret in sight; else it shows its start.

use super::input::TextInput;
use crate::theme;
use gpui::{
    App, Bounds, ContentMask, DispatchPhase, Element, ElementId, ElementInputHandler, Entity,
    GlobalElementId, Hsla, InspectorElementId, IntoElement, LayoutId, MouseMoveEvent, MouseUpEvent,
    Pixels, ShapedLine, SharedString, Style, TextRun, UnderlineStyle, Window, fill, point, px,
    relative, size,
};

/// How wide the caret is.
const CARET: f32 = 1.5;

/// The line as last drawn, for the pointer to find its place in.
pub(super) struct Drawn {
    pub(super) line: ShapedLine,
    pub(super) bounds: Bounds<Pixels>,
}

pub(super) struct LineElement {
    pub(super) input: Entity<TextInput>,
    /// Shown while the field is empty.
    pub(super) hint: SharedString,
}

/// The line laid out.
pub(super) struct Laid {
    text: ShapedLine,
    /// The hint, when there is no text.
    hint: Option<ShapedLine>,
    scrolled: Pixels,
}

impl IntoElement for LineElement {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl LineElement {
    fn lay_out(&self, width: Pixels, window: &Window, cx: &App) -> Laid {
        let input = self.input.read(cx);
        let line = &input.line;
        let style = window.text_style();
        let size = style.font_size.to_pixels(window.rem_size());
        let shown = line.shown().into_owned();
        let hint = shown.is_empty().then(|| {
            let runs = [run(&style, self.hint.len(), theme::active(cx).hint())];
            window
                .text_system()
                .shape_line(self.hint.clone(), size, &runs, None)
        });
        let marked = line.marked().map_or(shown.len()..shown.len(), |marked| {
            line.to_shown(marked.start)..line.to_shown(marked.end)
        });
        let composed = TextRun {
            underline: Some(UnderlineStyle {
                color: Some(style.color),
                thickness: px(1.0),
                wavy: false,
            }),
            ..run(&style, marked.len(), style.color)
        };
        let runs = [
            run(&style, marked.start, style.color),
            composed,
            run(&style, shown.len() - marked.end, style.color),
        ];
        let runs: Vec<TextRun> = runs.into_iter().filter(|run| run.len > 0).collect();
        let text = window
            .text_system()
            .shape_line(shown.into(), size, &runs, None);
        let caret = input.is_focused(window);
        let caret = caret.then(|| text.x_for_index(line.to_shown(line.caret())));
        let scrolled = scrolled(input.scrolled, caret, (text.width, width));
        Laid {
            text,
            hint,
            scrolled,
        }
    }
}

fn run(style: &gpui::TextStyle, len: usize, color: Hsla) -> TextRun {
    TextRun {
        len,
        font: style.font(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

/// How far left a line `long` wide is moved in `room`, from `now`, so that the caret shows and no room is wasted. Not at
/// all without a caret: whoever reads the field reads it from its start.
fn scrolled(now: Pixels, caret: Option<Pixels>, (long, room): (Pixels, Pixels)) -> Pixels {
    let Some(caret) = caret else {
        return px(0.0);
    };
    let room = room - px(CARET);
    let seen = now.min(caret).max(caret - room);
    seen.min(long - room).max(px(0.0))
}

impl Element for LineElement {
    type RequestLayoutState = ();
    type PrepaintState = Laid;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Laid {
        self.input.update(cx, |input, cx| input.seen(window, cx));
        self.lay_out(bounds.size.width, window, cx)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        laid: &mut Laid,
        window: &mut Window,
        cx: &mut App,
    ) {
        let input = self.input.read(cx);
        if input.availability.is_enabled() {
            let focus = input.focus.clone();
            let handler = ElementInputHandler::new(bounds, self.input.clone());
            window.handle_input(&focus, handler, cx);
            follows(&self.input, window);
        }
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            self.paint_line((bounds, laid), window, cx);
        });
        let (line, scrolled) = (laid.text.clone(), laid.scrolled);
        self.input.update(cx, |input, _| {
            input.drawn = Some(Drawn { line, bounds });
            input.scrolled = scrolled;
        });
        // Afterwards: telling that the keyboard went may change what is being drawn.
        let input = self.input.clone();
        window.defer(cx, move |window, cx| {
            input.update(cx, |input, cx| input.focus_seen(window, cx));
        });
    }
}

/// Once pressed, the selection follows the pointer wherever it goes until the button is let go: the field's own
/// element hears only of what happens over it.
fn follows(input: &Entity<TextInput>, window: &mut Window) {
    let field = input.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        if phase == DispatchPhase::Capture && field.read(cx).dragging {
            field.update(cx, |input, cx| input.dragged(event, cx));
        }
    });
    let field = input.clone();
    window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
        if phase == DispatchPhase::Capture && field.read(cx).dragging {
            field.update(cx, |input, _| input.let_go());
        }
    });
}

impl LineElement {
    fn paint_line(
        &self,
        (bounds, laid): (Bounds<Pixels>, &Laid),
        window: &mut Window,
        cx: &mut App,
    ) {
        let palette = theme::active(cx);
        let input = self.input.read(cx);
        let focused = input.focus.is_focused(window) && input.availability.is_enabled();
        let caret_shows = focused && input.caret_shows;
        let selection = input.line.selection();
        let x = |offset: usize| {
            bounds.left() + laid.text.x_for_index(input.line.to_shown(offset)) - laid.scrolled
        };
        let (from, to, caret) = (x(selection.start), x(selection.end), x(input.line.caret()));
        if focused && from != to {
            let selected =
                Bounds::from_corners(point(from, bounds.top()), point(to, bounds.bottom()));
            window.paint_quad(fill(selected, Hsla::from(palette.primary).opacity(0.35)));
        }
        let line = laid.hint.as_ref().unwrap_or(&laid.text);
        let origin = point(bounds.left() - laid.scrolled, bounds.top());
        if let Err(error) = line.paint(origin, window.line_height(), window, cx) {
            tracing::error!(target: "bounty_board::window", "a field's text could not be drawn: {error:#}");
        }
        if caret_shows {
            let tall = size(px(CARET), bounds.size.height);
            window.paint_quad(fill(
                Bounds::new(point(caret, bounds.top()), tall),
                Hsla::from(palette.fg),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CARET, scrolled};
    use gpui::px;

    #[test]
    fn unit_a_long_line_moves_only_as_far_as_the_caret_needs() {
        let room = px(100.0 + CARET);
        let to =
            |now: f32, caret: f32, long: f32| scrolled(px(now), Some(px(caret)), (px(long), room));
        assert_eq!(to(0.0, 50.0, 80.0), px(0.0), "it fits");
        assert_eq!(to(0.0, 300.0, 300.0), px(200.0), "typing at the end");
        assert_eq!(to(200.0, 250.0, 300.0), px(200.0), "the caret is in sight");
        assert_eq!(to(200.0, 40.0, 300.0), px(40.0), "moved back");
        assert_eq!(
            to(200.0, 120.0, 120.0),
            px(20.0),
            "shortened: no room is wasted"
        );
        let left = scrolled(px(200.0), None, (px(300.0), room));
        assert_eq!(left, px(0.0), "nobody types in it: its start");
    }
}
