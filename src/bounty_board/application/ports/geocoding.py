#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.406650
Revised: 2026/10/04 16:56:00.541984

Port: turning a place description into coordinates.
"""

from typing import Protocol

from bounty_board.domain.geo import Coordinates


class GeocodeError(Exception):
    """The geocoding service could not be reached or answered with an error."""


class Geocoder(Protocol):
    def locate(self, query: str) -> Coordinates | None: ...
