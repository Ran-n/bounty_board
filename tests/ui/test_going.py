#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/07 16:17:43.633573
Revised: 2026/11/15 21:50:48.113321

Who's going: the read-only line on tournament cards and in the map panel (only
when someone is going), marking players in the strip the Who's going button
opens, and the Tournaments tab's who's going filter (remembered between runs).
"""

import flet as ft
import pytest

from bounty_board.domain.view_state import GOING_ANYONE
from bounty_board.ui.views.map import MapView
from bounty_board.ui.views.regionals import RegionalsView
from tests.ui.conftest import texts, walk

pytestmark = pytest.mark.ui


def going_chips(control) -> dict[str, ft.Chip]:
    """The strip's going chips, by the handle their tooltip names."""
    return {
        c.tooltip.removeprefix("Mark ").split(" ")[0]: c
        for c in walk(control)
        if isinstance(c, ft.Chip) and isinstance(c.label, ft.Text) and c.label.value == "Going"
    }


def going_line(control) -> str | None:
    """The names after "Going:" on a card or panel, or ``None`` when there is no such line."""
    shown = texts(control)
    return shown[shown.index("Going:") + 1] if "Going:" in shown else None


def open_strip(control) -> None:
    button = next(c for c in walk(control) if isinstance(c, ft.TextButton) and c.content == "Who's going")
    button.on_click(None)


def card(view: RegionalsView, organizer: str) -> ft.Control:
    return next(c for c in view._list.controls if any(organizer in t for t in texts(c)))


def organizers(view: RegionalsView) -> list[str]:
    shown = [t for c in view._list.controls for t in texts(c)]
    return [o for o in ("Soon", "Later", "Far") if any(o in t for t in shown)]


@pytest.fixture
def ana_and_bo(services):
    ana, bo = services.players.add(), services.players.add()
    services.players.set_field(ana.id, "first_name", "Ana")
    services.players.set_field(ana.id, "username", "ana_op")
    services.players.set_field(ana.id, "country", "Spain")
    services.players.set_field(bo.id, "first_name", "Bo")  # no username: goes by the name
    return services.players.all()


def show_everything(view: RegionalsView) -> None:
    view._selected = set(view._regions)
    view._render()


def test_cards_have_no_going_line_without_players(fake_page, services, seeded):
    view = RegionalsView(fake_page, services)
    view.refresh()
    assert going_chips(view.control) == {} and going_line(view.control) is None


def test_cards_stay_short_while_nobody_is_going(fake_page, services, seeded, ana_and_bo):
    view = RegionalsView(fake_page, services)
    view.refresh()
    assert going_line(card(view, "Soon")) is None and going_chips(view.control) == {}


def test_many_players_add_nothing_to_a_card_until_they_go(fake_page, services, seeded):
    for i in range(40):
        services.players.set_field(services.players.add().id, "username", f"p{i}")
    view = RegionalsView(fake_page, services)
    view.refresh()
    assert going_line(card(view, "Soon")) is None and going_chips(view.control) == {}
    p7 = next(p for p in services.players.all() if p.handle == "p7")
    view._panels.set_going(
        next(v.id for v in services.board.regionals() if v.regional.organizer == "Soon"), p7.id, True
    )
    assert going_line(card(view, "Soon")) == "p7"


def test_who_is_going_button_opens_the_strip_with_a_going_chip_per_player(fake_page, services, seeded, ana_and_bo):
    view = RegionalsView(fake_page, services)
    view.refresh()
    open_strip(card(view, "Soon"))
    chips = going_chips(card(view, "Soon"))
    assert set(chips) == {"ana_op", "Bo"} and not any(c.selected for c in chips.values())
    assert chips["ana_op"].tooltip == "Mark ana_op as going (got a ticket)"
    assert going_chips(card(view, "Later")) == {}  # only that card's strip
    hide = next(c for c in walk(card(view, "Soon")) if isinstance(c, ft.TextButton) and c.content == "Hide who's going")
    hide.on_click(None)
    assert going_chips(card(view, "Soon")) == {}


def test_marking_in_the_strip_shows_the_going_line_and_unmarking_hides_it(fake_page, services, seeded, ana_and_bo):
    ana, bo = ana_and_bo
    view = RegionalsView(fake_page, services)
    view.refresh()
    open_strip(card(view, "Soon"))
    going_chips(card(view, "Soon"))["Bo"].on_select(None)
    going_chips(card(view, "Soon"))["ana_op"].on_select(None)
    soon = next(v for v in services.board.regionals() if v.regional.organizer == "Soon")
    assert soon.going == {ana.id, bo.id} and fake_page.update.called
    assert going_line(card(view, "Soon")) == "ana_op, Bo"  # saved order, by handle
    chips = going_chips(card(view, "Soon"))  # the strip stays open
    assert chips["ana_op"].selected and chips["ana_op"].tooltip == "ana_op is going; click if not any more"
    assert going_line(card(view, "Later")) is None  # only that tournament
    chips["ana_op"].on_select(None)
    going_chips(card(view, "Soon"))["Bo"].on_select(None)
    assert going_line(card(view, "Soon")) is None
    assert all(not v.going for v in services.board.regionals())


def test_going_filter_lists_players_and_is_off_by_default(fake_page, services, seeded, ana_and_bo):
    view = RegionalsView(fake_page, services)
    view.refresh()
    ana, bo = ana_and_bo
    assert view._going.value == "" and not view._going.disabled
    assert [o.key for o in view._going.options] == ["", GOING_ANYONE, str(ana.id), str(bo.id)]
    assert [o.text for o in view._going.options] == ["All tournaments", "Someone's going", "ana_op", "Bo"]


def test_going_filter_is_greyed_out_without_players(fake_page, services, seeded):
    view = RegionalsView(fake_page, services)
    view.refresh()
    assert view._going.disabled and view._going.tooltip == "Add players in the Players tab to mark who's going"


def test_going_filter_keeps_someones_or_one_players_tournaments_and_is_remembered(
    fake_page, services, seeded, ana_and_bo
):
    ana, bo = ana_and_bo
    view = RegionalsView(fake_page, services)
    view.refresh()
    show_everything(view)
    by_name = {v.regional.organizer: v.id for v in services.board.regionals()}
    services.players.set_going(by_name["Soon"], ana.id, True)
    services.players.set_going(by_name["Far"], bo.id, True)
    view.refresh()
    assert organizers(view) == ["Soon", "Later", "Far"]
    view._going.value = GOING_ANYONE
    view._going.on_select(None)
    assert organizers(view) == ["Soon", "Far"]
    assert services.settings.current.view.regionals.going == GOING_ANYONE
    view._going.value = str(bo.id)
    view._going.on_select(None)
    assert organizers(view) == ["Far"]
    restarted = RegionalsView(fake_page, services)
    restarted.refresh()
    assert restarted._going.value == str(bo.id)


def test_going_filter_on_a_deleted_player_shows_everything(fake_page, services, seeded, ana_and_bo):
    _, bo = ana_and_bo
    services.settings.update(lambda s: setattr(s.view.regionals, "going", str(bo.id)))
    services.players.delete(bo.id)
    view = RegionalsView(fake_page, services)
    view.refresh()
    show_everything(view)
    assert view._going.value == "" and organizers(view) == ["Soon", "Later", "Far"]


def test_map_panel_marks_who_is_going_from_the_strip(fake_page, services, seeded, ana_and_bo, uow, clock):
    from bounty_board.domain.geo import Coordinates, Place

    with uow() as u:
        u.venues.put("Porto, Portugal", Place(Coordinates(41.15, -8.61), "PT"), clock())
    ana, _ = ana_and_bo
    soon = next(v for v in services.board.regionals() if v.regional.organizer == "Soon")
    view = MapView(fake_page, services)
    view.focus(soon.id)
    view.refresh()
    assert going_line(view._panel) is None and going_chips(view._panel) == {}
    open_strip(view._panel)
    going_chips(view._panel)["ana_op"].on_select(None)
    assert next(v for v in services.board.regionals() if v.id == soon.id).going == {ana.id}
    assert going_line(view._panel) == "ana_op"
