/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:13.591353
+ Revised: 	2026/12/23 18:39:16.475577
*/

//! Pictures: shown small with what they are said, and enlarged in place, never in a dialog ([`stage`]).

mod addresses;
mod kept;
mod paint;
pub mod stage;

pub(crate) use kept::Wanted;
#[cfg(test)]
pub(crate) use kept::testing;

pub use addresses::read_with;
pub use stage::{Stage, enlarged_height, picture_arrow};

use crate::{
    Located,
    icons::{Icon, icon},
    located::note_picture,
    style::ROUND,
    theme,
};
use bounty_board_core::pictures::ImageSource;
use gpui::{
    AnyElement, App, Image, ImageFormat, InteractiveElement, IntoElement, Length, ObjectFit,
    ParentElement, RenderImage, RenderOnce, SharedString, StatefulInteractiveElement, Styled,
    Window, div, prelude::FluentBuilder, px,
};
use std::sync::{Arc, OnceLock};

/// The mark in the place of a picture that isn't there.
const MARK: f32 = 28.0;
/// The shape of the place kept for a [`tall`](Picture::tall) picture until its own is known, width to height.
const UNREAD_SHAPE: f32 = 4.0 / 3.0;

/// A picture: its saved copy, or what is at its address until there is one, read by whom [`read_with`] was given.
/// Until it is read a quiet mark holds its place, and
/// another when it can't be. Its label says what it shows; it is required, and the hint under the pointer.
#[derive(IntoElement)]
pub struct Picture {
    id: SharedString,
    source: ImageSource,
    label: SharedString,
    width: Length,
    height: Length,
    /// As tall as this, and as wide as its own shape makes it.
    tall: Option<f32>,
    fit: ObjectFit,
    hinted: bool,
}

impl Picture {
    /// `id` keeps its place between frames and is unique in the window.
    pub fn new(
        id: impl Into<SharedString>,
        source: &ImageSource,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            source: source.clone(),
            label: label.into(),
            width: gpui::relative(1.0).into(),
            height: gpui::relative(1.0).into(),
            tall: None,
            fit: ObjectFit::Contain,
            hinted: true,
        }
    }

    /// Its place, which the picture is fitted in; all the room there is unless told.
    #[must_use]
    pub fn size(mut self, width: impl Into<Length>, height: impl Into<Length>) -> Self {
        (self.width, self.height) = (width.into(), height.into());
        self
    }

    /// `height` tall and as wide as its own shape makes it, so pictures side by side are equally tall with nothing
    /// between them; no wider than the room there is. One not read keeps a place of [`UNREAD_SHAPE`].
    #[must_use]
    pub fn tall(mut self, height: f32) -> Self {
        self.tall = Some(height);
        self
    }

    /// Fill the place, its edges cut where the shapes differ; its corners are square then, as gpui rounds the whole
    /// picture and not the part in sight.
    #[must_use]
    pub fn covering(mut self) -> Self {
        self.fit = ObjectFit::Cover;
        self
    }

    /// Without the hint: what holds it says it already.
    #[must_use]
    pub fn labelled_outside(mut self) -> Self {
        self.hinted = false;
        self
    }
}

/// What stands where a picture should: `mark` in the middle of its place.
fn stand_in(mark: Icon, cx: &App) -> impl Fn() -> AnyElement + use<> {
    let dim = theme::active(cx).fg_dim;
    move || {
        let mark = icon(mark, MARK, gpui::Hsla::from(dim).opacity(0.6));
        let place = div().size_full().flex().items_center().justify_center();
        place.child(mark).into_any_element()
    }
}

impl RenderOnce for Picture {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let label = self.label;
        let place = match self.tall {
            Some(tall) => (gpui::relative(1.0).into(), px(tall).into()),
            None => (self.width, self.height),
        };
        let wanted = Wanted::new(&self.source, place, &self.fit, window);
        // a failure is logged where it is read, and the mark drawn says so
        let read = kept::read(&wanted, window, cx);
        let (width, height) = self.tall.map_or(place, |tall| {
            let shape = read.as_ref().and_then(|read| read.as_ref().ok()?.shape);
            let width = px(tall * shape.unwrap_or(UNREAD_SHAPE));
            (width.into(), px(tall).into())
        });
        note_picture(&self.id, (&self.source, &label, read.is_some()), cx);
        let shown = match read {
            Some(Ok(read)) => paint::painted(read.image, self.fit, ROUND).into_any_element(),
            Some(Err(_)) => stand_in(Icon::BrokenImageOutlined, cx)(),
            None => stand_in(Icon::ImageOutlined, cx)(),
        };
        let picture = div()
            .id(self.id.clone())
            // Out of the flow, or its own shape would decide its height and the place cut it.
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(shown);
        div()
            .id(crate::controls::part(&self.id, "place"))
            .relative()
            .flex_none()
            .w(width)
            .max_w_full()
            .h(height)
            .rounded(px(ROUND))
            .overflow_hidden()
            .child(picture)
            .when(self.hinted && !label.is_empty(), |place| {
                place.tooltip(crate::controls::tip(label))
            })
            .located(self.id)
    }
}

/// A picture the app carries in itself (its icon, Breren's logo): decoded on the UI thread the first time it is drawn, so
/// it is there in the first frame and in every capture, with words for what it shows like a [`Picture`]. The bytes, and
/// the picture once it was decoded (`None`: it can't be, logged).
pub struct BuiltIn {
    format: ImageFormat,
    bytes: &'static [u8],
    decoded: OnceLock<Option<Arc<RenderImage>>>,
}

impl BuiltIn {
    pub const fn new(format: ImageFormat, bytes: &'static [u8]) -> Self {
        Self {
            format,
            bytes,
            decoded: OnceLock::new(),
        }
    }

    fn decoded(&self, cx: &App) -> Option<Arc<RenderImage>> {
        let decode = || {
            let image = Image::from_bytes(self.format, self.bytes.to_vec());
            let decoded = image.to_image_data(cx.svg_renderer());
            decoded
                .inspect_err(|error| {
                    tracing::error!(target: "bounty_board::window", "a picture built into the app can't be read: {error:#}");
                })
                .ok()
        };
        self.decoded.get_or_init(decode).clone()
    }
}

/// `picture` in a square `size` pixels wide, `label` its hint; the mark of a missing picture if it can't be read.
pub fn built_in(
    id: impl Into<SharedString>,
    (picture, label): (&'static BuiltIn, impl Into<SharedString>),
    size: f32,
    cx: &App,
) -> AnyElement {
    let id = id.into();
    let shown = match picture.decoded(cx) {
        Some(decoded) => paint::painted(decoded, ObjectFit::Contain, 0.0).into_any_element(),
        None => stand_in(Icon::BrokenImageOutlined, cx)(),
    };
    div()
        .id(crate::controls::part(&id, "place"))
        .flex_none()
        .size(px(size))
        .child(shown)
        .tooltip(crate::controls::tip(label))
        .located(id)
        .into_any_element()
}
