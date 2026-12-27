/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:15.848406
+ Revised: 	2026/12/27 12:16:12.986902
*/

//! Pictures, flags and icons: small, missing, and enlarged in place.

use super::frame::{any, assert_every_look, line, page, specimens};
use bounty_board_core::{
    enlarged::{EnlargedPicture, Moved},
    pictures::ImageSource,
};
use bounty_board_i18n::{LANGUAGES, t};
use bounty_board_settings::{
    Browsers, InstalledBrowser,
    testing::{FakeBrowserCatalog, FakeSettings},
};
use bounty_board_ui_shared::{
    Icon,
    controls::Tile,
    driver::{Inspect, serve},
    flags::flag_image,
    harness::{App as Harness, State},
    icon,
    languages::language_flag,
    pictures::{Picture, Stage, stage::ARROW_SIZE},
    theme,
};
use gpui::{
    App, Context, Div, IntoElement, ParentElement, Render, ScrollHandle, Styled, Window, div, px,
};
use serde_json::{Value, json};
use std::{env, path::PathBuf, sync::Arc};

const URLS: [&str; 3] = [
    "https://x.test/a.png",
    "https://x.test/b.png",
    "https://x.test/c.png",
];
const LABEL: &str = "Prize picture of Playmat";

#[test]
#[ignore = "the window the other tests start"]
fn the_page() {
    serve("pictures::the_page", |_, _| Pictures::new());
}

struct Pictures {
    enlarged: EnlargedPicture<&'static str>,
    folder: PathBuf,
    browsers: Arc<Browsers>,
    /// What the chosen browser was started with.
    started: Arc<FakeBrowserCatalog>,
    /// Whether the enlarged pictures can be gone round.
    steps: bool,
    scroll: ScrollHandle,
}

impl Pictures {
    /// Its pictures are files of the page's own data folder: a wide one, a tall one and one that isn't one.
    fn new() -> Self {
        let folder = PathBuf::from(env::var_os("BOUNTY_BOARD_HOME").expect("a data folder"));
        for (name, width, height) in [("a", 320, 180), ("b", 60, 84)] {
            let picture = image::RgbImage::from_fn(width, height, |x, y| {
                let edge = x < 3 || y < 3 || x + 3 >= width || y + 3 >= height;
                let (across, down) = (x * 255 / width, y * 255 / height);
                image::Rgb(if edge {
                    [250, 250, 250]
                } else {
                    [across as u8, 110, down as u8]
                })
            });
            picture
                .save(folder.join(format!("{name}.png")))
                .expect("a demo picture");
        }
        std::fs::write(folder.join("c.png"), "no picture").expect("a broken picture");
        let settings = Arc::new(FakeSettings::default());
        let started = Arc::new(FakeBrowserCatalog::new(vec![InstalledBrowser {
            key: "Brave".to_owned(),
            name: "Brave".to_owned(),
            executable: PathBuf::from("C:/b/brave.exe"),
        }]));
        let browsers = Browsers::new(Arc::clone(&started) as _, settings);
        browsers.choose("Brave").expect("settings that save");
        Self {
            enlarged: EnlargedPicture::default(),
            folder,
            browsers: Arc::new(browsers),
            started,
            steps: true,
            scroll: ScrollHandle::new(),
        }
    }

    /// The saved copy of the picture at `url`.
    fn saved(&self, url: &str) -> ImageSource {
        let name = url.rsplit('/').next().unwrap_or_default();
        ImageSource::File(self.folder.join(name))
    }

    fn thumbnails(&self, cx: &Context<Self>) -> Div {
        let thumbnail = |at: usize| {
            let id = ["first", "second", "broken"][at];
            let small = Picture::new(format!("{id}-image"), &self.saved(URLS[at]), LABEL);
            let small = small.size(px(140.0), px(100.0));
            let tile = Tile::new(id, div().p_2().child(small)).tooltip(t("products.show_picture"));
            any(tile.on_click(cx.listener(move |page, _, _, cx| {
                page.enlarged
                    .open("prize", URLS.map(str::to_owned).into(), at);
                cx.notify();
            })))
        };
        let cover = Picture::new("cover", &self.saved(URLS[0]), LABEL).covering();
        let cover = cover.size(px(100.0), px(100.0));
        let alone = |id: &'static str, words: &str, count: usize| {
            let tile = Tile::new(id, div().p_2().child(t(words)));
            any(tile.on_click(cx.listener(move |page, _, _, cx| {
                let urls = URLS[..count].iter().map(|&url| url.to_owned());
                page.enlarged.open("prize", urls.collect(), 0);
                page.steps = false;
                cx.notify();
            })))
        };
        let others = [
            any(cover),
            alone("single", "products.show_picture", 1),
            alone("no-steps", "common.next_picture", 3),
        ];
        let parts = (0..3).map(thumbnail).chain(others);
        specimens("Pictures", cx).child(line(parts))
    }

    fn stage(&self, cx: &Context<Self>) -> Option<Stage> {
        let showing = self.enlarged.showing(&"prize")?;
        let stage = Stage::new(
            ("stage", LABEL),
            showing,
            |url| self.saved(url),
            &self.browsers,
        );
        let close = cx.listener(|page, (): &(), _, cx| {
            page.enlarged.close();
            cx.notify();
        });
        let step = cx.listener(|page, turn, _, cx| {
            if page.enlarged.step(*turn) == Moved::Yes {
                cx.notify();
            }
        });
        let stage = stage.on_close(move |window, cx| close(&(), window, cx));
        if !self.steps {
            return Some(stage);
        }
        Some(stage.on_step(move |turn, window, cx| step(&turn, window, cx)))
    }

    fn marks(cx: &Context<Self>) -> Vec<Div> {
        let flags = LANGUAGES
            .map(|(code, _)| any(language_flag(code, cx)))
            .into_iter();
        let unknown = ["", "zz"].map(|code| any(flag_image(code, cx)));
        let fg = theme::active(cx).fg;
        let icons = Icon::ALL.iter().map(|which| any(icon(*which, 24.0, fg)));
        vec![
            specimens("Flags", cx).child(line(flags.chain(unknown))),
            specimens("Icons", cx).child(line(icons)),
        ]
    }
}

impl Inspect for Pictures {
    fn inspect(&self, _: &Window, _: &App) -> Value {
        let started = self.started.launches();
        let saved = self.folder.join("a.png");
        json!({
            "showing": self.enlarged.showing(&"prize").map(|(_, at)| at), "started": started,
            "saved": saved.to_string_lossy(),
        })
    }
}

impl Render for Pictures {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut parts = match self.stage(cx) {
            Some(stage) => vec![div().child(stage)],
            None => vec![self.thumbnails(cx)],
        };
        parts.extend(Self::marks(cx));
        page(&self.scroll, parts)
    }
}

fn open() -> Harness {
    Harness::page("pictures::the_page")
}

fn showing(app: &Harness, which: &Value) {
    app.wait_for("the picture", |state| state.page()["showing"] == *which);
}

#[test]
fn rendered_pictures_flags_and_icons() {
    let app = open();
    assert_every_look(&app, "pictures");
    app.close();
}

#[test]
fn rendered_several_pictures_go_round_with_arrows_and_say_which_one_of_how_many_is_shown() {
    let app = open();
    app.click("second");
    showing(&app, &json!(1));
    assert_every_look(&app, "stage");
    app.click("stage-next");
    showing(&app, &json!(2));
    app.click("stage-next");
    showing(&app, &json!(0));
    app.click("stage-previous");
    showing(&app, &json!(2));
    app.close();
}

/// Open the picture the thumbnail `name` shows.
fn enlarge(app: &Harness, name: &str) -> State {
    app.click(name);
    app.wait_for("the picture", |state| {
        state.whole("stage-picture").is_some()
    })
}

#[test]
fn rendered_the_enlarged_height_is_most_of_the_window_and_a_fallback_while_unknown() {
    // gpui always knows the window's size, so there is nothing to fall back to.
    let app = open();
    enlarge(&app, "second");
    for height in [820.0, 600.0] {
        app.resize(760.0, height);
        let tall = app.state().whole("stage-picture").expect("drawn").height;
        assert!((tall - f64::from(height) * 0.7).abs() < 1.0, "{tall}");
    }
    app.close();
}

/// A picture with no size kept its own, so a small one stayed small in the enlarged frame.
#[test]
fn regression_the_enlarged_picture_is_as_tall_as_its_frame_so_a_small_source_grows() {
    let app = open();
    let state = enlarge(&app, "second");
    let tall = |name: &str| state.whole(name).expect("drawn").height;
    let (picture, frame) = (tall("stage-image"), tall("stage-picture"));
    assert!(
        (picture - (frame - 20.0)).abs() < 1.0,
        "{picture} in {frame}"
    );
    app.close();
}

#[test]
fn rendered_a_single_enlarged_picture_shows_its_label_and_closes_by_button_or_click() {
    let app = open();
    for way in ["stage-picture", "stage-close"] {
        let state = enlarge(&app, "single");
        for arrow in ["stage-next", "stage-previous", "stage-counter"] {
            assert!(state.whole(arrow).is_none(), "{arrow} with one picture");
        }
        let (source, label) = state.picture("stage-image").expect("a picture");
        let saved = state.page()["saved"].as_str().expect("the saved copy");
        assert_eq!((source, label), (saved, LABEL), "not the address");
        app.hover("stage-picture");
        let hint = format!("{LABEL}\nShow smaller");
        app.wait_for("its hint", |state| state.hints() == [hint.as_str()]);
        app.click(way);
        showing(&app, &Value::Null);
    }
    app.close();
}

#[test]
fn rendered_several_pictures_without_a_way_to_step_have_no_arrows() {
    let app = open();
    let state = enlarge(&app, "no-steps");
    assert!(state.whole("stage-next").is_none() && state.whole("stage-previous").is_none());
    assert!(state.whole("stage-counter").is_some(), "1 / 3");
    app.close();
}

#[test]
fn rendered_an_arrow_calls_its_handler_and_sits_at_its_place() {
    let app = open();
    let state = enlarge(&app, "first");
    let place = |name: &str| state.whole(name).expect("drawn");
    let (frame, next, previous) = (
        place("stage-picture"),
        place("stage-next"),
        place("stage-previous"),
    );
    let size = f64::from(ARROW_SIZE);
    assert_eq!((next.width, next.height), (size, size));
    let right = frame.left + frame.width - 8.0 - size;
    assert!((next.left - right).abs() < 1.0, "{next:?} in {frame:?}");
    assert!((previous.left - frame.left - 8.0).abs() < 1.0);
    assert!(
        (next.centre().1 - frame.centre().1).abs() < 1.0,
        "half way down"
    );
    app.click("stage-next");
    showing(&app, &json!(1));
    app.close();
}

#[test]
fn rendered_open_in_browser_opens_the_original_address_in_the_chosen_browser() {
    let app = open();
    enlarge(&app, "second");
    app.click("stage-browser");
    // The address, not the saved copy that is shown.
    let state = app.wait_for("the browser", |state| {
        state.page()["started"] == json!([["Brave", URLS[1]]])
    });
    assert!(state.links().is_empty(), "nothing for the default browser");
    app.close();
}

#[test]
fn rendered_open_in_browser_on_an_enlarged_picture_uses_the_chosen_browser() {
    let app = open();
    enlarge(&app, "first");
    app.click("stage-previous"); // round to the last one
    showing(&app, &json!(2));
    app.click("stage-browser");
    app.wait_for("the browser", |state| {
        state.page()["started"] == json!([["Brave", URLS[2]]])
    });
    app.close();
}
