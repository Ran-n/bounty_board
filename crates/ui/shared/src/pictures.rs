/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:13.591353
+ Revised: 	2026/12/23 21:55:15.223440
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
use image::{Frame, Rgba, RgbaImage, imageops::thumbnail};
use std::sync::{Arc, Mutex, PoisonError};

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
/// it is there in the first frame and in every capture, with words for what it shows like a [`Picture`].
pub struct BuiltIn {
    format: ImageFormat,
    bytes: &'static [u8],
    /// The picture as it was last drawn, for a place this many pixels of the screen wide; none when it can't be read.
    decoded: Mutex<Option<(u32, Option<Arc<RenderImage>>)>>,
}

impl BuiltIn {
    pub const fn new(format: ImageFormat, bytes: &'static [u8]) -> Self {
        Self {
            format,
            bytes,
            decoded: Mutex::new(None),
        }
    }

    /// The picture for a place `side` pixels of the screen wide and high; `None` (logged) when it can't be read.
    fn decoded(&self, side: u32, cx: &App) -> Option<Arc<RenderImage>> {
        let mut kept = self.decoded.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, decoded)) = kept.as_ref().filter(|(at, _)| *at == side) {
            return decoded.clone();
        }
        let decoded = self.read(side, cx);
        *kept = Some((side, decoded.clone()));
        decoded
    }

    fn read(&self, side: u32, cx: &App) -> Option<Arc<RenderImage>> {
        let image = Image::from_bytes(self.format, self.bytes.to_vec());
        let decoded = image.to_image_data(cx.svg_renderer());
        let decoded = decoded
            .inspect_err(|error| {
                tracing::error!(target: "bounty_board::window", "a picture built into the app can't be read: {error:#}");
            })
            .ok()?;
        match self.format {
            ImageFormat::Svg => drawn_to_size(&decoded, side),
            _ => Some(decoded),
        }
    }
}

/// An SVG as gpui 0.2.2 decodes it, made ready to draw at most `side` pixels wide and high. gpui hands over what its
/// renderer drew as it is, red first and each colour multiplied by its opacity, where it draws blue first and
/// unmultiplied (it converts every other format): red and blue changed places. And drawn from its full size down to a
/// small place, thin lines came out broken, as only four pixels are read for each one shown.
fn drawn_to_size(svg: &RenderImage, side: u32) -> Option<Arc<RenderImage>> {
    let size = svg.size(0);
    let (width, height) = (size.width.0.unsigned_abs(), size.height.0.unsigned_abs());
    let mut pixels = RgbaImage::from_raw(width, height, svg.as_bytes(0)?.to_vec())?;
    let by = f64::from(side) / f64::from(width.max(height).max(1));
    if by < 1.0 {
        let to = |long: u32| ((f64::from(long) * by).round() as u32).max(1);
        pixels = thumbnail(&pixels, to(width), to(height));
    }
    for Rgba([red, green, blue, opacity]) in pixels.pixels_mut() {
        std::mem::swap(red, blue);
        for colour in [red, green, blue] {
            let whole = u32::from(*colour) * 255 / u32::from(*opacity).max(1);
            *colour = u8::try_from(whole).unwrap_or(u8::MAX);
        }
    }
    Some(Arc::new(RenderImage::new(vec![Frame::new(pixels)])))
}

/// `picture` in a square `size` points wide, `label` its hint; the mark of a missing picture if it can't be read.
pub fn built_in(
    id: impl Into<SharedString>,
    (picture, label): (&'static BuiltIn, impl Into<SharedString>),
    size: f32,
) -> AnyElement {
    BuiltInPlace {
        id: id.into(),
        picture,
        label: label.into(),
        size,
    }
    .into_any_element()
}

/// Where a [`BuiltIn`] is drawn: how large it is on the screen is known once it is.
#[derive(IntoElement)]
struct BuiltInPlace {
    id: SharedString,
    picture: &'static BuiltIn,
    label: SharedString,
    size: f32,
}

impl RenderOnce for BuiltInPlace {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let side = (self.size * window.scale_factor()).round().max(1.0) as u32;
        let shown = match self.picture.decoded(side, cx) {
            Some(decoded) => paint::painted(decoded, ObjectFit::Contain, 0.0).into_any_element(),
            None => stand_in(Icon::BrokenImageOutlined, cx)(),
        };
        div()
            .id(crate::controls::part(&self.id, "place"))
            .flex_none()
            .size(px(self.size))
            .child(shown)
            .tooltip(crate::controls::tip(self.label))
            .located(self.id)
    }
}

#[cfg(test)]
mod tests {
    use super::BuiltIn;
    use gpui::{ImageFormat, TestAppContext};

    static HUT: BuiltIn = BuiltIn::new(
        ImageFormat::Svg,
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 256" width="512" height="256">
            <rect width="256" height="256" fill="#c9944f"/>
            <rect x="256" width="256" height="256" fill="#c9944f" fill-opacity="0.5"/></svg>"##,
    );

    /// Breren's logo had blue huts for brown ones: gpui draws blue first and was handed red first.
    #[gpui::test]
    fn regression_an_svg_keeps_its_colours_at_the_size_it_is_drawn(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let drawn = HUT.decoded(48, cx).expect("it reads");
            let size = drawn.size(0);
            assert_eq!((size.width.0, size.height.0), (48, 24));
            let pixels = drawn.as_bytes(0).expect("its pixels");
            assert_eq!(pixels[..4], [0x4f, 0x94, 0xc9, 0xff], "blue, green, red");
            let faint = &pixels[47 * 4..48 * 4];
            assert!((126..=129).contains(&faint[3]), "half seen: {faint:?}");
            for (drawn, asked) in faint.iter().zip([0x4f_u8, 0x94, 0xc9]) {
                assert!(drawn.abs_diff(asked) <= 2, "not darkened: {faint:?}");
            }
            let larger = HUT.decoded(96, cx).expect("on a denser screen");
            assert_eq!(larger.size(0).width.0, 96);
        });
    }
}
