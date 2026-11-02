#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 14:51:28.405174
Revised: 2026/11/02 08:41:10.718127

Products tab: same-size tiles, both orders, filters that are remembered, NEW
and CHANGED, and a product's own page with its details, pictures and history.
"""

import asyncio
import datetime as dt
import threading
from dataclasses import replace

import flet as ft
import pytest

from bounty_board.domain.products import ProductDetails
from bounty_board.ui.shell import TAB_IDS, Shell
from bounty_board.ui.views.chip_filter import ALL
from bounty_board.ui.views.products import PICTURE_HEIGHT, TILE_HEIGHT, ProductsView
from tests.fakes import product
from tests.ui.conftest import texts, walk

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
    assert view._order.content == "Coming soon first"
    assert view._order.tooltip == "Click to order by: Recently announced"
    view.switch_order()
    assert view._order.content == "Recently announced" and view._order.tooltip == "Click to order by: Coming soon first"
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
    view.switch_order()
    shown = [
        text for text in texts(view.control) if text in {OP18.title, EB05.title, ST36.title, SLEEVE.title, "OP-06"}
    ]
    assert shown == [EB05.title, OP18.title, ST36.title, SLEEVE.title, "OP-06"]


def test_upcoming_only_still_applies_in_announced_order(fake_page, services, listed):
    view = ProductsView(fake_page, services)
    view.refresh()
    view.switch_order()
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


def test_a_thumbnail_shows_its_picture_big(fake_page, services, listed):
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
        if isinstance(c, ft.Container) and c.width == 64 and c.content.src == "https://img.test/cards.webp"
    )
    thumb.on_click(None)
    big = next(c for c in walk(view.control) if isinstance(c, ft.Container) and c.height == 420)
    assert big.content.src == "https://img.test/cards.webp"
    big.on_click(None)
    fake_page.show_dialog.assert_called()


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
    import asyncio
    import threading

    listed.product_source.details[ST36.link] = ProductDetails(facts=(("Rarities", "Leader Card x 1"),))
    fake_page.run_task.side_effect = lambda task: asyncio.run(task())
    view = ProductsView(fake_page, services)
    view.refresh()
    open_tile(view, ST36.title)
    assert "Reading the product page…" in texts(view.control)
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
    import asyncio
    import threading

    pictures = ("https://img.test/box.webp", "https://img.test/cards.webp")
    listed.product_source.details[ST36.link] = ProductDetails(pictures=pictures)
    fake_page.run_task.side_effect = lambda task: asyncio.run(task())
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
    view.switch_order()
    view.switch_order()
    assert settings.current.view.products.order == "coming_soon" and "COMING SOON · 2" in texts(view.control)


@pytest.mark.regression
def test_an_unexpected_error_reading_a_product_page_is_logged_and_shown(
    fake_page, services, listed, caplog, real_threads
):
    """Only ``SourceError`` was caught: any other error ended the thread with "Reading the product page…" for
    good."""
    import asyncio
    import threading

    listed.product_source.details[ST36.link] = KeyError("facts")
    fake_page.run_task.side_effect = lambda task: asyncio.run(task())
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
    fake_page.run_task.side_effect = lambda task: asyncio.run(task())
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
