/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:13.674035
+ Revised: 	2026/12/20 02:48:13.674035
*/

//! A picture enlarged where it was clicked: as wide as its card, most of the window's height, with a cross, "Open in
//! browser" for the original, and arrows and "n / total" when its set has several. A click on it makes it small
//! again. Which set and picture is enlarged is the view's `EnlargedPicture`.

use super::Picture;
use crate::{
    Located,
    controls::{Availability, Button, IconButton, Pressable, part, tip},
    icons::Icon,
    links,
    style::{ROUND, column, note, row},
    theme,
};
use bounty_board_core::{enlarged::Turn, pictures::ImageSource};
use bounty_board_i18n::{t, t_with};
use bounty_board_settings::Browsers;
use gpui::{
    App, Div, IntoElement, ParentElement, Pixels, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use std::{rc::Rc, sync::Arc};

/// The width and height of an arrow over a picture.
pub const ARROW_SIZE: f32 = crate::style::CONTROL;
/// An enlarged picture's height as a share of the window's.
const ENLARGED_SHARE: f32 = 0.7;
/// The room between an enlarged picture and its frame, on every side.
const FRAME_PADDING: f32 = 10.0;

/// Most of the window's height, so the picture grows with the window and stays whole on screen.
pub fn enlarged_height(window: &Window) -> Pixels {
    window.viewport_size().height * ENLARGED_SHARE
}

/// ‹ or › over a picture `tall` high, at its side and half way down.
pub fn picture_arrow(
    id: impl Into<SharedString>,
    turn: Turn,
    tall: Pixels,
    act: impl Fn(&mut Window, &mut App) + 'static,
) -> Div {
    let (shown, hint) = match turn {
        Turn::Previous => (Icon::ChevronLeft, "common.previous_picture"),
        Turn::Next => (Icon::ChevronRight, "common.next_picture"),
    };
    let arrow = IconButton::new(id, shown, t(hint)).over_picture();
    let place = div().absolute().top((tall - px(ARROW_SIZE)) / 2.0);
    let place = match turn {
        Turn::Previous => place.left(px(8.0)),
        Turn::Next => place.right(px(8.0)),
    };
    place.child(arrow.on_click(move |_, window, cx| act(window, cx)))
}

type OnClose = Rc<dyn Fn(&mut Window, &mut App)>;
type OnStep = Rc<dyn Fn(Turn, &mut Window, &mut App)>;

/// One picture of a set, enlarged.
#[derive(IntoElement)]
pub struct Stage {
    id: SharedString,
    label: SharedString,
    urls: Vec<String>,
    index: usize,
    source: Option<ImageSource>,
    browsers: Arc<Browsers>,
    on_close: Option<OnClose>,
    on_step: Option<OnStep>,
}

impl Stage {
    /// `showing` is what `EnlargedPicture::showing` gave; `label` says what the picture is, and `image` gives what
    /// to show for an address (its saved copy, or the address itself).
    pub fn new(
        (id, label): (impl Into<SharedString>, impl Into<SharedString>),
        (urls, index): (&[String], usize),
        image: impl Fn(&str) -> ImageSource,
        browsers: &Arc<Browsers>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            source: urls.get(index).map(|url| image(url)),
            urls: urls.to_vec(),
            index,
            browsers: Arc::clone(browsers),
            on_close: None,
            on_step: None,
        }
    }

    #[must_use]
    pub fn on_close(mut self, act: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(act));
        self
    }

    /// Go round the set with the arrows, which show only with it.
    #[must_use]
    pub fn on_step(mut self, act: impl Fn(Turn, &mut Window, &mut App) + 'static) -> Self {
        self.on_step = Some(Rc::new(act));
        self
    }

    /// Which of how many, "Open in browser" and the cross.
    fn header(&self, cx: &App) -> Div {
        let (shown, total) = (self.index + 1, self.urls.len());
        let counter = (total > 1).then(|| {
            let values: [(&str, &dyn std::fmt::Display); 2] = [("n", &shown), ("total", &total)];
            note(t_with("common.picture_of", &values), cx).located(part(&self.id, "counter"))
        });
        let counter = div().flex_1().children(counter);
        let open = self.urls.get(self.index).cloned().map(|url| {
            let browsers = Arc::clone(&self.browsers);
            Button::new(part(&self.id, "browser"), t("common.open_in_browser"))
                .quiet()
                .icon(Icon::OpenInNew)
                .on_click(move |_, _, cx| links::open(&browsers, &url, cx))
        });
        let close = IconButton::new(part(&self.id, "close"), Icon::Close, t("common.close"));
        let close = close.when_some(self.on_close.clone(), |button, act| {
            button.on_click(move |_, window, cx| act(window, cx))
        });
        row()
            .gap(px(6.0))
            .child(counter)
            .children(open)
            .child(close)
    }

    fn arrows(&self, tall: Pixels) -> Vec<Div> {
        let Some(step) = self.on_step.as_ref().filter(|_| self.urls.len() > 1) else {
            return Vec::new();
        };
        let turns = [(Turn::Previous, "previous"), (Turn::Next, "next")];
        let arrows = turns.map(|(turn, name)| {
            let step = Rc::clone(step);
            let act = move |window: &mut Window, cx: &mut App| step(turn, window, cx);
            picture_arrow(part(&self.id, name), turn, tall, act)
        });
        arrows.into()
    }
}

impl RenderOnce for Stage {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tall = enlarged_height(window);
        let (header, arrows) = (self.header(cx), self.arrows(tall));
        let picture = self.source.as_ref().map(|source| {
            // Given the frame's height, so a small picture grows to it.
            Picture::new(part(&self.id, "image"), source, self.label.clone()).labelled_outside()
        });
        let close = self.on_close.clone();
        let close: crate::controls::Click = Rc::new(move |_, window, cx| {
            if let Some(close) = &close {
                close(window, cx);
            }
        });
        let name = part(&self.id, "picture");
        let hint = format!("{}\n{}", self.label, t("common.view_smaller"));
        let frame = Pressable::new(&name, Availability::Enabled)
            .on_click(Some(close))
            .element(window, cx)
            .w_full()
            .h(tall)
            .p(px(FRAME_PADDING))
            .rounded(px(ROUND))
            .bg(theme::active(cx).surface_high)
            .children(picture)
            .tooltip(tip(hint))
            .located(name);
        let frame = div()
            .relative()
            .w_full()
            .h(tall)
            .child(frame)
            .children(arrows);
        column().w_full().gap(px(6.0)).child(header).child(frame)
    }
}
