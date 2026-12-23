/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 17:33:23.765426
+ Revised: 	2026/12/23 18:39:16.722173
*/

//! The place a picture takes by its own shape.

use super::cards::alone;
use crate::{
    controls::Tile,
    driver::registry,
    pictures::{Picture, read_with, testing},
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

/// What a kept picture of 64 by 64 takes.
const ONE: usize = 64 * 64 * 4;

/// The pictures of a long list in sight now.
struct List(std::ops::Range<usize>);

impl Render for List {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let shown = self.0.clone().map(|at| {
            let source = ImageSource::Url(url(&format!("p{at}")));
            Picture::new(format!("p{at}"), &source, "a picture").size(px(64.0), px(64.0))
        });
        row().children(shown)
    }
}

/// Draws the list until `reached` says so of how many pictures are kept and what they take.
fn drawn_until(cx: &mut VisualTestContext, reached: impl Fn((usize, usize)) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let kept = cx.update(|_, cx| testing::kept(cx));
        if reached(kept) {
            return;
        }
        assert!(Instant::now() < deadline, "{kept:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// gpui kept every picture until the app quit: scrolling a long list only ever took more memory.
#[gpui::test]
fn regression_pictures_out_of_sight_go_once_they_take_too_much(cx: &mut TestAppContext) {
    let pictures = (0..8).map(|at| picture(&format!("p{at}"), (64, 64)));
    let reader = Arc::new(FakePictureReader::with(pictures));
    cx.update(|cx| {
        read_with(reader.clone(), cx);
        testing::bound(3 * ONE, cx);
    });
    let (list, cx) = alone(cx, |_, _| List(0..2));
    let scroll = |to: std::ops::Range<usize>, cx: &mut VisualTestContext| {
        list.update(cx, |list, cx| {
            list.0 = to;
            cx.notify();
        });
    };
    drawn_until(cx, |kept| kept == (2, 2 * ONE));
    scroll(2..4, cx);
    drawn_until(cx, |kept| kept == (3, 3 * ONE));
    let read = || reader.asked().len();
    assert_eq!(read(), 4);
    scroll(0..8, cx); // more than fits, and all in sight
    drawn_until(cx, |kept| kept == (8, 8 * ONE));
    assert_eq!(read(), 9, "the one let go was read again");
    scroll(6..8, cx);
    drawn_until(cx, |kept| kept == (3, 3 * ONE));
    scroll(6..8, cx);
    drawn_until(cx, |kept| kept == (3, 3 * ONE));
    assert_eq!(read(), 9, "those in sight stay");
}

#[gpui::test]
fn test_a_large_picture_takes_what_its_place_needs(cx: &mut TestAppContext) {
    let reader = FakePictureReader::with([picture("p0", (1024, 1024)), picture("p1", (64, 64))]);
    cx.update(|cx| read_with(Arc::new(reader), cx));
    let (_, cx) = alone(cx, |_, _| List(0..2));
    // 64 by 64 points on a screen of two pixels a point, as gpui's test window has it.
    drawn_until(cx, |kept| kept == (2, 128 * 128 * 4 + ONE));
}
