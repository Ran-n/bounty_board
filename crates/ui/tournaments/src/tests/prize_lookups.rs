/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 06:14:48.229812
+ Revised: 	2026/12/21 06:14:48.229812
*/

//! Where the prize pictures' saved copies are looked up: once per read, on the read's worker, never while a card is
//! drawn (the lookup looks on disk).

use super::made_up::{World, seeded};
use super::opened::{read, tab, toggle_prizes};
use bounty_board_core::pictures::ImageSource;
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

fn taken(lookups: &Lookups) -> Vec<String> {
    lookups.lock().expect("the lookups").clone()
}

#[gpui::test]
fn regression_prize_pictures_are_looked_up_with_the_read_never_while_drawing(
    cx: &mut TestAppContext,
) {
    let mut world = World::new(seeded());
    let lookups = counted(&mut world);
    let urls: usize = seeded()
        .iter()
        .map(|view| {
            view.prize_pictures
                .iter()
                .map(|picture| picture.urls.len())
                .sum::<usize>()
        })
        .sum();
    let (tab, _, cx) = tab(&world, cx);
    assert_eq!(
        taken(&lookups).len(),
        urls,
        "every tournament's, open or not"
    );
    toggle_prizes(&tab, 1, cx);
    toggle_prizes(&tab, 2, cx);
    for _ in 0..3 {
        tab.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    }
    assert_eq!(
        taken(&lookups).len(),
        urls,
        "opening the tables and drawing them again looks nothing up"
    );
    read(&tab, cx);
    let lookups = taken(&lookups);
    assert_eq!(lookups.len(), 2 * urls, "once more with the next read");
    assert!(
        lookups.iter().all(|thread| thread == LOAD_THREAD),
        "only on the read's worker: {lookups:?}"
    );
}
