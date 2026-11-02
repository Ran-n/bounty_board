#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:20.807683
Revised: 2026/11/02 08:41:12.040465

Adapter tests never wait for real: the pauses between a read's tries are recorded instead of slept.
"""

import pytest

from bounty_board.adapters import http_retry


@pytest.fixture(autouse=True)
def pauses(monkeypatch) -> list[float]:
    """Every pause ``http_retry`` was asked to make, in seconds."""
    asked: list[float] = []
    monkeypatch.setattr(http_retry, "_pause", asked.append)
    return asked


@pytest.fixture(autouse=True)
def retries_allowed():
    """A test (or a closed container) that stopped the retries must not leave them stopped for the next one."""
    http_retry.resume_retries()
    yield
    http_retry.resume_retries()
