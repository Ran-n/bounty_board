/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:20.752346
+ Revised: 	2026/12/20 01:11:48.110417
*/

//! `tests/adapters/official_site/test_products.py`: the product list and a product's own page, parsed and read
//! from a local stand-in.

use super::barrier::Barrier;
use super::fixtures::fixture_html;
use super::source::{serving, site_on};
use crate::product_page::parse_product_page;
use crate::products::{PRODUCTS_URL, page_count, page_url, parse_products};
use bounty_board_core::failures::SourceError;
use bounty_board_http::testing::Reply;
use bounty_board_products::{Product, ProductDetails, ProductSource};
use jiff::civil::date;
use std::collections::BTreeSet;
use std::sync::Arc;

const PRICE: &str =
    r#"<p class="linkListColPrice"><span class="head">MSRP</span><span class="data">{}</span></p>"#;

fn price(text: &str) -> String {
    PRICE.replace("{}", text)
}

/// One item of the list (Python's `item()`), with these parts.
struct Item<'a> {
    title: &'a str,
    href: &'a str,
    cat: &'a str,
    tags: &'a str,
    date: &'a str,
    price: String,
}

impl Default for Item<'_> {
    fn default() -> Self {
        Self {
            title: "Title",
            href: "/products/x.html",
            cat: "others",
            tags: "",
            date: "",
            price: price("USD $9.00"),
        }
    }
}

impl Item<'_> {
    fn html(&self) -> String {
        format!(
            r#"
<li class="linkListColBox" data-cat="{cat}">
  <a href="{href}" class="linkListColItem">
    <div class="linkListColThumb"><img class="lazy" src="/placeholder.webp" data-src="/img/item.webp?_=1" alt=""></div>
    <div class="linkListColDetail">
      <div class="linkListColHead"><span class="linkListColCat">X</span>{tags}</div>
      <h4 class="linkListColTitle">{title}</h4>
      {date}
      {price}
    </div>
  </a>
</li>
"#,
            cat = self.cat,
            href = self.href,
            tags = self.tags,
            title = self.title,
            date = self.date,
            price = self.price
        )
    }

    fn parsed(&self) -> Product {
        let [found] = <[Product; 1]>::try_from(parse_products(&self.html()))
            .unwrap_or_else(|all| panic!("one product, not {}", all.len()));
        found
    }
}

#[test]
fn test_parses_every_product_on_a_real_page() {
    let products = parse_products(fixture_html("products.html"));
    assert_eq!(products.len(), 12);
    let first = &products[0];
    let expected = Product {
        link: "https://en.onepiece-cardgame.com/products/3rd_anniversary_set_cn.html".to_owned(),
        title: "Chinese 3rd Anniversary Set".to_owned(),
        category: "others".to_owned(),
        release_date: None,
        price: "USD $100.00".to_owned(),
        image: first.image.clone(),
        tags: vec!["PREMIUM BANDAI".to_owned()],
        listed_on: None,
    };
    assert_eq!(*first, expected);
    assert!(
        first
            .image
            .starts_with("https://en.onepiece-cardgame.com/onepiececg/bccard/en/products/")
    );
    let booster = products
        .iter()
        .find(|p| p.title.contains("[OP-18]"))
        .unwrap_or_else(|| panic!("no OP-18"));
    assert_eq!(booster.title, "BOOSTER PACK -THE DOMINANCE OF GOD- [OP-18]"); // double space collapsed
    assert_eq!(booster.category, "boosters");
    assert_eq!(booster.release_date, Some(date(2026, 11, 20)));
    assert_eq!(booster.price, "USD $4.99 per pack");
    assert!(booster.tags.is_empty());
    assert_eq!(
        products[1].title,
        "Premium Card Collection -Ace & Sabo & Luffy-"
    ); // entities decoded
    assert_eq!(first.listed_on, Some(date(2026, 7, 24))); // from the picture's dated path
}

#[test]
fn test_last_page_shares_links_between_products() {
    let products = parse_products(fixture_html("products_last.html"));
    assert_eq!(products.len(), 4);
    assert_eq!(products[0].link, products[1].link);
    assert_ne!(products[0].title, products[1].title);
    let categories: BTreeSet<&str> = products.iter().map(|p| p.category.as_str()).collect();
    assert_eq!(categories, BTreeSet::from(["decks", "others"]));
    // pictures from before the redesign carry no date
    assert!(products.iter().all(|p| p.listed_on.is_none()));
}

#[test]
fn test_page_count_reads_the_pager() {
    assert_eq!(page_count(fixture_html("products.html")), 18);
    assert_eq!(page_count("<html>no pager</html>"), 1);
    assert_eq!(page_count(r#"<span class="pageMax">0</span>"#), 1);
}

#[test]
fn test_page_urls() {
    assert_eq!(page_url(1), PRODUCTS_URL);
    assert_eq!(page_url(3), format!("{PRODUCTS_URL}?page=3"));
}

#[test]
fn test_odd_spaces_in_prices_and_titles_are_cleaned() {
    let found = Item {
        title: " A  &amp; B ",
        price: price("USD&nbsp;$10.00\u{200b}"),
        ..Item::default()
    }
    .parsed();
    assert_eq!(
        (found.title.as_str(), found.price.as_str()),
        ("A & B", "USD $10.00")
    );
}

#[test]
fn test_missing_price_date_and_category_stay_empty() {
    let found = Item {
        price: String::new(),
        cat: "",
        ..Item::default()
    }
    .parsed();
    assert!(found.price.is_empty() && found.release_date.is_none() && found.category.is_empty());
}

#[test]
fn test_items_without_a_title_are_skipped() {
    let item = Item {
        title: "  ",
        ..Item::default()
    };
    assert!(parse_products(&item.html()).is_empty());
}

#[test]
fn test_bad_release_date_is_left_out() {
    let found = Item {
        date: r#"<time class="newsDate" datetime="2026-13-40">?</time>"#,
        ..Item::default()
    }
    .parsed();
    assert_eq!(found.release_date, None);
}

#[test]
fn test_tags_keep_their_order() {
    let tags = r#"<span class="linkListColTag">North America Exclusive</span><span class="linkListColTag">PREMIUM BANDAI</span>"#;
    let found = Item {
        tags,
        ..Item::default()
    }
    .parsed();
    assert_eq!(found.tags, ["North America Exclusive", "PREMIUM BANDAI"]);
}

#[test]
fn test_relative_links_become_absolute() {
    let found = Item {
        href: "decks/st12.php",
        ..Item::default()
    }
    .parsed();
    assert_eq!(
        found.link,
        "https://en.onepiece-cardgame.com/products/decks/st12.php"
    );
    assert_eq!(
        found.image,
        "https://en.onepiece-cardgame.com/img/item.webp?_=1"
    );
}

#[test]
fn test_fetch_products_reads_every_page_in_order() {
    let server = serving(|seen| match seen.target.as_str() {
        "/products/?page=18" => Reply::page(fixture_html("products_last.html")),
        _ => Reply::page(fixture_html("products.html")),
    });
    let products = site_on(&server).fetch_products().unwrap_or_default();
    assert_eq!(products.len(), 17 * 12 + 4);
    let last = products.last().map(|p| p.title.as_str());
    assert_eq!(last, Some("Playmat and Card Case set -25th Edition-"));
}

#[test]
fn test_fetch_products_stops_at_the_page_limit() {
    let server = serving(|_| Reply::page(fixture_html("products.html")));
    let site = site_on(&server).with_max_product_pages(2);
    let (found, logged) =
        bounty_board_core::log_capture::logs_at(tracing::Level::WARN, || site.fetch_products());
    assert_eq!(found.map(|all| all.len()).ok(), Some(24));
    assert_eq!(server.requests().len(), 2);
    assert!(
        logged.contains("the product list has 18 pages; reading the first 2"),
        "{logged}"
    );
}

#[test]
fn test_an_empty_product_list_is_a_layout_error() {
    let server = serving(|_| Reply::page("<html>redesigned</html>"));
    let found = site_on(&server).fetch_products();
    assert!(matches!(found, Err(SourceError::Layout(_))), "{found:?}");
}

#[test]
fn test_a_page_that_fails_fails_the_whole_read() {
    let two_pages =
        fixture_html("products.html").replace(r#"class="pageMax">18<"#, r#"class="pageMax">2<"#);
    let server = serving(move |seen| match seen.target.as_str() {
        "/products/?page=2" => Reply::status(503),
        _ => Reply::page(&two_pages),
    });
    let found = site_on(&server).fetch_products();
    assert!(
        matches!(found, Err(SourceError::Unreachable(_))),
        "{found:?}"
    );
}

const OP18_PAGE: &str = "https://en.onepiece-cardgame.com/products/op18.html";
const ST01_PAGE: &str = "https://en.onepiece-cardgame.com/products/decks/st01-04.php";

fn fact<'a>(details: &'a ProductDetails, label: &str) -> &'a str {
    details
        .facts
        .iter()
        .find(|(name, _)| name == label)
        .map_or("", |(_, value)| value.as_str())
}

#[test]
fn test_a_2026_page_gives_lead_facts_notes_and_pictures() {
    let d = parse_product_page(fixture_html("product_page.html"), OP18_PAGE);
    assert_eq!(
        d.lead[0],
        "The World Government's Greatest Power Has Arrived…!"
    );
    let debut = "Saint Gunko and Saint Shamrock make their ONE PIECE CARD GAME debut!";
    assert!(d.lead.iter().any(|line| line == debut));
    let facts: Vec<(&str, &str)> = d
        .facts
        .iter()
        .map(|(l, v)| (l.as_str(), v.as_str()))
        .collect();
    assert_eq!(
        facts,
        [
            (
                "Release Date",
                "November 20, 2026\n*Tournament Legal after 7 days."
            ),
            ("MSRP", "USD $4.99 per pack"),
            ("Contents", "127+1 types in total"),
        ]
    );
    let note = "*The illustration may differ somewhat from the final product.";
    assert!(d.notes.iter().any(|n| n == note));
    // the site footer is left out
    assert!(
        !d.notes
            .iter()
            .any(|n| n.contains("Apple") || n.contains("Google"))
    );
    the_2026_pictures_are_the_products(&d.pictures);
}

fn the_2026_pictures_are_the_products(pictures: &[String]) {
    assert_eq!(pictures.len(), 4);
    assert!(
        pictures
            .iter()
            .all(|p| p.starts_with("https://en.onepiece-cardgame.com/onepiececg/"))
    );
    let unwanted = ["bg_mv", "logo", "thumbnail"];
    assert!(
        !pictures
            .iter()
            .any(|p| unwanted.iter().any(|word| p.contains(word)))
    );
}

#[test]
fn test_an_older_page_gives_its_card_pictures_and_status_boxes() {
    let d = parse_product_page(fixture_html("product_page_old.html"), ST01_PAGE);
    let labels: Vec<&str> = d.facts.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Product Name",
            "Release Date",
            "MSRP",
            "Contents",
            "Rarities"
        ]
    );
    // bullets dropped
    assert!(fact(&d, "Contents").starts_with("Constructed Deck x 1 (51 cards)\nDON!! Cards x 10"));
    assert_eq!(
        fact(&d, "Rarities"),
        "Leader Card x 1\nSuper Rare x 2\nCommon x 14\n*Same contents for any deck type."
    );
    assert_eq!(
        d.lead[0],
        "Simultaneous release of 4 different Starter Decks!"
    );
    assert_eq!(
        d.pictures[0],
        "https://en.onepiece-cardgame.com/images/products/decks/st01-04/mv_01.jpg?v3"
    );
    let card = "https://en.onepiece-cardgame.com/images/products/decks/st01-04/ST04-017.png?v2";
    assert!(d.pictures.iter().any(|p| p == card));
    // other products, banners
    let unwanted = ["img_thumbnail", "bnr", "/common/"];
    assert!(
        !d.pictures
            .iter()
            .any(|p| unwanted.iter().any(|word| p.contains(word)))
    );
    // already part of a fact
    assert!(
        !d.notes
            .iter()
            .any(|n| n == "*Same contents for any deck type.")
    );
}

#[test]
fn test_a_short_page_gives_what_it_has() {
    let url = "https://en.onepiece-cardgame.com/products/x.html";
    let d = parse_product_page(fixture_html("product_page_short.html"), url);
    assert_eq!(d.lead, ["Available at BANDAI CARD GAMES Fest 26-27!"]);
    let facts: Vec<(&str, &str)> = d
        .facts
        .iter()
        .map(|(l, v)| (l.as_str(), v.as_str()))
        .collect();
    assert_eq!(
        facts,
        [("MSRP", "USD $10.00"), ("Contents", "1 set: 70 sleeves")]
    );
    assert_eq!(d.pictures.len(), 1);
}

#[test]
fn test_a_page_without_anything_known_is_empty_not_an_error() {
    let page = "<html><main><p>soon</p></main></html>";
    assert_eq!(
        parse_product_page(page, OP18_PAGE),
        ProductDetails::default()
    );
}

#[test]
fn test_fetch_details_reads_the_product_page() {
    let server = serving(|seen| match seen.target.as_str() {
        "/products/op18.html" => Reply::page(fixture_html("product_page.html")),
        _ => Reply::status(404),
    });
    let details = site_on(&server)
        .fetch_details(OP18_PAGE)
        .unwrap_or_default();
    assert_eq!(
        details.facts[1],
        ("MSRP".to_owned(), "USD $4.99 per pack".to_owned())
    );
}

#[test]
fn test_an_unreachable_product_page_is_a_source_error() {
    let server = serving(|_| Reply::status(404));
    assert!(site_on(&server).fetch_details(OP18_PAGE).is_err());
}

#[test]
fn test_facts_with_an_empty_label_or_value_are_left_out() {
    let page = concat!(
        r#"<main><section class="detailColStatus">"#,
        "<dl><dt> </dt><dd>Orphan value</dd><dt>Empty</dt><dd>・ </dd><dt>MSRP</dt><dd>USD $4.99</dd></dl>",
        "</section></main>"
    );
    let facts = parse_product_page(page, OP18_PAGE).facts;
    assert_eq!(facts, [("MSRP".to_owned(), "USD $4.99".to_owned())]);
}

/// They were read one at a time, eighteen requests in a row; the order of the products is still the site's.
#[test]
fn regression_the_pages_after_the_first_are_read_side_by_side() {
    let three_pages =
        fixture_html("products.html").replace(r#"class="pageMax">18<"#, r#"class="pageMax">3<"#);
    let together = Arc::new(Barrier::new(2));
    let server = serving(move |seen| match seen.target.as_str() {
        "/products/?page=2" | "/products/?page=3" => {
            together.wait(); // fails unless pages 2 and 3 are asked for at the same time
            let last = seen.target.ends_with("page=3");
            Reply::page(if last {
                fixture_html("products_last.html")
            } else {
                &three_pages
            })
        }
        _ => Reply::page(&three_pages),
    });
    let products = site_on(&server).fetch_products().unwrap_or_default();
    assert_eq!(products.len(), 2 * 12 + 4);
    let last = products.last().map(|p| p.title.as_str());
    assert_eq!(last, Some("Playmat and Card Case set -25th Edition-"));
}
