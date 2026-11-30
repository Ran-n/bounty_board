#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 12:53:42.921078
Revised: 2026/11/15 02:47:42.207463

Where map pins go and which labels fit, in Web Mercator pixels.

Every venue is a dot centred on its point with a one-line label beside it
(map_dots). ``stack`` groups venues whose dots would sit on top of each other;
the group's dot stands at the ``centroid`` of their real points, so it is never
somewhere none of them is. ``place_labels`` then puts, in priority order, each
label right or else left of its dot where it covers no dot and no label already
placed; the rest are left off, so every venue stays on the map as its dot.
"""

import math
import unicodedata
from collections.abc import Iterable, Iterator, Sequence
from dataclasses import dataclass
from itertools import product
from typing import Literal

type Side = Literal["right", "left"]
"""Which side of its dot a label sits on."""
type Box = tuple[float, float, float, float]
"""(left, top, right, bottom) in Web Mercator pixels."""

TILE_SIZE = 256
"""Web Mercator pixels across the world at zoom 0."""
EM_REGULAR, EM_BOLD = 0.52, 0.6
"""Average character width per font size, a little generous so estimates err wide."""
EM_WIDE = 1.0
"""Width of a full-width character (Japanese, Chinese, Korean) per font size: a whole em."""


@dataclass(frozen=True, slots=True)
class Spot:
    """Where a pin's dot is and the size of the label beside it, in pixels."""

    latitude: float
    longitude: float
    width: float
    height: float


def project(latitude: float, longitude: float, zoom: float) -> tuple[float, float]:
    """Web Mercator pixel (x, y) of a point at ``zoom``."""
    scale = TILE_SIZE * 2**zoom
    sin = math.sin(math.radians(max(min(latitude, 85.0511), -85.0511)))
    x = (longitude + 180) / 360 * scale
    y = (0.5 - math.log((1 + sin) / (1 - sin)) / (4 * math.pi)) * scale
    return x, y


def text_width(text: str, size: float, bold: bool = False) -> float:
    """Rough rendered width of one line of text, for sizing pins without asking the window; full-width
    characters count as a whole em."""
    wide = sum(unicodedata.east_asian_width(c) in "WF" for c in text)
    return (wide * EM_WIDE + (len(text) - wide) * (EM_BOLD if bold else EM_REGULAR)) * size


def place_labels(
    spots: Sequence[Spot],
    zoom: float,
    dot: float,
    gap: float,
    blocks: Sequence[tuple[float, float, float]] = (),
    view: Box | None = None,
    dots: Sequence[float] | None = None,
) -> list[Side | None]:
    """Where each of ``spots`` shows its label at ``zoom`` (None: left off), taken in the order given.

    A spot's label is a ``width`` × ``height`` box ``gap`` pixels beside its ``dot``-wide dot, centred on it
    vertically; a zero-width spot has none. A label goes right of its dot, or else left, where it covers no dot
    (every spot's, and each of ``blocks``: (latitude, longitude, diameter)), no label placed before it, and stays
    inside ``view`` (the map on screen, in pixels at ``zoom``) when that is known. ``dots`` gives each spot its own
    dot diameter (the selected pin's is bigger); otherwise every dot is ``dot`` wide.
    """
    points = [project(s.latitude, s.longitude, zoom) for s in spots]
    sizes = list(dots) if dots is not None else [dot] * len(spots)
    taken = _BoxGrid(max([MIN_CELL, *(s.width + gap + size for s, size in zip(spots, sizes, strict=True))]))
    for (x, y), size in zip(points, sizes, strict=True):
        taken.add(_square(x, y, size))
    for lat, lon, size in blocks:
        taken.add(_square(*project(lat, lon, zoom), size))
    placed: list[Side | None] = []
    for spot, (x, y), size in zip(spots, points, sizes, strict=True):
        near, far = size / 2 + gap, size / 2 + gap + spot.width
        top, bottom = y - spot.height / 2, y + spot.height / 2
        boxes: dict[Side, Box] = {
            "right": (x + near, top, x + far, bottom),
            "left": (x - far, top, x - near, bottom),
        }
        free: Iterator[Side] = (
            s for s, box in boxes.items() if (view is None or _inside(box, view)) and not taken.overlaps(box)
        )
        side = next(free, None) if spot.width > 0 else None
        if side is not None:
            taken.add(boxes[side])
        placed.append(side)
    return placed


MIN_CELL = 64.0
"""Smallest grid cell, in pixels, for the box index."""


class _BoxGrid:
    """Boxes bucketed by the square cells they touch, so an overlap test looks only at its neighbours instead of
    at every box placed (the answers are the same as testing them all)."""

    def __init__(self, cell: float) -> None:
        self._cell = cell
        self._cells: dict[tuple[int, int], list[Box]] = {}

    def _span(self, box: Box) -> Iterable[tuple[int, int]]:
        c = self._cell
        return product(
            range(math.floor(box[0] / c), math.floor(box[2] / c) + 1),
            range(math.floor(box[1] / c), math.floor(box[3] / c) + 1),
        )

    def add(self, box: Box) -> None:
        for key in self._span(box):
            self._cells.setdefault(key, []).append(box)

    def overlaps(self, box: Box) -> bool:
        return any(_overlap(box, other) for key in self._span(box) for other in self._cells.get(key, ()))


def view_box(latitude: float, longitude: float, zoom: float, width: float, height: float) -> Box:
    """The pixels at ``zoom`` a ``width`` × ``height`` map centred on (``latitude``, ``longitude``) shows."""
    x, y = project(latitude, longitude, zoom)
    return x - width / 2, y - height / 2, x + width / 2, y + height / 2


def _square(x: float, y: float, size: float) -> Box:
    return x - size / 2, y - size / 2, x + size / 2, y + size / 2


def _overlap(a: Box, b: Box) -> bool:
    return a[0] < b[2] and b[0] < a[2] and a[1] < b[3] and b[1] < a[3]


def _inside(a: Box, b: Box) -> bool:
    return b[0] <= a[0] and a[2] <= b[2] and b[1] <= a[1] and a[3] <= b[3]


def stack(spots: Sequence[Spot], zoom: float, radius: float) -> list[list[int]]:
    """Indices of ``spots`` grouped by distance at ``zoom``: a spot joins the first group whose first spot is
    within ``radius`` pixels, otherwise it starts a new one."""
    points = [project(s.latitude, s.longitude, zoom) for s in spots]
    groups: list[list[int]] = []
    if radius <= 0:
        return [[i] for i in range(len(points))]
    # Group numbers by the radius-wide cell their first spot lies in: a spot within the radius is in a neighbour cell.
    leaders: dict[tuple[int, int], list[int]] = {}
    for i, (x, y) in enumerate(points):
        cx, cy = math.floor(x / radius), math.floor(y / radius)
        near = (
            n
            for dx, dy in product((-1, 0, 1), repeat=2)
            for n in leaders.get((cx + dx, cy + dy), ())
            if math.dist(points[groups[n][0]], (x, y)) < radius
        )
        home = min(near, default=None)  # the first group made, as a plain scan would find
        if home is None:
            leaders.setdefault((cx, cy), []).append(len(groups))
            groups.append([i])
        else:
            groups[home].append(i)
    return groups


def centroid(spots: Sequence[Spot]) -> tuple[float, float]:
    """(latitude, longitude) of the mean of the spots' points in Web Mercator, where the map draws them."""
    points = [project(s.latitude, s.longitude, 0) for s in spots]
    return unproject(sum(x for x, _ in points) / len(points), sum(y for _, y in points) / len(points), 0)


def unproject(x: float, y: float, zoom: float) -> tuple[float, float]:
    """(latitude, longitude) of a Web Mercator pixel at ``zoom``."""
    scale = TILE_SIZE * 2**zoom
    latitude = math.degrees(math.atan(math.sinh(math.pi * (1 - 2 * y / scale))))
    return latitude, x / scale * 360 - 180


def centre(spots: Sequence[Spot]) -> tuple[float, float]:
    """(latitude, longitude) at the middle of the box around the spots' points, in Web Mercator."""
    points = [project(s.latitude, s.longitude, 0) for s in spots]
    xs, ys = [x for x, _ in points], [y for _, y in points]
    return unproject((min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2, 0)


def fit_zoom(
    points: Sequence[tuple[float, float]], width: float, height: float, padding: float, max_zoom: float
) -> float:
    """Highest zoom (at most ``max_zoom``) where every (latitude, longitude) fits a ``width`` × ``height`` view."""
    if len(points) < 2:
        return max_zoom
    xs, ys = zip(*(project(lat, lon, 0) for lat, lon in points), strict=True)
    span_x, span_y = max(xs) - min(xs), max(ys) - min(ys)
    room_x, room_y = max(width - 2 * padding, 1), max(height - 2 * padding, 1)
    fits = [math.log2(room / span) for room, span in ((room_x, span_x), (room_y, span_y)) if span > 0]
    return min([max_zoom, *fits])
