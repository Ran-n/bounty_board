#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:06:26.325518
Revised: 2026/11/15 21:50:48.519990

Store events: identity by TCG+ ID, change detection in display form, which
ones may be reported removed, and the alerts they produce.
"""

import datetime as dt

import pytest

from bounty_board.domain import alerts
from bounty_board.domain.alerts import AlertKind
from bounty_board.domain.events import FieldChange
from bounty_board.domain.preferences import StoreEventSettings, from_dict, to_dict
from bounty_board.domain.pricing import Money
from bounty_board.domain.store_event_kinds import (
    ALL_STORE_EVENT_KINDS,
    KINDS_KNOWN_UNTIL_0_18,
    OTHER_KIND,
    alert_kind,
    store_event_kind,
    store_event_kinds,
    upgrade_alert_kinds,
)
from bounty_board.domain.store_events import (
    STORE_EVENT_FIELDS,
    StoredStoreEvent,
    diff_store_events,
    fee_text,
    store_event_changes,
)
from tests.fakes import MADRID, store_event

ST = "Store Tournament"


def always(_):
    return True


def test_link_points_at_the_tcg_plus_event_page():
    assert store_event(event_id=7566069).link == "https://www.bandai-tcg-plus.com/event/7566069"


@pytest.mark.parametrize(
    ("fee", "shown"), [(None, ""), (Money(0, "EUR"), "Free"), (Money(700, "EUR"), "€7"), (Money(550, "GBP"), "£5.50")]
)
def test_fee_text(fee, shown):
    assert fee_text(fee) == shown


def test_diff_adds_matches_and_removes_by_id():
    kept, gone = store_event(1), store_event(2)
    stored = {1: StoredStoreEvent(kept), 2: StoredStoreEvent(gone)}
    diff = diff_store_events(stored, [kept, store_event(3)], always)
    assert [e.id for e in diff.added] == [3]
    assert [m.key for m in diff.matched] == [1] and not diff.changed
    assert diff.removed == [2]


def test_diff_only_removes_what_should_still_be_listed():
    started = store_event(1, starts_at=dt.datetime(2026, 9, 1, 10, tzinfo=MADRID))
    stored = {1: StoredStoreEvent(started)}
    assert diff_store_events(stored, [], lambda e: e.starts_at > dt.datetime(2026, 10, 1, tzinfo=MADRID)).removed == []


def test_diff_does_not_remove_twice_and_reports_restored():
    e = store_event(1)
    diff = diff_store_events({1: StoredStoreEvent(e, removed=True)}, [], always)
    assert diff.removed == []
    back = diff_store_events({1: StoredStoreEvent(e, removed=True)}, [e], always)
    assert back.restored and back.restored[0].key == 1


def test_changes_are_recorded_as_shown():
    old = store_event(starts_at=dt.datetime(2026, 10, 10, 17, tzinfo=MADRID), fee=Money(500, "EUR"))
    new = store_event(starts_at=dt.datetime(2026, 10, 11, 18, tzinfo=MADRID), fee=Money(0, "EUR"), cancelled=True)
    assert store_event_changes(old, new) == (
        FieldChange("starts_at", "Sat 10 Oct 2026 17:00", "Sun 11 Oct 2026 18:00"),
        FieldChange("entry_fee", "€5", "Free"),
        FieldChange("cancelled", "no", "yes"),
    )


def test_store_name_and_coordinates_are_not_tracked_changes():
    old = store_event()
    assert store_event_changes(old, store_event(store_name="Renamed", where=None)) == ()


def test_favourite_stores_always_alert_others_by_distance():
    s = StoreEventSettings(alert_radius_km=10, favourite_stores=[7])
    assert s.alerts_for(7, 500.0, ST) and s.alerts_for(7, None, ST)
    assert s.alerts_for(8, 9.9, ST) and not s.alerts_for(8, 10.1, ST) and not s.alerts_for(8, None, ST)


def test_alert_radius_zero_means_favourites_only():
    s = StoreEventSettings(alert_radius_km=0, favourite_stores=[7])
    assert not s.alerts_for(8, 0.1, ST) and s.alerts_for(7, 0.1, ST)


def test_every_store_event_type_alerts_by_default():
    assert StoreEventSettings().alert_kinds == list(ALL_STORE_EVENT_KINDS)
    assert ALL_STORE_EVENT_KINDS[-1] == OTHER_KIND and "Pre-release" in ALL_STORE_EVENT_KINDS


def test_types_turned_off_never_alert_not_even_at_favourite_stores():
    s = StoreEventSettings(alert_radius_km=10, favourite_stores=[7], alert_kinds=["Pre-release"])
    assert not s.alerts_for(8, 1.0, ST) and not s.alerts_for(7, 1.0, ST)
    assert s.alerts_for(8, 1.0, "Pre-release") and s.alerts_for(7, 500.0, "Pre-release")
    assert s.near_enough(7, 500.0) and s.near_enough(8, 1.0) and not s.near_enough(8, 11.0)


def test_no_type_picked_means_no_store_alerts():
    s = StoreEventSettings(favourite_stores=[7], alert_kinds=[])
    assert not any(s.alerts_for(7, 0.0, k) for k in ALL_STORE_EVENT_KINDS)


def test_store_settings_survive_a_round_trip():
    data = to_dict(from_dict({"stores": {"radius_km": 50, "favourite_stores": [3, 9]}}))
    assert data["stores"]["radius_km"] == 50 and data["stores"]["favourite_stores"] == [3, 9]
    assert data["stores"]["alert_radius_km"] == 10 and data["view"]["stores"]["favourites_only"] is False
    assert data["stores"]["alert_kinds"] == list(ALL_STORE_EVENT_KINDS)


def test_alert_types_survive_a_round_trip():
    saved = {"alert_kinds": ["Pirates Party", OTHER_KIND], "known_kinds": list(ALL_STORE_EVENT_KINDS)}
    data = to_dict(from_dict({"stores": saved}))
    assert data["stores"]["alert_kinds"] == ["Pirates Party", OTHER_KIND]


def test_new_store_event_alert_reads_like_the_card():
    e = store_event(capacity=16, lottery=True, opens_at=dt.datetime(2026, 10, 1, 14, tzinfo=dt.UTC))
    a = alerts.new_store_event(e)
    assert a.kind is AlertKind.NEW_STORE_EVENT and a.store_event_id == e.id and a.link == e.link
    assert a.headline == "NEW STORE EVENT: Dragon Cards 10 Oct 17:00"
    assert "Entry: €5" in a.detail and "Places: 16 (lottery)" in a.detail and "Registration opens" in a.detail
    assert a.detail.endswith(e.link)


def test_store_alert_leaves_out_unknown_details():
    detail = alerts.new_store_event(store_event(fee=None, capacity=None)).detail
    assert "Entry" not in detail and "Places" not in detail and "Registration" not in detail


def test_cancellation_is_its_own_alert_kind():
    change = (FieldChange("cancelled", "no", "yes"),)
    a = alerts.store_event_changed(store_event(cancelled=True), change, restored=False)
    assert a.kind is AlertKind.STORE_EVENT_CANCELLED and a.headline.startswith("CANCELLED")


def test_changed_alert_lists_the_changes_and_restored_reads_back_on_the_list():
    change = (FieldChange("entry_fee", "€5", "€7"),)
    a = alerts.store_event_changed(store_event(), change, restored=False)
    assert a.kind is AlertKind.STORE_EVENT_CHANGED and "Entry fee: €5 → €7" in a.detail and a.store_event_id == 101
    assert alerts.store_event_changed(store_event(), (), restored=True).headline.startswith("BACK ON THE LIST")


@pytest.mark.parametrize(("days", "word"), [(0, "TODAY"), (1, "TOMORROW"), (3, "in 3d")])
def test_store_reminder_says_when(days, word):
    assert f"SOON ({word})" in alerts.store_reminder(store_event(), days).headline


def test_removed_and_registration_alerts():
    removed = alerts.store_event_removed(store_event())
    assert removed.kind is AlertKind.STORE_EVENT_REMOVED and removed.store_event_id == 101
    assert removed.detail.splitlines()[1].startswith("  Why: it left TCG+ before it started")
    opening = alerts.store_registration_opening(store_event(opens_at=dt.datetime(2026, 10, 1, 14, tzinfo=dt.UTC)))
    assert opening.kind is AlertKind.STORE_REGISTRATION_OPENING and "REGISTRATION OPENS" in opening.headline


@pytest.mark.parametrize(
    ("series", "kind"),
    [
        ("[October 2026] OP Store Tournament Event", "Store Tournament"),
        ("CS26-27 Store Championship October (Season 2) [EU]", "Store Championship"),
        ("Pirates Party 2026 Vol.3", "Pirates Party"),
        ("[Europe] Heroines Battle Vol.2 [EB-05]", "Heroines Battle"),
        ("ONE PIECE CARD GAME Extra Grand Battle for Stores 2026 September-October", "Extra Grand Battle"),
        ("OP-14 Pre-Release Event", "Pre-release"),
        ("OP14 Prerelease", "Pre-release"),
        ("OP-14 Release Event", "Release Event"),
        ("Treasure Cup 2026", "Treasure Cup"),
        ("Standard Battle October", "Store Tournament"),
        ("Learn to play day", "Learn to play day"),
        ("Girls Cup 2026 Vol.1", "Girls Cup"),
        ("ONE PIECE CARD GAME Girls Cup - October", "Girls Cup"),
        ("[Official Shop] Kid's Cup", "Kid's Cup"),
        ("[October] Meet-up event [ID,MY,PH,SG]", "Meet-up event"),
        ("[Oct-Dec 2026] OP 8 PACKS BATTLE", "8 PACKS BATTLE"),
        ("Marineford Showdown May 2026", "Marineford Showdown"),
        ("Instant Event", "Instant Event"),
        ("[October 2026] (EU)", OTHER_KIND),
        ("", OTHER_KIND),
    ],
)
def test_series_title_gives_the_event_type(series, kind):
    assert store_event_kind(series) == kind
    assert store_event(series=series).kind == kind


def test_types_present_come_known_first_then_named_a_to_z_other_last():
    events = [
        store_event(1, series="Pirates Party 2026 Vol.3"),
        store_event(2, series="Learn to play day"),
        store_event(3),
        store_event(4),
        store_event(5, series="Girls Cup 2026"),
        store_event(6, series="[2026]"),
    ]
    assert store_event_kinds(events) == [
        "Store Tournament",
        "Pirates Party",
        "Girls Cup",
        "Learn to play day",
        OTHER_KIND,
    ]
    assert store_event_kinds([]) == []


def test_types_named_from_their_title_alert_as_other():
    assert alert_kind("Girls Cup") == OTHER_KIND and alert_kind("Pirates Party") == "Pirates Party"
    assert alert_kind(OTHER_KIND) == OTHER_KIND
    s = StoreEventSettings(alert_radius_km=10, alert_kinds=[OTHER_KIND])
    assert s.kind_alerts("Girls Cup") and s.alerts_for(8, 1.0, "Girls Cup") and not s.kind_alerts(ST)
    assert not StoreEventSettings(alert_kinds=[ST]).kind_alerts("Girls Cup")


def test_store_filters_round_trip_types_and_open_store():
    data = to_dict(from_dict({"view": {"stores": {"types": ["Pirates Party"], "open_store": 30}}}))
    assert data["view"]["stores"]["types"] == ["Pirates Party"] and data["view"]["stores"]["open_store"] == 30
    assert to_dict(from_dict({}))["view"]["stores"]["open_store"] is None


def test_a_registration_opening_without_a_known_moment_says_it_is_open():
    opening = alerts.store_registration_opening(store_event(opens_at=None))
    assert opening.kind is AlertKind.STORE_REGISTRATION_OPENING and "REGISTRATION OPEN" in opening.headline
    assert "REGISTRATION OPENS" not in opening.headline


def test_the_opening_is_shown_on_this_pcs_clock_as_in_the_alert_and_the_start_on_the_stores():
    opens = dt.datetime(2026, 10, 8, 9, 0, tzinfo=dt.UTC)
    event = store_event(opens_at=opens.astimezone(MADRID), starts_at=dt.datetime(2026, 10, 10, 17, 0, tzinfo=MADRID))
    shown = {name: f(event) for name, f in STORE_EVENT_FIELDS.items()}
    assert shown["registration_opens_at"].endswith(f"{opens.astimezone():%H:%M}")
    assert shown["starts_at"].endswith("17:00")
    assert not store_event_changes(event, store_event(opens_at=opens, starts_at=event.starts_at))


def test_no_opening_has_no_shown_time():
    assert STORE_EVENT_FIELDS["registration_opens_at"](store_event()) == ""


def test_heroines_battle_is_a_type_of_its_own_in_alerts():
    assert alert_kind("Heroines Battle") == "Heroines Battle"
    assert "Heroines Battle" in ALL_STORE_EVENT_KINDS and "Heroines Battle" not in KINDS_KNOWN_UNTIL_0_18


def test_a_type_learnt_since_saving_follows_other():
    assert "Heroines Battle" in upgrade_alert_kinds([ST, OTHER_KIND], KINDS_KNOWN_UNTIL_0_18)
    assert upgrade_alert_kinds([ST], KINDS_KNOWN_UNTIL_0_18) == [ST]


def test_a_type_already_known_when_saving_is_left_as_chosen():
    assert upgrade_alert_kinds([ST, OTHER_KIND], ALL_STORE_EVENT_KINDS) == [ST, OTHER_KIND]


def test_upgraded_types_keep_display_order_and_unknown_names():
    kinds = upgrade_alert_kinds([OTHER_KIND, "Gone Cup", ST], KINDS_KNOWN_UNTIL_0_18)
    assert kinds == [ST, "Heroines Battle", OTHER_KIND, "Gone Cup"]


def test_settings_saved_before_known_kinds_existed_tick_the_new_type_with_other():
    old = from_dict({"stores": {"alert_kinds": [ST, OTHER_KIND]}})
    assert old.stores.kind_alerts("Heroines Battle") and old.stores.known_kinds == list(ALL_STORE_EVENT_KINDS)
    without_other = from_dict({"stores": {"alert_kinds": [ST]}})
    assert not without_other.stores.kind_alerts("Heroines Battle")


def test_a_type_unticked_after_it_was_known_stays_unticked():
    saved = to_dict(
        from_dict({"stores": {"alert_kinds": [ST, OTHER_KIND], "known_kinds": list(ALL_STORE_EVENT_KINDS)}})
    )
    assert not from_dict(saved).stores.kind_alerts("Heroines Battle")


def test_settings_without_store_types_get_every_type():
    assert from_dict({}).stores.alert_kinds == list(ALL_STORE_EVENT_KINDS)
    assert from_dict({"stores": {"radius_km": 5}}).stores.alert_kinds == list(ALL_STORE_EVENT_KINDS)
