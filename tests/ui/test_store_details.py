#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/19 12:51:49.691679
Revised: 2026/11/15 00:18:55.923825

A store event's Details on the Stores tab and the Map tab's store panel:
the button, reading on open (inline here instead of on a thread), what the
panel shows, failures with a retry, refresh, and the open details saved
between runs.
"""

import datetime as dt
import logging
import threading
import time

import flet as ft
import pytest

from bounty_board import i18n
from bounty_board.application.ports.site import SourceError
from bounty_board.domain.store_event_details import EventStatus, LoggedChange
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.views.map import MapView
from bounty_board.ui.views.store_details import LABEL_WIDTH, MAX_OPEN, MAX_READING
from bounty_board.ui.views.stores import StoresView
from tests.fakes import HOME, START, store_event, store_event_details
from tests.ui.conftest import catalog, needs_windows_fonts, run_now, text_width, texts, walk

pytestmark = pytest.mark.ui

FACT_NAMES = ("entry_method", "registration", "format", "team", "identity", "phone")
"""The ``details.*`` keys naming the facts in the label column."""


@pytest.fixture
def stocked(wired, settings):
    """Dragon Cards (event 1) and Hobby Port (event 2) near home; event 1 has a TCG+ page, event 2 none."""
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.store_source.returns(store_event(1), store_event(2, store_id=30, store_name="Hobby Port"))
    wired.stores.update()
    wired.store_details.pages = {
        1: store_event_details(
            1,
            applicants=12,
            capacity=16,
            banner_url="https://files.test/banner.png",
            changes=(LoggedChange(START - dt.timedelta(days=3), "capacity", "8", "16"),),
            team_size=2,
            identity_check=True,
            registration_closes_at=dt.datetime(2026, 10, 9, 20, tzinfo=dt.UTC),
        )
    }
    return wired


@pytest.fixture
def loop_page(fake_page):
    """A page whose event loop runs what it is handed straight away."""
    fake_page.run_task.side_effect = run_now
    return fake_page


def _stores(loop_page, services) -> StoresView:
    stores = StoresView(loop_page, services)
    stores.refresh()
    return stores


@pytest.fixture
def view(loop_page, services, stocked):
    """The Stores tab, shown: it has read both cards' pages for their players-in count (event 2's failed)."""
    return _stores(loop_page, services)


def _details_button(control, index=0, text=None):
    buttons = [
        c
        for c in walk(control)
        if isinstance(c, ft.TextButton)
        and c.content in ("Details", "Hide details")
        and (text is None or c.content == text)
    ]
    return buttons[index]


def _button(control, text):
    return next(c for c in walk(control) if isinstance(c, ft.TextButton) and c.content == text)


def _count(shown):
    """The players-in count and the places ("/ 16") from the shown texts, as (count, places)."""
    i = shown.index("players in")
    return tuple(shown[i - 2 : i]) if shown[i - 1].startswith("/ ") else (shown[i - 1], "")


def _players_in(control):
    return _count(texts(control))


def test_every_card_has_a_details_button(view):
    buttons = [c for c in walk(view.control) if isinstance(c, ft.TextButton) and c.content == "Details"]
    assert len(buttons) == 2
    assert buttons[0].tooltip.startswith("Everything TCG+ shows")
    assert "players in" not in texts(view.control)


MORE = (
    "2 players per team",
    "Players' identity is checked at entry or check-in",
    "986 000 000",
    "Themed Battle: Four Emperors leaders only",
    "Doors open 30 minutes early",
    "For more information, see the official website.",
    "Changes logged by TCG+",
)
"""What only the second step ("More details") shows."""


def test_first_step_shows_players_in_big_and_the_key_facts(view, services, stocked):
    _details_button(view.control).on_click(None)
    shown = texts(view.control)
    assert _count(shown) == ("12", "/ 16")
    count = next(c for c in walk(view.control) if isinstance(c, ft.Text) and c.value == "12")
    assert count.size == 30 and count.weight == ft.FontWeight.BOLD
    bar = next(c for c in walk(view.control) if isinstance(c, ft.ProgressBar))
    assert bar.value == 12 / 16
    for fact in ("Registration open", "4 places left", "First come, first served", "Constructed : Standard Regulation"):
        assert fact in shown, fact
    assert any(t.startswith("opens ") and " · closes " in t for t in shown)
    assert any(t.startswith("Read from TCG+ at ") for t in shown)
    for fact in MORE:
        assert fact not in shown, fact
    assert not any(isinstance(c, ft.Image) for c in walk(view.control))
    assert _details_button(view.control).content == "Hide details"
    assert _button(view.control, "More details").tooltip.startswith("Team size, phone")
    assert stocked.store_details.reads == [1, 2]  # read for the cards' counts; opening Details asked nothing more
    assert services.settings.current.view.stores.open_details == [1]
    assert services.settings.current.view.stores.more_details == []


def test_second_step_shows_everything_else(view, services, stocked):
    _details_button(view.control).on_click(None)
    _button(view.control, "More details").on_click(None)
    shown = texts(view.control)
    for fact in MORE:
        assert fact in shown, fact
    assert any("Places: 8 → 16" in t for t in shown)
    assert _count(shown) == ("12", "/ 16")  # the first step stays
    banner = next(c for c in walk(view.control) if isinstance(c, ft.Image))
    assert banner.src == "https://files.test/banner.png"
    assert services.settings.current.view.stores.more_details == [1]
    assert stocked.store_details.reads == [1, 2]  # nothing more to read than the cards' counts

    _button(view.control, "Fewer details").on_click(None)
    shown = texts(view.control)
    assert "986 000 000" not in shown and _count(shown) == ("12", "/ 16")
    assert services.settings.current.view.stores.more_details == []


def test_hiding_the_details_closes_both_steps(view, services):
    _details_button(view.control).on_click(None)
    _button(view.control, "More details").on_click(None)
    _details_button(view.control, text="Hide details").on_click(None)
    assert services.settings.current.view.stores.more_details == []
    _details_button(view.control).on_click(None)
    assert "986 000 000" not in texts(view.control)  # opens at the first step again


def test_a_full_event_shows_its_count_in_the_removed_colour(loop_page, services, stocked):
    stocked.store_details.pages[1] = store_event_details(1, applicants=16, capacity=16, full=True)
    view = _stores(loop_page, services)
    _details_button(view.control).on_click(None)
    count = next(c for c in walk(view.control) if isinstance(c, ft.Text) and c.value == "16")
    bar = next(c for c in walk(view.control) if isinstance(c, ft.ProgressBar))
    assert count.color == bar.color == tk.color("removed") and bar.value == 1.0


def test_more_players_than_places_fills_the_bar_no_further(loop_page, services, stocked):
    stocked.store_details.pages[1] = store_event_details(1, applicants=20, capacity=16)
    view = _stores(loop_page, services)
    _details_button(view.control).on_click(None)
    assert next(c for c in walk(view.control) if isinstance(c, ft.ProgressBar)).value == 1.0


def test_banner_enlarges_in_place_and_closes_again(view, loop_page):
    _details_button(view.control).on_click(None)
    _button(view.control, "More details").on_click(None)
    small = next(c for c in walk(view.control) if isinstance(c, ft.OutlinedButton) and isinstance(c.content, ft.Image))
    small.on_click(None)
    frame = next(c for c in walk(view.control) if isinstance(c, ft.Container) and c.tooltip == "Show smaller")
    assert frame.content.src == small.content.src and frame.content.semantics_label.startswith("Banner of")
    loop_page.show_dialog.assert_not_called()  # no modal dialog: the banner grows where it is
    frame.on_click(None)
    assert not any(isinstance(c, ft.Container) and c.tooltip == "Show smaller" for c in walk(view.control))


def test_closing_hides_the_details_and_is_saved(view, services, stocked):
    _details_button(view.control).on_click(None)
    _details_button(view.control, text="Hide details").on_click(None)
    assert "players in" not in texts(view.control)
    assert services.settings.current.view.stores.open_details == []


def test_reopening_soon_after_costs_no_request(view, stocked):
    _details_button(view.control).on_click(None)
    _details_button(view.control, text="Hide details").on_click(None)
    _details_button(view.control).on_click(None)
    assert stocked.store_details.reads == [1, 2]  # only the cards' counts


def test_refresh_reads_tcg_plus_again(view, stocked):
    _details_button(view.control).on_click(None)
    stocked.store_details.pages[1] = store_event_details(1, applicants=16, capacity=16, full=True)
    _button(view.control, "Refresh").on_click(None)
    shown = texts(view.control)
    assert stocked.store_details.reads == [1, 2, 1]  # the cards' counts, then the refresh
    assert _count(shown) == ("16", "/ 16") and "FULL" in shown and "4 places left" not in shown


def test_lottery_hidden_capacity_and_store_only_entry(loop_page, services, stocked):
    stocked.store_details.pages[1] = store_event_details(
        1,
        applicants=40,
        capacity=None,
        lottery=True,
        status=EventStatus.DRAWN,
        registration_opens_at=None,
        registration_closes_at=dt.datetime(2026, 10, 9, 20, tzinfo=dt.UTC),
    )
    view = _stores(loop_page, services)
    _details_button(view.control).on_click(None)
    shown = texts(view.control)
    assert any(t.startswith("closes ") for t in shown) and not any(t.startswith("opens ") for t in shown)
    assert "Lottery drawn" in shown and "Lottery among those who apply" in shown
    assert _count(shown) == ("40", "")
    assert not any(isinstance(c, ft.ProgressBar) for c in walk(view.control))
    assert not any("places left" in t for t in shown)
    stocked.store_details.pages[1] = store_event_details(
        1, at_store_only=True, status=EventStatus.UNKNOWN, formats=(), conditions="", notes="", description=""
    )
    _button(view.control, "Refresh").on_click(None)
    _button(view.control, "More details").on_click(None)
    shown = texts(view.control)
    assert "Entry at the store only, not through TCG+" in shown
    assert "Format" not in shown and "Conditions" not in shown and "Status unknown" not in shown


def test_a_failed_read_says_why_and_retries(view, stocked):
    _details_button(view.control, 1).on_click(None)  # Hobby Port: no page
    shown = texts(view.control)
    assert "Couldn't read the event from TCG+: TCG+ no longer has this page: it may have been removed." in shown
    stocked.store_details.pages[2] = store_event_details(2, applicants=3)
    _button(view.control, "Try again").on_click(None)
    shown = texts(view.control)
    assert not any(t.startswith("Couldn't read") for t in shown)
    assert _count(shown) == ("3", "/ 16")


def test_a_failed_refresh_keeps_what_was_read(view, stocked):
    _details_button(view.control).on_click(None)
    stocked.store_details.pages[1] = SourceError("TCG+ down")
    _button(view.control, "Refresh").on_click(None)
    shown = texts(view.control)
    assert (
        "Couldn't read the event from TCG+: Couldn't reach TCG+. Check the internet connection and try again "
        "in a while."
        in shown
        and _count(shown) == ("12", "/ 16")
    )


def test_while_reading_it_says_so(loop_page, services, stocked, held_work):
    view = StoresView(loop_page, services)
    view.refresh()
    _details_button(view.control).on_click(None)
    assert "Reading the event from TCG+…" in texts(view.control)
    held_work.run()
    assert _players_in(view.control) == ("12", "/ 16")
    _button(view.control, "Refresh").on_click(None)
    refresh = _button(view.control, "Refresh")
    assert refresh.disabled and any(isinstance(c, ft.ProgressRing) for c in walk(view.control))


def test_details_left_open_are_read_again_on_start(loop_page, services, stocked):
    services.settings.update(lambda s: setattr(s.view.stores, "open_details", [1]))
    view = StoresView(loop_page, services)
    view.refresh()
    assert _players_in(view.control) == ("12", "/ 16")
    view.refresh()
    assert stocked.store_details.reads == [1, 2]  # one read of event 1 for both; event 2 for its count


def test_a_failed_read_on_start_is_not_retried_by_itself(loop_page, services, stocked):
    services.settings.update(lambda s: setattr(s.view.stores, "open_details", [2]))
    view = StoresView(loop_page, services)
    view.refresh()
    view.refresh()
    assert stocked.store_details.reads == [2, 1]  # event 1 only for its card's count; event 2 not again


def test_only_the_latest_opened_details_are_remembered(view, services):
    services.settings.update(lambda s: setattr(s.view.stores, "open_details", list(range(1000, 1000 + MAX_OPEN))))
    _details_button(view.control).on_click(None)
    saved = services.settings.current.view.stores.open_details
    assert len(saved) == MAX_OPEN and saved[-1] == 1 and 1000 not in saved


def test_removed_events_cannot_open_details(loop_page, services, stocked, clock):
    stocked.store_source.returns(store_event(2, store_id=30, store_name="Hobby Port"))
    stocked.stores.update()
    view = StoresView(loop_page, services)
    view._past.value = True
    view.refresh()
    dragon = [c for c in walk(view.control) if isinstance(c, ft.TextButton) and c.content == "Details"]
    assert [b.disabled for b in dragon] == [True, False]


def test_window_closed_while_reading_is_logged(fake_page, services, stocked, caplog, real_delivery):
    view = StoresView(fake_page, services)
    view.refresh()
    fake_page.run_task.side_effect = RuntimeError("An attempt to fetch destroyed session.")  # the window is gone now
    with caplog.at_level(logging.INFO, "bounty_board.ui.background"):
        _details_button(view.control).on_click(None)
    assert any("window already closed" in r.message for r in caplog.records)


def test_details_on_a_real_thread(fake_page, services, stocked, real_threads):
    shown = threading.Event()
    fake_page.run_task.side_effect = lambda task: (run_now(task), shown.set())
    view = StoresView(fake_page, services)
    view.refresh()
    _details_button(view.control).on_click(None)
    assert shown.wait(5) and _players_in(view.control) == ("12", "/ 16")


@pytest.mark.regression
def test_an_unexpected_error_is_logged_and_shown_instead_of_reading_forever(loop_page, services, stocked, caplog):
    """Only ``SourceError`` was caught: any other error ended the thread with the panel saying "Reading…"
    for good."""
    stocked.store_details.pages[1] = KeyError("status")
    with caplog.at_level(logging.ERROR, "bounty_board.ui.views.store_details"):
        view = _stores(loop_page, services)
        _details_button(view.control).on_click(None)
    shown = texts(view.control)
    assert (
        "Couldn't read the event from TCG+: Something went wrong inside the app. The details are in the log." in shown
    )
    assert "Reading the event from TCG+…" not in shown
    assert any(r.exc_info and "details of TCG+ event 1 failed" in r.message for r in caplog.records)


@pytest.mark.regression
def test_only_a_few_pages_are_read_at_once(fake_page, services, stocked, monkeypatch, real_threads):
    """Every open event used to get its own thread at once: many details left open sent that many requests to
    TCG+ together on start."""
    lock, reading, most = threading.Lock(), [0], [0]
    release = threading.Event()
    done = threading.Semaphore(0)
    real = stocked.store_details.details

    def slow(event_id):
        with lock:
            reading[0] += 1
            most[0] = max(most[0], reading[0])
        release.wait(5)
        with lock:
            reading[0] -= 1
        done.release()
        return real(event_id)

    monkeypatch.setattr(stocked.store_details, "details", slow)
    stocked.store_details.pages = {i: store_event_details(i) for i in range(100, 100 + 3 * MAX_READING)}
    services.settings.update(lambda s: setattr(s.view.stores, "open_details", list(stocked.store_details.pages)))
    view = StoresView(fake_page, services)
    view._details.load_open(stocked.store_details.pages)
    deadline = time.monotonic() + 5
    while most[0] < MAX_READING and time.monotonic() < deadline:
        time.sleep(0.01)
    time.sleep(0.1)  # give any extra thread the chance to start reading too
    assert most[0] == MAX_READING
    release.set()
    assert all(done.acquire(timeout=5) for _ in stocked.store_details.pages)


def test_cards_are_rebuilt_only_when_their_details_change(view):
    before = list(view._list.controls)
    _details_button(view.control).on_click(None)
    after = list(view._list.controls)
    assert after[1] is not before[1]  # Dragon Cards' card: its details opened
    assert after[2] is before[2]  # Hobby Port's card: unchanged, reused


def test_store_page_cards_have_details_too(view, stocked):
    view.open_store(30)
    _details_button(view.control).on_click(None)
    assert "Couldn't read the event from TCG+: TCG+ no longer has this page: it may have been removed." in texts(
        view.control
    )


def test_map_store_panel_has_details(loop_page, services, stocked):
    services.settings.update(lambda s: setattr(s.view.map, "stores", True))
    view = MapView(loop_page, services)
    view.refresh()
    view._select_store(7)
    _details_button(view._panel).on_click(None)
    assert _players_in(view._panel) == ("12", "/ 16")
    assert services.settings.current.view.stores.open_details == [1]


def test_details_opened_on_the_stores_tab_show_on_the_map_too(view, loop_page, services, stocked):
    _details_button(view.control).on_click(None)
    services.settings.update(lambda s: setattr(s.view.map, "stores", True))
    map_view = MapView(loop_page, services)
    map_view.refresh()
    map_view._select_store(7)
    assert _players_in(map_view._panel) == ("12", "/ 16")
    assert stocked.store_details.reads == [1, 2]  # the Stores tab's card counts; the Map reads nothing again


@pytest.mark.regression
@needs_windows_fonts
@pytest.mark.parametrize("language", sorted(i18n.LANGUAGES))
def test_every_fact_name_fits_its_column_in_every_language(language):
    """ "Téléphone de la boutique" (fr) used to be wider than the 132 px column and wrap."""
    names = catalog(language)["details"]
    assert max(text_width(language, names[key], 12) for key in FACT_NAMES) <= LABEL_WIDTH


# ---------------------------------------------------------------- players in, on every card


def _badge(control, start):
    """The badge whose text starts with ``start``, as (its text control, its tooltip)."""
    return next(
        (c.content, c.tooltip)
        for c in walk(control)
        if isinstance(c, ft.Container) and isinstance(c.content, ft.Text) and str(c.content.value).startswith(start)
    )


def test_every_upcoming_card_shows_its_players_in_without_details(view, stocked):
    text, tip = _badge(view._list.controls[1], "12 / 16")
    assert text.value == "12 / 16 players" and tip.startswith("Players entered on TCG+ · read ")
    assert not any("16 places" in t for t in texts(view._list.controls[1]))  # instead of the places
    assert text.color == tk.MUTED  # a neutral badge until the event is full
    assert stocked.store_details.reads == [1, 2] and "players in" not in texts(view.control)  # Details closed


def test_a_card_whose_page_fails_keeps_its_places_and_says_why_in_the_tooltip(view, stocked, loop_page, caplog):
    text, tip = _badge(view._list.controls[2], "16 places")  # Hobby Port: no TCG+ page
    assert tip == "Couldn't read the players in: TCG+ no longer has this page: it may have been removed."
    assert not loop_page.show_dialog.called  # no message per card
    assert any("details of TCG+ event 2 failed" in r.message for r in caplog.get_records("setup"))  # read on show


def test_a_full_event_badge_is_red(loop_page, services, stocked):
    stocked.store_details.pages[1] = store_event_details(1, applicants=16, capacity=16, full=True)
    view = _stores(loop_page, services)
    text, _ = _badge(view.control, "16 / 16")
    assert text.color == themes.active().ink("removed")


@pytest.mark.parametrize(("applicants", "shown"), [(1, "1 player"), (7, "7 players")])
def test_hidden_capacity_shows_players_only(loop_page, services, stocked, applicants, shown):
    stocked.store_details.pages[1] = store_event_details(1, applicants=applicants, capacity=None)
    view = _stores(loop_page, services)
    assert _badge(view._list.controls[1], shown)[0].value == shown


def test_past_cancelled_and_removed_events_are_not_read(loop_page, services, stocked, clock):
    stocked.store_source.returns(
        store_event(1),
        store_event(3, store_id=31, store_name="Gone Cards", cancelled=True),
        store_event(4, store_id=32, store_name="Old Cards", starts_at=dt.datetime(2026, 10, 3, 17, tzinfo=dt.UTC)),
    )
    stocked.stores.update()
    stocked.store_source.returns(store_event(1), store_event(3, store_id=31, store_name="Gone Cards", cancelled=True))
    stocked.stores.update()  # event 4 and Hobby Port's event 2 are gone from TCG+
    view = StoresView(loop_page, services)
    view._past.value = True
    view.refresh()
    view._details.load_counts(view._views, services.board.now())
    assert stocked.store_details.reads == [1]


def test_counts_are_read_again_only_after_15_minutes(view, stocked, clock):
    assert stocked.store_details.reads == [1, 2]
    clock.advance(minutes=14)
    view.refresh()
    assert stocked.store_details.reads == [1, 2]
    clock.advance(minutes=2)
    stocked.store_details.pages[1] = store_event_details(1, applicants=13, capacity=16)
    view.refresh()
    assert stocked.store_details.reads == [1, 2, 1, 2]  # the failed one is tried again too
    assert _badge(view._list.controls[1], "13 / 16")[0].value == "13 / 16 players"


def test_opening_details_after_the_count_costs_no_request(view, stocked):
    _details_button(view.control).on_click(None)
    assert _players_in(view.control) == ("12", "/ 16") and stocked.store_details.reads == [1, 2]


def test_a_count_read_rebuilds_only_its_card(loop_page, services, stocked, held_work):
    view = StoresView(loop_page, services)
    view.refresh()
    before = list(view._list.controls)
    assert any("16 places" in t for t in texts(before[1]))  # not read yet: the places
    held_work.pop(0)[1]()  # Dragon Cards' page arrives first
    after = list(view._list.controls)
    assert after[1] is not before[1] and after[2] is before[2]
    assert _badge(after[1], "12 / 16")[0].value == "12 / 16 players"
    held_work.run()


@pytest.mark.regression
def test_only_a_few_card_counts_are_read_at_once(fake_page, services, stocked, monkeypatch, real_threads):
    """Every card shown reads its page: many store events must not send that many requests to TCG+ together."""
    lock, reading, most = threading.Lock(), [0], [0]
    release = threading.Event()
    done = threading.Semaphore(0)
    real = stocked.store_details.details

    def slow(event_id):
        with lock:
            reading[0] += 1
            most[0] = max(most[0], reading[0])
        release.wait(5)
        with lock:
            reading[0] -= 1
        done.release()
        return real(event_id)

    ids = range(100, 100 + 3 * MAX_READING)
    monkeypatch.setattr(stocked.store_details, "details", slow)
    stocked.store_details.pages = {i: store_event_details(i) for i in ids}
    stocked.store_source.returns(*(store_event(i, store_id=i, store_name=f"Store {i}") for i in ids))
    stocked.stores.update()
    StoresView(fake_page, services).refresh()
    deadline = time.monotonic() + 5
    while most[0] < MAX_READING and time.monotonic() < deadline:
        time.sleep(0.01)
    time.sleep(0.1)  # give any extra thread the chance to start reading too
    assert most[0] == MAX_READING
    release.set()
    assert all(done.acquire(timeout=5) for _ in ids)


def test_map_panel_cards_show_players_in(loop_page, services, stocked):
    services.settings.update(lambda s: setattr(s.view.map, "stores", True))
    map_view = MapView(loop_page, services)
    map_view.refresh()
    map_view._select_store(7)
    assert _badge(map_view._panel, "12 / 16")[0].value == "12 / 16 players"
    assert stocked.store_details.reads == [1]  # only the store shown in the panel
