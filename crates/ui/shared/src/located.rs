/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:19.428745
+ Revised: 	2026/12/21 12:37:02.250289
*/

//! Names for the parts of the window the UI tests click, type in and look at. A test asks for `check-now`, never
//! for a place in pixels, so a layout change moves the click with it.

use bounty_board_core::pictures::ImageSource;
use gpui::{App, IntoElement, SharedString, Window};

/// Gives an element a name the UI tests find it by: the last call on it, since what comes back is only an element.
/// In a build without the `test-driver` feature (every build for the user) it changes nothing.
pub trait Located: IntoElement + Sized {
    /// `name` is unique in the window: kebab-case, with the thing's ID where there are several (`store-12-map`).
    #[cfg(feature = "test-driver")]
    fn located(self, name: impl Into<SharedString>) -> impl IntoElement {
        crate::driver::marked::Marked::new(name.into(), self)
    }

    #[cfg(not(feature = "test-driver"))]
    fn located(self, _name: impl Into<SharedString>) -> impl IntoElement {
        self
    }
}

impl<E: IntoElement> Located for E {}

/// Called first in every `render` of a window's root view, which is drawn before any other: the names recorded so
/// far were the last frame's. Does nothing in a build without the `test-driver` feature.
pub fn begin_frame(window: &Window, cx: &mut App) {
    #[cfg(feature = "test-driver")]
    crate::driver::registry::begin_frame(window, cx);
    #[cfg(not(feature = "test-driver"))]
    let _ = (window, cx);
}

/// Tell the UI tests what the picture `name` is drawn from and said to show, and whether it has been read yet; nothing
/// in a build for the user.
pub(crate) fn note_picture(
    name: &SharedString,
    (source, label): (&ImageSource, &str),
    (window, cx): (&mut Window, &mut App),
) {
    #[cfg(feature = "test-driver")]
    {
        let read = crate::pictures::is_read(source, window, cx);
        let source = match source {
            ImageSource::File(path) => path.to_string_lossy(),
            ImageSource::Url(url) => url.as_str().into(),
        };
        crate::driver::registry::picture(name, (&source, label, read), cx);
    }
    #[cfg(not(feature = "test-driver"))]
    let _ = (name, source, label, window, cx);
}

/// Tell the UI tests the words on the button `name` being drawn; nothing in a build for the user.
pub(crate) fn note_label(name: &SharedString, words: &SharedString, cx: &mut App) {
    #[cfg(feature = "test-driver")]
    crate::driver::registry::label(name, words, cx);
    #[cfg(not(feature = "test-driver"))]
    let _ = (name, words, cx);
}

/// Tell the UI tests what the text field being drawn shows (a secret's bullets); nothing in a build for the user.
pub(crate) fn note_text(input: &gpui::Entity<crate::fields::TextInput>, cx: &mut App) {
    #[cfg(feature = "test-driver")]
    {
        let input = input.read(cx);
        let composing = input.composing().map(str::to_owned);
        let selected = Some(input.selected()).filter(|selected| !selected.is_empty());
        let selected = selected.map(str::to_owned);
        let (name, shown) = (input.id.clone(), input.shown());
        crate::driver::registry::text(&name, (shown, composing, selected), cx);
    }
    #[cfg(not(feature = "test-driver"))]
    let _ = (input, cx);
}

/// Tell the UI tests that the control `name` being drawn is the one picked; nothing in a build for the user.
pub(crate) fn note_selected(name: &SharedString, cx: &mut App) {
    #[cfg(feature = "test-driver")]
    crate::driver::registry::selected(name, cx);
    #[cfg(not(feature = "test-driver"))]
    let _ = (name, cx);
}

/// Tell the UI tests the words of a hint being drawn; nothing in a build for the user.
pub(crate) fn note_hint(words: &SharedString, cx: &mut App) {
    #[cfg(feature = "test-driver")]
    crate::driver::registry::hint(words, cx);
    #[cfg(not(feature = "test-driver"))]
    let _ = (words, cx);
}
