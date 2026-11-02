#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:33:20.285037
Revised: 2026/11/02 08:41:02.738688

World region of a venue address, for pages that list one venue without a region header.

Tournament pages group their events under region headings (Europe, North
America, ...); single-venue pages (conventions, BANDAI CARD GAMES Fest) don't,
so the region is inferred from the country the address ends with. The regions
are the ones the official English site covers. Addresses without a known
country get ``OTHER_REGION``, except US ("Orlando, FL 32819", "Shop Plano TX")
and UK ("London E16 1XL") ones, recognised by their state or postal codes.
"""

import re

from bounty_board.domain.phone_countries import country_called, phone_country

OTHER_REGION = "Other"

_REGION_COUNTRIES = {
    "North America": "US CA PR",
    "Latin America": "MX GT BZ SV HN NI CR PA CU DO HT JM TT BS BB AR BO BR CL CO EC GY PY PE SR UY VE",
    "Oceania": "AU NZ FJ PG NC PF GU",
    "Middle East": "AE SA QA KW BH OM JO LB IL PS IQ EG YE",
    "Europe": (
        "AD AL AT BA BE BG BY CH CY CZ DE DK EE ES FI FO FR GB GI GR HR HU IE IS IT LI LT LU LV MC MD ME MK MT NL "
        "NO PL PT RO RS SE SI SK SM TR UA VA XK"
    ),
}
"""ISO 3166-1 alpha-2 codes of each region's countries, space-separated."""
_BY_CODE = {code: region for region, codes in _REGION_COUNTRIES.items() for code in codes.split()}
_US_STATE_ZIP = re.compile(r"\b[A-Z]{2}\s+\d{5}(?:-\d{4})?$")
_US_STATE_CODES = (
    "AL AK AZ AR CA CO CT DE DC FL GA HI ID IL IN IA KS KY LA ME MD MA MI MN MS MO MT NE NV NH NJ NM NY NC ND OH OK "
    "OR PA RI SC SD TN TX UT VT VA WA WV WI WY"
)
_US_STATES = frozenset(_US_STATE_CODES.split())
"""Postal abbreviations ("Official Shop Plano TX"); matched case-sensitively, as the last word only."""
_ISO_CODE = re.compile(r"[A-Z]{2}")
_UK_POSTCODE = re.compile(r"\b[A-Z]{1,2}\d[A-Z\d]?\s+\d[A-Z]{2}$")


def region_of(address: str) -> str:
    """World region of ``address`` from its last part ("..., Dubai, United Arab Emirates" → "Middle East")."""
    parts = [p for p in (q.strip().rstrip(".").strip() for q in address.split(",")) if p]
    if not parts:
        return OTHER_REGION
    last = parts[-1]
    if _US_STATE_ZIP.search(last) or last.rsplit(maxsplit=1)[-1] in _US_STATES:
        # The site writes US venues "Buford, GA" and spells other countries out, so a code that is both a state and
        # a country (GA Gabon, IN India, CA Canada, DE Germany) is the state.
        return "North America"
    if _ISO_CODE.fullmatch(last) and (country := phone_country(last)):
        return _BY_CODE.get(country.code, OTHER_REGION)
    if _UK_POSTCODE.search(last):
        return "Europe"
    country = country_called(last)
    return _BY_CODE.get(country.code if country else "", OTHER_REGION)
