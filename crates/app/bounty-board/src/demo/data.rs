/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:25:20.088684
+ Revised: 	2026/12/21 10:54:37.143819
*/

//! What the made-up world holds. Every name, address and number is invented, and every web address is `.test`.

use super::DemoError;
use crate::composition::{Services, Uow};
use bounty_board_core::{
    events::{EventPage, Regional},
    store::StoreError,
    testing::{REG_URL, regional, start},
};
use bounty_board_entries::{AutoEntryRule, TcgPlusAccount, testing::FakeTcgPlusApi};
use bounty_board_events::testing::FakeEventSource;
use bounty_board_players::{Going, PlayerError, SavedPlayers};
use bounty_board_products::{
    Product, ProductDetails,
    testing::{FakeProductSource, FakeTicketPages, product},
};
use bounty_board_settings::{
    SecretVault, Settings,
    ports::{tcg_plus_account, tcg_plus_token},
    testing::FakeVault,
};
use bounty_board_stores::{
    LoggedChange, StoreEvent, StoreEventDetails, StoreListing,
    testing::{
        FakeGeocoder, FakeStoreEventDetails, FakeStoreSource, NEAR, TOWN, home, in_madrid,
        store_event, store_event_details,
    },
};
use jiff::{ToSpan, civil::date};

const FEST_URL: &str = "https://example.test/events/fest.html";
const STARTER: &str = "https://example.test/products/st30.html";
/// The token Ana is signed in to TCG+ with.
const ANAS_TOKEN: &str = "token-1";

/// The settings the app starts with: English, home in Vigo, no toasts, one favourite store.
pub fn settings(settings: &mut Settings) {
    "en".clone_into(&mut settings.language);
    settings.toast_enabled = false;
    settings.home = home();
    settings.regions = ["Europe", "Oceania"].map(str::to_owned).into();
    settings.stores.favourite_stores = vec![7];
    settings.stores.radius_km = 150;
}

fn tournament(organizer: &str, region: &str, (day, venue): (&str, &str)) -> Regional {
    let slug = organizer.to_lowercase().replace(' ', "-");
    Regional {
        organizer: organizer.to_owned(),
        region: region.to_owned(),
        date_text: day.to_owned(),
        venue: venue.to_owned(),
        link: format!("https://reg.test/{slug}"),
        ..regional()
    }
}

/// Who holds the tournament a check finds once the test asks for one more (`web::NEW_TOURNAMENT`).
pub const NEW_ORGANIZER: &str = "Lisbon Spring Open";

/// The tournament a check finds once the test asks for one more.
pub fn new_tournament() -> Regional {
    tournament(
        NEW_ORGANIZER,
        "Europe",
        ("November 21, 2026", "Lisbon, Portugal"),
    )
}

fn tournaments() -> Vec<Regional> {
    let porto = ("October 24, 2026", "Porto, Portugal");
    let bordeaux = ("November 7-8, 2026", "Bordeaux, France");
    let sydney = ("October 20, 2026", "Sydney, Australia");
    vec![
        tournament("Porto Masters", "Europe", porto),
        tournament("Bordeaux Open", "Europe", bordeaux),
        tournament("Sydney Cup", "Oceania", sydney),
    ]
}

/// An event page of the official list.
fn event_page(url: &str, title: &str, (kind, period): (&str, &str)) -> EventPage {
    EventPage {
        url: url.to_owned(),
        title: title.to_owned(),
        kind: kind.to_owned(),
        period: period.to_owned(),
    }
}

/// What the official list holds at the first check: the tournaments' page, and one event of each group.
fn event_pages() -> Vec<EventPage> {
    vec![
        event_page(
            REG_URL,
            "Regionals Season 2",
            ("Tournament", "Sep – Nov, 2026"),
        ),
        event_page(
            FEST_URL,
            "Fest London",
            ("Convention Event", "January 2027"),
        ),
        event_page(
            "https://example.test/events/store-4.html",
            "Store Tournament Vol. 4",
            ("Tournament, Official Shop Only", "October 1 – 31, 2026"),
        ),
        event_page(
            "https://example.test/events/cup-august.html",
            "Treasure Cup August 2026",
            ("Tournament", "August 2026"),
        ),
    ]
}

pub fn site() -> FakeEventSource {
    let site = FakeEventSource::default();
    site.set(|answers| {
        answers.pages = Some(Ok(event_pages()));
        let found = Ok(tournaments());
        answers.regionals.insert(REG_URL.to_owned(), found);
    });
    site
}

fn listed_products() -> Vec<Product> {
    let starter = Product {
        link: STARTER.to_owned(),
        title: "STARTER DECK -SEA EMPERORS- [ST-30]".to_owned(),
        category: "decks".to_owned(),
        release_date: Some(date(2026, 10, 30)),
        price: "USD $11.99".to_owned(),
        image: "https://example.test/img/st30.webp".to_owned(),
        tags: vec!["NEW".to_owned()],
        ..product()
    };
    let sleeves = Product {
        link: "https://example.test/products/sleeves.html".to_owned(),
        title: "OFFICIAL CARD SLEEVE 15".to_owned(),
        category: "others".to_owned(),
        release_date: Some(date(2026, 9, 12)),
        price: "USD $8.99".to_owned(),
        image: "https://example.test/img/sleeves.webp".to_owned(),
        ..product()
    };
    vec![product(), starter, sleeves]
}

pub fn products() -> FakeProductSource {
    let source = FakeProductSource::default();
    source.returns(Ok(listed_products()));
    let starter = (STARTER.to_owned(), Ok(starters_page()));
    source
        .details
        .lock()
        .expect("the product pages")
        .extend([starter]);
    source
}

/// The starter deck's own page: two pictures, to go round.
fn starters_page() -> ProductDetails {
    let pictures = ["st30.webp", "st30-back.webp"];
    ProductDetails {
        lead: vec!["A deck that can be played as soon as it is opened.".to_owned()],
        facts: vec![("Contents".to_owned(), "51 cards, 10 DON!! cards".to_owned())],
        notes: vec!["*The illustration may differ from the final product.".to_owned()],
        pictures: pictures
            .map(|name| format!("https://example.test/img/{name}"))
            .into(),
    }
}

fn listed_events() -> Vec<StoreEvent> {
    let pontevedra = StoreEvent {
        store_id: 8,
        store_name: "Pontevedra Games".to_owned(),
        starts_at: in_madrid(date(2026, 10, 17).at(13, 0, 0, 0)),
        address: "Rúa da Oliva 2, 36001 Pontevedra".to_owned(),
        coordinates: Some(TOWN),
        capacity: Some(32),
        store_link: "https://pontevedra.test".to_owned(),
        ..store_event(102)
    };
    let coruna = StoreEvent {
        store_id: 9,
        store_name: "Coruña Duel Hall".to_owned(),
        starts_at: in_madrid(date(2026, 10, 24).at(18, 0, 0, 0)),
        address: "Rúa Real 3, 15003 A Coruña".to_owned(),
        coordinates: None, // TCG+ doesn't say where it is: its Map button goes to Google Maps
        lottery: true,
        store_link: "https://coruna.test".to_owned(),
        ..store_event(103)
    };
    vec![store_event(101), pontevedra, coruna]
}

pub fn store_events() -> FakeStoreSource {
    let source = FakeStoreSource::default();
    source.returns(listing(listed_events()));
    source
}

fn listing(events: Vec<StoreEvent>) -> StoreListing {
    StoreListing {
        events,
        complete: true,
    }
}

/// The store events' own pages. Coruña's has none, so its details can't be read.
pub fn details() -> FakeStoreEventDetails {
    let moved = LoggedChange {
        at: start() - 88.hours(),
        field: "starts_at".to_owned(),
        old: "Sat 03 Oct 2026 10:30".to_owned(),
        new: "Sat 10 Oct 2026 17:00".to_owned(),
    };
    let dragon = StoreEventDetails {
        applicants: 12,
        changes: vec![moved],
        ..store_event_details(101)
    };
    let pontevedra = StoreEventDetails {
        applicants: 32,
        capacity: Some(32),
        full: true,
        ..store_event_details(102)
    };
    let source = FakeStoreEventDetails::default();
    for page in [dragon, pontevedra] {
        source.set(page.event_id, Ok(page));
    }
    source
}

/// The pages the usual world has none of, Coruña's (103) and Hobby Port's (104), given too: the world of automatic
/// entries reads every listed event's page for its players-in count, and nothing in it may fail.
pub fn every_page(source: &FakeStoreEventDetails) {
    for event_id in [103, 104] {
        source.set(event_id, Ok(store_event_details(event_id)));
    }
}

pub fn tickets() -> FakeTicketPages {
    let pages = FakeTicketPages::default();
    pages.set(
        "https://reg.test/porto-masters",
        "Main event\nTicket: 25,00 €",
    );
    pages
}

/// Where the tournaments' venues are; Sydney can't be found, so its Map button goes to Google Maps.
pub fn places() -> FakeGeocoder {
    let places = FakeGeocoder::default();
    for (query, at, country) in [
        ("Porto, Portugal", (41.1579, -8.6291), "pt"),
        ("Bordeaux, France", (44.8378, -0.5792), "fr"),
        ("Madrid, Spain", (40.4168, -3.7038), "es"),
        ("Vigo, Spain", (42.2406, -8.7207), "es"),
    ] {
        places.place(query, at, country);
    }
    places
}

/// What the second check finds: a tournament, a store event and an event page more, one of each moved, an event page
/// gone, and a cheaper product.
pub fn list_more(site: &FakeEventSource, stores: &FakeStoreSource, shop: &FakeProductSource) {
    let mut found = tournaments();
    "November 14-15, 2026".clone_into(&mut found[1].date_text);
    let late = ("December 5, 2026", "Madrid, Spain");
    found.push(tournament("Madrid Winter Cup", "Europe", late));
    let mut pages = event_pages();
    pages.pop(); // the August cup is taken off the list
    pages.push(event_page(
        "https://example.test/events/cup-december.html",
        "Treasure Cup December 2026",
        ("Tournament", "December 2026 onwards"),
    ));
    site.set(|answers| {
        answers.pages = Some(Ok(pages));
        answers.regionals.insert(REG_URL.to_owned(), Ok(found));
    });
    let mut events = listed_events();
    events[0].starts_at = in_madrid(date(2026, 10, 10).at(18, 0, 0, 0));
    events.push(StoreEvent {
        store_id: 10,
        store_name: "Hobby Port".to_owned(),
        starts_at: in_madrid(date(2026, 10, 11).at(16, 30, 0, 0)),
        address: "Rúa Colón 4, 36201 Vigo".to_owned(),
        coordinates: Some(NEAR),
        store_link: "https://hobbyport.test".to_owned(),
        ..store_event(104)
    });
    stores.returns(listing(events));
    let mut products = listed_products();
    "USD $9.99".clone_into(&mut products[1].price);
    shop.returns(Ok(products));
}

/// Who may sign in to TCG+; Ana is entered at Pontevedra already.
pub fn tcg_plus() -> FakeTcgPlusApi {
    let api = FakeTcgPlusApi::default();
    api.with(|state| {
        for (token, name, id) in [
            (ANAS_TOKEN, "Ana", "bnid-1"),
            ("token-2", "Bruno", "bnid-2"),
        ] {
            let account = TcgPlusAccount::new(name, id);
            state.accounts.insert(token.to_owned(), account);
        }
        state.entries.insert("bnid-1".to_owned(), [102].into());
    });
    api
}

/// Ana, the first player, signed in to TCG+.
pub fn vault() -> FakeVault {
    let vault = FakeVault::default();
    let account = r#"{"name": "Ana", "id": "bnid-1"}"#;
    for (name, value) in [
        (tcg_plus_token(1), ANAS_TOKEN),
        (tcg_plus_account(1), account),
    ] {
        vault.set(&name, value).expect("a vault in memory");
    }
    vault
}

const PLAYERS: [[(&str, &str); 6]; 2] = [
    [
        ("first_name", "Ana"),
        ("last_name", "Outeiro"),
        ("bandai_id", "0001234567"),
        ("username", "anaplays"),
        ("email", "ana@example.test"),
        ("country", "Spain"),
    ],
    [
        ("first_name", "Bruno"),
        ("last_name", "Costa"),
        ("bandai_id", "0007654321"),
        ("username", "brunocosta"),
        ("email", "bruno@example.test"),
        ("country", "Portugal"),
    ],
];

/// Two players; the one a new database starts with, if any, becomes Ana.
pub fn add_players(players: &SavedPlayers<Uow>) -> Result<(), PlayerError> {
    let saved = players.all()?;
    for (place, fields) in PLAYERS.iter().enumerate() {
        let id = match saved.get(place).and_then(|player| player.id) {
            Some(id) => id,
            None => players.add()?.id.unwrap_or_default(),
        };
        for (name, value) in fields {
            players.set_field(id, name, value)?;
        }
    }
    Ok(())
}

/// Both players go to the first tournament, and Ana is entered by herself in her favourite stores' pre-releases on
/// Saturdays (none is listed, so nothing is entered yet).
pub fn add_plans(services: &Services) -> Result<(), DemoError> {
    let first = services.board.regionals()?.into_iter().next();
    let first = first.ok_or_else(|| StoreError::Failed("no tournament was stored".to_owned()))?;
    let players = services.players.all()?;
    for player in players.iter().filter_map(|player| player.id) {
        let going = services.players.set_going(first.id, player, Going::Yes);
        going?;
    }
    let ana = players.first().and_then(|player| player.id).unwrap_or(1);
    let added = services.auto_entry_rules.add(ana)?;
    let rule = AutoEntryRule {
        weekdays: [5].into(),
        kinds: ["Pre-release".to_owned()].into(),
        ..added
    };
    services.auto_entry_rules.save(&rule)?;
    Ok(())
}
