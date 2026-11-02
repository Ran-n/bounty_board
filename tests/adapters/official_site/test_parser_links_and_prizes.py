#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:21.407579
Revised: 2026/11/02 08:41:12.608964

Registration links made absolute, prize tiers that don't swallow a caption, and the markup regex shared with the
shared HTML helper.
"""

import pytest
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.adapters import html_text
from bounty_board.adapters.official_site import products
from bounty_board.adapters.official_site.parser import parse_prizes, parse_regionals
from bounty_board.domain.prizes import PrizeTier

PAGE_URL = "https://en.onepiece-cardgame.com/events/regional-x.html"

LISTED = """<h4>Europe</h4>
<div><h5>Store One</h5>
<p>Date: June 1, 2026</p><p>Venue: Main St 1, Vigo, Spain</p>
<p><a href="{href}">Registration</a></p></div>"""

SINGLE_PAGE = """<h2>Event Z</h2><h4>Date</h4><p>June 1, 2026</p><h4>Location</h4><p>Hall, Vigo, Spain</p>
<a href="{href}">Registration</a>"""


@pytest.mark.regression
@pytest.mark.parametrize(
    ("href", "absolute"),
    [
        ("/events/reg/store-one", "https://en.onepiece-cardgame.com/events/reg/store-one"),
        ("store-one.html", "https://en.onepiece-cardgame.com/events/store-one.html"),
        ("../shop?a=1&amp;b=2", "https://en.onepiece-cardgame.com/shop?a=1&b=2"),
        ("https://tickets.example/e/1", "https://tickets.example/e/1"),
    ],
)
def test_listed_registration_links_are_joined_with_the_page_url(href, absolute):
    """Relative hrefs were stored as written ("/events/reg/store-one"), which opens nowhere from the app."""
    [regional] = parse_regionals(LISTED.format(href=href), PAGE_URL)
    assert regional.link == absolute


@pytest.mark.regression
@pytest.mark.parametrize(
    ("href", "absolute"),
    [
        ("/tickets/z", "https://en.onepiece-cardgame.com/tickets/z"),
        ("https://tickets.example/e/2", "https://tickets.example/e/2"),
    ],
)
def test_single_event_page_links_are_joined_with_the_page_url(href, absolute):
    [regional] = parse_regionals(SINGLE_PAGE.format(href=href), PAGE_URL)
    assert regional.link == absolute


@given(st.from_regex(r"[a-z]{1,8}(/[a-z]{1,8}){0,3}", fullmatch=True))
def test_a_relative_link_always_lands_on_the_page_host(path):
    [regional] = parse_regionals(LISTED.format(href=path), PAGE_URL)
    assert regional.link.startswith("https://en.onepiece-cardgame.com/")


@pytest.mark.regression
def test_a_caption_before_a_tier_does_not_become_part_of_its_label():
    """``<h4>(.*?)</h4>`` is lazy, but it began at the caption and, finding no list after it, ran on to the next
    tier's ``</h4>``: the label became "Playmat image Champion"."""
    page = (
        "<h3>Prize</h3>"
        "<h4>Playmat image</h4><img src=x>"
        "<h4>Champion</h4><ul><li>Playmat</li></ul>"
        "<h4>Top 4</h4><section><ul><li>Pack</li></ul></section>"
    )
    assert parse_prizes(page) == (PrizeTier("Champion", ("Playmat",)), PrizeTier("Top 4", ("Pack",)))


def test_several_captions_in_a_row_before_a_tier():
    page = "<h3>Prize</h3><h4>A</h4><h4>B</h4><h4>Winner</h4><ul><li>Pack</li></ul>"
    assert parse_prizes(page) == (PrizeTier("Winner", ("Pack",)),)


@given(st.lists(st.text(alphabet="abc XYZ", min_size=1, max_size=8).filter(str.strip), min_size=1, max_size=4))
def test_a_tier_label_is_always_its_own_heading(captions):
    page = "<h3>Prize</h3>" + "".join(f"<h4>{c}</h4><img src=x>" for c in captions) + "<h4>Tier</h4><ul><li>x</li></ul>"
    assert parse_prizes(page) == (PrizeTier("Tier", ("x",)),)


def test_the_hidden_markup_pattern_is_the_html_helpers():
    assert products.HIDDEN_MARKUP is html_text.HIDDEN_MARKUP


def test_templates_are_hidden_for_the_product_pages_too():
    assert html_text.HIDDEN_MARKUP.sub("", "a<template>x</template>b<!-- c --><style>y</style>") == "ab"
