#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:18.048077
Revised: 2026/11/15 02:47:42.763756
"""

import pytest

from bounty_board.domain.preferences import HomeLocation, Settings, from_dict, to_dict


def test_defaults():
    s = Settings()
    assert s.regions == ["Europe"] and s.remind_days_before == 14 and s.theme == "gruvbox"
    assert s.alerts.product_releases and s.release_remind_days_before == 1
    assert s.browser == ""  # the Windows default browser


def test_round_trip():
    s = Settings(regions=["Oceania"], event_keywords=["fest"])
    s.email.sender = "me@x.test"
    s.home.latitude, s.home.longitude = 1.0, 2.0
    assert from_dict(to_dict(s)) == s


def test_missing_keys_get_defaults_and_unknown_keys_are_ignored():
    s = from_dict({"regions": ["*"], "email": {"enabled": True}, "obsolete": 1})
    assert s.regions == ["*"] and s.email.enabled and s.email.smtp_port == 465


def test_nested_value_of_wrong_type_is_rejected():
    with pytest.raises(TypeError):
        from_dict({"email": "nope"})


@pytest.mark.parametrize(
    ("regions", "region", "follows"),
    [
        (["Europe"], "Europe", True),
        (["europe"], "Europe", True),
        (["Europe"], "Oceania", False),
        (["*"], "Oceania", True),
    ],
)
def test_follows_region(regions, region, follows):
    assert Settings(regions=regions).follows_region(region) is follows


@pytest.mark.parametrize(
    ("keywords", "text", "matches"),
    [
        ([], "anything", True),
        (["fest"], "BANDAI Card Games FEST", True),
        (["treasure"], "Regionals", False),
        ([" "], "x", True),
    ],
)
def test_matches_keywords(keywords, text, matches):
    assert Settings(event_keywords=keywords).matches_keywords(text) is matches


def test_home_is_set():
    s = Settings()
    assert not s.home.is_set
    s.home.latitude, s.home.longitude = 0.0, 0.0
    assert s.home.is_set


def test_home_point_needs_both_coordinates():
    home = HomeLocation(latitude=None, longitude=2.0)
    assert home.point is None and not home.is_set
    home.latitude = 1.5
    assert home.point == (1.5, 2.0) and home.is_set


def test_view_state_defaults():
    view = Settings().view
    assert view.tab == "regionals" and view.regionals.regions is None and view.map.regions is None
    assert view.window.width == 1180 and view.window.left is None and not view.window.maximized
    assert Settings().close_to_tray is False


def test_view_state_round_trips():
    s = Settings()
    s.view.tab = "map"
    s.view.regionals.query, s.view.regionals.regions, s.view.regionals.max_distance_km = "porto", ["Europe"], 500
    s.view.events.show_removed = True
    s.view.map.regions = ["Oceania"]
    s.view.window.left, s.view.window.top, s.view.window.maximized = 10.0, 20.0, True
    s.close_to_tray = True
    assert from_dict(to_dict(s)) == s


def test_settings_from_before_view_state_still_load():
    old = {"regions": ["Europe"], "max_distance_km": 250, "theme": "nord"}
    loaded = from_dict(old)
    assert loaded.theme == "nord" and loaded.view == Settings().view


def test_alerts_follow_region_and_tournament_type():
    s = Settings(regions=["Europe"])
    assert s.alerts.tournament_types == ["Regional"]
    assert s.alerts_for("Europe", "Regional")
    assert not s.alerts_for("Europe", "Treasure Cup")
    assert not s.alerts_for("Oceania", "Regional")
    s.alerts.tournament_types.append("Treasure Cup")
    assert s.alerts_for("Europe", "Treasure Cup")


def test_product_filters_and_alert_round_trip():
    s = Settings()
    assert s.alerts.new_products and s.view.products.categories is None and not s.view.products.upcoming_only
    s.alerts.new_products = False
    s.view.products.query, s.view.products.categories, s.view.products.upcoming_only = "op-18", ["boosters"], True
    back = from_dict(to_dict(s))
    assert back.view.products == s.view.products and not back.alerts.new_products


def test_settings_from_before_products_still_load():
    old = to_dict(Settings())
    del old["view"]["products"]
    del old["alerts"]["new_products"]
    loaded = from_dict(old)
    assert loaded.view.products.query == "" and loaded.alerts.new_products


def test_debug_log_is_off_by_default_round_trips_and_old_files_load():
    assert Settings().debug_log is False
    on = Settings(debug_log=True)
    assert from_dict(to_dict(on)).debug_log is True
    assert from_dict({"theme": "gruvbox"}).debug_log is False


def test_the_stores_tab_radius_overrides_the_listed_one_but_never_narrows_the_search():
    s = Settings()
    assert s.store_radius_km == s.store_search_radius_km == 25  # nothing picked on the tab: the one in settings
    s.view.stores.radius_km = 100
    assert s.store_radius_km == s.store_search_radius_km == 100
    s.view.stores.radius_km = 5
    assert s.store_radius_km == 5 and s.store_search_radius_km == 25  # alerts still come from the whole area


def test_the_stores_tab_radius_survives_a_round_trip_and_old_files_have_none():
    s = Settings()
    s.view.stores.radius_km = 150
    assert from_dict(to_dict(s)).view.stores.radius_km == 150
    assert from_dict({"view": {"stores": {"query": "x"}}}).view.stores.radius_km is None
