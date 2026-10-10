#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 12:53:42.921078
Revised: 2026/10/10 00:18:37.476456

Which map pins share a spot, at two levels of detail.

Zoomed out (the overview), every venue is a small location marker; ``stack``
groups venues whose markers would sit on top of each other, and the group's
marker stands at the ``centroid`` of their real points, so it is never
somewhere none of them is. Zoomed in (the detail level), venues are labelled
pills and ``cluster`` merges pills that would overlap into one cluster pin.

Pills hang above their venue (marker alignment ``TOP_CENTER``), so each one
covers a ``width`` × ``height`` box whose bottom centre is the venue's point
in Web Mercator pixels. Clustering is greedy, in the order the spots are
given: a spot joins the first cluster whose lead it would overlap, otherwise
it leads a new one. Leads never overlap each other, and a cluster pin is drawn
at its lead's point no bigger than a pin, so nothing on the map overlaps.
"""

import math
from collections.abc import Sequence
from dataclasses import dataclass

TILE_SIZE = 256
"""Web Mercator pixels across the world at zoom 0."""
EM_REGULAR, EM_BOLD = 0.52, 0.6
"""Average character width per font size, a little generous so estimates err wide."""


@dataclass(frozen=True, slots=True)
class Spot:
    """Where a pin points and the size of the box it covers, in pixels."""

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
    """Rough rendered width of one line of text, for sizing pins without asking the window."""
    return len(text) * size * (EM_BOLD if bold else EM_REGULAR)


def _overlap(a: Spot, pa: tuple[float, float], b: Spot, pb: tuple[float, float]) -> bool:
    return abs(pa[0] - pb[0]) < (a.width + b.width) / 2 and pa[1] - a.height < pb[1] and pb[1] - b.height < pa[1]


def cluster(spots: Sequence[Spot], zoom: float) -> list[list[int]]:
    """Indices of ``spots`` grouped by overlap at ``zoom``; each group's lead first, groups in lead order."""
    points = [project(s.latitude, s.longitude, zoom) for s in spots]
    groups: list[list[int]] = []
    for i, spot in enumerate(spots):
        home = next((g for g in groups if _overlap(spots[g[0]], points[g[0]], spot, points[i])), None)
        if home is None:
            groups.append([i])
        else:
            home.append(i)
    return groups


def stack(spots: Sequence[Spot], zoom: float, radius: float) -> list[list[int]]:
    """Indices of ``spots`` grouped by distance at ``zoom``: a spot joins the first group whose first spot is
    within ``radius`` pixels, otherwise it starts a new one."""
    points = [project(s.latitude, s.longitude, zoom) for s in spots]
    groups: list[list[int]] = []
    for i, (x, y) in enumerate(points):
        home = next((g for g in groups if math.dist(points[g[0]], (x, y)) < radius), None)
        if home is None:
            groups.append([i])
        else:
            home.append(i)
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


def centre(spots: Sequence[Spot], zoom: float) -> tuple[float, float]:
    """(latitude, longitude) at the middle of what the spots' pins cover at ``zoom``, pills above points included."""
    points = [project(s.latitude, s.longitude, zoom) for s in spots]
    xs = [x for x, _ in points]
    tops = [y - s.height for (_, y), s in zip(points, spots, strict=True)]
    bottoms = [y for _, y in points]
    return unproject((min(xs) + max(xs)) / 2, (min(tops) + max(bottoms)) / 2, zoom)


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
