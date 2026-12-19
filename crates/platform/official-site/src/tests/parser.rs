/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:20.645549
+ Revised: 	2026/12/15 15:20:20.645549
*/

//! `tests/adapters/official_site/test_parser.py`.

use super::fixtures::fixture_html;
use crate::parser::{
    EVENTS_URL, is_tournament_page, parse_event_pages, parse_page_locations, parse_prize_pictures,
    parse_prizes, parse_regionals, venue_count,
};
use bounty_board_core::events::{EventPage, Regional};
use bounty_board_events::prizes::PrizeTier;
use std::collections::BTreeSet;

const REG_URL: &str = "https://en.onepiece-cardgame.com/events/regional-season2-26-27.html";

fn one(regionals: Vec<Regional>) -> Regional {
    let [found] = <[Regional; 1]>::try_from(regionals)
        .unwrap_or_else(|all| panic!("one tournament, not {}", all.len()));
    found
}

#[test]
fn test_event_pages_from_fixture() {
    let pages = parse_event_pages(fixture_html("events.html"));
    assert_eq!(pages.len(), 21);
    let first = &pages[0];
    assert_eq!(
        first.url,
        "https://en.onepiece-cardgame.com/events/26-27_Finals_Season_2.html"
    );
    assert_eq!(first.title, "Championship 26-27 Finals Season 2");
    assert_eq!(
        (first.kind.as_str(), first.period.as_str()),
        ("Tournament", "January 2027")
    );
    assert!(pages.iter().all(|p| !p.title.contains('\u{200b}')));
}

#[test]
fn test_regionals_from_fixture() {
    let regionals = parse_regionals(fixture_html("regional.html"), REG_URL);
    assert_eq!(regionals.len(), 37);
    let regions: BTreeSet<&str> = regionals.iter().map(|r| r.region.as_str()).collect();
    assert_eq!(
        regions,
        BTreeSet::from(["North America", "Europe", "Oceania", "Latin America"])
    );
    let utrecht = regionals
        .iter()
        .find(|r| r.organizer == "CS-International GmbH")
        .unwrap_or_else(|| panic!("no Utrecht"));
    assert_eq!(utrecht.date_text, "September 5-6, 2026");
    assert_eq!(
        utrecht.venue,
        "Jaarbeurs Utrecht, Jaarbeursboulevard, Utrecht, Netherlands"
    );
    assert!(utrecht.link.starts_with("https://shop.weeztix.com/"));
    assert_eq!(
        utrecht.registration_note,
        "Registration begins 2nd August 9AM(CEST)"
    );
    assert!(regionals.iter().all(|r| r.page_url == REG_URL));
}

#[test]
fn test_organizer_trailing_space_and_inline_link_text_are_cleaned() {
    let regionals = parse_regionals(fixture_html("regional.html"), REG_URL);
    assert!(
        regionals
            .iter()
            .any(|r| r.organizer == "PPG Event Management")
    );
    assert!(
        regionals
            .iter()
            .all(|r| !r.venue.contains("Link:") && !r.venue.ends_with('.'))
    );
}

#[test]
fn test_side_event_page_has_no_regionals() {
    assert!(parse_regionals(fixture_html("regional_side.html"), "x").is_empty());
}

#[test]
fn test_regional_without_registration_link_falls_back_to_page() {
    let html =
        "<h5>Europe</h5><div><h5>Org</h5> Date: May 1, 2026<br> Venue: Hall, Vigo, Spain</div>";
    let found = one(parse_regionals(html, "https://p.test"));
    assert_eq!(
        (
            found.link.as_str(),
            found.region.as_str(),
            found.venue.as_str()
        ),
        ("https://p.test", "Europe", "Hall, Vigo, Spain")
    );
}

#[test]
fn test_convention_page_is_one_event_at_its_location() {
    let url = "https://en.onepiece-cardgame.com/events/02_483.html";
    let found = one(parse_regionals(fixture_html("convention.html"), url));
    assert_eq!(
        (found.organizer.as_str(), found.date_text.as_str()),
        ("tabletop.me 2026", "November 6 - 8, 2026")
    );
    assert_eq!(
        found.venue,
        "The Concourse Convention Center, Dubai Outlet Mall, Dubai, United Arab Emirates"
    );
    assert_eq!(found.region, "Middle East");
    assert_eq!(
        (found.link.as_str(), found.page_url.as_str()),
        ("https://tabletop-me.platinumlist.net/", url)
    );
}

#[test]
fn test_fest_page_is_one_event_from_its_venue_and_address_lines() {
    let found = one(parse_regionals(fixture_html("fest.html"), "https://p.test"));
    assert_eq!(found.organizer, "BANDAI CARD GAMES Fest 26-27 in LONDON");
    assert_eq!(found.date_text, "January 15-17, 2027");
    assert_eq!(
        found.venue,
        "ExCel London Hall 1-11, Royal Victoria Dock, 1 Western Gateway, London E16 1XL"
    );
    assert_eq!(
        (found.region.as_str(), found.link.as_str()),
        ("Europe", "https://p.test")
    );
}

#[test]
fn test_location_drops_booth_lines_and_venue_label() {
    let html = concat!(
        "<h2>Show</h2><h4>Date</h4><p>May 1, 2026</p>",
        "<h4>Location</h4><p>Venue: <br> Hall A<br> Booth: F69<br>Messeplatz 1, Essen, Germany</p><h4>Admission</h4>x"
    );
    assert_eq!(
        parse_page_locations(html),
        ["Hall A, Messeplatz 1, Essen, Germany"]
    );
    let found = one(parse_regionals(html, "https://p.test"));
    assert_eq!(found.venue, "Hall A, Messeplatz 1, Essen, Germany");
    assert_eq!(
        (found.date_text.as_str(), found.organizer.as_str()),
        ("May 1, 2026", "Show")
    );
}

#[test]
fn test_finals_page_names_organizers_in_bold_under_region_headings() {
    let regionals = parse_regionals(fixture_html("finals.html"), "https://p.test");
    let found: Vec<(&str, &str, &str)> = regionals
        .iter()
        .map(|r| {
            (
                r.region.as_str(),
                r.organizer.as_str(),
                r.date_text.as_str(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            ("North America", "Play!TCG", "January 9-10, 2027"),
            ("Europe", "CS-International", "January 16-17, 2027"),
            ("Latin America", "Sang Sang", "January 30-31, 2027"),
            ("Oceania", "Tak Games", "January 22-24, 2027"),
        ]
    );
    assert_eq!(regionals[1].venue, "ExCel London Hall 1-11");
    assert_eq!(regionals[3].venue, "Melbourne, Australia");
}

#[test]
fn test_shop_qualifier_page_is_one_event_per_listed_shop() {
    let regionals = parse_regionals(fixture_html("shop_qualifier.html"), "https://p.test");
    assert_eq!(regionals.len(), 9);
    // the first dated stage of the "Period" block
    let dates: BTreeSet<&str> = regionals.iter().map(|r| r.date_text.as_str()).collect();
    assert_eq!(dates, BTreeSet::from(["August 8, 2026"]));
    assert_eq!(
        regionals[0].venue,
        "ONE PIECE CARD GAME Official Shop Plano TX"
    );
    // "NEW!" badge dropped
    assert_eq!(
        regionals[8].venue,
        "ONE PIECE CARD GAME Official Shop Gurnee IL"
    );
    assert!(regionals.iter().all(|r| r.region == "North America"));
}

#[test]
fn test_location_lines_give_one_venue_each() {
    assert_eq!(
        parse_page_locations(fixture_html("mall_tour.html")),
        [
            "5 Woodfield Mall, Schaumburg, IL 60173",
            "3333 Buford Dr, Buford, GA",
            "2131 Lindau Lane Bloomington, MN 55425",
        ]
    );
}

#[test]
fn test_store_search_pages_name_no_venue() {
    let html =
        "<h4>Date</h4><p>May 1, 2026</p><h4>Location</h4><p>Search for a local store on TCG+!</p>";
    assert!(parse_page_locations(html).is_empty());
    assert!(parse_regionals(html, "x").is_empty());
    assert_eq!(venue_count(html), 0);
}

/// The guard behind the "couldn't read N venues" warning: on every known layout it finds nothing missed.
#[test]
fn test_every_venue_a_saved_page_names_becomes_an_event() {
    let names = [
        "regional.html",
        "regional_side.html",
        "convention.html",
        "fest.html",
        "finals.html",
        "shop_qualifier.html",
    ];
    for name in names {
        let page = fixture_html(name);
        assert_eq!(
            venue_count(page),
            parse_regionals(page, "https://p.test").len(),
            "{name}"
        );
    }
}

#[test]
fn test_venues_in_an_unknown_layout_are_counted_but_not_parsed() {
    let html = "<table><tr><td>Venue: Hall A, Essen, Germany</td></tr></table>";
    assert_eq!(venue_count(html), 1);
    assert!(parse_regionals(html, "x").is_empty());
}

#[test]
fn test_listed_events_win_over_page_details() {
    let html = concat!(
        "<h4>Location</h4><p>Elsewhere, Spain</p><h4>Date</h4><p>May 2, 2026</p>",
        "<h5>Europe</h5><div><h5>Org</h5> Date: May 1, 2026<br> Venue: Hall, Vigo, Spain</div>"
    );
    let found = one(parse_regionals(html, "https://p.test"));
    assert_eq!(
        (found.organizer.as_str(), found.venue.as_str()),
        ("Org", "Hall, Vigo, Spain")
    );
}

#[test]
fn test_page_without_date_or_location_has_no_single_event() {
    assert!(parse_regionals("<h4>Location</h4><p>Hall, Essen, Germany</p>", "x").is_empty());
    assert!(parse_regionals("<h4>Date</h4><p>May 1, 2026</p>", "x").is_empty());
    assert!(parse_page_locations("<h3>Rules</h3>").is_empty());
}

#[test]
fn test_relative_card_urls_are_made_absolute() {
    let html = r#"<a href="/events/x.html" class="linkCard"><h4>X&amp;Y</h4></a>"#;
    let [found] =
        <[EventPage; 1]>::try_from(parse_event_pages(html)).unwrap_or_else(|_| panic!("one card"));
    assert_eq!(found.url, "https://en.onepiece-cardgame.com/events/x.html");
    assert_eq!((found.title.as_str(), found.period.as_str()), ("X&Y", ""));
}

#[test]
fn test_empty_page_gives_nothing() {
    assert!(parse_event_pages("<html></html>").is_empty());
    assert!(parse_regionals("<html></html>", EVENTS_URL).is_empty());
}

#[test]
fn test_is_tournament_page() {
    let cases = [
        ("https://x/events/regional-season2-26-27.html", "", true),
        ("https://x/events/REGIONAL.html", "", true),
        (
            "https://x/events/treasure-cup-dec-2026.html",
            "Tournament",
            true,
        ),
        (
            "https://x/events/extra-grand-battle-l-2026.html",
            "OFFICIAL EVENTS, Tournament",
            true,
        ),
        (
            "https://x/events/pirates-party.html",
            "Regularly Held, Beginner",
            false,
        ),
        ("https://x/a", "", false),
    ];
    for (url, kind, expected) in cases {
        let page = EventPage {
            url: url.to_owned(),
            title: "t".to_owned(),
            kind: kind.to_owned(),
            period: String::new(),
        };
        assert_eq!(is_tournament_page(&page), expected, "{url}");
    }
}

#[test]
fn test_prizes_from_fixture() {
    let table = parse_prizes(fixture_html("regional.html"));
    let labels: Vec<&str> = table.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Participation",
            "TOP 512 (When the event is for 1024 players or more)",
            "TOP 256 (When the event is for 512 players or more)",
            "TOP 128",
            "TOP 64",
            "Top 32",
            "Top 16",
            "Top 8",
            "2nd Place",
            "Champion",
        ]
    );
    assert_eq!(
        table[0].items[0],
        "Regional Participation Pack 2026 Vol.2 x2"
    );
    assert_eq!(
        table[9].items,
        [
            "Promotion Playmat -Regional 26-27 Champion- x1",
            "Regionals Champion Card Set 26-27 Vol.2 x1",
            "Promotion Sleeve Premium Matte -Roronoa Zoro- x1",
        ]
    );
}

#[test]
fn test_prizes_ignore_captions_without_a_list_and_stop_at_the_next_section() {
    let page = concat!(
        "<h3>Prize</h3><h4>Champion</h4><ul><li>Playmat</li><li> </li></ul>",
        "<h4>Playmat image</h4><img src=x>",
        "<h3>Side Event</h3><h4>Participation</h4><ul><li>Pack</li></ul>"
    );
    assert_eq!(
        parse_prizes(page),
        [PrizeTier::new("Champion", &["Playmat"])]
    );
}

#[test]
fn test_no_prize_section() {
    assert!(parse_prizes("<h3>Rules</h3><h4>Top 8</h4><ul><li>x</li></ul>").is_empty());
}

#[test]
fn test_prize_pictures_from_fixture() {
    let gallery = parse_prize_pictures(fixture_html("regional.html"));
    let captions: Vec<&str> = gallery.iter().map(|p| p.caption.as_str()).collect();
    assert_eq!(captions[0], "Promotion Sleeve Premium Matte -Roronoa Zoro");
    assert_eq!(
        captions.last().copied(),
        Some("Promotion Playmat -Regional 26-27 Champion")
    );
    assert!(!captions.contains(&"Participation")); // tier headings have no pictures
    let pack = gallery
        .iter()
        .find(|p| p.caption == "Event Pack Vol.9")
        .unwrap_or_else(|| panic!("no pack"));
    assert_eq!(pack.urls.len(), 5); // the pack, then its featured card list
    let prefix = "https://en.onepiece-cardgame.com/onepiececg/";
    assert!(
        gallery
            .iter()
            .flat_map(|p| &p.urls)
            .all(|u| u.starts_with(prefix))
    );
}

#[test]
fn test_prize_pictures_dedupe_and_skip_images_before_any_caption() {
    let page = concat!(
        r#"<h3>Prize</h3><img src="/stray.webp"><h4>Playmat</h4>"#,
        r#"<a href="/m.webp"><img src="/m.webp"></a><img src="/m.webp"><h4>No image</h4><h3>Next</h3><img src="/x.webp">"#
    );
    let gallery = parse_prize_pictures(page);
    let found: Vec<(&str, Vec<&str>)> = gallery
        .iter()
        .map(|p| {
            (
                p.caption.as_str(),
                p.urls.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [("Playmat", vec!["https://en.onepiece-cardgame.com/m.webp"])]
    );
}

#[test]
fn test_no_prize_pictures_without_a_prize_section() {
    assert!(parse_prize_pictures("<h4>Playmat</h4><img src='/m.webp'>").is_empty());
}

const ARCHIVE: &str = r#"
<h3>Archive</h3><div class="text-area"><div></div> <h5>North America 【Ended】</h5></div>
<div class="text-area"><h5>Play!TCG</h5> <dl>
<dd>Date: September 19-20, 2026<br>
Kay Bailey Hutchison Convention Center Dallas 650 S Griffin St, Dallas, TX 75202 USA</dd>
<dd>Link: Registration Link Coming Soon</dd></dl></div>
<div class="text-area"><div></div> <h5>Europe [Ended]</h5></div>
<div class="text-area"><h5>CS-International</h5> <dl>
<dd>Date: September 4, 2026</dd><dd>Jaarbeurs Utrecht, Jaarbeursplein 6, 3521 AL Utrecht, Netherlands</dd>
<dd>Registration <a href="https://tickets.test/x">Link</a></dd></dl></div>
<div class="text-area"><h5>Oceania</h5></div>
<div class="text-area"><h5>Tak Games</h5> <dl><dd>Date: January 22-24, 2027</dd><dd>Link: Registration</dd></dl></div>
"#;

/// Ended tournaments moved to an Archive block came out as "North America 【Ended】" with no venue.
#[test]
fn regression_archived_tournaments_keep_their_region_and_unlabelled_venue() {
    let regionals = parse_regionals(ARCHIVE, "https://x.test/p");
    let found: Vec<(&str, &str, &str)> = regionals
        .iter()
        .map(|r| (r.region.as_str(), r.organizer.as_str(), r.venue.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            (
                "North America",
                "Play!TCG",
                "Kay Bailey Hutchison Convention Center Dallas 650 S Griffin St, Dallas, TX 75202 USA",
            ),
            (
                "Europe",
                "CS-International",
                "Jaarbeurs Utrecht, Jaarbeursplein 6, 3521 AL Utrecht, Netherlands"
            ),
            ("Oceania", "Tak Games", ""), // a link line after the date is no venue
        ]
    );
}

#[test]
fn test_prize_tiers_without_a_heading_or_without_readable_items_are_left_out() {
    let page = concat!(
        "<h3>Prize</h3><h4> </h4><ul><li>Orphan</li></ul>",
        "<h4>Participation</h4><ul><li> </li></ul>",
        "<h4>Champion</h4><ul><li>Playmat</li></ul>"
    );
    assert_eq!(
        parse_prizes(page),
        [PrizeTier::new("Champion", &["Playmat"])]
    );
}
