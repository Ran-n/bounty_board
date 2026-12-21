/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 08:33:31.627460
+ Revised: 	2026/12/21 09:00:32.349006
*/

//! A small picture drawn large, at a place that starts between two pixels, beside another one gpui keeps next to it:
//! its edges show only its own colour, whatever was read before it.

use bounty_board_core::pictures::ImageSource;
use bounty_board_ui_shared::{
    driver::{Inspect, serve},
    harness::{App as Harness, Place},
    pictures::Picture,
    style::ROUND,
};
use gpui::{App, Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use image::{Rgb, RgbImage};
use serde_json::{Value, json};
use std::{env, path::PathBuf};

/// The colour of the picture looked at; the one beside it is red.
const BLUE: Rgb<u8> = Rgb([40, 160, 220]);
/// Its 24 pixels are drawn about four times as wide, from a place that starts 0.4 pixels into one.
const SIDE: u32 = 24;
const DRAWN: f32 = 101.2;

#[test]
#[ignore = "the window the other tests start"]
fn the_page() {
    serve("edges::the_page", |_, _| Edges::new());
}

struct Edges {
    folder: PathBuf,
}

impl Edges {
    fn new() -> Self {
        let folder = PathBuf::from(env::var_os("BOUNTY_BOARD_HOME").expect("a data folder"));
        for (name, colour) in [("red", Rgb([255, 0, 0])), ("blue", BLUE)] {
            RgbImage::from_pixel(SIDE, SIDE, colour)
                .save(folder.join(format!("{name}.png")))
                .expect("a picture of one colour");
        }
        Self { folder }
    }

    fn picture(&self, name: &'static str) -> Picture {
        let source = ImageSource::File(self.folder.join(format!("{name}.png")));
        Picture::new(name, &source, name).labelled_outside()
    }
}

impl Inspect for Edges {
    fn inspect(&self, _: &Window, _: &App) -> Value {
        json!({})
    }
}

impl Render for Edges {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The red one is drawn first, so gpui keeps it where the blue one's edge reads past itself.
        let red = self.picture("red").size(px(24.0), px(24.0));
        let blue = self.picture("blue").size(px(DRAWN), px(DRAWN));
        div()
            .flex()
            .gap(px(20.0))
            .pt(px(40.4))
            .pl(px(40.4))
            .child(red)
            .child(blue)
    }
}

/// The pixels of `place` that aren't `BLUE` or the page under it, its rounded corners left out.
fn stray_pixels(shown: &RgbImage, place: Place) -> Vec<(u32, u32, Rgb<u8>)> {
    let corner = ROUND as u32 + 2;
    let (left, top) = (place.left.floor() as u32, place.top.floor() as u32);
    let (right, bottom) = (
        (place.left + place.width).ceil() as u32,
        (place.top + place.height).ceil() as u32,
    );
    let under = *shown.get_pixel(left - 4, top + 30);
    let in_a_corner = |x: u32, y: u32| {
        let across = x < left + corner || x + corner > right;
        let down = y < top + corner || y + corner > bottom;
        across && down
    };
    let mut stray = Vec::new();
    for y in top..=bottom {
        for x in left..=right {
            let pixel = *shown.get_pixel(x, y);
            if pixel != BLUE && pixel != under && !in_a_corner(x, y) {
                stray.push((x, y, pixel));
            }
        }
    }
    stray
}

/// The products page showed 370 pixels of its pictures' edges in other colours from run to run: gpui reads a stretched
/// picture's outermost pixels partly from whatever it keeps beside it.
#[test]
fn regression_a_stretched_picture_shows_nothing_but_itself_at_its_edges() {
    let app = Harness::page("edges::the_page");
    let shown = app.picture();
    let place = app.state().whole("blue").expect("the blue picture drawn");
    assert_eq!(stray_pixels(&shown, place), [], "at {place:?}");
    let blue = shown.pixels().filter(|pixel| **pixel == BLUE).count();
    assert!(blue > 90 * 90, "the picture is drawn: {blue} pixels");
    app.close();
}
