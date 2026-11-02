#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:20.581212
Revised: 2026/11/02 08:41:11.822188

What may be handed to a browser or to Windows as a link: web addresses only. Links come from scraped pages, so an
address starting with ``-`` (read by a browser as a flag) or with another scheme (``file:``, ``ms-msdt:``…) must
never reach one.
"""

from urllib.parse import urlsplit

WEB_SCHEMES = frozenset({"http", "https"})


def is_web_link(url: str) -> bool:
    """True for an ``http(s)`` address with a host."""
    try:
        parts = urlsplit(url)
    except ValueError:  # e.g. an unbalanced bracket in the host
        return False
    return parts.scheme.lower() in WEB_SCHEMES and bool(parts.netloc) and url == url.strip() and "\x00" not in url
