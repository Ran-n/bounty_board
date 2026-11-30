#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 18:34:02.124882
Revised: 2026/11/21 18:34:02.124882

Fixtures shared by the application tests in this folder.
"""

import pytest

from tests.application.auto_entry_world import World, make_world


@pytest.fixture
def world(wired, uow, clock, settings) -> World:
    return make_world(wired, uow, clock, settings)
