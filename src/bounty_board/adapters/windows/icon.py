#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.033702
Revised: 2026/10/05 14:36:24.074416

The app icon, drawn at runtime: a pinned wanted poster with a skull and crossbones.

Drawn on a supersampled canvas in unit coordinates and downscaled, so edges stay smooth at every size;
tiny sizes drop the details that would only turn into noise.
"""

import logging
import math
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

logger = logging.getLogger("bounty_board.adapters.windows.icon")

PAPER_LIGHT = (246, 230, 190, 255)
PAPER_DARK = (214, 182, 122, 255)
EDGE = (120, 74, 36, 255)
INK = (58, 30, 16, 255)
RED = (184, 30, 40, 255)
RED_LIGHT = (232, 92, 92, 255)
SHADOW = (0, 0, 0, 110)

SUPERSAMPLE = 4
SMALL = 24
FONTS = ("ROCKEB.TTF", "ROCKB.TTF", "georgiab.ttf", "seguibl.ttf")


def _font(px: int) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    for name in FONTS:
        try:
            return ImageFont.truetype(name, px)
        except OSError:
            continue
    logger.warning("no icon font found among %s; using Pillow's default", ", ".join(FONTS))
    return ImageFont.load_default(px)


def _paper(canvas: int, box: tuple[int, int, int, int], radius: int) -> Image.Image:
    """The parchment: light in the middle, browning toward the edges, clipped to the poster shape."""
    x0, y0, x1, y1 = box
    w, h = x1 - x0, y1 - y0
    tone = Image.radial_gradient("L").resize((w, h))  # 0 at the centre, 255 toward the corners
    paper = Image.composite(Image.new("RGBA", (w, h), PAPER_DARK), Image.new("RGBA", (w, h), PAPER_LIGHT), tone)
    mask = Image.new("L", (w, h), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, w - 1, h - 1), radius=radius, fill=255)
    layer = Image.new("RGBA", (canvas, canvas), (0, 0, 0, 0))
    layer.paste(paper, (x0, y0), mask)
    return layer


def _crossbones(d: ImageDraw.ImageDraw, cx: float, cy: float, scale: float) -> None:
    half, thick, knob = scale * 0.62, scale * 0.13, scale * 0.1
    for angle in (math.pi / 4, -math.pi / 4):
        dx, dy = half * math.cos(angle), half * math.sin(angle)
        px, py = -math.sin(angle) * knob * 0.75, math.cos(angle) * knob * 0.75  # perpendicular, for the twin knobs
        d.line((cx - dx, cy - dy, cx + dx, cy + dy), fill=INK, width=round(thick))
        for ex, ey in ((cx - dx, cy - dy), (cx + dx, cy + dy)):
            for k in (1, -1):
                kx, ky = ex + px * k, ey + py * k
                d.ellipse((kx - knob, ky - knob, kx + knob, ky + knob), fill=INK)


def _skull(d: ImageDraw.ImageDraw, cx: float, cy: float, scale: float, teeth: bool) -> None:
    """A skull centred on (cx, cy); scale is its width."""
    r = scale / 2
    d.ellipse((cx - r, cy - r * 1.05, cx + r, cy + r * 0.75), fill=INK)
    jaw_w, jaw_top, jaw_bottom = r * 0.62, cy + r * 0.3, cy + r * 0.98
    d.rounded_rectangle((cx - jaw_w, jaw_top, cx + jaw_w, jaw_bottom), radius=r * 0.18, fill=INK)
    eye = r * 0.3
    for ex in (cx - r * 0.4, cx + r * 0.4):
        d.ellipse((ex - eye, cy - r * 0.22 - eye, ex + eye, cy - r * 0.22 + eye * 1.1), fill=PAPER_LIGHT)
    nose = r * 0.13
    d.polygon(((cx, cy + r * 0.12), (cx - nose, cy + r * 0.42), (cx + nose, cy + r * 0.42)), fill=PAPER_LIGHT)
    if teeth:
        gap = r * 0.07
        for tx in (cx - jaw_w * 0.42, cx, cx + jaw_w * 0.42):
            d.rectangle((tx - gap / 2, jaw_top + r * 0.22, tx + gap / 2, jaw_bottom - r * 0.02), fill=PAPER_LIGHT)


def _pin(d: ImageDraw.ImageDraw, cx: float, cy: float, r: float, outline: int) -> None:
    d.ellipse((cx - r, cy - r, cx + r, cy + r), fill=RED, outline=INK, width=outline)
    glint = r * 0.6
    d.ellipse((cx - glint * 1.1, cy - glint * 1.1, cx - glint * 0.1, cy - glint * 0.1), fill=RED_LIGHT)


def draw_icon(size: int = 64) -> Image.Image:
    small = size <= SMALL
    n = size * SUPERSAMPLE

    def u(v: float) -> int:
        return round(v * n)

    image = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    poster = (u(0.06), u(0.04), u(0.94), u(0.96)) if small else (u(0.1), u(0.08), u(0.9), u(0.95))
    x0, y0, x1, y1 = poster
    radius = u(0.05)

    if not small:
        offset = u(0.025)
        shadow = Image.new("RGBA", (n, n), (0, 0, 0, 0))
        ImageDraw.Draw(shadow).rounded_rectangle(
            (x0 + offset, y0 + offset, x1 + offset, y1 + offset), radius=radius, fill=SHADOW
        )
        image.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(u(0.02))))

    image.alpha_composite(_paper(n, poster, radius))
    d = ImageDraw.Draw(image)
    d.rounded_rectangle(poster, radius=radius, outline=EDGE, width=max(SUPERSAMPLE, u(0.03)))

    if small:
        _skull(d, n / 2, (y0 + y1) / 2 - u(0.02), u(0.66), teeth=False)
        return image.resize((size, size), Image.Resampling.LANCZOS)

    inset = u(0.07)
    band = (x0 + inset, y0 + u(0.1), x1 - inset, y0 + u(0.23))
    d.rectangle(band, fill=INK)
    if size >= 48:
        centre = ((band[0] + band[2]) / 2, (band[1] + band[3]) / 2)
        d.text(centre, "WANTED", font=_font(u(0.1)), fill=PAPER_LIGHT, anchor="mm")

    figure_y = y0 + u(0.46)
    if size >= 32:
        _crossbones(d, n / 2, figure_y + u(0.03), u(0.36))
    _skull(d, n / 2, figure_y, u(0.3), teeth=size >= 48)

    bar_y = y1 - u(0.14)
    d.rectangle((x0 + inset, bar_y, x1 - inset, bar_y + u(0.06)), fill=RED)

    _pin(d, n / 2, y0 + u(0.015), u(0.065), max(SUPERSAMPLE, u(0.012)))
    return image.resize((size, size), Image.Resampling.LANCZOS)


def write_ico(path: Path) -> Path:
    """Each frame is drawn at its own size, so the small ones get the simplified design."""
    sizes = (256, 128, 64, 48, 32, 24, 16)
    largest, *rest = (draw_icon(s) for s in sizes)
    largest.save(path, format="ICO", sizes=[(s, s) for s in sizes], append_images=rest)
    return path
