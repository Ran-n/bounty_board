#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/07 14:45:43.178474
Revised: 2026/11/02 08:41:06.897232

``one_line`` descriptions of httpx failures.
"""

import httpx
import pytest
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.adapters.http_errors import UNREADABLE_URL, one_line, safe_url

URL = "https://img.test/picture.webp"


@pytest.mark.parametrize(("status", "expected"), [(404, "HTTP 404 Not Found"), (503, "HTTP 503 Service Unavailable")])
def test_status_errors_give_the_status_on_one_line(status, expected):
    request = httpx.Request("GET", URL)
    ex = httpx.HTTPStatusError("two\nlines", request=request, response=httpx.Response(status, request=request))
    assert one_line(ex) == expected


def test_other_errors_give_their_type_and_text():
    assert one_line(httpx.ConnectTimeout("slow")) == "ConnectTimeout: slow"


@pytest.mark.regression
def test_safe_url_drops_the_user_info():
    """``https://u:pw@h/a?x`` used to keep ``u:pw@``, a credential, in log lines and error messages."""
    assert safe_url("https://u:pw@h.test/a?x") == "https://h.test/a?…"
    assert safe_url("https://only@h.test:8080/a") == "https://h.test:8080/a"
    assert safe_url("https://:pw@h.test/a") == "https://h.test/a"


_WORDS = st.text(alphabet=st.characters(categories=["Ll", "Nd"]), min_size=8, max_size=16)


@pytest.mark.property
@given(user=_WORDS, password=_WORDS, query=_WORDS, fragment=_WORDS)
def test_safe_url_never_shows_the_query_fragment_or_user_info(user, password, query, fragment):
    shown = safe_url(f"https://{user}:{password}@host.test/path?k={query}#{fragment}")
    assert shown == "https://host.test/path?…"
    assert not any(secret in shown for secret in (user, password, query, fragment))


@pytest.mark.regression
@pytest.mark.parametrize("url", ["http://a\x00b", "::::"])
def test_safe_url_of_an_address_httpx_cannot_parse_is_a_placeholder(url):
    """``safe_url`` raised httpx.InvalidURL, so a scraped link with a control character broke the error report."""
    assert safe_url(url) == UNREADABLE_URL


@pytest.mark.property
@given(st.text(max_size=60))
def test_safe_url_never_raises(text):
    assert isinstance(safe_url(text), str)
