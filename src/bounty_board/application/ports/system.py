#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.781153
Revised: 2026/10/04 16:56:00.914526

Port: operating-system integration the app needs.
"""

from typing import Protocol


class Autostart(Protocol):
    def is_enabled(self) -> bool: ...

    def enable(self) -> None: ...

    def disable(self) -> None: ...
