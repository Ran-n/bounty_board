/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:03:23.914204
+ Revised: 	2026/12/20 15:32:16.540111
*/

//! Products that don't exist, as the checks would have stored them by 2026-10-04.

use crate::services::DatedChange;
use bounty_board_check::ProductView;
use bounty_board_core::{events::FieldChange, testing::start};
use bounty_board_products::{Product, ProductDetails, testing::product};
use jiff::{ToSpan, civil::date};

pub const BOOSTER: &str = "BOOSTER PACK -THE DOMINANCE OF GOD- [OP-18]";
pub const DECK: &str = "STARTER DECK -YELLOW Kid- [ST-36]";
pub const SLEEVES: &str = "OFFICIAL CARD SLEEVES 16";
pub const EXTRA: &str = "EXTRA BOOSTER [EB-05]";
pub const PLAIN: &str = "PLAIN BOX";

/// The pictures on the booster's own page.
pub const THREE: [&str; 3] = [
    "https://img.test/box.webp",
    "https://img.test/cards.webp",
    "https://img.test/back.webp",
];

/// The link of the product whose page is called `name`.
pub fn link(name: &str) -> String {
    format!("https://example.test/products/{name}.html")
}

fn view(id: i64, product: Product) -> ProductView {
    ProductView {
        id,
        product,
        first_seen: start() - 6.hours(),
        last_changed_at: None,
        announced: false,
    }
}

fn listed(name: &str, title: &str, category: &str) -> Product {
    Product {
        link: link(name),
        title: title.to_owned(),
        category: category.to_owned(),
        image: format!("https://img.test/{name}.webp"),
        ..product()
    }
}

/// Three products read first (quietly), then a fourth one and a changed release date.
pub fn four() -> Vec<ProductView> {
    let booster = Product {
        release_date: Some(date(2026, 12, 4)),
        ..listed("op18", BOOSTER, "boosters")
    };
    let deck = Product {
        release_date: Some(date(2026, 7, 31)),
        price: "USD $11.99".to_owned(),
        ..listed("st36", DECK, "decks")
    };
    let sleeves = Product {
        release_date: Some(date(2026, 8, 28)),
        price: "USD $10.00".to_owned(),
        tags: vec!["Official Shops Exclusive".to_owned()],
        ..listed("sleeve042", SLEEVES, "others")
    };
    let extra = Product {
        release_date: None,
        ..listed("eb05", EXTRA, "boosters")
    };
    let mut views = vec![view(1, booster), view(2, deck), view(3, sleeves)];
    views[0].last_changed_at = Some(start());
    views.push(ProductView {
        announced: true,
        first_seen: start(),
        ..view(4, extra)
    });
    views
}

/// A fuller list, for what is looked at: long words, no picture, no price, out in three days.
pub fn many() -> Vec<ProductView> {
    let mut views = four();
    let long = Product {
        release_date: Some(date(2026, 10, 7)),
        tags: [
            "PREMIUM BANDAI",
            "Official Shops Exclusive",
            "Made to order",
        ]
        .map(str::to_owned)
        .into(),
        price: "USD $189.99 (shipping and taxes of the country of delivery not included)"
            .to_owned(),
        ..listed(
            "anniversary",
            "ONE PIECE CARD GAME 4th ANNIVERSARY SET -Special Goods Set with Playmat, Sleeves and Storage Box-",
            "others",
        )
    };
    let plain = Product {
        image: String::new(),
        price: String::new(),
        release_date: Some(date(2026, 9, 12)),
        ..listed("plain", PLAIN, "others")
    };
    views.push(ProductView {
        announced: true,
        last_changed_at: Some(start()),
        ..view(5, long)
    });
    views.push(view(6, plain));
    for number in 7..=12 {
        let title = format!("BOOSTER PACK VOL. {number}");
        let old = Product {
            release_date: Some(date(2025, 1, 1) + i64::from(number).weeks()),
            ..listed(&format!("vol{number}"), &title, "boosters")
        };
        views.push(view(number.into(), old));
    }
    views
}

/// The booster's release date, moved.
pub fn moved() -> DatedChange {
    let change = FieldChange {
        field: "release_date".to_owned(),
        old: "2026-11-20".to_owned(),
        new: "2026-12-04".to_owned(),
    };
    (start(), change)
}

/// The booster's own page.
pub fn booster_page() -> ProductDetails {
    ProductDetails {
        lead: vec!["The 18th Booster Pack!".to_owned()],
        facts: vec![
            ("Contents".to_owned(), "127+1 types in total".to_owned()),
            (
                "Rarities".to_owned(),
                "Leader Card x 6, Common x 45, Uncommon x 30, Rare x 26, Super Rare x 10, Secret Rare x 2, \
                 Special Card x 6, DON!! Card x 2"
                    .to_owned(),
            ),
        ],
        notes: vec![
            "*The illustration may differ.".to_owned(),
            "*The contents and the release date may change without notice.".to_owned(),
        ],
        pictures: THREE.map(str::to_owned).into(),
    }
}

/// A page with these pictures and nothing else.
pub fn pictured(pictures: &[&str]) -> ProductDetails {
    ProductDetails {
        pictures: pictures.iter().map(|&url| url.to_owned()).collect(),
        ..ProductDetails::default()
    }
}
