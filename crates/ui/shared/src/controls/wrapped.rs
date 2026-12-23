/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 10:15:48.530696
+ Revised: 	2026/12/21 10:54:01.867662
*/

//! Text on as many lines as it needs, broken between words only. gpui's own wrapping also breaks before a ";", a "(" or
//! any sign it doesn't count as part of a word, which then starts a line; Python's Flutter text never does.

use gpui::{
    App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, Pixels, SharedString, Size, Style, TextStyle, Window, WrappedLine, size,
};

/// `text`, in the style around it, broken at its spaces where it is wider than its place.
pub struct Wrapped {
    text: SharedString,
}

impl Wrapped {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into() }
    }
}

impl IntoElement for Wrapped {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

/// The lines of `text` in `width`: as many words on each as fit; a word wider than a line alone is cut between its
/// letters, so that no line is wider than `width` (right-aligned, it would cover what is beside it).
fn broken(text: &str, width: Option<Pixels>, style: &TextStyle, window: &Window) -> Vec<String> {
    let fits = |line: &str| width.is_none_or(|width| shape(line, style, window).width() <= width);
    let mut lines: Vec<String> = Vec::new();
    for word in text.split(' ').filter(|word| !word.is_empty()) {
        let longer = lines.last().map(|line| format!("{line} {word}"));
        match longer {
            Some(longer) if fits(&longer) => {
                if let Some(last) = lines.last_mut() {
                    *last = longer;
                }
            }
            Some(_) | None => lines.extend(pieces(word, &fits)),
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// `word` on lines of its own: whole when it fits, else cut between its letters, at least one on each line.
fn pieces(word: &str, fits: &impl Fn(&str) -> bool) -> Vec<String> {
    if fits(word) {
        return vec![word.to_owned()];
    }
    let mut pieces = vec![String::new()];
    for letter in word.chars() {
        let last = pieces.last_mut().filter(|piece| {
            let longer = format!("{piece}{letter}");
            piece.is_empty() || fits(&longer)
        });
        match last {
            Some(piece) => piece.push(letter),
            None => pieces.push(letter.to_string()),
        }
    }
    pieces
}

/// One line of `text`, unwrapped; empty, logged, when the system can't shape it.
fn shape(text: &str, style: &TextStyle, window: &Window) -> WrappedLine {
    let font_size = style.font_size.to_pixels(window.rem_size());
    let runs = [style.to_run(text.len())];
    let shaped =
        window
            .text_system()
            .shape_text(text.to_owned().into(), font_size, &runs, None, None);
    let line = shaped
        .inspect_err(|error| {
            tracing::warn!(target: "bounty_board::window", "a text can't be drawn: {error:#}");
        })
        .ok()
        .and_then(|lines| lines.into_iter().next());
    line.unwrap_or_default()
}

fn line_height(style: &TextStyle, window: &Window) -> Pixels {
    let font_size = style.font_size.to_pixels(window.rem_size());
    style
        .line_height
        .to_pixels(font_size.into(), window.rem_size())
}

/// How much room `lines` take.
fn measure(lines: &[String], style: &TextStyle, window: &Window) -> Size<Pixels> {
    let height = line_height(style, window);
    lines.iter().fold(Size::default(), |all, line| {
        let width = shape(line, style, window).width();
        size(all.width.max(width).ceil(), all.height + height)
    })
}

impl Element for Wrapped {
    type RequestLayoutState = TextStyle;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, TextStyle) {
        let (text, style) = (self.text.clone(), window.text_style());
        let look = style.clone();
        let layout =
            window.request_measured_layout(Style::default(), move |known, available, window, _| {
                let width = known.width.or(match available.width {
                    AvailableSpace::Definite(width) => Some(width),
                    AvailableSpace::MinContent | AvailableSpace::MaxContent => None,
                });
                measure(&broken(&text, width, &look, window), &look, window)
            });
        (layout, style)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut TextStyle,
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        style: &mut TextStyle,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let height = line_height(style, window);
        let mut origin = bounds.origin;
        for words in broken(&self.text, Some(bounds.size.width), style, window) {
            let line = shape(&words, style, window);
            let painted = line.paint(origin, height, style.text_align, Some(bounds), window, cx);
            if let Err(error) = painted {
                tracing::warn!(target: "bounty_board::window", "a text wasn't drawn: {error:#}");
            }
            origin.y += height;
        }
    }
}

#[cfg(test)]
mod tests;
