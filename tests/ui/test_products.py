#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 14:51:28.405174
Revised: 2026/11/15 00:18:44.957719

Products tab: same-size tiles, both orders, filters that are remembered, NEW
and CHANGED, and a product's own page with its details, pictures and history.
"""

import datetime as dt
import threading
from dataclasses import replace
from types import SimpleNamespace

import flet as ft
import pytest

from bounty_board.domain.products import ProductDetails
from bounty_board.ui import toolkit as tk
from bounty_board.ui.shell import TAB_IDS, Shell
from bounty_board.ui.views.chip_filter import ALL
from bounty_board.ui.views.products import PICTURE_HEIGHT, TILE_HEIGHT, ProductsView
from tests.fakes import product
from tests.ui.conftest import run_now, texts, walk

pytestmark = pytest.mark.ui

OP18 = product()
EB05 = product(link="https://example.test/products/eb05.html", title="EXTRA BOOSTER [EB-05]", release_date=None)
ST36 = product(
    link="https://example.test/products/st36.html",
    title="STARTER DECK -YELLOW Kid- [ST-36]",
    category="decks",
    release_date=dt.date(2026, 7, 31),
    price="USD $11.99",
)
SLEEVE = product(
    link="https://example.test/products/sleeve042.html",
    title="OFFICIAL CARD SLEEVES 16",
    category="others",
    release_date=dt.date(2026, 8, 28),
    price="USD $10.00",
    tags=("Official Shops Exclusive",),
)


@pytest.fixture
def listed(wired, clock):
    """Three products read first (quietly), then a fourth one and a changed release date."""
    wired.product_source.result = [OP18, ST36, SLEEVE]
    wired.products.update()
    clock.advance(hours=6)
    wired.product_source.result = [replace(OP18, release_date=dt.date(2026, 12, 4)), EB05, ST36, SLEEVE]
    wired.products.update()
    return wired


def titles(view) -> list[str]:
    known = {OP18.title, EB05.title, ST36.title, SLEEVE.title}
    return [text for text in texts(view.control) if text in known]


def button(view, label: str) -> ft.TextButton:
    return next(c for c in walk(view.control) if isinstance(c, ft.TextButton) and c.content == label)


def test_empty_list_says_how_to_read_it_and_stays_bounded(fake_page, services):
    view = ProductsView(fake_page, services)
    view.refresh()
    shown = texts(view.control)
    assert any(text.startswith("No products yet. Click Check products") for text in shown)
    assert "The product list hasn't been read yet." in shown
    (holder,) = view._list.controls
    assert isinstance(holder, ft.ResponsiveRow)


@pytest.mark.parametrize("filled", [False, True])
def test_no_wrapping_row_holds_an_expanding_control(fake_page, services, request, filled):
    """Flutter can't lay out an expanding child inside a wrapping row: the window drew the tab as a grey box."""
    if filled:
        request.getfixturevalue("listed")
    view = ProductsView(fake_page, services)
    view.refresh()
    bad = [
        child
        for row in walk(view.control)
        if isinstance(row, ft.Row) and row.wrap
        for child in row.controls
        if getattr(child, "expand", None)
    ]
    assert bad == []


def test_coming_soon_first_then_out_now_newest_first(fake_page, services, listed):
    view = ProductsView(fake_page, services)
    view.refresh()
    shown = texts(view.control)
    assert "COMING SOON · 2" in shown and "OUT NOW · 2" in shown and "4 products" in shown
    assert titles(view) == [OP18.title, EB05.title, SLEEVE.title, ST36.title]
    assert "Out 04 Dec 2026" in shown and "Release date not announced" in shown and "Released 31 Jul 2026" in shown
    assert "USD $11.99" in shown and "Official Shops Exclusive" in shown and "Decks" in shown


def test_a_render_keeps_the_grids_and_tiles_so_they_are_not_sent_again(fake_page, services, listed):
    view = ProductsView(fake_page, services)
    view.refresh()
    grids = [c for c in view._list.controls if isinstance(c, ft.ResponsiveRow)]
    tiles = [tile for grid in grids for tile in grid.controls]
    view._changed(None)
    again = [c for c in view._list.controls if isinstance(c, ft.ResponsiveRow)]
    assert [id(g) for g in again] == [id(g) for g in grids]
    assert [id(tile) for grid in again for tile in grid.controls] == [id(tile) for tile in tiles]


def test_new_and_changed_badges(fake_page, services, listed):
    view = ProductsView(fake_page, services)
    view.refresh()
    shown = texts(view.control)
    assert shown.count("NEW") == 1  # EB-05 only: the first read is not news
    assert shown.count("CHANGED") == 1


def test_search_finds_titles_tags_and_categories(fake_page, services, listed):
    view = ProductsView(fake_page, services)
    view.refresh()
    view._search.value = "shops exclusive"
    view._changed(None)
    assert titles(view) == [SLEEVE.title] and "1 of 4 products" in texts(view.control)
    view._search.value = "decks"
    view._changed(None)
    assert titles(view) == [ST36.title]
    view._search.value = "nothing like this"
    view._changed(None)
    assert "No products match these filters." in texts(view.control)


def test_category_chips_filter_and_are_remembered(fake_page, services, listed, settings):
    view = ProductsView(fake_page, services)
    view.refresh()
    assert [c.label for c in view._categories.control.controls] == ["All", "Boosters", "Decks", "Other"]
    view._categories.toggle(ALL)
    view._categories.toggle("decks")
    assert titles(view) == [ST36.title]
    assert settings.current.view.products.categories == ["decks"]
    again = ProductsView(fake_page, services)
    again.refresh()
    assert titles(again) == [ST36.title]


def test_upcoming_only_is_remembered(fake_page, services, listed, settings):
    view = ProductsView(fake_page, services)
    view.refresh()
    view._upcoming.value = True
    view._toggled(None)
    assert titles(view) == [OP18.title, EB05.title] and "OUT NOW" not in " ".join(texts(view.control))
    assert settings.current.view.products.upcoming_only
    again = ProductsView(fake_page, services)
    again.refresh()
    assert titles(again) == [OP18.title, EB05.title]


def test_search_is_saved_with_the_other_filters(fake_page, services, listed, settings):
    view = ProductsView(fake_page, services)
    view.refresh()
    view._search.value = "sleeves"
    view._save()
    assert settings.current.view.products.query == "sleeves"
    assert ProductsView(fake_page, services)._search.value == "sleeves"


def tiles(view) -> list[ft.Container]:
    return [c for row in walk(view.control) if isinstance(row, ft.ResponsiveRow) for c in row.controls if c.height]


def test_every_tile_has_the_same_height_and_a_big_picture(fake_page, services, listed):
    view = ProductsView(fake_page, services)
    view.refresh()
    shown = tiles(view)
    assert len(shown) == 4 and {c.height for c in shown} == {TILE_HEIGHT}
    pictures = [c for c in walk(view.control) if isinstance(c, ft.Container) and isinstance(c.content, ft.Image)]
    assert {c.height for c in pictures} == {PICTURE_HEIGHT}
    titled = [c for c in walk(view.control) if isinstance(c, ft.Text) and c.value in {OP18.title, EB05.title}]
    assert all(t.max_lines == 2 for t in titled)


def test_recently_announced_order_is_remembered(fake_page, services, listed, settings):
    view = ProductsView(fake_page, services)
    view.refresh()
    assert view._order.control.content == "Coming soon first"
    assert view._order.control.tooltip == "Click to order by: Recently announced"
    view._order.switch()
    assert (
        view._order.control.content == "Recently announced"
        and view._order.control.tooltip == "Click to order by: Coming soon first"
    )
    shown = texts(view.control)
    assert "RECENTLY ANNOUNCED · 4" in shown and "COMING SOON · 2" not in shown
    assert titles(view) == [EB05.title, OP18.title, ST36.title, SLEEVE.title]  # newest first, then site order
    assert settings.current.view.products.order == "announced"
    again = ProductsView(fake_page, services)
    again.refresh()
    assert titles(again) == [EB05.title, OP18.title, ST36.title, SLEEVE.title]


def test_an_old_product_found_later_is_not_ranked_as_announced(fake_page, services, listed, clock):
    """An old product a later read finds (the site re-listed it, an earlier read missed it) isn't news."""
    old = product(link="https://example.test/products/op06.html", title="OP-06", release_date=dt.date(2024, 3, 15))
    clock.advance(hours=6)
    listed.product_source.result = [*listed.product_source.result, old]
    listed.products.update()
    view = ProductsView(fake_page, services)
    view.refresh()
    view._order.switch()
    shown = [
        text for text in texts(view.control) if text in {OP18.title, EB05.title, ST36.title, SLEEVE.title, "OP-06"}
    ]
    assert shown == [EB05.title, OP18.title, ST36.title, SLEEVE.title, "OP-06"]


def test_upcoming_only_still_applies_in_announced_order(fake_page, services, listed):
    view = ProductsView(fake_page, services)
    view.refresh()
    view._order.switch()
    view._upcoming.value = True
    view._toggled(None)
    assert titles(view) == [EB05.title, OP18.title]


def open_tile(view, title: str) -> None:
    next(c for c in tiles(view) if c.tooltip == title).on_click(None)


def test_clicking_a_tile_opens_its_page_with_details_and_pictures(fake_page, services, listed):
    pictures = ("https://img.test/box.webp", "https://img.test/cards.webp")
    listed.product_source.details[OP18.link] = ProductDetails(
        lead=("The 18th Booster Pack!",),
        facts=(("Contents", "127+1 types in total"),),
        notes=("*The illustration may differ.",),
        pictures=pictures,
    )
    listed.products.details(OP18.link)  # already read this session: no wait
    view = ProductsView(fake_page, services)
    view.refresh()
    open_tile(view, OP18.title)
    shown = texts(view.control)
    assert not view._filters.visible
    assert "The 18th Booster Pack!" in shown and "CONTENTS" in shown and "127+1 types in total" in shown
    assert "*The illustration may differ." in shown and "Out 04 Dec 2026" in shown
    assert any("Release date: 20 Nov 2026 → 04 Dec 2026" in text for text in shown)  # the history
    images = [c.src for c in walk(view.control) if isinstance(c, ft.Image)]
    assert (
        set(pictures) <= set(images) and OP18.image not in images
    )  # the page's own pictures, the list's copy left out


def test_a_thumbnail_shows_its_picture_big_and_the_big_one_enlarges_in_place(fake_page, services, listed):
    listed.product_source.details[OP18.link] = ProductDetails(
        pictures=("https://img.test/box.webp", "https://img.test/cards.webp")
    )
    listed.products.details(OP18.link)
    view = ProductsView(fake_page, services)
    view.refresh()
    open_tile(view, OP18.title)
    thumb = next(
        c
        for c in walk(view.control)
        if isinstance(c, ft.OutlinedButton)
        and isinstance(c.content, ft.Container)
        and c.content.width == 64
        and c.content.content.src == "https://img.test/cards.webp"
    )
    thumb.on_click(None)
    big = _big(view.control)
    assert big.content.src == "https://img.test/cards.webp"
    _big_button(view.control).on_click(None)
    assert _enlarged(view.control).src == "https://img.test/cards.webp"
    fake_page.show_dialog.assert_not_called()


def test_a_page_without_pictures_shows_the_list_picture_alone(fake_page, services, listed):
    listed.products.details(EB05.link)  # an empty page
    view = ProductsView(fake_page, services)
    view.refresh()
    open_tile(view, EB05.title)
    assert [c.src for c in walk(view.control) if isinstance(c, ft.Image)] == [EB05.image]


def test_the_open_product_is_remembered_and_the_arrow_comes_back(fake_page, services, listed, settings):
    listed.products.details(EB05.link)
    view = ProductsView(fake_page, services)
    view.refresh()
    open_tile(view, EB05.title)
    assert settings.current.view.products.open_product is not None
    again = ProductsView(fake_page, services)
    again.refresh()
    assert not again._filters.visible
    next(c for c in walk(again.control) if isinstance(c, ft.IconButton) and c.icon == ft.Icons.ARROW_BACK).on_click(
        None
    )
    assert again._filters.visible and settings.current.view.products.open_product is None
    assert len(tiles(again)) == 4


def test_a_product_page_is_read_in_the_background(fake_page, services, listed, real_threads):
    import threading

    listed.product_source.details[ST36.link] = ProductDetails(facts=(("Rarities", "Leader Card x 1"),))
    fake_page.run_task.side_effect = run_now
    view = ProductsView(fake_page, services)
    view.refresh()
    open_tile(view, ST36.title)  # the read is on its own thread: it may finish before this line is reached
    for thread in threading.enumerate():
        if thread.name.startswith("bounty-board-product-"):
            thread.join(timeout=5)
    assert "Leader Card x 1" in texts(view.control)
    assert listed.product_source.pages_read == [ST36.link]


def test_an_unreadable_product_page_says_why_and_is_tried_again(fake_page, services, listed, held_work):
    from bounty_board.application.ports.site import SourceError

    listed.product_source.details[SLEEVE.link] = SourceError("page down")
    view = ProductsView(fake_page, services)
    view.refresh()
    view._failed[SLEEVE.link] = "page down"  # as the background read leaves it
    view.open_product(next(v.id for v in view._products if v.product.link == SLEEVE.link))
    assert SLEEVE.link not in view._failed  # opening again tries again


def test_a_product_no_longer_listed_goes_back_to_the_list(fake_page, services, listed, settings):
    settings.update(lambda s: setattr(s.view.products, "open_product", 999))
    view = ProductsView(fake_page, services)
    view.refresh()
    assert view._filters.visible and len(tiles(view)) == 4


def test_release_day_shows_today(fake_page, services, wired, clock):
    wired.product_source.result = [product(release_date=dt.date(2026, 10, 4))]
    wired.products.update()
    view = ProductsView(fake_page, services)
    view.refresh()
    shown = texts(view.control)
    assert "TODAY" in shown and "OUT NOW · 1" in shown


def test_cards_are_reused_between_renders(fake_page, services, listed):
    view = ProductsView(fake_page, services)
    view.refresh()
    before = [c for c in walk(view.control) if isinstance(c, ft.ResponsiveRow)]
    first_cards = [card for row in before for card in row.controls]
    view.refresh()
    after = [card for row in walk(view.control) if isinstance(row, ft.ResponsiveRow) for card in row.controls]
    assert all(a is b for a, b in zip(first_cards, after, strict=True))


def test_shell_has_a_products_tab(fake_page, services):
    shell = Shell(fake_page, services)
    assert "products" in TAB_IDS
    assert shell._rail.destinations[TAB_IDS.index("products")].label == "Products"


def test_check_products_reads_the_list_on_its_own(fake_page, services, wired):
    view = ProductsView(fake_page, services)
    view.refresh()
    wired.product_source.result = [OP18]
    view.check_now()
    assert view._check.disabled and "Reading the product list…" in texts(view.control)
    wired.scheduler.run_once()  # the worker thread's next turn
    assert wired.product_source.reads == 1 and not wired.scheduler.checking_products
    view.refresh()
    shown = texts(view.control)
    assert OP18.title in shown and "Product list read just now" in shown and not view._check.disabled


def test_a_failed_read_says_why(fake_page, services, wired):
    from bounty_board.application.ports.site import SourceError

    wired.product_source.result = SourceError("products down")
    wired.products.update()
    view = ProductsView(fake_page, services)
    view.refresh()
    assert (
        "Couldn't read the product list: Couldn't reach the One Piece site. Check the internet connection and try "
        "again in a while." in texts(view.control)
    )


def test_tiles_show_the_saved_picture_once_there_is_one(fake_page, services, listed):
    view = ProductsView(fake_page, services)
    view.refresh()
    assert OP18.image in [c.src for c in walk(view.control) if isinstance(c, ft.Image)]
    listed.product_pictures.save([OP18.image])
    view.refresh()
    sources = [c.src for c in walk(view.control) if isinstance(c, ft.Image)]
    assert listed.product_picture_files.local_path(OP18.image) in sources and OP18.image not in sources


def test_an_opened_page_s_pictures_are_saved(fake_page, services, listed, real_threads):
    import threading

    pictures = ("https://img.test/box.webp", "https://img.test/cards.webp")
    listed.product_source.details[ST36.link] = ProductDetails(pictures=pictures)
    fake_page.run_task.side_effect = run_now
    view = ProductsView(fake_page, services)
    view.refresh()
    open_tile(view, ST36.title)
    for thread in threading.enumerate():
        if thread.name.startswith("bounty-board-product-"):
            thread.join(timeout=5)
    assert set(pictures) <= set(listed.product_picture_files.saved)


def test_the_order_button_switches_back(fake_page, services, listed, settings):
    view = ProductsView(fake_page, services)
    view.refresh()
    view._order.switch()
    view._order.switch()
    assert settings.current.view.products.order == "coming_soon" and "COMING SOON · 2" in texts(view.control)


@pytest.mark.regression
def test_an_unexpected_error_reading_a_product_page_is_logged_and_shown(
    fake_page, services, listed, caplog, real_threads
):
    """Only ``SourceError`` was caught: any other error ended the thread with "Reading the product page…" for
    good."""
    import threading

    listed.product_source.details[ST36.link] = KeyError("facts")
    fake_page.run_task.side_effect = run_now
    view = ProductsView(fake_page, services)
    view.refresh()
    with caplog.at_level("ERROR", "bounty_board.ui.views.products"):
        open_tile(view, ST36.title)
        for thread in threading.enumerate():
            if thread.name.startswith("bounty-board-product-"):
                thread.join(timeout=5)
    assert (
        view._failed[ST36.link] == "Something went wrong inside the app. The details are in the log."
        and ST36.link not in view._loading
    )
    assert "Reading the product page…" not in texts(view.control)
    assert any(r.exc_info for r in caplog.records)


NO_PICTURE = replace(product(link="https://example.test/products/plain.html", title="PLAIN BOX"), image="")


def _listed_without_a_picture(wired):
    wired.product_source.result = [NO_PICTURE]
    wired.products.update()


def test_a_product_without_any_picture_shows_a_placeholder_icon_in_the_list_and_on_its_page(fake_page, services, wired):
    _listed_without_a_picture(wired)
    wired.products.details(NO_PICTURE.link)
    view = ProductsView(fake_page, services)
    view.refresh()
    assert [c.icon for c in walk(view.control) if isinstance(c, ft.Icon)].count(ft.Icons.INVENTORY_2_OUTLINED) == 1
    open_tile(view, NO_PICTURE.title)
    assert any(isinstance(c, ft.Icon) and c.size == 64 for c in walk(view.control))
    assert not [c for c in walk(view.control) if isinstance(c, ft.Image)]


def test_reopening_the_open_product_keeps_the_picked_picture(fake_page, services, listed):
    listed.products.details(EB05.link)
    view = ProductsView(fake_page, services)
    view.refresh()
    product_id = next(v.id for v in view._products if v.product.link == EB05.link)
    view.open_product(product_id)
    view._picked = "https://img.test/cards.webp"
    view.open_product(product_id)
    assert view._picked == "https://img.test/cards.webp"
    view.open_product(None)
    assert view._picked == ""


def test_a_page_read_for_a_product_no_longer_open_is_not_drawn(fake_page, services, listed):
    fake_page.run_task.side_effect = run_now
    view = ProductsView(fake_page, services)
    view.refresh()
    drawn = []
    view._render = lambda: drawn.append(True)
    view._loading.add(ST36.link)
    view._details_read(999, ST36.link, (), None)  # the page read for another product than the one open (none)
    assert drawn == [] and ST36.link not in view._loading


def test_a_page_read_after_the_window_closed_is_logged_and_its_pictures_not_saved(
    fake_page, services, listed, caplog, real_threads
):
    listed.product_source.details[ST36.link] = ProductDetails(pictures=("https://img.test/box.webp",))
    fake_page.run_task.side_effect = RuntimeError("destroyed session")
    view = ProductsView(fake_page, services)
    view.refresh()
    with caplog.at_level("INFO", "bounty_board.ui.background"):
        view._read_details(1, ST36.link)
        for thread in threading.enumerate():
            if thread.name.startswith("bounty-board-product-"):
                thread.join(timeout=5)
    assert "window already closed" in caplog.text
    assert services.product_pictures.image("https://img.test/box.webp") == "https://img.test/box.webp"


# ---------------------------------------------------------------- going round a product's pictures

THREE = ("https://img.test/box.webp", "https://img.test/cards.webp", "https://img.test/back.webp")


@pytest.fixture
def pictured(fake_page, services, listed):
    """OP18's page open, its own page (already read) holding ``THREE``."""
    listed.product_source.details[OP18.link] = ProductDetails(pictures=THREE)
    listed.products.details(OP18.link)
    view = ProductsView(fake_page, services)
    view.refresh()
    open_tile(view, OP18.title)
    return view


def _big(control):
    return next(c for c in walk(control) if isinstance(c, ft.Container) and c.height == 420)


def _big_button(control):
    """The big picture as the button a click enlarges it through."""
    return next(
        c
        for c in walk(control)
        if isinstance(c, ft.OutlinedButton) and isinstance(c.content, ft.Container) and c.content.height == 420
    )


def _arrow(control, forward: bool):
    icon = ft.Icons.CHEVRON_RIGHT if forward else ft.Icons.CHEVRON_LEFT
    return next((c for c in walk(control) if isinstance(c, ft.IconButton) and c.icon == icon), None)


def _key(view, key: str, **held: bool) -> bool:
    modifiers = {"ctrl": False, "alt": False, "shift": False, "meta": False} | held
    return view.on_key(SimpleNamespace(key=key, **modifiers))


def _highlighted(control) -> str:
    """The thumbnail drawn with the thick border: the picture shown big."""
    return next(
        c.content.src
        for c in walk(control)
        if isinstance(c, ft.Container) and c.width == 64 and c.border.top.width == 2
    )


def test_a_page_with_several_pictures_has_next_previous_and_a_counter(pictured):
    assert _arrow(pictured.control, False).tooltip == "Previous picture"
    assert _arrow(pictured.control, True).tooltip == "Next picture"
    assert "1 / 3" in texts(pictured.control)


def test_next_and_previous_go_round(pictured):
    _arrow(pictured.control, True).on_click(None)
    assert _big(pictured.control).content.src == THREE[1] and "2 / 3" in texts(pictured.control)
    assert _highlighted(pictured.control) == THREE[1]
    _arrow(pictured.control, True).on_click(None)
    _arrow(pictured.control, True).on_click(None)
    assert _big(pictured.control).content.src == THREE[0]  # from the last back to the first
    _arrow(pictured.control, False).on_click(None)
    assert _big(pictured.control).content.src == THREE[2] and "3 / 3" in texts(pictured.control)


def test_moving_saves_the_picked_picture(pictured, settings):
    _arrow(pictured.control, True).on_click(None)
    assert settings.current.view.products.picked_picture == THREE[1]


def test_one_picture_has_no_navigation(fake_page, services, listed):
    listed.products.details(EB05.link)  # an empty page: the list's picture alone
    view = ProductsView(fake_page, services)
    view.refresh()
    open_tile(view, EB05.title)
    assert _arrow(view.control, True) is None and _arrow(view.control, False) is None
    assert "1 / 1" not in texts(view.control)
    assert _key(view, "Arrow Right") is False


def test_the_arrows_appear_once_the_page_is_read(fake_page, services, listed, held_work):
    fake_page.run_task.side_effect = run_now
    listed.product_source.details[OP18.link] = ProductDetails(pictures=THREE)
    view = ProductsView(fake_page, services)
    view.refresh()
    open_tile(view, OP18.title)
    assert _arrow(view.control, True) is None  # the list's picture only, while the page is read
    held_work.run()
    assert _arrow(view.control, True) is not None and "1 / 3" in texts(view.control)


def test_arrow_keys_move_the_picture(pictured):
    assert _key(pictured, "Arrow Right") is True
    assert _big(pictured.control).content.src == THREE[1]
    assert _key(pictured, "Arrow Left") is True and _key(pictured, "Arrow Left") is True
    assert _big(pictured.control).content.src == THREE[2]


@pytest.mark.parametrize("held", ["ctrl", "alt", "shift", "meta"])
def test_arrow_keys_with_a_modifier_are_ignored(pictured, held):
    assert _key(pictured, "Arrow Right", **{held: True}) is False
    assert _big(pictured.control).content.src == THREE[0]


@pytest.mark.parametrize("key", ["Arrow Up", "Arrow Down", "Enter", "A"])
def test_other_keys_are_left_alone(pictured, key):
    assert _key(pictured, key) is False


def test_arrow_keys_do_nothing_on_the_list(fake_page, services, listed):
    view = ProductsView(fake_page, services)
    view.refresh()
    assert _key(view, "Arrow Right") is False


def _enlarged(control):
    """The picture shown enlarged in place (its frame says "Show smaller"), as the ``ft.Image``, or ``None``."""
    frame = next((c for c in walk(control) if isinstance(c, ft.Container) and c.tooltip == "Show smaller"), None)
    return frame.content if frame is not None else None


def test_the_big_picture_enlarges_in_place_with_next_previous_and_a_counter(pictured, fake_page):
    _arrow(pictured.control, True).on_click(None)
    _big_button(pictured.control).on_click(None)
    image = _enlarged(pictured.control)
    assert image.src == THREE[1] and image.semantics_label == f"Product picture of {OP18.title}"
    assert "2 / 3" in texts(pictured.control)
    assert _arrow(pictured.control, True) is not None and _arrow(pictured.control, False) is not None
    fake_page.show_dialog.assert_not_called()  # no modal dialogs


def test_moving_in_the_enlarged_picture_moves_the_page_too(pictured, settings):
    _big_button(pictured.control).on_click(None)
    _arrow(pictured.control, True).on_click(None)
    assert _enlarged(pictured.control).src == THREE[1] and "2 / 3" in texts(pictured.control)
    assert _highlighted(pictured.control) == THREE[1]
    assert settings.current.view.products.picked_picture == THREE[1]


def test_closing_the_enlarged_picture_leaves_the_last_one_looked_at(pictured, fake_page):
    _big_button(pictured.control).on_click(None)
    _key(pictured, "Arrow Right")
    close = next(c for c in walk(pictured.control) if isinstance(c, ft.IconButton) and c.icon == ft.Icons.CLOSE)
    close.on_click(None)
    assert _enlarged(pictured.control) is None
    assert _big(pictured.control).content.src == THREE[1]
    fake_page.show_dialog.assert_not_called()


def test_keys_move_the_enlarged_picture_once(pictured):
    _big_button(pictured.control).on_click(None)
    assert _key(pictured, "Arrow Right") is True
    assert _enlarged(pictured.control).src == THREE[1]  # one step, not two


def test_a_zoom_click_after_the_product_closed_does_nothing(pictured):
    click = _big_button(pictured.control).on_click
    pictured.open_product(None)  # e.g. Back, the click on the old page arriving after it
    click(None)
    assert _enlarged(pictured.control) is None and not pictured._zoomed


def test_open_in_browser_opens_the_picture_shown(pictured, monkeypatch):
    opened: list[str] = []
    monkeypatch.setattr(tk, "open_url", lambda page, browsers, url: opened.append(url))
    _big_button(pictured.control).on_click(None)
    _arrow(pictured.control, False).on_click(None)
    next(c for c in walk(pictured.control) if isinstance(c, ft.TextButton) and c.content == "Open in browser").on_click(
        None
    )
    assert opened == [THREE[2]]


def test_the_shell_hands_keys_to_the_tab_shown_only(fake_page, services, monkeypatch):
    taken: list[str] = []
    monkeypatch.setattr(ProductsView, "on_key", lambda self, e: taken.append(e.key) or True)
    shell = Shell(fake_page, services)
    shell.start()
    assert fake_page.on_keyboard_event == shell._on_key  # the page's one keyboard handler
    fake_page.on_keyboard_event(SimpleNamespace(key="Arrow Right"))
    assert taken == []  # the Tournaments tab is shown
    shell._show_tab(TAB_IDS.index("products"))
    fake_page.update.reset_mock()
    fake_page.on_keyboard_event(SimpleNamespace(key="Arrow Right"))
    assert taken == ["Arrow Right"] and fake_page.update.called


def test_a_tab_that_takes_no_keys_ignores_them(fake_page, services):
    shell = Shell(fake_page, services)
    shell.start()
    shell._show_tab(TAB_IDS.index("stores"))
    fake_page.update.reset_mock()
    fake_page.on_keyboard_event(SimpleNamespace(key="Arrow Right"))
    assert not fake_page.update.called
