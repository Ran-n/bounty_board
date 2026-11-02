#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 12:53:53.135712
Revised: 2026/11/02 08:41:10.393539

Laying out map pins: projection, venues sharing a dot, which labels fit,
text widths, and the zoom that fits a set of points.
"""

import math

import pytest
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.ui.views.map_clusters import (
    EM_REGULAR,
    TILE_SIZE,
    Box,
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

PORTO = Spot(41.15, -8.61, 150, 56)
BORDEAUX = Spot(44.84, -0.58, 150, 56)
SYDNEY = Spot(-33.87, 151.21, 150, 56)


def test_project_puts_the_origin_mid_world_and_doubles_per_zoom():
    assert project(0, 0, 0) == pytest.approx((TILE_SIZE / 2, TILE_SIZE / 2))
    assert project(0, 180, 1) == pytest.approx((2 * TILE_SIZE, TILE_SIZE))
    north = project(60, 0, 3)[1]
    assert north < project(0, 0, 3)[1]  # north is up
    assert project(90, 0, 0)[1] == pytest.approx(project(85.0511, 0, 0)[1])  # poles clamp to the tile edge


def label(lat, lon, width=100, height=18):
    return Spot(lat, lon, width, height)


def test_far_apart_labels_all_go_right():
    assert place_labels([label(41.15, -8.61), label(-33.87, 151.21)], 2, 16, 4) == ["right", "right"]


def test_a_label_that_would_cover_an_earlier_label_goes_left():
    porto, braga = label(41.15, -8.61), label(41.55, -8.42)  # a few pixels apart at zoom 4
    assert place_labels([porto, braga], 4, 16, 4) == ["right", "left"]
    assert place_labels([braga, porto], 4, 16, 4) == ["right", "left"]  # the order given is the priority
    assert place_labels([porto, braga], 10, 16, 4) == ["right", "right"]


def test_a_label_never_covers_a_dot():
    west, east = label(0, 0), label(0, 0.1)  # ~73 px apart at zoom 10: west's 100 px label reaches east's dot
    assert place_labels([west, east], 10, 16, 4) == ["left", "right"]
    assert place_labels([west], 10, 16, 4, [(0, 0.1, 30)]) == ["left"]  # nor a block such as home


def test_a_label_with_no_free_side_is_left_off():
    west, middle, east = label(0, -0.1), label(0, 0), label(0, 0.1)
    assert place_labels([middle, west, east], 10, 16, 4) == [None, "left", "right"]
    assert place_labels([middle], 10, 16, 4, [(0, -0.1, 30), (0, 0.1, 30)]) == [None]


def test_a_label_stays_inside_the_view():
    spot = label(0, 0)
    x, y = project(0, 0, 10)
    room = view_box(0, 0, 10, 1000, 500)
    assert room == pytest.approx((x - 500, y - 250, x + 500, y + 250))
    by_right_edge = view_box(0, -0.6, 10, 1000, 500)  # the point ~437 px right of the middle: 63 px from the edge
    by_left_edge = view_box(0, 0.6, 10, 1000, 500)
    assert place_labels([spot], 10, 16, 4, view=room) == ["right"]
    assert place_labels([spot], 10, 16, 4, view=by_right_edge) == ["left"]
    assert place_labels([spot], 10, 16, 4, view=by_left_edge) == ["right"]
    assert place_labels([spot], 10, 16, 4, view=view_box(0, 0, 10, 100, 500)) == [None]  # no room either side


def test_labels_above_each_other_both_go_right():
    above, below = label(0.05, 0), label(0, 0)  # ~36 px apart vertically at zoom 10, labels 18 px tall
    assert place_labels([above, below], 10, 16, 4) == ["right", "right"]


@pytest.mark.regression
def test_a_bigger_dot_blocks_the_labels_that_would_cover_it():
    """Every dot was counted as ``dot`` wide, so a label could cover the edge of the selected pin's bigger dot."""
    x, y = project(0, 0, 10)
    selected = Spot(0, 0, 0, 0)
    above_left = Spot(*unproject(x - 50, y - 18, 10), 100, 18)
    # Its right label spans 9 to 27 px above the dot's centre: clear of a 16 px dot, across a 40 px one.
    assert place_labels([selected, above_left], 10, 16, 4) == [None, "right"]
    assert place_labels([selected, above_left], 10, 16, 4, dots=[40, 16]) == [None, "left"]


@pytest.mark.regression
def test_a_bigger_dot_pushes_its_own_label_further_out():
    x, y = project(0, 0, 10)
    big, neighbour = Spot(0, 0, 100, 18), Spot(*unproject(x + 130, y, 10), 0, 0)
    # The neighbour's dot starts 122 px right: a 16 px dot's label ends at 112, a 40 px dot's at 124.
    assert place_labels([big, neighbour], 10, 16, 4) == ["right", None]
    assert place_labels([big, neighbour], 10, 16, 4, dots=[40, 16]) == ["left", None]


def test_a_spot_without_a_label_gets_none_but_its_dot_still_blocks():
    dot_only, beside = Spot(0, 0.1, 0, 0), label(0, 0)
    assert place_labels([dot_only, beside], 10, 16, 4) == [None, "left"]


def test_text_width_grows_with_length_and_size_and_bold_is_wider():
    assert text_width("", 10) == 0
    assert text_width("Porto", 10) == pytest.approx(2 * text_width("Porto", 5))
    assert text_width("Bordeaux", 10) > text_width("Porto", 10)
    assert text_width("Porto", 10, bold=True) > text_width("Porto", 10)


@pytest.mark.property
@given(st.text(max_size=30), st.text(min_size=1, max_size=5), st.floats(1, 40), st.booleans())
def test_text_width_adds_up_and_never_shrinks_as_text_grows(head, tail, size, bold):
    whole = text_width(head + tail, size, bold)
    assert whole == pytest.approx(text_width(head, size, bold) + text_width(tail, size, bold))
    assert whole > text_width(head, size, bold)


def test_a_full_width_character_counts_as_a_whole_em():
    assert text_width("月", 10) == pytest.approx(10) and text_width("月", 10, bold=True) == pytest.approx(10)
    assert text_width("10月28日", 10) == pytest.approx(2 * 10 + 4 * 10 * EM_REGULAR)


def test_unproject_undoes_project():
    for lat, lon, zoom in ((41.15, -8.61, 6), (-33.87, 151.21, 2), (0, 0, 0)):
        assert unproject(*project(lat, lon, zoom), zoom) == pytest.approx((lat, lon))


def test_centre_is_the_middle_of_the_points_in_map_pixels():
    (x0, y0), (x1, y1) = project(41.15, -8.61, 6), project(44.84, -0.58, 6)
    assert project(*centre([PORTO, BORDEAUX]), 6) == pytest.approx(((x0 + x1) / 2, (y0 + y1) / 2))
    assert centre([PORTO, BORDEAUX, SYDNEY]) == pytest.approx(centre([SYDNEY, PORTO, BORDEAUX]))


def test_fit_zoom_fits_the_points_in_the_view():
    z = fit_zoom([(41.15, -8.61), (44.84, -0.58)], 1000, 560, 64, 18)
    (x0, y0), (x1, y1) = project(41.15, -8.61, z), project(44.84, -0.58, z)
    assert max(abs(x1 - x0) / (1000 - 128), abs(y1 - y0) / (560 - 128)) == pytest.approx(1)


def test_fit_zoom_is_capped_and_needs_two_points():
    assert fit_zoom([(41.15, -8.61), (41.1501, -8.6101)], 1000, 560, 64, 9) == 9
    assert fit_zoom([(41.15, -8.61)], 1000, 560, 64, 9) == 9


def test_stack_keeps_far_spots_apart():
    assert stack([PORTO, BORDEAUX, SYDNEY], 2, 9) == [[0], [1], [2]]


def test_stack_merges_spots_within_the_radius_and_splits_them_as_the_zoom_rises():
    braga = Spot(41.55, -8.42, 18, 18)  # ~3 px from Porto at zoom 2
    assert stack([PORTO, braga, SYDNEY], 2, 9) == [[0, 1], [2]]
    assert stack([PORTO, braga, SYDNEY], 6, 9) == [[0], [1], [2]]


def test_stack_groups_greedily_around_the_first_spot():
    a, b, c = Spot(0, 0, 1, 1), Spot(0, 0.1, 1, 1), Spot(0, 0.2, 1, 1)  # ~73 px apart in a row at zoom 10
    assert stack([a, b, c], 10, 100) == [[0, 1], [2]]


def test_centroid_of_one_spot_is_that_spot():
    assert centroid([PORTO]) == pytest.approx((41.15, -8.61))


def test_centroid_is_the_middle_in_mercator_even_far_north():
    assert centroid([Spot(10, -5, 1, 1), Spot(-10, 5, 1, 1)]) == pytest.approx((0, 0), abs=1e-9)
    north = centroid([Spot(60, 0, 1, 1), Spot(70, 0, 1, 1)])
    (_, y0), (_, y1) = project(60, 0, 0), project(70, 0, 0)
    assert project(*north, 0)[1] == pytest.approx((y0 + y1) / 2)
    assert north[0] > 65  # Mercator stretches the north: the middle is above the mean latitude


def naive_place_labels(spots, zoom, dot, gap, blocks=(), view=None, dots=None):
    """The greedy layout as first written: every candidate box tested against every box taken."""
    points = [project(s.latitude, s.longitude, zoom) for s in spots]
    sizes = list(dots) if dots is not None else [dot] * len(spots)

    def square(x, y, size):
        return x - size / 2, y - size / 2, x + size / 2, y + size / 2

    def overlap(a: Box, b: Box):
        return a[0] < b[2] and b[0] < a[2] and a[1] < b[3] and b[1] < a[3]

    taken = [square(x, y, size) for (x, y), size in zip(points, sizes, strict=True)]
    taken += [square(*project(lat, lon, zoom), size) for lat, lon, size in blocks]
    placed = []
    for spot, (x, y), size in zip(spots, points, sizes, strict=True):
        near, far = size / 2 + gap, size / 2 + gap + spot.width
        top, bottom = y - spot.height / 2, y + spot.height / 2
        boxes = {"right": (x + near, top, x + far, bottom), "left": (x - far, top, x - near, bottom)}
        side = None
        for name, box in boxes.items():
            inside = view is None or (
                view[0] <= box[0] and box[2] <= view[2] and view[1] <= box[1] and box[3] <= view[3]
            )
            if spot.width > 0 and inside and not any(overlap(box, other) for other in taken):
                side = name
                break
        if side is not None:
            taken.append(boxes[side])
        placed.append(side)
    return placed


def naive_stack(spots, zoom, radius):
    points = [project(s.latitude, s.longitude, zoom) for s in spots]
    groups = []
    for i, (x, y) in enumerate(points):
        home = next((g for g in groups if math.dist(points[g[0]], (x, y)) < radius), None)
        if home is None:
            groups.append([i])
        else:
            home.append(i)
    return groups


crowd = st.lists(
    st.builds(
        Spot,
        st.floats(40.0, 40.4),
        st.floats(-4.0, -3.5),
        st.sampled_from([0, 30, 90, 160, 250]),
        st.sampled_from([0, 18]),
    ),
    max_size=60,
)


@pytest.mark.property
@given(crowd, st.floats(7, 15), st.floats(1, 40))
def test_stack_matches_the_scan_of_every_group(spots, zoom, radius):
    assert stack(spots, zoom, radius) == naive_stack(spots, zoom, radius)


@pytest.mark.property
@given(
    crowd,
    st.floats(7, 15),
    st.floats(2, 30),
    st.floats(0, 8),
    st.lists(st.tuples(st.floats(40.0, 40.4), st.floats(-4.0, -3.5), st.floats(5, 40)), max_size=4),
    st.booleans(),
    st.data(),
)
def test_place_labels_matches_testing_every_box_taken(spots, zoom, dot, gap, blocks, use_dots, data):
    view = (
        view_box(40.2, -3.75, zoom, *data.draw(st.tuples(st.floats(100, 1500), st.floats(100, 900))))
        if (data.draw(st.booleans()))
        else None
    )
    dots = [data.draw(st.sampled_from([dot, dot * 1.3])) for _ in spots] if use_dots else None
    assert place_labels(spots, zoom, dot, gap, blocks, view, dots) == naive_place_labels(
        spots, zoom, dot, gap, blocks, view, dots
    )


def test_stack_with_no_radius_keeps_every_spot_alone():
    assert stack([PORTO, PORTO], 5, 0) == [[0], [1]]


def test_a_crowd_of_hundreds_is_laid_out_quickly():
    spots = [Spot(40 + (i % 30) * 0.01, -4 + (i // 30) * 0.01, 120, 18) for i in range(600)]
    assert len(place_labels(spots, 9, 16, 4)) == 600 and sum(map(len, stack(spots, 9, 16))) == 600
