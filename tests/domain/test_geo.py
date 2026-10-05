#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:17.898862
Revised: 2026/10/04 16:56:05.983642
"""

import pytest

from bounty_board.domain.geo import Coordinates, distance_km

MADRID = Coordinates(40.4168, -3.7038)
PARIS = Coordinates(48.8566, 2.3522)


def test_known_distance():
    assert distance_km(MADRID, PARIS) == pytest.approx(1053, abs=5)


def test_zero_and_symmetry():
    assert distance_km(PARIS, PARIS) == 0
    assert distance_km(MADRID, PARIS) == pytest.approx(distance_km(PARIS, MADRID))


def test_antipodes_are_half_circumference():
    assert distance_km(Coordinates(0, 0), Coordinates(0, 180)) == pytest.approx(20015, abs=5)
