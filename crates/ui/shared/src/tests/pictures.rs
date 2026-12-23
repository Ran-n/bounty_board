/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 17:33:23.765426
+ Revised: 	2026/12/20 17:50:20.925272
*/

//! The place a picture takes by its own shape.

use super::cards::alone;
use crate::{
    controls::Tile,
    driver::registry,
    pictures::{Picture, read_with},
    style::row,
};
use bounty_board_core::{pictures::ImageSource, testing::FakePictureReader};
use gpui::{
    Context, IntoElement, ParentElement, Render, Styled, TestAppContext, VisualTestContext, Window,
    px,
};
use std::{
    io::Cursor,
    sync::Arc,
    time::{Duration, Instant},
};

const TALL: f32 = 84.0;
const ROOM: f32 = 300.0;

fn url(name: &str) -> String {
    format!("https://img.test/{name}.png")
}

fn picture(name: &str, (width, height): (u32, u32)) -> (String, Vec<u8>) {
    let mut png = Cursor::new(Vec::new());
    image::RgbImage::new(width, height)
        .write_to(&mut png, image::ImageFormat::Png)
        .expect("a picture");
    (url(name), png.into_inner())
}

/// A wide, a tall, a very wide and a lost picture, as the prizes show them.
struct Row;

const NAMES: [&str; 4] = ["wide", "upright", "panorama", "lost"];

impl Render for Row {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let small = NAMES.map(|name| {
            let source = ImageSource::Url(url(name));
            let small = Picture::new(format!("{name}-image"), &source, name).tall(TALL);
            Tile::new(name, small).plain()
        });
        row().w(px(ROOM)).flex_wrap().gap(px(6.0)).children(small)
    }
}

#[gpui::test]
fn unit_a_tall_picture_is_as_wide_as_its_shape_and_no_wider_than_its_room(cx: &mut TestAppContext) {
    let reader = FakePictureReader::with([
        picture("wide", (320, 160)),
        picture("upright", (60, 84)),
        picture("panorama", (1000, 100)),
    ]);
    cx.update(|cx| read_with(Arc::new(reader), cx));
    let (_, cx) = alone(cx, |_, _| Row);
    assert_eq!(sizes(cx)[3], (112.0, TALL), "the mark's place");
    let read = [(168.0, TALL), (60.0, TALL), (ROOM, TALL), (112.0, TALL)];
    let deadline = Instant::now() + Duration::from_secs(20);
    while sizes(cx) != read {
        assert!(Instant::now() < deadline, "{:?}", sizes(cx));
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// How wide and tall each picture's place is now.
fn sizes(cx: &mut VisualTestContext) -> [(f32, f32); 4] {
    cx.update(|window, _| window.refresh()); // no frame comes by itself here
    cx.run_until_parked();
    NAMES.map(|name| {
        let place = cx.update(|_, cx| registry::place_of(name, cx));
        let place = place.expect("drawn").size;
        let whole = |length| f32::from(length).round();
        (whole(place.width), whole(place.height))
    })
}
