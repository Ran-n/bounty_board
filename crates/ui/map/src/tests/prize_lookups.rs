/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 06:15:43.439527
+ Revised: 	2026/12/21 06:15:43.439527
*/

//! Where the side panel's prize pictures' saved copies are looked up: once per read, on the read's worker, never while
//! the panel is drawn (the lookup looks on disk).

use super::{
    demo::{SOON, located, seeded},
    made_up::World,
    support::{SPAIN, panel, read, tab, tap, zoom_map},
};
use bounty_board_check::RegionalView;
use bounty_board_core::pictures::ImageSource;
use bounty_board_events::PrizePicture;
use bounty_board_ui_shared::loader::LOAD_THREAD;
use gpui::TestAppContext;
use std::sync::{Arc, Mutex};

/// The threads each lookup ran on, in order.
type Lookups = Arc<Mutex<Vec<String>>>;

/// `world`, its lookups written down.
fn counted(world: &mut World) -> Lookups {
    let lookups = Lookups::default();
    let heard = Arc::clone(&lookups);
    world.image = Arc::new(move |url: &str| {
        let thread = std::thread::current()
            .name()
            .unwrap_or("unnamed")
            .to_owned();
        heard.lock().expect("the lookups").push(thread);
        ImageSource::Url(url.to_owned())
    });
    lookups
}

/// The tournaments, Porto's playmat and Bordeaux's pack pictured.
fn pictured() -> Vec<RegionalView> {
    let mut views = located(seeded());
    views[0].prize_pictures = vec![PrizePicture::new(
        "Promotion Playmat",
        &["https://img.test/playmat.webp"],
    )];
    views[1].prize_pictures = vec![PrizePicture::new(
        "Event Pack",
        &["https://img.test/pack.webp", "https://img.test/card1.webp"],
    )];
    views
}

fn taken(lookups: &Lookups) -> Vec<String> {
    lookups.lock().expect("the lookups").clone()
}

#[gpui::test]
fn regression_map_prize_pictures_are_looked_up_with_the_read_never_while_drawing(
    cx: &mut TestAppContext,
) {
    let mut world = World::new(pictured(), Vec::new());
    let lookups = counted(&mut world);
    let (tab, cx) = tab(&world, cx);
    let urls = taken(&lookups).len();
    assert_eq!(urls, 3, "every tournament's pictures, with the read");
    zoom_map(&tab, 6.0, SPAIN, cx);
    tap(&tab, "Porto", cx);
    let panels = tab.read_with(cx, |tab, _| tab.panels.clone());
    panels.update(cx, |panels, cx| panels.toggle_prizes(SOON, cx));
    cx.run_until_parked();
    assert!(
        panel(&tab, cx)["tournaments"][0]["prizes"].is_array(),
        "the table is open"
    );
    for _ in 0..3 {
        tab.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    }
    assert_eq!(
        taken(&lookups).len(),
        urls,
        "drawing the table looks nothing up"
    );
    read(&tab, cx);
    let lookups = taken(&lookups);
    assert_eq!(lookups.len(), 2 * urls, "once more with the next read");
    assert!(
        lookups.iter().all(|thread| thread == LOAD_THREAD),
        "only on the read's worker: {lookups:?}"
    );
}
