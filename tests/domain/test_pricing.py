#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.635389
Revised: 2026/10/05 11:14:49.498157

Entry price picking from ticket page text, typed price parsing, money labels.

Texts are trimmed from real organizer pages (RK9, Humanitix, Organized Play,
Carta Magica, Olli Baba, CCG Eventos, Weeztix).
"""

import pytest
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.domain.pricing import Money, find_ticket_price, page_currency, parse_price_input


@pytest.mark.parametrize(
    ("money", "label"),
    [
        (Money(3800, "EUR"), "€38"),
        (Money(3850, "EUR"), "€38.50"),
        (Money(3700, "USD"), "$37"),
        (Money(4100, "CAD"), "CA$41"),
        (Money(6500, "AUD"), "A$65"),
        (Money(7500, "BRL"), "R$75"),
        (Money(3700, "$"), "$37"),
        (Money(2500000, "CLP"), "25,000 CLP"),
        (Money(29900, "SEK"), "299 SEK"),
    ],
)
def test_money_label(money, label):
    assert money.label() == label


@pytest.mark.parametrize(
    ("text", "hint", "expected"),
    [
        ("Tournament details Date November 7, 2026 Price $37.00 Refund policy", "", Money(3700, "$")),
        ("Tournament details Price $37.00", "USD", Money(3700, "USD")),
        ("Event Cost The cost for this event is $41.00 USD Refunds are available", "", Money(4100, "USD")),
        # Regional ticket wins over the booking fee and the cheaper side-event passes listed after it.
        (
            "The Regional Championship starts 10am on Saturday Sold out $65.00 + $3.95 fee Join waitlist "
            "Pirate Pass ticket This Pass grants the following: $20 Side Event Voucher $20.00 + $1.97 fee",
            "AUD",
            Money(6500, "AUD"),
        ),
        # The free spectator pass is ignored.
        (
            "TICKET One Piece Regionals Ticket - London PRICE £38.00 QUANTITY Sold out "
            "TICKET OPCG London - Spectator Pass PRICE £0.00",
            "",
            Money(3800, "GBP"),
        ),
        ("ONE PIECE | Championship Offline Regionals Season 2 Normaler Preis €38,00 EUR", "", Money(3800, "EUR")),
        # Only side events priced: no Regional price to report.
        (
            "SIDE EVENT 1 4 Eventos no fim de semana! Torneios Individuais | Cap 8 players 3 Rodadas | "
            "Eliminação Simples Inscrição: 75,00 14 de Novembro",
            "BRL",
            None,
        ),
        ("Inscrição: 120,00", "BRL", Money(12000, "BRL")),
        ("Inscrição: 120,00", "", None),  # a bare number needs a currency from somewhere
        ("Regional Player Ticket €38.00 Sold out Total €0.00", "", Money(3800, "EUR")),
        ("Tickets will be released August 23rd, 12:30 WEST with all tickets available.", "EUR", None),
        ("", "", None),
        ("Entrada 299 kr per spelare", "", Money(29900, "SEK")),
    ],
)
def test_find_ticket_price(text, hint, expected):
    assert find_ticket_price(text, hint) == expected


def test_ties_go_to_the_amount_repeated_most():
    text = "Card shop gift 2€ with every order. Regional Player Ticket €38.00 Regional Day 2 €38.00"
    assert find_ticket_price(text) == Money(3800, "EUR")


def test_ties_without_repeats_go_to_the_first_amount():
    assert find_ticket_price("Entry Fee: $55 CAD, Entry Fee: $30 CAD") == Money(5500, "CAD")


@pytest.mark.parametrize(
    ("html", "currency"),
    [
        ('{"siteDisplayName":"CCG","currency":"BRL","mainPageId":"c1"}', "BRL"),
        ('<script type="application/ld+json">{"priceCurrency": "eur"}</script>', ""),
        ('"priceCurrency":"EUR"', "EUR"),
        ("<html>no data</html>", ""),
    ],
)
def test_page_currency(html, currency):
    assert page_currency(html) == currency


@pytest.mark.parametrize(
    ("text", "default", "expected"),
    [
        ("38", "EUR", Money(3800, "EUR")),
        ("38,50", "EUR", Money(3850, "EUR")),
        ("€38,50", "USD", Money(3850, "EUR")),
        ("45 USD", "EUR", Money(4500, "USD")),
        ("$41", "CAD", Money(4100, "CAD")),
        ("$41", "EUR", Money(4100, "$")),  # a dollar sign never becomes euros
        ("1.234,56 €", "", Money(123456, "EUR")),
        ("$1,234.56", "USD", Money(123456, "USD")),
        ("25.000", "CLP", Money(2500000, "CLP")),
        ("38", "", Money(3800, "$")),
        ("  ", "EUR", None),
        ("abc", "EUR", None),
        ("38 euros please", "EUR", None),
    ],
)
def test_parse_price_input(text, default, expected):
    assert parse_price_input(text, default) == expected


@pytest.mark.property
@given(cents=st.integers(min_value=1, max_value=99_999_99), currency=st.sampled_from(["EUR", "GBP", "BRL", "CAD"]))
def test_label_parses_back_to_the_same_money(cents, currency):
    money = Money(cents, currency)
    assert parse_price_input(money.label(), "") == money
