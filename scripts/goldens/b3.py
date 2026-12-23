#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/12/15 19:19:28.937916
Revised: 2026/12/15 19:30:03.991074

The differential goldens of batch B3 (``model/map``, ``platform/map-tiles``), read by ``scripts/rust_goldens.py``.

The map's layout has no saved fixtures, so its goldens run the Python rules of ``ui/views/map_clusters.py`` and
``ui/views/map_dots.py`` over a fixed generated corpus (the same on every run) and write what they compute: the
projection both ways, the view box, text and label widths (Latin, accented, full-width, combining and emoji
text), label placement with blocks, a view and per-spot dots, stacks, centroids, centres and the zoom that fits.
``tiles.json`` is the basemap's tile addresses, closest zoom and credits (``ui/views/map.py``).
``east_asian_wide.json`` is every code point Python's ``unicodedata`` counts as full width (``W`` or ``F``), as
ranges, so the Rust table can be checked against all of them.
"""

import random
import sys
import unicodedata
from collections.abc import Callable
from pathlib import Path
from typing import Any

from bounty_board.ui.views import map as map_view
from bounty_board.ui.views.map_clusters import (
    Spot,
    centre,
    centroid,
    fit_zoom,
    place_labels,
    project,
    stack,
    text_width,
    unproject,
    view_box,
)
from bounty_board.ui.views.map_dots import label_width

SEED = 20261215
"""The generated corpus is the same on every run: the goldens only change when the Python rules do."""
TEXTS = [
    "",
    "Porto · 10 OCT",
    "Mönchengladbach · 28 NOV +12",
    "東京 · 10月28日",
    "10月28日",
    "ＡＢＣ",
    "ｱｲｳ",
    "é",
    "\U0001f3c6 Cup",
    "한국어",
    "Ελληνικά",
    "　",
    "a\tb",
]


def east_asian_wide_golden() -> list[list[int]]:
    """Every run of code points whose East Asian Width is W or F, as [first, last]."""
    ranges: list[list[int]] = []
    start = None
    for code in range(sys.maxunicode + 2):
        wide = code <= sys.maxunicode and unicodedata.east_asian_width(chr(code)) in "WF"
        if wide and start is None:
            start = code
        elif not wide and start is not None:
            ranges.append([start, code - 1])
            start = None
    return ranges


def _spot(rng: random.Random) -> Spot:
    return Spot(
        rng.uniform(40.0, 40.4), rng.uniform(-4.0, -3.5), rng.choice([0, 30, 90, 160, 250]), rng.choice([0, 18])
    )


def _spots(spots: list[Spot]) -> list[list[float]]:
    return [[s.latitude, s.longitude, s.width, s.height] for s in spots]


def _label_case(rng: random.Random) -> dict[str, Any]:
    spots = [_spot(rng) for _ in range(rng.randrange(0, 60))]
    zoom, dot, gap = rng.uniform(7, 15), rng.uniform(2, 30), rng.uniform(0, 8)
    blocks = [(rng.uniform(40.0, 40.4), rng.uniform(-4.0, -3.5), rng.uniform(5, 40)) for _ in range(rng.randrange(5))]
    view = view_box(40.2, -3.75, zoom, rng.uniform(100, 1500), rng.uniform(100, 900)) if rng.random() < 0.5 else None
    dots = [rng.choice([dot, dot * 1.3]) for _ in spots] if rng.random() < 0.5 else None
    return {
        "spots": _spots(spots),
        "zoom": zoom,
        "dot": dot,
        "gap": gap,
        "blocks": [list(b) for b in blocks],
        "view": None if view is None else list(view),
        "dots": dots,
        "sides": place_labels(spots, zoom, dot, gap, blocks, view, dots),
    }


def _points(rng: random.Random) -> list[tuple[float, float]]:
    return [(rng.uniform(-80, 80), rng.uniform(-179, 179)) for _ in range(rng.randrange(1, 8))]


def layout_golden() -> dict[str, Any]:
    """What the layout rules compute over the generated corpus."""
    rng = random.Random(SEED)
    projections = []
    for _ in range(100):
        lat, lon, zoom = rng.uniform(-90, 90), rng.uniform(-180, 180), rng.uniform(0, 18)
        x, y = project(lat, lon, zoom)
        projections.append({
            "latitude": lat,
            "longitude": lon,
            "zoom": zoom,
            "x": x,
            "y": y,
            "back": unproject(x, y, zoom),
        })
    views = []
    for _ in range(50):
        lat, lon, zoom, width, height = (
            rng.uniform(-80, 80),
            rng.uniform(-180, 180),
            rng.uniform(2, 18),
            *(rng.uniform(10, 2000) for _ in range(2)),
        )
        views.append({
            "centre": [lat, lon],
            "zoom": zoom,
            "size": [width, height],
            "box": list(view_box(lat, lon, zoom, width, height)),
        })
    widths = [
        {
            "text": text,
            "size": size,
            "regular": text_width(text, size),
            "bold": text_width(text, size, bold=True),
            "label": label_width(text),
        }
        for text in TEXTS
        for size in (5, 11, 17.5)
    ]
    stacks = []
    for _ in range(60):
        spots = [_spot(rng) for _ in range(rng.randrange(0, 60))]
        zoom, radius = rng.uniform(7, 15), rng.choice([0, -1, rng.uniform(1, 40)])
        stacks.append({"spots": _spots(spots), "zoom": zoom, "radius": radius, "groups": stack(spots, zoom, radius)})
    middles = []
    for _ in range(100):
        points = _points(rng)
        spots = [Spot(lat, lon, 0, 0) for lat, lon in points]
        middles.append({
            "points": [list(p) for p in points],
            "centroid": list(centroid(spots)),
            "centre": list(centre(spots)),
        })
    fits = []
    for _ in range(100):
        points = _points(rng) if rng.random() < 0.8 else [(41.15, -8.61), (41.15, -8.61)]
        width, height, padding, top = (
            rng.uniform(50, 2000),
            rng.uniform(50, 1200),
            rng.choice([0, 64, 400]),
            rng.choice([9, 18]),
        )
        fits.append({
            "points": [list(p) for p in points],
            "size": [width, height],
            "padding": padding,
            "max_zoom": top,
            "zoom": fit_zoom(points, width, height, padding, top),
        })
    return {
        "projections": projections,
        "views": views,
        "widths": widths,
        "labels": [_label_case(rng) for _ in range(80)],
        "stacks": stacks,
        "middles": middles,
        "fits": fits,
    }


def tiles_golden() -> dict[str, Any]:
    """The basemap's tile addresses per palette darkness, its closest zoom and its credits."""
    return {
        "light": list(map_view.TILES[False]),
        "dark": list(map_view.TILES[True]),
        "max_zoom": map_view.TILE_MAX_ZOOM,
        "attribution": map_view.ESRI_ATTRIBUTION,
        "terms": map_view.ESRI_TERMS,
        "osm_copyright": map_view.OSM_COPYRIGHT,
    }


GOLDENS: dict[Path, Callable[[], Any]] = {
    Path("crates/platform/map-tiles/goldens/tiles.json"): tiles_golden,
    Path("crates/model/map/goldens/east_asian_wide.json"): east_asian_wide_golden,
    Path("crates/model/map/goldens/layout.json"): layout_golden,
}
