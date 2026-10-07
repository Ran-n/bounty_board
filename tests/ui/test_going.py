#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/07 16:17:43.633573
Revised: 2026/10/07 18:34:27.274068

Who's going: player chips on tournament cards and in the map panel, and the
Tournaments tab's who's going filter (remembered between runs).
"""

import flet as ft
import pytest

from bounty_board.domain.preferences import GOING_ANYONE
from bounty_board.ui.views.map import MapView
from bounty_board.ui.views.regionals import RegionalsView
from tests.ui.conftest import texts, walk

pytestmark = pytest.mark.ui


def going_chips(control) -> dict[str, ft.Chip]:
    """Chips of the who's going rows, by player handle."""
    return {c.label.value: c for c in walk(control) if isinstance(c, ft.Chip) and c.show_checkmark is False}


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


def test_cards_have_no_going_row_without_players(fake_page, services, seeded):
    view = RegionalsView(fake_page, services)
    view.refresh()
    assert going_chips(view.control) == {} and "Going:" not in texts(view.control)


def test_cards_show_a_chip_per_player_by_handle_without_a_flag(fake_page, services, seeded, ana_and_bo):
    view = RegionalsView(fake_page, services)
    view.refresh()
    chips = going_chips(card(view, "Soon"))
    assert set(chips) == {"ana_op", "Bo"} and not any(c.selected for c in chips.values())
    assert "Going:" in texts(card(view, "Soon")) and "Ana" not in texts(card(view, "Soon"))
    assert all(c.leading is None for c in chips.values())
    assert not any(isinstance(c, ft.Image) for c in walk(card(view, "Soon")))
    assert chips["ana_op"].tooltip == "Mark ana_op as going (got a ticket)"


def test_clicking_a_chip_marks_and_unmarks_going_in_place(fake_page, services, seeded, ana_and_bo):
    ana, _ = ana_and_bo
    view = RegionalsView(fake_page, services)
    view.refresh()
    going_chips(card(view, "Soon"))["ana_op"].on_select(None)
    soon = next(v for v in services.board.regionals() if v.regional.organizer == "Soon")
    assert soon.going == {ana.id} and fake_page.update.called
    chip = going_chips(card(view, "Soon"))["ana_op"]
    assert chip.selected and chip.tooltip == "ana_op is going; click if not any more"
    assert not going_chips(card(view, "Later"))["ana_op"].selected  # only that tournament
    chip.on_select(None)
    assert not going_chips(card(view, "Soon"))["ana_op"].selected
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


def test_map_panel_marks_who_is_going(fake_page, services, seeded, ana_and_bo, uow, clock):
    from bounty_board.domain.geo import Coordinates, Place

    with uow() as u:
        u.venues.put("Porto, Portugal", Place(Coordinates(41.15, -8.61), "PT"), clock())
    ana, _ = ana_and_bo
    soon = next(v for v in services.board.regionals() if v.regional.organizer == "Soon")
    view = MapView(fake_page, services)
    view.focus(soon.id)
    view.refresh()
    going_chips(view._panel)["ana_op"].on_select(None)
    assert next(v for v in services.board.regionals() if v.id == soon.id).going == {ana.id}
    assert going_chips(view._panel)["ana_op"].selected
