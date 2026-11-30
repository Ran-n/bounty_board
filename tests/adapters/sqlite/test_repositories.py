#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.969912
Revised: 2026/11/15 00:18:05.874027

SQLite repositories against a real migrated database.
"""

import datetime as dt
from dataclasses import replace

import pytest
from sqlalchemy import create_engine, event, inspect, text
from sqlalchemy.exc import IntegrityError

from bounty_board.adapters.sqlite.db import make_engine, migrate
from bounty_board.adapters.sqlite.tables import TicketPriceRow
from bounty_board.application.ports.store import Delivery, NewNotification, RunOutcome
from bounty_board.domain.diff import diff_pages, diff_regionals
from bounty_board.domain.events import FieldChange
from bounty_board.domain.geo import Coordinates, Place
from bounty_board.domain.players import Player
from bounty_board.domain.pricing import Money, TicketPrice
from bounty_board.domain.prizes import PrizePicture, PrizeTier
from bounty_board.domain.products import diff_products
from bounty_board.domain.store_events import StoredStoreEvent, diff_store_events
from tests.fakes import MADRID, REG_URL, page, product, regional, store_event

T0 = dt.datetime(2026, 10, 1, 12, tzinfo=dt.UTC)
T1 = T0 + dt.timedelta(days=1)


def seed(uow, regionals):
    p = page()
    with uow() as u:
        u.events.apply_page_diff(diff_pages({}, {p.url: p}), T0)
        ids = u.events.apply_regional_diff(diff_regionals([], regionals), T0)
    return ids


def test_schema_has_every_table(engine):
    assert set(inspect(engine).get_table_names()) >= {
        "event_page",
        "event_page_change",
        "regional",
        "regional_change",
        "notification",
        "delivery",
        "check_run",
        "venue_location",
        "prize_tier",
        "prize_item",
        "ticket_price",
        "prize_picture",
        "prize_picture_image",
        "player",
        "store",
        "store_event",
        "store_event_change",
        "attendance",
        "product",
        "product_tag",
        "product_change",
        "alembic_version",
    }


def test_pages_round_trip_with_changes_and_removal(uow):
    a, b = page("u/a"), page("u/b")
    with uow() as u:
        assert u.events.is_empty()
        u.events.apply_page_diff(diff_pages({}, {a.url: a, b.url: b}), T0)
    renamed = page("u/a", title="Renamed")
    with uow() as u:
        u.events.apply_page_diff(diff_pages(u.events.stored_pages(), {renamed.url: renamed}), T1)
    with uow() as u:
        tracked = {t.page.url: t for t in u.events.pages()}
        stored = u.events.stored_pages()
    assert tracked["u/a"].page.title == "Renamed" and tracked["u/a"].last_changed_at == T1
    assert tracked["u/b"].removed_at == T1 and stored["u/b"].removed
    assert tracked["u/a"].first_seen == T0


def test_page_changes_are_added_and_listed_newest_first(uow):
    a = page("u/a")
    with uow() as u:
        u.events.apply_page_diff(diff_pages({}, {a.url: a}), T0)
        u.events.add_page_changes(a.url, (FieldChange("prizes", "Top 8: Pack", "Top 8: Promo"),), T0)
        u.events.add_page_changes(a.url, (FieldChange("prizes", "Top 8: Promo", "Top 8: Mat"),), T1)
    with uow() as u:
        history = u.events.page_changes(a.url)
        [tracked] = u.events.pages()
        assert u.events.page_changes("u/other") == []
    assert [(at, c.new) for at, c in history] == [(T1, "Top 8: Mat"), (T0, "Top 8: Promo")]
    assert tracked.last_changed_at == T1


def test_regionals_ids_changes_and_last_change(uow):
    [rid] = seed(uow, [regional()])
    moved = regional(date_text="December 5-6, 2026")
    with uow() as u:
        d = diff_regionals(u.events.stored_regionals(moved.page_url), [moved])
        assert u.events.apply_regional_diff(d, T1) == []
    with uow() as u:
        [tracked] = u.events.regionals()
        history = u.events.changes(rid)
        assert u.events.last_change(rid, "date_text") == T1
        assert u.events.last_change(rid, "venue") is None
    assert tracked.regional.date_text == "December 5-6, 2026" and tracked.last_changed_at == T1
    assert [(at, c.field, c.old, c.new) for at, c in history] == [
        (T1, "date_text", "November 28-29, 2026", "December 5-6, 2026")
    ]


def test_regional_removed_then_restored(uow):
    r = regional()
    [rid] = seed(uow, [r])
    with uow() as u:
        u.events.apply_regional_diff(diff_regionals(u.events.stored_regionals(r.page_url), []), T1)
    with uow() as u:
        assert u.events.stored_regionals(r.page_url)[0].removed
        u.events.apply_regional_diff(diff_regionals(u.events.stored_regionals(r.page_url), [r]), T1)
    with uow() as u:
        assert u.events.regionals()[0].removed_at is None


def test_unit_of_work_rolls_back_on_error(uow):
    p = page()
    with pytest.raises(RuntimeError), uow() as u:
        u.events.apply_page_diff(diff_pages({}, {p.url: p}), T0)
        raise RuntimeError("boom")
    with uow() as u:
        assert u.events.is_empty()


def test_notifications_deliveries_and_read_state(uow):
    [rid] = seed(uow, [regional()])
    with uow() as u:
        first = u.notifications.add(NewNotification("reminder", "SOON", "body", "https://l", regional_id=rid), T0)
        second = u.notifications.add(NewNotification("summary", "Hi", "body"), T1)
        u.notifications.add_delivery(first, Delivery("toast", True, ""), T0)
        u.notifications.add_delivery(first, Delivery("email", False, "smtp down"), T0)
        u.notifications.add_delivery(first, Delivery("email", True, ""), T1)  # retry replaces
    with uow() as u:
        recent = u.notifications.recent(10)
        assert [n.id for n in recent] == [second, first]
        assert recent[1].deliveries == (Delivery("email", True, ""), Delivery("toast", True, ""))
        assert u.notifications.unread_count() == 2
        assert u.notifications.sent_since("reminder", rid, None)
        assert u.notifications.sent_since("reminder", rid, T0)
        assert not u.notifications.sent_since("reminder", rid, T1)
        assert not u.notifications.sent_since("registration_opening", rid, None)
        assert u.notifications.mark_all_read(T1) == 2
        assert u.notifications.unread_count() == 0


def test_runs(uow):
    with uow() as u:
        assert u.runs.last() is None
        failed = u.runs.start(T0)
        u.runs.finish(failed, RunOutcome(ok=False, error="down"), T0)
        good = u.runs.start(T1)
        u.runs.finish(good, RunOutcome(True, 21, 37, 2), T1)
        unfinished = u.runs.start(T1 + dt.timedelta(hours=1))
    with uow() as u:
        assert u.runs.last().id == good
        assert u.runs.last_successful().outcome == RunOutcome(True, 21, 37, 2, "")
        assert unfinished not in (u.runs.last().id,)


def test_venue_cache(uow):
    with uow() as u:
        u.venues.put("IFA, Elx, Spain", Place(Coordinates(38.2, -0.6)), T0)
        u.venues.put("Nowhere", None, T0)
    with uow() as u:
        assert u.venues.known() == {"IFA, Elx, Spain": Coordinates(38.2, -0.6), "Nowhere": None}
        u.venues.put("Nowhere", Place(Coordinates(1, 2)), T1)
    with uow() as u:
        assert u.venues.known()["Nowhere"] == Coordinates(1, 2)


def test_naive_datetimes_are_rejected(uow):
    with pytest.raises(Exception, match="naive"), uow() as u:
        u.runs.start(dt.datetime(2026, 1, 1))


TABLE = (PrizeTier("Participation", ("Booster x6", "Event Pack x1")), PrizeTier("Champion", ("Playmat",)))


def test_prizes_round_trip_in_order_and_replace(uow):
    seed(uow, [regional()])
    with uow() as u:
        u.prizes.replace(REG_URL, TABLE)
    with uow() as u:
        assert u.prizes.all() == {REG_URL: TABLE}
        u.prizes.replace(REG_URL, (PrizeTier("Top 8", ("Promo",)),))
    with uow() as u:
        assert u.prizes.all() == {REG_URL: (PrizeTier("Top 8", ("Promo",)),)}


def test_prizes_need_a_known_page(uow):
    with pytest.raises(IntegrityError), uow() as u:
        u.prizes.replace("https://unknown.test/page", TABLE)


def test_prizes_go_with_their_page(uow, engine):
    seed(uow, [regional()])
    with uow() as u:
        u.prizes.replace(REG_URL, TABLE)
    with engine.begin() as c:
        c.execute(text("DELETE FROM regional"))
        c.execute(text("DELETE FROM event_page"))
        assert c.execute(text("SELECT COUNT(*) FROM prize_item")).scalar() == 0


def test_ticket_prices_put_and_replace(uow):
    [rid] = seed(uow, [regional()])
    auto = TicketPrice(Money(3800, "EUR"), checked_at=T0)
    unknown = TicketPrice(None, checked_at=T1)
    with uow() as u:
        u.prices.put(rid, auto)
    with uow() as u:
        assert u.prices.all() == {rid: auto}
        u.prices.put(rid, unknown)
    with uow() as u:
        assert u.prices.all() == {rid: unknown}


def test_ticket_price_amount_and_currency_go_together(uow):
    [rid] = seed(uow, [regional()])
    with pytest.raises(IntegrityError), uow() as u:
        u._session.add(TicketPriceRow(regional_id=rid, amount_minor=3800, currency=None, checked_at=T0))


def test_ticket_prices_go_with_their_regional(uow, engine):
    [rid] = seed(uow, [regional()])
    with uow() as u:
        u.prices.put(rid, TicketPrice(Money(100, "EUR"), checked_at=T0))
    with engine.begin() as c:
        c.execute(text("DELETE FROM regional"))
        assert c.execute(text("SELECT COUNT(*) FROM ticket_price")).scalar() == 0


def _migrated_from(revision, tmp_path, *statements, params=None):
    """A database left at ``revision`` with ``statements`` run on it, then migrated to the latest schema."""
    from alembic import command
    from alembic.config import Config

    from bounty_board.adapters.sqlite.db import MIGRATIONS_DIR

    db = tmp_path / f"v{revision}.db"
    old = create_engine(f"sqlite:///{db}")
    config = Config()
    config.set_main_option("script_location", str(MIGRATIONS_DIR))
    with old.begin() as c:
        config.attributes["connection"] = c
        command.upgrade(config, revision)
        for statement in statements:
            c.execute(text(statement), params or {})
    old.dispose()
    engine = make_engine(db)
    migrate(engine)
    return engine


def _downgraded_to(revision, tmp_path):
    """A database migrated to the latest schema, then downgraded to ``revision``."""
    from alembic import command
    from alembic.config import Config

    from bounty_board.adapters.sqlite.db import MIGRATIONS_DIR

    engine = make_engine(tmp_path / "down.db")
    migrate(engine)
    config = Config()
    config.set_main_option("script_location", str(MIGRATIONS_DIR))
    with engine.begin() as c:
        config.attributes["connection"] = c
        command.downgrade(config, revision)
    return engine


def test_migration_0002_forgets_venues_that_were_not_found(tmp_path):
    engine = _migrated_from(
        "0001",
        tmp_path,
        "INSERT INTO venue_location VALUES ('Found', 1.0, 2.0, '2026-10-01'), ('Missed', NULL, NULL, '2026-10-01')",
    )
    with engine.connect() as c:
        assert c.execute(text("SELECT query FROM venue_location")).scalars().all() == ["Found"]
    engine.dispose()


def test_prize_pictures_round_trip_in_order_and_replace(uow):
    seed(uow, [regional()])
    gallery = (PrizePicture("Playmat", ("https://i/1", "https://i/2")), PrizePicture("Sleeve", ("https://i/3",)))
    with uow() as u:
        u.prizes.replace_pictures(REG_URL, gallery)
    with uow() as u:
        assert u.prizes.pictures() == {REG_URL: gallery}
        u.prizes.replace_pictures(REG_URL, ())
    with uow() as u:
        assert u.prizes.pictures() == {}


def test_players_add_update_list_delete(uow):
    with uow() as u:
        ana = u.players.save(Player(first_name="Ana", email="a@b.example"))
        bo = u.players.save(Player(first_name="Bo"))
    assert ana.id is not None and bo.id != ana.id
    with uow() as u:
        u.players.save(Player(id=ana.id, first_name="Ana", last_name="Lago", email="a@b.example"))
    with uow() as u:
        assert [p.full_name for p in u.players.all()] == ["Ana Lago", "Bo"]
        u.players.delete(bo.id)
        u.players.delete(9999)  # already gone: nothing to do
    with uow() as u:
        assert [p.id for p in u.players.all()] == [ana.id]


def test_player_round_trips_every_field(uow):
    player = Player(
        first_name="Ana",
        last_name="Lago",
        bandai_id="0123",
        username="ana_lago",
        email="a@b.example",
        phone_country="ES",
        phone="600 000 000",
        country="Spain",
        birth_date="2001-04-23",
        email_alerts=True,
        alert_email="ana@c.example",
        telegram_chat_id="77",
        telegram_alerts=True,
    )
    with uow() as u:
        saved = u.players.save(player)
    with uow() as u:
        assert u.players.all() == [replace(player, id=saved.id)]


def test_migration_0003_clears_prizes_so_they_are_read_again_with_pictures(tmp_path):
    engine = _migrated_from(
        "0002",
        tmp_path,
        "INSERT INTO event_page VALUES ('u', 't', '', '', '2026-10-01', '2026-10-01', NULL)",
        "INSERT INTO prize_tier VALUES ('u', 0, 'Champion')",
        "INSERT INTO prize_item VALUES ('u', 0, 0, 'Playmat')",
    )
    with engine.connect() as c:
        assert c.execute(text("SELECT COUNT(*) FROM prize_tier")).scalar() == 0
        assert c.execute(text("SELECT COUNT(*) FROM event_page")).scalar() == 1
    engine.dispose()


def test_migration_0004_keeps_players_and_leaves_the_new_fields_empty(tmp_path):
    engine = _migrated_from(
        "0003", tmp_path, "INSERT INTO player VALUES (1, 'Ana', 'Lago', '0123', 'a@b.example', '600', 'Spain', '')"
    )
    with engine.connect() as c:
        row = c.execute(text("SELECT first_name, username, phone_country, phone FROM player")).one()
        assert tuple(row) == ("Ana", "", "", "600")
    engine.dispose()


@pytest.mark.parametrize(
    ("saved_code", "country"),
    [("+34", "ES"), ("34", "ES"), ("+1", "US"), ("+44", "GB"), ("+383", "XK"), ("", ""), ("+999", ""), ("Spain", "")],
)
def test_migration_0005_turns_saved_dialling_codes_into_countries(tmp_path, saved_code, country):
    engine = _migrated_from(
        "0004",
        tmp_path,
        "INSERT INTO player VALUES (1, 'Ana', '', '', '', '600', '', '', 'ana', :code)",
        params={"code": saved_code},
    )
    with engine.connect() as c:
        assert c.execute(text("SELECT phone_country, phone, username FROM player")).one() == (country, "600", "ana")
        columns = [r[1] for r in c.execute(text("PRAGMA table_info(player)"))]
        assert "phone_country_code" not in columns
    engine.dispose()


def test_migration_0006_drops_typed_prices_and_keeps_looked_up_ones(tmp_path):
    engine = _migrated_from(
        "0005",
        tmp_path,
        "INSERT INTO event_page VALUES ('u', 't', '', '', '2026-10-01', '2026-10-01', NULL)",
        "INSERT INTO regional (id, page_url, organizer, region, date_text, venue, link, registration_note, first_seen,"
        " last_seen) VALUES (1, 'u', 'A', 'Europe', '', '', '', '', '2026-10-01', '2026-10-01'),"
        " (2, 'u', 'B', 'Europe', '', '', '', '', '2026-10-01', '2026-10-01')",
        "INSERT INTO ticket_price VALUES (1, 3800, 'EUR', 0, '2026-10-01'), (2, 4000, 'EUR', 1, '2026-10-01')",
    )
    with engine.connect() as c:
        assert c.execute(text("SELECT regional_id, amount_minor FROM ticket_price")).all() == [(1, 3800)]
        assert "manual" not in [r[1] for r in c.execute(text("PRAGMA table_info(ticket_price)"))]
    engine.dispose()


# ------------------------------------------------------------ store events


def _store_diff(uow, *events, removed=(), now=T0):
    with uow() as u:
        stored = u.store_events.stored()
        diff = diff_store_events(stored, list(events), lambda e: e.id in removed)
        u.store_events.apply_diff(diff, now)
    return diff


def test_store_events_round_trip_with_local_time(uow):
    e = store_event(opens_at=T0, listed_at=T0, lottery=True)
    _store_diff(uow, e)
    with uow() as u:
        (tracked,) = u.store_events.tracked()
        assert u.store_events.stored() == {e.id: StoredStoreEvent(e)}
        assert u.store_events.store_names() == {7: "Dragon Cards"}
        assert u.store_events.last_sync() == T0
    assert tracked.event == e and tracked.event.starts_at.tzinfo == MADRID
    assert tracked.first_seen == T0 and tracked.removed_at is None and tracked.last_changed_at is None


def test_store_events_without_fee_or_place_round_trip(uow):
    e = store_event(fee=None, where=None, capacity=None)
    _store_diff(uow, e)
    with uow() as u:
        assert u.store_events.stored()[e.id].event == e


def test_store_event_changes_removal_and_store_rename(uow):
    _store_diff(uow, store_event(1), store_event(2))
    moved = store_event(1, store_name="Dragon Cards Vigo", fee=Money(700, "EUR"))
    _store_diff(uow, moved, removed={2}, now=T1)
    with uow() as u:
        tracked = {t.event.id: t for t in u.store_events.tracked()}
        assert u.store_events.changes(1) == [(T1, FieldChange("entry_fee", "€5", "€7"))]
        assert u.store_events.last_change(1, "entry_fee") == T1 and u.store_events.last_change(1, "starts_at") is None
        assert u.store_events.stored()[2].removed and u.store_events.last_sync() == T1
    assert tracked[1].event.store_name == "Dragon Cards Vigo" and tracked[1].last_changed_at == T1
    assert tracked[2].removed_at == T1 and tracked[2].event.store_name == "Dragon Cards Vigo"  # same store


def test_store_event_comes_back_after_removal(uow):
    _store_diff(uow, store_event(1))
    _store_diff(uow, removed={1}, now=T1)
    diff = _store_diff(uow, store_event(1), now=T1 + dt.timedelta(days=1))
    assert diff.restored
    with uow() as u:
        assert u.store_events.tracked()[0].removed_at is None


def test_store_event_fee_must_have_both_parts(uow, engine):
    _store_diff(uow, store_event())
    with pytest.raises(IntegrityError), engine.begin() as c:
        c.execute(text("UPDATE store_event SET fee_currency = NULL"))


def test_notifications_remember_store_events_and_survive_their_deletion(uow, engine):
    _store_diff(uow, store_event())
    with uow() as u:
        u.notifications.add(NewNotification("store_reminder", "t", "b", store_event_id=101), T1)
    with uow() as u:
        assert u.notifications.sent_for_store_event("store_reminder", 101, None)
        assert u.notifications.sent_for_store_event("store_reminder", 101, T1)
        assert not u.notifications.sent_for_store_event("store_reminder", 101, T1 + dt.timedelta(seconds=1))
        assert not u.notifications.sent_for_store_event("store_reminder", 102, None)
        assert not u.notifications.sent_since("store_reminder", 101, None)  # a regional ID is something else
    with engine.begin() as c:
        c.execute(text("DELETE FROM store_event"))
        assert c.execute(text("SELECT COUNT(*) FROM notification WHERE store_event_id IS NULL")).scalar() == 1


def test_notifications_remember_their_product_and_go_when_it_does(uow, engine):
    (stored,) = _product_diff(uow, product())
    with uow() as u:
        u.notifications.add(NewNotification("product_released", "t", "b", product_id=stored.id), T1)
    with uow() as u:
        assert u.notifications.sent_for_product("product_released", stored.id, None)
        assert u.notifications.sent_for_product("product_released", stored.id, T1)
        assert not u.notifications.sent_for_product("product_released", stored.id, T1 + dt.timedelta(seconds=1))
        assert not u.notifications.sent_for_product("product_released", stored.id + 1, None)
        assert not u.notifications.sent_for_product("product_release_soon", stored.id, None)
    with engine.begin() as c:
        c.execute(text("DELETE FROM product"))
        assert c.execute(text("SELECT COUNT(*) FROM notification WHERE product_id IS NULL")).scalar() == 1


def test_product_last_change_is_per_field(uow):
    (stored,) = _product_diff(uow, product())
    _product_diff(uow, replace(product(), release_date=dt.date(2026, 12, 4)), now=T1)
    with uow() as u:
        assert u.products.last_change(stored.id, "release_date") == T1
        assert u.products.last_change(stored.id, "price") is None


def test_notifications_remember_their_page(uow):
    a, b = page(), page("https://example.test/events/other.html")
    with uow() as u:
        u.events.apply_page_diff(diff_pages({}, {a.url: a, b.url: b}), T0)
        u.notifications.add(NewNotification("site_warning", "t", "b", page_url=a.url), T1)
    with uow() as u:
        assert u.notifications.sent_for_page("site_warning", a.url, None)
        assert u.notifications.sent_for_page("site_warning", a.url, T1)
        assert not u.notifications.sent_for_page("site_warning", a.url, T1 + dt.timedelta(seconds=1))
        assert not u.notifications.sent_for_page("site_warning", b.url, None)
        assert not u.notifications.sent_for_page("new_event", a.url, None)


def test_run_outcome_keeps_the_store_event_count(uow):
    with uow() as u:
        run = u.runs.start(T0)
        u.runs.finish(run, RunOutcome(True, 1, 2, 3, "", store_events_found=9), T1)
    with uow() as u:
        assert u.runs.last().outcome.store_events_found == 9


def test_migration_0007_adds_store_events_and_keeps_notifications(tmp_path):
    engine = _migrated_from(
        "0006",
        tmp_path,
        "INSERT INTO notification (created_at, kind, title, body, link) VALUES ('2026-10-01', 'test', 't', 'b', '')",
        "INSERT INTO check_run (started_at, pages_found, regionals_found, alerts, error) "
        "VALUES ('2026-10-01', 1, 2, 3, '')",
    )
    tables = set(inspect(engine).get_table_names())
    assert {"store", "store_event", "store_event_change"} <= tables
    with engine.connect() as c:
        assert c.execute(text("SELECT store_event_id FROM notification")).scalar_one() is None
        assert c.execute(text("SELECT store_events_found FROM check_run")).scalar_one() == 0
    engine.dispose()


def test_migration_0007_downgrades_cleanly(tmp_path):
    engine = _downgraded_to("0006", tmp_path)
    inspector = inspect(engine)
    assert "store_event" not in inspector.get_table_names()
    assert "store_event_id" not in {col["name"] for col in inspector.get_columns("notification")}
    assert "store_events_found" not in {col["name"] for col in inspector.get_columns("check_run")}
    engine.dispose()


def test_venue_cache_keeps_the_country_apart_from_never_asked(uow):
    with uow() as u:
        u.venues.put("Porto, Portugal", Place(Coordinates(41.15, -8.61), "PT"), T0)
        u.venues.put("Somewhere", Place(Coordinates(1, 2)), T0)
        u.venues.put("Nowhere", None, T0)
    with uow() as u:
        assert u.venues.countries() == {"Porto, Portugal": "PT", "Somewhere": "", "Nowhere": ""}


def test_attendance_marks_unmarks_and_lists(uow):
    first, second = seed(uow, [regional(), regional(organizer="B")])
    with uow() as u:
        ana, bo = u.players.save(Player(first_name="Ana")), u.players.save(Player(first_name="Bo"))
        assert u.attendance.all() == {}
        u.attendance.set(first, ana.id, True)
        u.attendance.set(first, ana.id, True)  # already going: still one mark
        u.attendance.set(first, bo.id, True)
        u.attendance.set(second, bo.id, True)
        u.attendance.set(second, ana.id, False)  # wasn't going: nothing to do
    with uow() as u:
        assert u.attendance.all() == {first: frozenset({ana.id, bo.id}), second: frozenset({bo.id})}
        u.attendance.set(second, bo.id, False)
    with uow() as u:
        assert u.attendance.all() == {first: frozenset({ana.id, bo.id})}


def test_deleting_a_player_drops_their_attendance(uow):
    [rid] = seed(uow, [regional()])
    with uow() as u:
        ana, bo = u.players.save(Player(first_name="Ana")), u.players.save(Player(first_name="Bo"))
        u.attendance.set(rid, ana.id, True)
        u.attendance.set(rid, bo.id, True)
    with uow() as u:
        u.players.delete(ana.id)
    with uow() as u:
        assert u.attendance.all() == {rid: frozenset({bo.id})}


def test_attendance_needs_a_real_tournament_and_player(uow):
    with pytest.raises(IntegrityError), uow() as u:
        u.attendance.set(404, 404, True)


def test_migration_0008_adds_attendance_and_leaves_old_venue_countries_unasked(tmp_path):
    engine = _migrated_from(
        "0007",
        tmp_path,
        "INSERT INTO venue_location VALUES ('Porto, Portugal', 41.15, -8.61, '2026-10-01')",
    )
    assert "attendance" in inspect(engine).get_table_names()
    with engine.connect() as c:
        assert c.execute(text("SELECT country FROM venue_location")).scalar_one() is None
    engine.dispose()


def test_migration_0008_downgrades_cleanly(tmp_path):
    engine = _downgraded_to("0007", tmp_path)
    inspector = inspect(engine)
    assert "attendance" not in inspector.get_table_names()
    assert "country" not in {col["name"] for col in inspector.get_columns("venue_location")}
    engine.dispose()


def _product_diff(uow, *products, now=T0):
    with uow() as u:
        u.products.apply_diff(diff_products(u.products.stored(), list(products)), now)
        return u.products.stored()


def test_products_round_trip_with_tags_in_order(uow):
    tagged = product(title="Set", tags=("North America Exclusive", "PREMIUM BANDAI"), release_date=None, price="")
    stored = _product_diff(uow, product(), tagged)
    assert [s.product for s in stored] == [product(), tagged]
    with uow() as u:
        assert u.products.last_read() == T0
        (first, second) = u.products.tracked()
    assert first.first_seen == T0 and first.last_changed_at is None and second.product == tagged
    assert not first.announced and not second.announced


def test_product_changes_and_new_tags_are_kept(uow):
    (stored,) = _product_diff(uow, product())
    moved = replace(product(), release_date=dt.date(2026, 12, 4), tags=("Official Shops Exclusive",))
    _product_diff(uow, moved, now=T1)
    with uow() as u:
        (tracked,) = u.products.tracked()
        assert tracked.product == moved and tracked.first_seen == T0 and tracked.last_changed_at == T1
        assert u.products.changes(stored.id) == [(T1, FieldChange("release_date", "2026-11-20", "2026-12-04"))]
        assert u.products.last_read() == T1


def test_a_renamed_product_keeps_its_id_and_records_the_title(uow):
    (stored,) = _product_diff(uow, product(title="BOOSTER PACK [OP-18]"))
    (renamed,) = _product_diff(uow, product(), now=T1)
    assert renamed.id == stored.id and renamed.product.title == product().title
    with uow() as u:
        assert u.products.changes(stored.id)[0][1].field == "title"


def test_repeated_tags_are_stored_once(uow):
    (stored,) = _product_diff(uow, product(tags=("PREMIUM BANDAI", "PREMIUM BANDAI")))
    assert stored.product.tags == ("PREMIUM BANDAI",)


def test_link_and_title_are_unique_together(uow):
    _product_diff(uow, product())
    with pytest.raises(IntegrityError), uow() as u:
        u.products.apply_diff(diff_products([], [product()]), T1)


def test_no_products_means_no_read_yet(uow):
    with uow() as u:
        assert u.products.last_read() is None and u.products.tracked() == [] and u.products.stored() == []


def test_announced_products_are_remembered(uow):
    news = product(title="EB-05")
    with uow() as u:
        u.products.apply_diff(diff_products([], [product(), news]), T0, {news.key})
    with uow() as u:
        assert {t.product.title: t.announced for t in u.products.tracked()} == {product().title: False, "EB-05": True}


def test_product_tags_and_changes_go_with_their_product(uow, engine):
    _product_diff(uow, product(tags=("PREMIUM BANDAI",)))
    _product_diff(uow, replace(product(tags=("PREMIUM BANDAI",)), price="USD $5.49"), now=T1)
    with engine.begin() as c:
        c.execute(text("DELETE FROM product"))
        assert c.execute(text("SELECT COUNT(*) FROM product_tag")).scalar() == 0
        assert c.execute(text("SELECT COUNT(*) FROM product_change")).scalar() == 0


def test_migration_0009_adds_products_and_keeps_older_data(tmp_path):
    engine = _migrated_from(
        "0008", tmp_path, "INSERT INTO venue_location VALUES ('Porto, Portugal', 41.15, -8.61, '2026-10-01', 'PT')"
    )
    assert {"product", "product_tag", "product_change"} <= set(inspect(engine).get_table_names())
    with engine.connect() as c:
        assert c.execute(text("SELECT country FROM venue_location")).scalar_one() == "PT"
    engine.dispose()


def test_migration_0009_downgrades_cleanly(tmp_path):
    engine = _downgraded_to("0008", tmp_path)
    assert not {"product", "product_tag", "product_change"} & set(inspect(engine).get_table_names())
    engine.dispose()


def test_migration_0010_lets_notifications_point_at_products_and_keeps_them(tmp_path):
    engine = _migrated_from(
        "0009",
        tmp_path,
        "INSERT INTO notification (created_at, kind, title, body, link) VALUES ('2026-10-01', 'test', 't', 'b', '')",
    )
    assert "product_id" in {c["name"] for c in inspect(engine).get_columns("notification")}
    with engine.connect() as c:
        assert c.execute(text("SELECT kind, product_id FROM notification")).one() == ("test", None)
    engine.dispose()


def test_migration_0010_downgrades_cleanly(tmp_path):
    engine = _downgraded_to("0009", tmp_path)
    assert "product_id" not in {c["name"] for c in inspect(engine).get_columns("notification")}
    engine.dispose()


def test_migration_0011_keeps_players_with_no_alert_contacts(tmp_path):
    engine = _migrated_from(
        "0010",
        tmp_path,
        "INSERT INTO player (id, first_name, last_name, bandai_id, username, email, phone_country, phone, country,"
        " birth_date) VALUES (1, 'Ana', '', '', '', 'a@b.example', '', '', '', '')",
    )
    with engine.connect() as c:
        row = c.execute(text("SELECT email, email_alerts, alert_email, telegram_chat_id FROM player")).one()
        assert tuple(row) == ("a@b.example", 0, "", "")
    engine.dispose()


def test_migration_0011_downgrades_cleanly(tmp_path):
    engine = _downgraded_to("0010", tmp_path)
    columns = {c["name"] for c in inspect(engine).get_columns("player")}
    assert not {"email_alerts", "alert_email", "telegram_chat_id"} & columns and "email" in columns
    engine.dispose()


def test_migration_0012_switches_telegram_on_for_players_with_a_chat(tmp_path):
    columns = "id, first_name, last_name, bandai_id, username, email, phone_country, phone, country, birth_date"
    engine = _migrated_from(
        "0011",
        tmp_path,
        f"INSERT INTO player ({columns}, telegram_chat_id) VALUES (1, 'Ana', '', '', '', '', '', '', '', '', '77')",
        f"INSERT INTO player ({columns}, telegram_chat_id) VALUES (2, 'Bo', '', '', '', '', '', '', '', '', '')",
    )
    with engine.connect() as c:
        rows = c.execute(text("SELECT first_name, telegram_chat_id, telegram_alerts FROM player ORDER BY id")).all()
        assert [tuple(r) for r in rows] == [("Ana", "77", 1), ("Bo", "", 0)]
    engine.dispose()


def test_migration_0012_downgrades_cleanly(tmp_path):
    engine = _downgraded_to("0011", tmp_path)
    columns = {c["name"] for c in inspect(engine).get_columns("player")}
    assert "telegram_alerts" not in columns and "telegram_chat_id" in columns
    engine.dispose()


def test_stats_count_rows_without_loading_them(uow):
    seed(uow, [regional(organizer="A"), regional(organizer="B", date_text="November 7, 2026")])
    with uow() as u:
        u.players.save(Player(first_name="Ana"))
        u.notifications.add(NewNotification("summary", "Hi", "body"), T0)
        u.notifications.add(NewNotification("summary", "Old", "body"), T0)
    with uow() as u:
        u.notifications.mark_all_read(T1)
        u.notifications.add(NewNotification("summary", "New", "body"), T1)
    with uow() as u:
        counts = u.stats.counts()
    assert (counts.tournaments, counts.store_events, counts.products, counts.players) == (2, 0, 0, 1)
    assert counts.unread_alerts == 1  # the two read ones don't count


def test_a_finished_run_without_a_verdict_has_no_outcome(uow, engine):
    with engine.begin() as connection:
        connection.execute(
            text(
                "INSERT INTO check_run (started_at, finished_at, pages_found, regionals_found, alerts, error,"
                " store_events_found) VALUES (:at, :at, 0, 0, 0, '', 0)"
            ),
            {"at": "2026-01-01 00:00:00.000000"},
        )
    with uow() as u:
        run = u.runs.last()
    assert run is not None and run.outcome is None and run.finished_at is not None


def test_a_store_event_in_a_fixed_offset_is_stored_as_utc_and_comes_back_at_the_same_moment(uow):
    e = store_event(starts_at=dt.datetime(2026, 10, 10, 17, 0, tzinfo=dt.UTC))
    _store_diff(uow, e)
    with uow() as u:
        assert u.store_events.stored()[e.id].event.starts_at == e.starts_at


def test_leaving_a_unit_of_work_twice_is_harmless(uow):
    work = uow()
    with work:
        pass
    work.__exit__(None, None, None)


def _statements(engine, run) -> list[str]:
    """Every SQL statement ``run`` sends, lower-cased."""
    seen: list[str] = []

    def record(_conn, _cursor, statement, *_rest):
        seen.append(statement.lower())

    event.listen(engine, "before_cursor_execute", record)
    try:
        run()
    finally:
        event.remove(engine, "before_cursor_execute", record)
    return seen


def test_tags_that_did_not_change_are_not_written_again(uow, engine):
    """Every sync deleted and re-inserted the tags of every product it matched, some two hundred a day."""
    tagged = product(tags=("PREMIUM BANDAI", "Official Shops Exclusive"))
    _product_diff(uow, tagged)
    same = _statements(engine, lambda: _product_diff(uow, tagged, now=T1))
    assert not [s for s in same if "product_tag" in s and s.startswith(("delete", "insert"))]
    changed = _statements(engine, lambda: _product_diff(uow, replace(tagged, tags=("PREMIUM BANDAI",)), now=T1))
    assert [s for s in changed if "product_tag" in s and s.startswith("delete")]
    assert _product_diff(uow, replace(tagged, tags=("PREMIUM BANDAI",)), now=T1)[0].product.tags == ("PREMIUM BANDAI",)


def test_a_store_with_many_events_is_written_once_per_sync(uow, engine):
    """Each event merged its store row: one read of the same store per event."""
    events = [store_event(number) for number in range(1, 9)]  # all at store 7
    sent = _statements(engine, lambda: _store_diff(uow, *events))
    store_writes = [s for s in sent if s.startswith("insert into store ") or s.startswith("update store ")]
    store_reads = [s for s in sent if s.startswith("select") and "from store\n" in s + "\n" and "store_event" not in s]
    assert len(store_writes) == 1 and len(store_reads) <= 1
    with uow() as u:
        assert u.store_events.store_names() == {7: "Dragon Cards"} and len(u.store_events.stored()) == 8
