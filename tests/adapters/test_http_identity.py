#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/01 16:26:29.218598
Revised: 2026/11/13 14:04:25.616555

``http_identity``: the User-Agents, the geocoder's and the licence server's carrying the running version.
"""

from bounty_board.adapters import http_identity
from bounty_board.adapters.app_version import app_version


def test_the_user_agents_carry_the_running_version():
    running = app_version()
    assert running == http_identity.APP_VERSION
    assert f"bounty_board/{running} " in http_identity.GEOCODER_USER_AGENT
    assert f"bounty_board/{running}" == http_identity.LICENCE_USER_AGENT
