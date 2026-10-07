#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/07 14:45:43.178474
Revised: 2026/10/07 14:45:43.178474

``one_line`` descriptions of httpx failures.
"""

import httpx
import pytest

from bounty_board.adapters.http_errors import one_line

URL = "https://img.test/picture.webp"


@pytest.mark.parametrize(("status", "expected"), [(404, "HTTP 404 Not Found"), (503, "HTTP 503 Service Unavailable")])
def test_status_errors_give_the_status_on_one_line(status, expected):
    request = httpx.Request("GET", URL)
    ex = httpx.HTTPStatusError("two\nlines", request=request, response=httpx.Response(status, request=request))
    assert one_line(ex) == expected


def test_other_errors_give_their_type_and_text():
    assert one_line(httpx.ConnectTimeout("slow")) == "ConnectTimeout: slow"
