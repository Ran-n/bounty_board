/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:13.591353
+ Revised: 	2026/12/20 13:05:19.182252
*/

//! Pictures: shown small with what they are said, and enlarged in place, never in a dialog ([`stage`]).

mod addresses;
pub mod stage;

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
    AnyElement, App, InteractiveElement, IntoElement, Length, ObjectFit, ParentElement, RenderOnce,
    Resource, SharedString, StatefulInteractiveElement, Styled, StyledImage, Window, div, img,
    prelude::FluentBuilder, px,
};

/// The mark in the place of a picture that isn't there.
const MARK: f32 = 28.0;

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

fn drawn_from(source: &ImageSource) -> gpui::ImageSource {
    let resource: Resource = match source {
        ImageSource::File(path) => Resource::Path(path.as_path().into()),
        ImageSource::Url(url) => Resource::Uri(url.clone().into()),
    };
    gpui::ImageSource::Resource(resource)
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
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let label = self.label;
        note_picture(&self.id, (&self.source, &label), cx);
        let picture = img(drawn_from(&self.source))
            .id(self.id.clone())
            // Out of the flow, or its own shape would decide its height and the place cut it.
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .object_fit(self.fit)
            .rounded(px(ROUND))
            .with_loading(stand_in(Icon::ImageOutlined, cx))
            .with_fallback(stand_in(Icon::BrokenImageOutlined, cx));
        div()
            .id(crate::controls::part(&self.id, "place"))
            .relative()
            .flex_none()
            .w(self.width)
            .h(self.height)
            .rounded(px(ROUND))
            .overflow_hidden()
            .child(picture)
            .when(self.hinted && !label.is_empty(), |place| {
                place.tooltip(crate::controls::tip(label))
            })
            .located(self.id)
    }
}
