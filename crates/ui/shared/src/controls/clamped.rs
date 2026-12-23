/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:16:57.813532
+ Revised: 	2026/12/20 11:52:11.047075
*/

//! Text of a few lines at most, ending in "…" when there is more. gpui's `line_clamp` cuts through the last line, which
//! it leaves unwrapped.

use gpui::{
    App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, Pixels, SharedString, Size, Style, TextStyle, Window, WrappedLine, size,
};

const MORE: &str = "…";

/// `text` on up to `lines` lines, in the style around it. What is cut is told nowhere here: give the text as a hint
/// ([`tip`](super::tip)) too.
pub struct Clamped {
    text: SharedString,
    lines: usize,
}

impl Clamped {
    pub fn new(text: impl Into<SharedString>, lines: usize) -> Self {
        Self {
            text: text.into(),
            lines: lines.max(1),
        }
    }
}

impl IntoElement for Clamped {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

/// What is drawn, and how it was asked for.
pub struct Cut {
    words: Words,
    style: TextStyle,
}

#[derive(Clone)]
struct Words {
    text: SharedString,
    lines: usize,
}

impl Words {
    /// The lines of the longest start of the text that fits in `width`, whole words when there is a space to cut at.
    fn fit(&self, width: Option<Pixels>, style: &TextStyle, window: &Window) -> Vec<WrappedLine> {
        let whole = shape(&self.text, width, style, window);
        if rows(&whole) <= self.lines {
            return whole;
        }
        let ends: Vec<usize> = self.text.char_indices().map(|(at, _)| at).collect();
        let cut = |chars: usize| {
            let start = &self.text[..ends[chars]];
            let words = start.rsplit_once(' ').map_or(start, |(words, _)| words);
            shape(&format!("{}{MORE}", words.trim_end()), width, style, window)
        };
        let (mut fits, mut spills) = (0, ends.len());
        while spills - fits > 1 {
            let middle = fits.midpoint(spills);
            if rows(&cut(middle)) <= self.lines {
                fits = middle;
            } else {
                spills = middle;
            }
        }
        cut(fits)
    }
}

/// `text` wrapped to `width`; nothing, logged, when the system can't shape it.
fn shape(
    text: &str,
    width: Option<Pixels>,
    style: &TextStyle,
    window: &Window,
) -> Vec<WrappedLine> {
    let font_size = style.font_size.to_pixels(window.rem_size());
    let runs = [style.to_run(text.len())];
    let shaped =
        window
            .text_system()
            .shape_text(text.to_owned().into(), font_size, &runs, width, None);
    shaped
        .inspect_err(|error| {
            tracing::warn!(target: "bounty_board::window", "a text can't be drawn: {error:#}");
        })
        .map(Vec::from_iter)
        .unwrap_or_default()
}

fn rows(lines: &[WrappedLine]) -> usize {
    let rows = lines.iter().map(|line| line.wrap_boundaries().len() + 1);
    rows.sum()
}

fn line_height(style: &TextStyle, window: &Window) -> Pixels {
    let font_size = style.font_size.to_pixels(window.rem_size());
    style
        .line_height
        .to_pixels(font_size.into(), window.rem_size())
}

fn measure(lines: &[WrappedLine], line_height: Pixels) -> Size<Pixels> {
    lines.iter().fold(Size::default(), |all, line| {
        let one = line.size(line_height);
        size(all.width.max(one.width).ceil(), all.height + one.height)
    })
}

impl Element for Clamped {
    type RequestLayoutState = Cut;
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
    ) -> (LayoutId, Cut) {
        let (words, style) = (
            Words {
                text: self.text.clone(),
                lines: self.lines,
            },
            window.text_style(),
        );
        let (measured, look) = (words.clone(), style.clone());
        let layout =
            window.request_measured_layout(Style::default(), move |known, available, window, _| {
                let width = known.width.or(match available.width {
                    AvailableSpace::Definite(width) => Some(width),
                    AvailableSpace::MinContent | AvailableSpace::MaxContent => None,
                });
                let lines = measured.fit(width, &look, window);
                measure(&lines, line_height(&look, window))
            });
        (layout, Cut { words, style })
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Cut,
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        cut: &mut Cut,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let line_height = line_height(&cut.style, window);
        let mut origin = bounds.origin;
        for line in cut.words.fit(Some(bounds.size.width), &cut.style, window) {
            let align = cut.style.text_align;
            let painted = line.paint(origin, line_height, align, Some(bounds), window, cx);
            if let Err(error) = painted {
                tracing::warn!(target: "bounty_board::window", "a text wasn't drawn: {error:#}");
            }
            origin.y += line.size(line_height).height;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Words, rows};
    use gpui::{TestAppContext, TextStyle, px};

    const SAID: &str = "The site took too long to answer, so nothing was read";

    fn fit(
        text: &'static str,
        width: f32,
        lines: usize,
        cx: &mut TestAppContext,
    ) -> (usize, usize) {
        let words = Words {
            text: text.into(),
            lines,
        };
        let cx = cx.add_empty_window();
        cx.update(|window, _| {
            let fitted = words.fit(Some(px(width)), &TextStyle::default(), window);
            (rows(&fitted), fitted.iter().map(|line| line.len()).sum())
        })
    }

    #[gpui::test]
    fn unit_text_that_fits_is_whole(cx: &mut TestAppContext) {
        assert_eq!(fit(SAID, 5000.0, 2, cx), (1, SAID.len()));
        assert_eq!(fit("", 50.0, 2, cx), (1, 0));
    }

    #[gpui::test]
    fn unit_longer_text_is_cut_to_its_lines(cx: &mut TestAppContext) {
        for lines in 1..4 {
            let (rows, length) = fit(SAID, 100.0, lines, cx);
            assert!(rows <= lines, "{rows} rows for {lines}");
            assert!((1..SAID.len()).contains(&length), "{length}");
        }
    }

    #[gpui::test]
    fn unit_a_word_longer_than_a_line_never_spills(cx: &mut TestAppContext) {
        let (rows, _) = fit("ññññññññññññññññññññññññññññññ", 60.0, 1, cx);
        assert_eq!(rows, 1);
    }
}
