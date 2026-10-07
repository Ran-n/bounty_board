#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 14:30:45.512154
Revised: 2026/10/05 14:30:45.512154
"""

from bounty_board.domain.phone_countries import PHONE_COUNTRIES
from bounty_board.ui.flags import flag

PNG = b"\x89PNG"


def test_every_phone_country_has_a_bundled_flag():
    assert [c.code for c in PHONE_COUNTRIES if not (flag(c.code) or b"").startswith(PNG)] == []


def test_flag_ignores_case_and_is_none_when_missing():
    assert flag("es") == flag("ES") and flag("") is None and flag("zz") is None
