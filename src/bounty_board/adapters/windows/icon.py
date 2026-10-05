#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.033702
Revised: 2026/10/04 16:56:00.022261

The app icon, drawn at runtime: a small wanted poster with a "B".
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

PAPER = (233, 214, 168, 255)
INK = (92, 46, 22, 255)
RED = (176, 24, 38, 255)


def draw_icon(size: int = 64) -> Image.Image:
    image = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(image)
    pad, border = size // 16, max(2, size // 16)
    d.rounded_rectangle((pad, pad, size - pad, size - pad), radius=size // 8, fill=PAPER, outline=RED, width=border)
    try:
        font = ImageFont.truetype("seguisb.ttf", int(size * 0.62))
    except OSError:
        font = ImageFont.load_default(int(size * 0.62))
    d.text((size / 2, size / 2 + size * 0.02), "B", font=font, fill=INK, anchor="mm")
    return image


def write_ico(path: Path) -> Path:
    draw_icon(256).save(path, sizes=[(16, 16), (32, 32), (48, 48), (64, 64), (256, 256)])
    return path
