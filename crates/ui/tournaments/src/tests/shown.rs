/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:11.021059
+ Revised: 	2026/12/21 02:17:01.643486
*/

//! What the served tab shows: seven tournaments of every look, and the prize pictures at their addresses.

use super::made_up::{CUP_URL, tournament};
use bounty_board_check::RegionalView;
use bounty_board_core::{
    dates::DateRange,
    geo::Coordinates,
    money::{Money, TicketPrice},
    testing::{FakePictureReader, start},
};
use jiff::{SignedDuration, Timestamp, civil::date};
use std::io::Cursor;

fn hours_ago(hours: i64) -> Timestamp {
    start() - SignedDuration::from_hours(hours)
}

/// Soon (Porto), new and changed, with a price; Later (Bordeaux), changed, its registration opening; Far (Sydney), not
/// located, Ana going; a Treasure Cup in Vigo with a note on registering; an Extra Grand Battle in Lyon at a long address; one
/// over (Madrid) and one gone from the site (Milan).
pub fn listed() -> Vec<RegionalView> {
    let located = |view: RegionalView, km: f64| RegionalView {
        coordinates: Some(Coordinates::new(42.0, -8.0)),
        distance_km: Some(km),
        first_seen: hours_ago(24 * 30),
        ..view
    };
    let mut soon = tournament(
        1,
        ("Soon", "Porto, Portugal"),
        (date(2026, 10, 10), "October 10, 2026"),
    );
    soon = RegionalView {
        first_seen: start(),
        ..located(soon, 118.0)
    };
    soon.price = Some(TicketPrice {
        money: Some(Money::new(4000, "EUR")),
        checked_at: hours_ago(5),
    });
    soon.last_changed_at = Some(hours_ago(30));
    let mut later = located(
        tournament(
            2,
            ("Later", "Bordeaux, France"),
            (date(2026, 11, 7), "November 7-8, 2026"),
        ),
        757.0,
    );
    later.span = Some(DateRange {
        start: date(2026, 11, 7),
        end: date(2026, 11, 8),
    });
    later.last_changed_at = Some(hours_ago(30));
    later.registration_opens_at = Some(start() + SignedDuration::from_hours(24 * 16));
    vec![soon, later, far(), cup(), battle(), over(), gone()]
}

fn far() -> RegionalView {
    let mut far = tournament(
        3,
        ("Far", "Sydney, Australia"),
        (date(2026, 10, 20), "October 20, 2026"),
    );
    far.regional.region = "Oceania".to_owned();
    far.first_seen = hours_ago(24 * 30);
    far.going = [1].into();
    far
}

fn cup() -> RegionalView {
    let mut cup = tournament(
        4,
        ("Card Harbour", "Vigo, Spain"),
        (date(2026, 12, 12), "December 12, 2026"),
    );
    cup.regional.page_url = CUP_URL.to_owned();
    cup.regional.registration_note =
        "Registration at the store, first come first served".to_owned();
    cup.tournament = "Treasure Cup".to_owned();
    cup.first_seen = hours_ago(24 * 30);
    cup.distance_km = Some(1.2);
    cup.prizes = Vec::new();
    cup.prize_pictures = Vec::new();
    cup
}

fn battle() -> RegionalView {
    let venue = "Palais des Congrès de Lyon, 50 Quai Charles de Gaulle, 69006 Lyon, France";
    let mut battle = tournament(
        5,
        ("Grand Line Events", venue),
        (date(2026, 11, 21), "November 21, 2026"),
    );
    battle.tournament = "Extra Grand Battle".to_owned();
    battle.first_seen = hours_ago(24 * 30);
    battle
}

fn over() -> RegionalView {
    let mut over = tournament(
        6,
        ("Early", "Madrid, Spain"),
        (date(2026, 9, 20), "September 20, 2026"),
    );
    over.first_seen = hours_ago(24 * 60);
    over
}

fn gone() -> RegionalView {
    let mut gone = tournament(
        7,
        ("Gone", "Milan, Italy"),
        (date(2026, 11, 28), "November 28, 2026"),
    );
    gone.first_seen = hours_ago(24 * 60);
    gone.removed_at = Some(hours_ago(50));
    gone
}

/// A picture `width` by `height`, with a light edge, as a PNG.
pub fn drawn((width, height): (u32, u32)) -> Vec<u8> {
    let drawn = image::RgbImage::from_fn(width, height, |x, y| {
        let edge = x < 3 || y < 3 || x + 3 >= width || y + 3 >= height;
        let part = |at: u32, of: u32| u8::try_from(at * 255 / of).unwrap_or(u8::MAX);
        image::Rgb(if edge {
            [250, 250, 250]
        } else {
            [part(x, width), 110, part(y, height)]
        })
    });
    let mut png = Cursor::new(Vec::new());
    drawn
        .write_to(&mut png, image::ImageFormat::Png)
        .expect("a made-up picture");
    png.into_inner()
}

/// The prize pictures at their addresses: a wide playmat and the pack; the card can't be read.
pub fn drawn_pictures() -> FakePictureReader {
    FakePictureReader::with([
        (
            "https://img.test/playmat.webp".to_owned(),
            drawn((320, 180)),
        ),
        ("https://img.test/pack.webp".to_owned(), drawn((120, 160))),
    ])
}
