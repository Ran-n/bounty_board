/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:32:15.818939
+ Revised: 	2026/12/20 16:31:48.853210
*/

//! The tab served on a real, cloaked window, where the app's own window has it: beside the rail and under the header.

use super::{
    demo::{THREE, booster_page, link, many, moved, pictured},
    made_up::{FakeProducts, Page as Answer, World},
};
use crate::ProductsTab;
use bounty_board_core::{failures::SourceError, testing::FakePictureReader};
use bounty_board_settings::{SettingsRepository, testing::FakeSettings};
use bounty_board_ui_shared::{
    driver::{Inspect, serve},
    harness::{App as Harness, Launch},
    pictures::read_with,
    tab::Tab,
};
use gpui::{
    App, AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px,
};
use image::{ImageFormat, Rgba, RgbaImage};
use serde_json::{Value, json};
use std::{io::Cursor, path::PathBuf, sync::Arc};

const STATE_ENV: &str = "BOUNTY_BOARD_TEST_PRODUCTS";

/// The second picture of the starter deck's page, which only its page shows.
pub const DECK_BACK: &str = "https://img.test/st36-back.webp";
/// The end of the check, as a key.
pub const CHECKED: &str = "f5";
/// The site answers for the pages it was asked for, as a key.
pub const ANSWERED: &str = "f6";

/// What the tab is found in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// Twelve products, their pictures saved.
    Listed,
    /// The same without a saved picture: shown from their addresses.
    Unsaved,
    /// Products' own pages not answered yet.
    Held,
    /// Products' own pages that can't be read.
    Unreadable,
    /// Nothing read yet, and never to be.
    Loading,
    /// Before the first check.
    Empty,
    /// The first read of the list failed.
    Failed,
}

impl Found {
    const ALL: [Self; 7] = [
        Self::Listed,
        Self::Unsaved,
        Self::Held,
        Self::Unreadable,
        Self::Loading,
        Self::Empty,
        Self::Failed,
    ];

    fn asked_for() -> Self {
        let name = std::env::var(STATE_ENV).expect("the state the tab is found in");
        let mut all = Self::ALL.into_iter();
        all.find(|found| format!("{found:?}") == name)
            .expect("a state by that name")
    }

    fn has_products(self) -> bool {
        !matches!(self, Self::Loading | Self::Empty | Self::Failed)
    }

    /// The page in this state, in a window of its own.
    #[must_use]
    pub fn open(self) -> Harness {
        let launch = Launch::page("tests::pages::the_page");
        Harness::drawn(launch.environment(STATE_ENV, format!("{self:?}")))
    }

    fn world(self, folder: PathBuf) -> World {
        let products = if self.has_products() {
            many()
        } else {
            Vec::new()
        };
        let addresses: Vec<String> = products
            .iter()
            .map(|view| view.product.image.clone())
            .filter(|address| !address.is_empty())
            .collect();
        let world = World::new(products, folder);
        draw_pictures(&world.data, &addresses);
        world.data.with(|model| {
            model.changes.insert(1, vec![moved()]);
            let deck = pictured(&["https://img.test/st36.webp", DECK_BACK]);
            model.pages.insert(link("st36"), Answer::Says(deck));
            model
                .pages
                .insert(link("op18"), Answer::Says(booster_page()));
            let down = SourceError::Unreachable("down".to_owned());
            match self {
                Self::Unsaved => return,
                Self::Held => model.held = true,
                Self::Unreadable => {
                    model.pages.insert(link("st36"), Answer::Fails(down));
                }
                Self::Failed => model.problem = Some(down),
                Self::Listed | Self::Loading | Self::Empty => {}
            }
            model.saved.extend(addresses);
        });
        world
    }
}

/// The colour of the picture at `url`: never near black or white, so it stands out in either look.
pub fn colour_of(url: &str) -> [u8; 3] {
    let mixed = url.bytes().fold(0x811c_9dc5_u32, |mixed, byte| {
        (mixed ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    let [a, b, c, _] = mixed.to_le_bytes();
    [a, b, c].map(|part| 60 + part % 140)
}

/// The picture at `url`: of one colour, standing, lying or square. Its edge is clear: there a picture shows a little of
/// what lies beside it in the graphics card's memory, which depends on the order they were read in.
fn picture(url: &str) -> RgbaImage {
    const EDGE: u32 = 4;
    let [red, green, blue] = colour_of(url);
    let (width, height) = [(240, 240), (200, 280), (300, 200)][usize::from(red % 3)];
    let inside = |at: u32, of: u32| (EDGE..of - EDGE).contains(&at);
    RgbaImage::from_fn(width, height, |x, y| {
        let shown = inside(x, width) && inside(y, height);
        Rgba([red, green, blue, if shown { 255 } else { 0 }])
    })
}

/// Draws the copies of every picture; which of them are there to the tab is the model's `saved`.
fn draw_pictures(data: &FakeProducts, addresses: &[String]) {
    let others = THREE.iter().copied().chain([DECK_BACK]);
    for url in addresses.iter().map(String::as_str).chain(others) {
        let copy = data.copy_of(url);
        picture(url).save(copy).expect("a picture's copy");
    }
}

/// What is at the addresses of the products' pictures, the list's and those of their own pages.
fn at_addresses() -> FakePictureReader {
    let listed = many().into_iter().map(|view| view.product.image);
    let on_pages = THREE.iter().copied().chain([DECK_BACK]).map(str::to_owned);
    let pictures = listed.chain(on_pages).map(|url| {
        let mut bytes = Cursor::new(Vec::new());
        let written = picture(&url).write_to(&mut bytes, ImageFormat::Png);
        written.expect("a picture");
        (url, bytes.into_inner())
    });
    FakePictureReader::with(pictures)
}

#[test]
#[ignore = "the window the tests of `rendered` and `looks` start"]
fn the_page() {
    serve("tests::pages::the_page", |window, cx| {
        let found = Found::asked_for();
        let home = std::env::var_os("BOUNTY_BOARD_HOME").expect("the test's own folder");
        let world = found.world(home.into());
        read_with(Arc::new(at_addresses()), cx);
        let tab = cx.new(|cx| ProductsTab::new(world.services(), window, cx));
        if found != Found::Loading {
            tab.update(cx, |tab, cx| tab.refresh(cx));
        }
        draw_when_saved(&world.settings, cx);
        hear_keys(&world.data, cx);
        Page { tab, world }
    });
}

/// A state is of the last frame drawn: what was saved is told with one of its own.
fn draw_when_saved(settings: &Arc<FakeSettings>, cx: &mut Context<Page>) {
    let (tell, saved) = async_channel::unbounded();
    settings.subscribe(Box::new(move |_| {
        tell.try_send(()).expect("the page hears")
    }));
    cx.spawn(
        async move |page, cx| {
            while saved.recv().await.is_ok() && page.update(cx, |_, cx| cx.notify()).is_ok() {}
        },
    )
    .detach();
}

/// Hands the tab the keys, as the app's window does, but for those that are the world's.
fn hear_keys(data: &Arc<FakeProducts>, cx: &mut Context<Page>) {
    let data = Arc::clone(data);
    cx.observe_keystrokes(move |page, event, _, cx| {
        match event.keystroke.key.as_str() {
            CHECKED => data.with(|model| model.checking = false),
            ANSWERED => data.let_go(),
            _ => {
                page.tab
                    .update(cx, |tab, cx| tab.on_key(&event.keystroke, cx));
                return;
            }
        }
        page.tab.update(cx, |tab, cx| tab.refresh(cx));
    })
    .detach();
}

/// The tab with the rail's and the header's room left free.
struct Page {
    tab: Entity<ProductsTab>,
    world: World,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .pt(px(62.0))
            .pl(px(109.0))
            .pr(px(16.0))
            .pb(px(16.0))
            .child(self.tab.clone())
    }
}

impl Inspect for Page {
    fn inspect(&self, window: &Window, cx: &App) -> Value {
        let mut told = self.tab.read(cx).inspect(window, cx);
        let saved = &self.world.settings.current().view.products;
        told["saved"] = json!({
            "query": saved.query, "upcoming_only": saved.upcoming_only, "order": saved.order,
            "categories": saved.categories, "open_product": saved.open_product,
            "picked_picture": saved.picked_picture,
        });
        told["checks"] = self.world.data.with(|model| model.checks).into();
        told
    }
}
