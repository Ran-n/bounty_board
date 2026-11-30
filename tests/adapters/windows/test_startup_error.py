#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/30 12:15:11.087190
Revised: 2026/11/30 12:15:11.087190

The start-up error box: what it asks Windows for, and a system without one.
"""

import types

from bounty_board.adapters.windows import startup_error


def test_the_box_is_an_error_box_titled_with_the_app(monkeypatch):
    calls = []
    user32 = types.SimpleNamespace(MessageBoxW=lambda *a: calls.append(a) or 1)
    monkeypatch.setattr(startup_error.ctypes, "windll", types.SimpleNamespace(user32=user32), raising=False)
    startup_error.show("it broke")
    assert calls == [(None, "it broke", "Bounty Board", startup_error.MB_ICONERROR | startup_error.MB_SETFOREGROUND)]


def test_a_system_without_the_box_logs_the_text(monkeypatch, caplog):
    monkeypatch.delattr(startup_error.ctypes, "windll", raising=False)
    with caplog.at_level("ERROR", logger="bounty_board.adapters.windows.startup_error"):
        startup_error.show("it broke")
    assert "could not be shown" in caplog.text and "it broke" in caplog.text
