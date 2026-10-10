#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.033702
Revised: 2026/10/10 13:29:22.456526

The app icon, drawn at runtime: a bold skull and crossbones on a pinned parchment tile.

Flat shapes and thick strokes only, so it reads the same from the 256 px frame down to the 16 px tray icon;
drawn on a supersampled canvas in unit coordinates and downscaled, so edges stay smooth at every size.
The pin is left off below 48 px; the smallest sizes and the tray icon also drop the bones and enlarge the skull,
all that survives there.
"""

import math
from pathlib import Path

from PIL import Image, ImageDraw

PAPER = (244, 224, 176, 255)
EDGE = (110, 62, 26, 255)
INK = (46, 24, 12, 255)
RED = (196, 34, 44, 255)
RED_LIGHT = (240, 126, 120, 255)

SUPERSAMPLE = 4
SMALL = 24
TRAY = 32  # what Windows loads for the tray before scaling it to the taskbar's size


def _bone(d: ImageDraw.ImageDraw, a: tuple[float, float], b: tuple[float, float], thick: float) -> None:
    """One bone from a to b: a shaft with a pair of round knobs at each end."""
    (ax, ay), (bx, by) = a, b
    length = math.hypot(bx - ax, by - ay) or 1
    px, py = -(by - ay) / length, (bx - ax) / length  # perpendicular unit vector
    knob = thick * 0.75
    d.line((ax, ay, bx, by), fill=INK, width=round(thick))
    for ex, ey in (a, b):
        for k in (1, -1):
            kx, ky = ex + px * knob * 0.7 * k, ey + py * knob * 0.7 * k
            d.ellipse((kx - knob, ky - knob, kx + knob, ky + knob), fill=INK)


def _crossbones(d: ImageDraw.ImageDraw, cx: float, cy: float, span: float) -> None:
    half, rise = span / 2, span * 0.3
    for a, b in (((cx - half, cy - rise), (cx + half, cy + rise)), ((cx + half, cy - rise), (cx - half, cy + rise))):
        _bone(d, a, b, span * 0.13)


def _skull(d: ImageDraw.ImageDraw, cx: float, cy: float, width: float, outline: float) -> None:
    """A skull centred on (cx, cy); width is the cranium's. A paper-coloured outline keeps it apart from the bones."""
    r = width / 2
    if outline:
        o = outline
        d.ellipse((cx - r - o, cy - r - o, cx + r + o, cy + r * 0.6 + o), fill=PAPER)
        d.rounded_rectangle(
            (cx - r * 0.55 - o, cy, cx + r * 0.55 + o, cy + r * 1.05 + o), radius=r * 0.2 + o, fill=PAPER
        )
    d.ellipse((cx - r, cy - r, cx + r, cy + r * 0.6), fill=INK)
    d.rounded_rectangle((cx - r * 0.55, cy, cx + r * 0.55, cy + r * 1.05), radius=r * 0.2, fill=INK)
    eye = r * 0.3
    for ex in (cx - r * 0.42, cx + r * 0.42):
        d.ellipse((ex - eye, cy - r * 0.15 - eye, ex + eye, cy - r * 0.15 + eye), fill=PAPER)
    nose = r * 0.13
    d.polygon(((cx, cy + r * 0.22), (cx - nose, cy + r * 0.5), (cx + nose, cy + r * 0.5)), fill=PAPER)


def _pin(d: ImageDraw.ImageDraw, cx: float, cy: float, r: float) -> None:
    d.ellipse((cx - r, cy - r, cx + r, cy + r), fill=RED, outline=INK, width=round(r * 0.28))
    g = r * 0.3
    d.ellipse((cx - r * 0.35 - g, cy - r * 0.35 - g, cx - r * 0.35 + g, cy - r * 0.35 + g), fill=RED_LIGHT)


def draw_icon(size: int = 64) -> Image.Image:
    return _draw(size, small=size <= SMALL)


def draw_tray_icon(size: int = TRAY) -> Image.Image:
    """The notification-area icon: always the simplified design, since Windows shrinks it to 16-32 px anyway."""
    return _draw(size, small=True)


def _draw(size: int, small: bool) -> Image.Image:
    n = size * SUPERSAMPLE

    def u(v: float) -> float:
        return v * n

    image = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    d = ImageDraw.Draw(image)
    tile = (u(0.04), u(0.04), u(0.96), u(0.96)) if small else (u(0.08), u(0.1), u(0.92), u(0.94))
    d.rounded_rectangle(tile, radius=u(0.14), fill=PAPER, outline=EDGE, width=round(u(0.08 if small else 0.055)))

    cx, cy = n / 2, (tile[1] + tile[3]) / 2
    if small:
        _skull(d, cx, cy - u(0.05), u(0.62), outline=0)
    else:
        _crossbones(d, cx, cy + u(0.04), u(0.54))
        _skull(d, cx, cy - u(0.04), u(0.4), outline=u(0.03))
        if size >= 48:
            _pin(d, cx, tile[1] + u(0.01), u(0.075))
    return image.resize((size, size), Image.Resampling.LANCZOS)


def write_ico(path: Path) -> Path:
    """Each frame is drawn at its own size, so the small ones get the simplified design."""
    sizes = (256, 128, 64, 48, 32, 24, 16)
    largest, *rest = (draw_icon(s) for s in sizes)
    largest.save(path, format="ICO", sizes=[(s, s) for s in sizes], append_images=rest)
    return path
