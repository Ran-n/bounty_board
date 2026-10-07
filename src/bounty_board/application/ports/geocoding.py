#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.406650
Revised: 2026/10/07 16:17:25.196279

Port: turning a place description into coordinates and its country.
"""

from typing import Protocol

from bounty_board.domain.geo import Place


class GeocodeError(Exception):
    """The geocoding service could not be reached or answered with an error."""


class Geocoder(Protocol):
    def locate(self, query: str) -> Place | None: ...
