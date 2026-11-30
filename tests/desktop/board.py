#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 14:08:43.306203
Revised: 2026/11/30 12:35:47.949849

Where things are in the harness window (window coordinates at 100% scale,
for its fixed 1180x820 size, on the world of ``tests.desktop.world``) and
how to tell what it shows from pixels.

Every place a test clicks is named here, so a layout change is fixed in one
file. Tests check the effect of each click in the data folder
(``tests.desktop.app_data``) as well as on screen, so a click that lands on
the wrong thing fails instead of passing by accident.
"""

import time

from bounty_board.ui.shell import TAB_IDS
from tests.desktop.window import Shot, Window
from tests.desktop.world import BACK_COLOUR, PRIZE_COLOUR, PRODUCT_COLOUR

type Point = tuple[int, int]
type Box = tuple[int, int, int, int]

RAIL_X = 54
RAIL_TOP, RAIL_STEP = 64, 64
"""Centre of the first rail destination, and the distance between destinations."""
RAIL_BLANK = (54, 760)
"""Rail background below the last destination: where the pointer rests between steps."""
TITLE_BAR = (500, 15)
CHECK_NOW = (1045, 64)
HIDE_TO_TRAY = (1138, 64)
"""The ↘ button right of Check now."""
CONTENT: Box = (130, 90, 1160, 800)
"""Everything below the header."""
BADGE: Box = (56, 420, 72, 440)
"""Where the unread count sits on the Alerts destination."""


class Tournaments:
    SEARCH = (370, 116)
    REGION_OCEANIA = (366, 209)
    SHOW_PAST = (166, 256)
    COUNT: Box = (1040, 246, 1100, 268)
    """The numbers of "3 of 3 tournaments"."""
    WHOS_GOING = (407, 443)
    """The first card's buttons: Sydney (October 20)."""
    MAP = (518, 443)
    PRIZES = (607, 443)
    BELOW_FIRST_CARD: Box = (138, 475, 1143, 795)
    """Where an opened panel of the first card spreads to."""
    GOING = (380, 536)
    """The player's "Going" chip in the first card's open "Who's going" panel."""
    GOING_ONCE_MARKED = (380, 556)
    """The same chip once marked: a "Going: <player>" line above the buttons pushes the panel down."""


class Stores:
    SEARCH = (460, 116)
    FAVOURITES_ONLY = (166, 170)
    SHOW_PAST = (333, 170)
    FIRST_STORE = (297, 259)
    """Dragon Cards' name on its event card: opens the store's page."""
    FIRST_MAP = (552, 400)
    FIRST_DETAILS = (440, 400)
    """"Details" (then "Hide details") on Dragon Cards' event card."""
    FIRST_MORE_DETAILS = (300, 587)
    """"More details" (then "Fewer details") in that card's open details."""
    FIRST_CARD: Box = (138, 242, 1143, 795)
    """Dragon Cards' card and what unfolds below its buttons."""
    PAGE_BACK = (172, 126)
    PAGE_FAVOURITE = (258, 245)
    PAGE_MAP = (412, 245)
    LIST: Box = (138, 190, 1143, 650)
    RADIUS_10 = (624, 173)
    RADIUS_150 = (711, 173)
    """Stops on the radius slider (5, 10, 15, 25, 35, 50, 75, 100, 150... km)."""
    RADIUS_RESET = (807, 173)
    BELOW_SECOND_CARD: Box = (138, 690, 1143, 795)
    """Where a third card starts: empty with the two events within 25 km."""
    FIRST_FEE_BADGE = (436, 343)
    FIRST_PLAYERS_BADGE = (502, 343)
    """Inside the "€5 entry" and "12 / 16 players" badges on Dragon Cards' card, clear of their text."""
    SECOND_FEE_BADGE = (442, 583)
    SECOND_PLAYERS_BADGE = (509, 583)
    """The same on Pontevedra Games' card, whose event is full ("32 / 32 players", in the full colour)."""


class AutoEntry:
    """Dragon Cards' card on the Stores tab in the ``world.AUTO_ENTRY_ENV`` world, in English."""

    CHIP = (400, 364)
    """The signed-in player's chip: an alarm until registration opens."""
    CHIP_BOX: Box = (330, 350, 620, 380)
    """Around that chip, wide enough for its armed label (name and opening time)."""
    DETAILS = (428, 406)
    """The card's Details button."""
    EVERY_SATURDAY = (420, 470)
    """"Enter … here every Saturday", first thing in the open Details."""
    RULE_SATURDAY: Box = (472, 440, 544, 471)
    """The first rule's Saturday chip on the Players tab's card (ticked: an accent check mark)."""
    RULE_MONDAY: Box = (165, 440, 226, 471)
    """Its Monday chip, unticked for a Saturday habit."""


class Questionnaire:
    """Dragon Cards' card on the Stores tab in the ``world.QUESTIONNAIRE_ENV`` world, in English."""

    CHIP = (400, 364)
    """The signed-in player's "Register on TCG+" chip."""
    FORM: Box = (210, 345, 1143, 795)
    """Where the questionnaire unfolds in place of the chip row."""
    QUESTION: Box = (210, 400, 1143, 600)
    """The "Question n of 3" line and the question shown under it."""
    PLAYED_NO = (238, 494)
    """"No" on question 1; picking it moves on to question 2."""
    PLAYED_NO_RADIO: Box = (226, 484, 250, 505)
    NEXT = (390, 534)
    """Next, on question 1."""
    BACK = (374, 574)
    """Back to the chips, on question 1."""
    NOTICED_FRIEND = (238, 526)
    """"Friend" on question 2; picking it moves on to question 3, the last."""
    PREVIOUS = (286, 630)
    """Previous, on question 2 (its five choices push it down)."""
    REGISTER_DIMMED: Box = (224, 658, 338, 684)
    """The Register button on question 2, before its choice is picked."""
    REGISTER: Box = (224, 538, 338, 566)
    """The Register button on question 3: lit once both choice questions are answered."""


class Events:
    SEARCH = (474, 112)
    ORDER = (905, 112)
    SHOW_REMOVED = (1030, 112)
    REGIONAL = (265, 158)
    """The second level chip: the test world's pages are a Regional and a Fest (Major)."""
    LIST: Box = (138, 185, 1156, 320)
    """The group title and the first row of cards, under the level chips."""
    GROUP_TITLE: Box = (138, 185, 500, 202)
    """The first group's title alone ("NO DATE · 2", "RECENTLY PUBLISHED · 2"): a change of one line of small
    text is too few pixels to tell over the whole list."""


class Products:
    SEARCH = (380, 112)
    ORDER = (722, 112)
    UPCOMING = (852, 112)
    CHECK = (1072, 112)
    DECKS = (368, 158)
    FIRST_CARD = (303, 360)
    PAGE_BACK = (157, 111)
    BIG_PICTURE: Box = (140, 145, 548, 560)
    """The big picture on a product's page."""
    BIG_PICTURE_CENTRE = (344, 352)
    """A point on the big picture: a click there enlarges it, and a click on the enlarged one makes it small."""
    PICTURE_PREVIOUS = (165, 353)
    PICTURE_NEXT = (522, 353)
    """‹ and › on the big picture's edges, on a page with several pictures."""
    LIST: Box = (138, 230, 1143, 795)


class Map:
    STORE_EVENTS = (201, 108)
    REGION_OCEANIA = (366, 190)
    ZOOM_IN = (1123, 272)
    ZOOM_OUT = (1123, 312)
    SHOW_ALL = (1123, 352)
    BORDEAUX_PIN = (360, 302)
    """The label of Bordeaux's tournament pin on the opening view."""
    PANEL_CLOSE = (1121, 274)
    HOME_CLUSTER = (340, 322)
    """The label of the pin the venues around home share on the opening view, with store events on: a click zooms
    in on them."""
    DRAGON_CARDS_PIN = (720, 371)
    """The label of Dragon Cards' store pin once zoomed in on home."""
    STORE_DETAILS = (1018, 538)
    """"Details" (then "Hide details") of the first event in Dragon Cards' store panel."""
    BELOW_STORE_DETAILS: Box = (800, 560, 1156, 795)
    """Where that event's details unfold."""
    MAP: Box = (138, 240, 1100, 795)
    PANEL: Box = (800, 240, 1156, 795)
    """Where the side panel of a focused or picked pin opens."""


class Players:
    ADD = (205, 108)
    FIRST_NAME = (271, 223)
    SECOND_MORE = (1106, 482)
    """The ⋮ button at the end of the second card's header."""
    DELETE_ITEM = (1040, 494)
    """"Delete player…" in the second card's open ⋮ menu."""
    CONFIRM_DELETE = (1008, 480)
    KEEP = (1098, 480)
    """The second card's "Delete <name>? Delete / Keep" question."""
    SECOND_CARD: Box = (138, 444, 1143, 745)


class Alerts:
    MARK_ALL_READ = (204, 108)
    SEND_TEST = (380, 108)
    LIST: Box = (138, 130, 1143, 400)


class Settings:
    """Positions with the tab scrolled to the top (``*_TOP``), as far down as it goes (the System and Updates
    ones), or ``ABOVE_UPDATES`` up from there (language and themes)."""

    HOME_CLEAR_TOP = (622, 179)
    HOME_PICK_TOP = (743, 179)
    NORTH_AMERICA_TOP = (424, 348)
    STORE_LOOKUP_TOP = (183, 554)
    ABOVE_UPDATES = 242
    """The Updates section's height plus the gap above it: scrolled to the end and up this much, the Appearance
    section is where the end of the tab was before Updates came after System."""
    LANGUAGE = (284, 196)
    SPANISH = (229, 349)
    """In the open language menu."""
    GRUVBOX_LIGHT = (599, 231)
    DRACULA = (599, 319)
    TRAY_SWITCH = (183, 256)
    LOGON_SWITCH = (183, 306)
    DEBUG_LOG_SWITCH = (183, 456)
    OPEN_LOGS = (237, 502)
    SAVE_DIAGNOSTICS = (408, 502)
    UPDATES_SWITCH = (183, 640)
    UPDATES_RESULT: Box = (150, 700, 600, 716)
    """The line saying what the last check found."""
    PRIMARY = (230, 790)
    """Install / Downloading / Restart to update, on its own row; only in the packaged (``INSTALL_ENV``) world,
    where it pushes the result line and the buttons below it down."""
    SKIP = (534, 744)


def rail_point(tab: str) -> Point:
    return RAIL_X, RAIL_TOP + RAIL_STEP * TAB_IDS.index(tab)


def rest(window: Window) -> None:
    """Rest the pointer on blank rail, away from anything with a hover effect or tooltip."""
    window.move(*RAIL_BLANK)


def go(window: Window, tab: str) -> None:
    """Open ``tab`` from the rail and wait for it to draw."""
    window.click(*rail_point(tab))
    rest(window)
    window.shot(settle=0.8)


def selected_tab(window: Window, shot: Shot) -> str:
    """The rail destination drawn as selected: its icon sits on a tinted pill, the others on the rail's colour."""
    rail = background(window, shot)

    def tint(tab: str) -> int:
        x, y = rail_point(tab)
        return shot.count(window.box(x - 26, y - 22, x - 14, y - 8), lambda c: _differs(c, rail))

    return max(TAB_IDS, key=tint)


def has_badge(window: Window, shot: Shot) -> bool:
    """Whether the Alerts destination carries the red unread count."""
    return shot.count(window.box(*BADGE), is_red) > 10


def changed(window: Window, before: Shot, after: Shot, box: Box = CONTENT) -> float:
    """Percentage of ``box`` drawn differently in the two shots."""
    return after.changed_share(before, window.box(*box))


def settled(window: Window, timeout: float = 6.0, box: Box = CONTENT) -> Shot:
    """A shot once ``box`` stops changing between two shots in a row.

    A click while a wheel scroll is still running only stops the scroll (Flutter ignores taps on a moving list),
    so real input waits for the page to stand still first."""
    deadline = time.monotonic() + timeout
    last = window.shot(settle=0.3)
    while True:
        now = window.shot(settle=0.3)
        if changed(window, last, now, box) == 0:
            return now
        if time.monotonic() > deadline:
            raise AssertionError(f"the page was still moving after {timeout:.0f}s")
        last = now


def background(window: Window, shot: Shot) -> tuple[int, int, int]:
    """The page's background colour (rail, below the last destination)."""
    return shot.pixel(*window.point(*RAIL_BLANK))


def is_red(c: tuple[int, int, int]) -> bool:
    r, g, b = c
    return r > 180 and g < 90 and b < 90


def is_accent(c: tuple[int, int, int]) -> bool:
    """The theme's yellow accent, as a lit filled button is drawn in (250, 189, 47)."""
    r, g, b = c
    return r > 220 and 150 < g < 220 and b < 90


def is_prize_picture(c: tuple[int, int, int]) -> bool:
    return _near(c, PRIZE_COLOUR)


def is_product_picture(c: tuple[int, int, int]) -> bool:
    return _near(c, PRODUCT_COLOUR)


def is_back_picture(c: tuple[int, int, int]) -> bool:
    """The starter deck's second picture."""
    return _near(c, BACK_COLOUR)


def _near(c: tuple[int, int, int], colour: tuple[int, int, int]) -> bool:
    return all(abs(a - b) < 12 for a, b in zip(c, colour, strict=True))


def _differs(a: tuple[int, int, int], b: tuple[int, int, int]) -> bool:
    return sum(abs(x - y) for x, y in zip(a, b, strict=True)) > 30
