#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:22.731553
Revised: 2026/11/02 08:41:13.902147

What may be handed to a browser: web addresses with a host, and nothing else, whatever the text.
"""

import pytest
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.domain.web_links import WEB_SCHEMES, is_web_link


@pytest.mark.parametrize("url", ["http://a.test/x", "https://a.test", "HTTPS://A.TEST/?q=1#f", "http://[::1]:80/"])
def test_web_addresses_with_a_host_are_links(url):
    assert is_web_link(url)


@pytest.mark.parametrize(
    "url",
    [
        "",
        "-flag",
        "file:///c:/x",
        "ms-msdt:/id",
        "https://",
        "/relative",
        " https://a.test",
        "https://a.test ",
        "https://a.test/\x00",
    ],
)
def test_anything_else_is_not_a_link(url):
    assert not is_web_link(url)


@pytest.mark.parametrize("url", ["http://[::1", "https://[bad/x", "http://[::1]x:80/"])
def test_an_address_the_parser_rejects_is_not_a_link_and_does_not_raise(url):
    assert is_web_link(url) is False


@given(st.text())
def test_any_text_is_judged_without_raising_and_a_link_is_http_or_https(url):
    if is_web_link(url):
        assert url.split(":", 1)[0].lower() in WEB_SCHEMES
        assert url == url.strip() and "\x00" not in url
