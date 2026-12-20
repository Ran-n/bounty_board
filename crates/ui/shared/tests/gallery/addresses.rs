/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 12:59:59.555087
+ Revised: 	2026/12/20 13:05:19.296921
*/

//! Pictures without a saved copy, read from their addresses; on a page of their own, as what is drawn beside a picture
//! in the graphics card's memory shows at its edge.

use super::frame::{any, assert_every_look, line, page, specimens};
use bounty_board_core::{pictures::ImageSource, testing::FakePictureReader};
use bounty_board_ui_shared::{
    driver::{Inspect, serve},
    harness::App as Harness,
    pictures::{Picture, read_with},
};
use gpui::{App, Context, IntoElement, ParentElement, Render, ScrollHandle, Window, px};
use image::{ImageFormat, Rgb, RgbImage};
use serde_json::{Value, json};
use std::{io::Cursor, sync::Arc};

/// The second has nothing at it.
const URLS: [&str; 2] = ["https://x.test/listed.png", "https://x.test/lost.png"];
const LABEL: &str = "Prize picture of Playmat";
const TEAL: [u8; 3] = [40, 150, 140];

#[test]
#[ignore = "the window the other tests start"]
fn the_page() {
    serve("addresses::the_page", |_, cx| {
        let mut listed = Cursor::new(Vec::new());
        let written =
            RgbImage::from_pixel(60, 84, Rgb(TEAL)).write_to(&mut listed, ImageFormat::Png);
        written.expect("a demo picture");
        let listed = (URLS[0].to_owned(), listed.into_inner());
        let reader = Arc::new(FakePictureReader::with([listed]));
        read_with(Arc::clone(&reader) as _, cx);
        Unsaved {
            reader,
            scroll: ScrollHandle::new(),
        }
    });
}

struct Unsaved {
    reader: Arc<FakePictureReader>,
    scroll: ScrollHandle,
}

impl Inspect for Unsaved {
    fn inspect(&self, _: &Window, _: &App) -> Value {
        json!({"asked": self.reader.asked()})
    }
}

impl Render for Unsaved {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let picture = |at: usize| {
            let source = ImageSource::Url(URLS[at].to_owned());
            let picture = Picture::new(["listed", "lost"][at], &source, LABEL);
            any(picture.size(px(144.0), px(200.0)))
        };
        let pictures = line((0..2).map(picture));
        let parts = vec![specimens("Pictures not saved yet", cx).child(pictures)];
        page(&self.scroll, parts)
    }
}

/// gpui has no HTTP client of its own: a picture without a saved copy was always shown as a broken one.
#[test]
fn regression_a_picture_without_a_saved_copy_is_shown_from_its_address() {
    let app = Harness::page("addresses::the_page");
    app.wait_for("the picture at its address", |state| {
        let (x, y) = state.visible("listed").expect("in sight").centre();
        app.picture().get_pixel(x as u32, y as u32).0 == TEAL
    });
    app.wait_for("the other address", |state| {
        state.page()["asked"]
            .as_array()
            .is_some_and(|asked| asked.len() == 2)
    });
    let state = app.state();
    assert_eq!(state.picture("listed"), Some((URLS[0], LABEL)));
    assert_every_look(&app, "unsaved");
    let asked = app.state().page()["asked"].as_array().map(Vec::len);
    assert_eq!(asked, Some(2), "each once, however often it is drawn");
    app.close();
}
