/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:02.378467
+ Revised: 	2026/12/15 12:57:02.378467
*/

//! Ported from `tests/domain/test_pricing.py`: entry price picking from ticket page text, money labels. Texts are
//! trimmed from real organizer pages (RK9, Humanitix, Organized Play, Carta Magica, Olli Baba, CCG Eventos,
//! Weeztix).

use crate::money::Money;
use crate::pricing::{find_ticket_price, page_currency};

#[test]
fn test_money_label() {
    let cases = [
        (3800, "EUR", "€38"),
        (3850, "EUR", "€38.50"),
        (3700, "USD", "$37"),
        (4100, "CAD", "CA$41"),
        (6500, "AUD", "A$65"),
        (7500, "BRL", "R$75"),
        (3700, "$", "$37"),
        (2_500_000, "CLP", "25,000 CLP"),
        (29900, "SEK", "299 SEK"),
    ];
    for (amount, currency, label) in cases {
        assert_eq!(Money::new(amount, currency).label(), label);
        assert_eq!(Money::new(amount, currency).to_string(), label);
    }
}

type Case = (&'static str, &'static str, Option<(i64, &'static str)>);

const TICKET_PAGES: [Case; 13] = [
    (
        "Tournament details Date November 7, 2026 Price $37.00 Refund policy",
        "",
        Some((3700, "$")),
    ),
    (
        "Tournament details Price $37.00",
        "USD",
        Some((3700, "USD")),
    ),
    (
        "Event Cost The cost for this event is $41.00 USD Refunds are available",
        "",
        Some((4100, "USD")),
    ),
    // Regional ticket wins over the booking fee and the cheaper side-event passes listed after it.
    (
        "The Regional Championship starts 10am on Saturday Sold out $65.00 + $3.95 fee Join waitlist \
         Pirate Pass ticket This Pass grants the following: $20 Side Event Voucher $20.00 + $1.97 fee",
        "AUD",
        Some((6500, "AUD")),
    ),
    // The free spectator pass is ignored.
    (
        "TICKET One Piece Regionals Ticket - London PRICE £38.00 QUANTITY Sold out \
         TICKET OPCG London - Spectator Pass PRICE £0.00",
        "",
        Some((3800, "GBP")),
    ),
    (
        "ONE PIECE | Championship Offline Regionals Season 2 Normaler Preis €38,00 EUR",
        "",
        Some((3800, "EUR")),
    ),
    // Only side events priced: no Regional price to report.
    (
        "SIDE EVENT 1 4 Eventos no fim de semana! Torneios Individuais | Cap 8 players 3 Rodadas | \
         Eliminação Simples Inscrição: 75,00 14 de Novembro",
        "BRL",
        None,
    ),
    ("Inscrição: 120,00", "BRL", Some((12000, "BRL"))),
    ("Inscrição: 120,00", "", None), // a bare number needs a currency from somewhere
    (
        "Regional Player Ticket €38.00 Sold out Total €0.00",
        "",
        Some((3800, "EUR")),
    ),
    (
        "Tickets will be released August 23rd, 12:30 WEST with all tickets available.",
        "EUR",
        None,
    ),
    ("", "", None),
    ("Entrada 299 kr per spelare", "", Some((29900, "SEK"))),
];

#[test]
fn test_find_ticket_price() {
    for (text, hint, expected) in TICKET_PAGES {
        let expected = expected.map(|(amount, currency)| Money::new(amount, currency));
        assert_eq!(find_ticket_price(text, hint), expected, "{text}");
    }
}

#[test]
fn test_ties_go_to_the_amount_repeated_most() {
    let text =
        "Card shop gift 2€ with every order. Regional Player Ticket €38.00 Regional Day 2 €38.00";
    assert_eq!(find_ticket_price(text, ""), Some(Money::new(3800, "EUR")));
}

#[test]
fn test_ties_without_repeats_go_to_the_first_amount() {
    let found = find_ticket_price("Entry Fee: $55 CAD, Entry Fee: $30 CAD", "");
    assert_eq!(found, Some(Money::new(5500, "CAD")));
}

#[test]
fn test_page_currency() {
    let cases = [
        (
            r#"{"siteDisplayName":"CCG","currency":"BRL","mainPageId":"c1"}"#,
            "BRL",
        ),
        (
            r#"<script type="application/ld+json">{"priceCurrency": "eur"}</script>"#,
            "",
        ),
        (r#""priceCurrency":"EUR""#, "EUR"),
        ("<html>no data</html>", ""),
    ];
    for (html, currency) in cases {
        assert_eq!(page_currency(html), currency, "{html}");
    }
}

#[test]
fn unit_kronor_and_dollars_follow_the_page_currency() {
    assert_eq!(
        find_ticket_price("Entry 150 kr", "NOK"),
        Some(Money::new(15000, "NOK"))
    );
    assert_eq!(
        find_ticket_price("Price $40", "CLP"),
        Some(Money::new(4000, "CLP"))
    );
    assert_eq!(
        find_ticket_price("Price 12.5 CHF", ""),
        Some(Money::new(1250, "CHF"))
    );
}

#[test]
fn unit_an_amount_no_price_could_be_is_skipped() {
    let huge = "Price €99999999999999999999 Regional entry €38";
    assert_eq!(find_ticket_price(huge, ""), Some(Money::new(3800, "EUR")));
}

#[test]
fn unit_a_negative_amount_is_labelled_with_its_sign() {
    assert_eq!(Money::new(-123_456, "EUR").label(), "€-1,235.44");
}
