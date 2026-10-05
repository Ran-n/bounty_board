#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.969912
Revised: 2026/10/05 11:14:44.559400

SQLite repositories against a real migrated database.
"""

import datetime as dt

import pytest
from sqlalchemy import create_engine, inspect, text
from sqlalchemy.exc import IntegrityError

from bounty_board.adapters.sqlite.db import make_engine, migrate
from bounty_board.adapters.sqlite.tables import TicketPriceRow
from bounty_board.application.ports.store import Delivery, NewNotification, RunOutcome
from bounty_board.domain.diff import diff_pages, diff_regionals
from bounty_board.domain.geo import Coordinates
from bounty_board.domain.players import Player
from bounty_board.domain.pricing import Money, TicketPrice
from bounty_board.domain.prizes import PrizePicture, PrizeTier
from tests.fakes import REG_URL, page, regional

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
        u.venues.put("IFA, Elx, Spain", Coordinates(38.2, -0.6), T0)
        u.venues.put("Nowhere", None, T0)
    with uow() as u:
        assert u.venues.known() == {"IFA, Elx, Spain": Coordinates(38.2, -0.6), "Nowhere": None}
        u.venues.put("Nowhere", Coordinates(1, 2), T1)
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


def test_ticket_prices_put_replace_and_clear(uow):
    [rid] = seed(uow, [regional()])
    auto = TicketPrice(Money(3800, "EUR"), manual=False, checked_at=T0)
    unknown = TicketPrice(None, manual=False, checked_at=T1)
    with uow() as u:
        u.prices.put(rid, auto)
    with uow() as u:
        assert u.prices.all() == {rid: auto}
        u.prices.put(rid, unknown)
    with uow() as u:
        assert u.prices.all() == {rid: unknown}
        u.prices.clear(rid)
    with uow() as u:
        assert u.prices.all() == {}


def test_ticket_price_amount_and_currency_go_together(uow):
    [rid] = seed(uow, [regional()])
    with pytest.raises(IntegrityError), uow() as u:
        u._session.add(TicketPriceRow(regional_id=rid, amount_minor=3800, currency=None, manual=False, checked_at=T0))


def test_ticket_prices_go_with_their_regional(uow, engine):
    [rid] = seed(uow, [regional()])
    with uow() as u:
        u.prices.put(rid, TicketPrice(Money(100, "EUR"), manual=True, checked_at=T0))
    with engine.begin() as c:
        c.execute(text("DELETE FROM regional"))
        assert c.execute(text("SELECT COUNT(*) FROM ticket_price")).scalar() == 0


def test_migration_0002_forgets_venues_that_were_not_found(tmp_path):
    from alembic import command
    from alembic.config import Config

    from bounty_board.adapters.sqlite.db import MIGRATIONS_DIR

    db = tmp_path / "old.db"
    old = create_engine(f"sqlite:///{db}")
    config = Config()
    config.set_main_option("script_location", str(MIGRATIONS_DIR))
    with old.begin() as c:
        config.attributes["connection"] = c
        command.upgrade(config, "0001")
        c.execute(
            text(
                "INSERT INTO venue_location VALUES ('Found', 1.0, 2.0, '2026-10-01'), "
                "('Missed', NULL, NULL, '2026-10-01')"
            )
        )
    old.dispose()
    engine = make_engine(db)
    migrate(engine)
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


def test_migration_0003_clears_prizes_so_they_are_read_again_with_pictures(tmp_path):
    from alembic import command
    from alembic.config import Config

    from bounty_board.adapters.sqlite.db import MIGRATIONS_DIR

    db = tmp_path / "v2.db"
    old = create_engine(f"sqlite:///{db}")
    config = Config()
    config.set_main_option("script_location", str(MIGRATIONS_DIR))
    with old.begin() as c:
        config.attributes["connection"] = c
        command.upgrade(config, "0002")
        c.execute(text("INSERT INTO event_page VALUES ('u', 't', '', '', '2026-10-01', '2026-10-01', NULL)"))
        c.execute(text("INSERT INTO prize_tier VALUES ('u', 0, 'Champion')"))
        c.execute(text("INSERT INTO prize_item VALUES ('u', 0, 0, 'Playmat')"))
    old.dispose()
    engine = make_engine(db)
    migrate(engine)
    with engine.connect() as c:
        assert c.execute(text("SELECT COUNT(*) FROM prize_tier")).scalar() == 0
        assert c.execute(text("SELECT COUNT(*) FROM event_page")).scalar() == 1
    engine.dispose()
