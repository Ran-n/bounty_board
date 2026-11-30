#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/07 14:44:36.604361
Revised: 2026/11/15 00:17:34.762863

One-line descriptions of httpx failures for log lines and error messages, and URLs fit to put in them.
"""

import httpx


def one_line(ex: httpx.HTTPError | httpx.InvalidURL) -> str:
    """The status for HTTP errors (httpx's own text spans two lines), else the error's type and text.

    ``httpx.InvalidURL`` (a scraped link httpx cannot parse) is not an ``HTTPError``, hence the union."""
    if isinstance(ex, httpx.HTTPStatusError):
        return f"HTTP {ex.response.status_code} {ex.response.reason_phrase}"
    return f"{type(ex).__name__}: {ex}"


UNREADABLE_URL = "<unreadable address>"


def safe_url(url: str) -> str:
    """``url`` without its query string, fragment and user info, fit for log lines and error messages (which end
    up in log files shipped with diagnostics, in the database and on screen): queries carry the user's
    coordinates and tokens, and ``user:password@`` is a credential. An address httpx can't parse (a scraped link
    with a control character) is shown as ``UNREADABLE_URL``."""
    try:
        parsed = httpx.URL(url)
    except httpx.InvalidURL:
        return UNREADABLE_URL
    return str(parsed.copy_with(username=None, password=None, query=None, fragment=None)) + (
        "?…" if parsed.query or parsed.fragment else ""
    )
