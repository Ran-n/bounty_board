#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/07 14:44:36.604361
Revised: 2026/10/07 14:44:36.684763

One-line descriptions of httpx failures for log lines and error messages.
"""

import httpx


def one_line(ex: httpx.HTTPError) -> str:
    """The status for HTTP errors (httpx's own text spans two lines), else the error's type and text."""
    if isinstance(ex, httpx.HTTPStatusError):
        return f"HTTP {ex.response.status_code} {ex.response.reason_phrase}"
    return f"{type(ex).__name__}: {ex}"
