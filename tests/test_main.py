#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 15:35:13.790929
Revised: 2026/10/10 15:35:13.790929

The entry point's uptime line on exit.
"""

import pytest

from bounty_board.__main__ import uptime


@pytest.mark.parametrize(
    ("seconds", "text"),
    [(0.4, "0 s"), (38.9, "38 s"), (60, "1 min"), (14 * 60 + 5, "14 min"), (2 * 3600 + 14 * 60 + 59, "2 h 14 min")],
)
def test_uptime(seconds, text):
    assert uptime(seconds) == text
