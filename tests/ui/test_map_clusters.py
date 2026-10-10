#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 12:53:53.135712
Revised: 2026/10/10 00:18:37.628666

Merging map pins that would overlap: projection, greedy clustering, text
widths, and the zoom that fits a set of points.
"""

import pytest

from bounty_board.ui.views.map_clusters import (
    TILE_SIZE,
    Spot,
    centre,
    centroid,
    cluster,
    fit_zoom,
    project,
    stack,
    text_width,
    unproject,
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


def test_far_apart_spots_stay_single():
    assert cluster([PORTO, SYDNEY], 2) == [[0], [1]]


def test_close_spots_merge_under_the_first_and_split_when_zoomed_in():
    assert cluster([PORTO, BORDEAUX, SYDNEY], 2) == [[0, 1], [2]]
    assert cluster([PORTO, BORDEAUX, SYDNEY], 6) == [[0], [1], [2]]


def test_spots_only_overlap_when_their_boxes_do():
    tall = Spot(0, 0, 10, 100)
    beside = Spot(0, 0.02, 10, 100)  # ~15 px east at zoom 10: wider than half of both widths
    above = Spot(0.05, 0, 10, 100)  # ~36 px north at zoom 10: inside the tall box above the point
    assert cluster([tall, beside], 10) == [[0], [1]]
    assert cluster([tall, above], 10) == [[0, 1]]


def test_a_spot_joins_the_first_lead_it_overlaps_and_leads_never_overlap():
    a, b, c = Spot(0, 0, 100, 10), Spot(0, 0.1, 100, 10), Spot(0, 0.2, 100, 10)
    groups = cluster([a, b, c], 10)  # a–b and b–c overlap, a–c don't: c leads its own
    assert groups == [[0, 1], [2]]


def test_text_width_grows_with_length_and_size_and_bold_is_wider():
    assert text_width("", 10) == 0
    assert text_width("Porto", 10) == pytest.approx(2 * text_width("Porto", 5))
    assert text_width("Bordeaux", 10) > text_width("Porto", 10)
    assert text_width("Porto", 10, bold=True) > text_width("Porto", 10)


def test_unproject_undoes_project():
    for lat, lon, zoom in ((41.15, -8.61, 6), (-33.87, 151.21, 2), (0, 0, 0)):
        assert unproject(*project(lat, lon, zoom), zoom) == pytest.approx((lat, lon))


def test_centre_is_the_middle_of_the_pins_in_map_pixels():
    flat = [Spot(41.15, -8.61, 150, 0), Spot(44.84, -0.58, 150, 0)]
    (x0, y0), (x1, y1) = project(41.15, -8.61, 6), project(44.84, -0.58, 6)
    assert project(*centre(flat, 6), 6) == pytest.approx(((x0 + x1) / 2, (y0 + y1) / 2))
    lifted = project(*centre([PORTO, BORDEAUX], 6), 6)[1]
    assert lifted == pytest.approx((y0 + y1) / 2 - 28)  # pins hang 56 px above their points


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
