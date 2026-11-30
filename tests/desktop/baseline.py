#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/13 13:21:55.958406
Revised: 2026/11/15 00:18:18.959765

Reviewed screenshots: a part of the window compared with a checked-in PNG in ``tests/desktop/baselines/``.

A missing baseline fails the test; run once with ``BOUNTY_BOARD_UPDATE_BASELINES=1`` to write it, look at it,
and check it in only when it shows what it should. The comparison allows a small mean difference, as text
anti-aliasing varies a little between runs.
"""

import os
from pathlib import Path

from PIL import Image, ImageChops, ImageStat

from tests.desktop.window import Shot, Window

BASELINES = Path(__file__).parent / "baselines"
UPDATE_ENV = "BOUNTY_BOARD_UPDATE_BASELINES"
TOLERANCE = 2.0
"""Mean per-channel difference (0-255) still counted as the same picture."""

type Box = tuple[int, int, int, int]


def crop(window: Window, shot: Shot, box: Box) -> Image.Image:
    whole = Image.frombuffer("RGBA", (shot.width, shot.height), shot._pixels, "raw", "BGRA", 0, 1).convert("RGB")
    return whole.crop(window.box(*box))


def matches(window: Window, shot: Shot, box: Box, name: str) -> bool:
    """Whether ``box`` of ``shot`` already looks like the baseline (to wait for a window still redrawing)."""
    path = BASELINES / f"{name}.png"
    if not path.exists():
        return True  # nothing to wait for: assert_matches says what is missing
    expected, picture = Image.open(path).convert("RGB"), crop(window, shot, box)
    return expected.size == picture.size and _difference(expected, picture) <= TOLERANCE


def _difference(a: Image.Image, b: Image.Image) -> float:
    return sum(ImageStat.Stat(ImageChops.difference(a, b)).mean) / 3


def assert_matches(window: Window, shot: Shot, box: Box, name: str) -> None:
    """``box`` of ``shot`` looks like the reviewed ``baselines/<name>.png``."""
    picture = crop(window, shot, box)
    path = BASELINES / f"{name}.png"
    if os.environ.get(UPDATE_ENV) == "1":
        BASELINES.mkdir(exist_ok=True)
        picture.save(path)
    if not path.exists():
        raise AssertionError(f"no baseline {path.name}: run with {UPDATE_ENV}=1, review it, then check it in")
    expected = Image.open(path).convert("RGB")
    if expected.size != picture.size:
        raise AssertionError(f"{path.name} is {expected.size}, the window drew {picture.size} (another scale?)")
    difference = _difference(expected, picture)
    if difference > TOLERANCE:
        picture.save(path.with_name(f"{name}.actual.png"))
        raise AssertionError(f"{path.name} differs by {difference:.1f} (see {name}.actual.png beside it)")
