#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/12/21 21:25:05.831714
Revised: 2026/12/21 22:02:17.287057

The data folder the hand-over tests of batch H (``app/bounty-board``, ``tools/release``) open: what the last 0.x left,
beside the database ``scripts/goldens/c1_fixture.py`` builds (``crates/platform/database/fixtures/python_0015.db``).

- ``settings_<version>.json``: the settings file of every 0.x since 0.15, each written by that version's own
  ``JsonSettingsRepository`` (its code taken from the release's tag with ``git archive``) after the same hand-picked
  changes, as far as that version has the field. Start at logon, e-mail and Telegram stay off and the update check
  is off, so a person's run on them never touches the registry's Run key, the credential store or the network.
- ``product_pictures/`` and ``prize_pictures/``: the pictures the database names, saved under the names the Python
  app gives them (``adapters/picture_files.py``: the URL's BLAKE3 and its extension), drawn here (demo pictures).
- ``logs/bounty_board.log``: lines written by the Python app's own log setup.

Demo data only: nothing of a real data folder. ``scripts/goldens/h.py`` writes what the Python app reads from the
settings files. Build it again only when a 0.x release is added, then run ``scripts/rust_goldens.py``:

    uv run python scripts/goldens/h_fixture.py --build-fixture
"""

import argparse
import io
import logging
import os
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
FIXTURE = ROOT / "crates" / "app" / "bounty-board" / "tests" / "handover" / "data"
VERSIONS = ("0.15.0", "0.16.0", "0.16.1", "0.17.0", "0.18.0", "0.19.0")
"""Every 0.x since 0.15: their settings files are the ones a person may still have."""
PRODUCT_PICTURES = ("https://example.test/img/op18.webp",)
PRIZE_PICTURES = ("https://img.test/playmat.webp", "https://img.test/pack.webp", "https://img.test/card1.webp")
"""The picture URLs the database fixture names (``product.image``, ``prize_picture_image.url``)."""
OLD_PYTHON = ("uv", "run", "--no-project", "--python", "3.14", "python", "-I")
"""The interpreter the old releases' code runs on: their annotations name classes defined further down, which only
Python 3.14 reads lazily. Isolated (``-I``), so it imports the release's code alone, from the path the script puts
first."""
GOLDENS: dict = {}
"""None of its own: ``scripts/rust_goldens.py`` loads every module here; ``h.py`` holds the golden."""

WRITE_SETTINGS = r"""
import sys
from pathlib import Path

sys.path.insert(0, sys.argv[1])
from bounty_board.adapters.settings_json import JsonSettingsRepository


def assign(target, name, value):
    if hasattr(target, name):
        setattr(target, name, value)


def change(s):
    for name, value in (
        ("regions", ["Europe", "Asia"]),
        ("remind_days_before", 5),
        ("check_interval_hours", 12),
        ("language", "es"),
        ("theme", "nord"),
        ("close_to_tray", True),
        ("start_at_logon", False),
    ):
        assign(s, name, value)
    s.email.enabled, s.email.sender, s.email.recipient = False, "demo@example.test", "inbox@example.test"
    s.telegram.enabled, s.telegram.chat_id = False, "123456"
    s.home.label, s.home.latitude, s.home.longitude = "Vigo — Galicia", 42.2406, -8.7207
    s.stores.radius_km, s.stores.favourite_stores = 40, [7, 11]
    if hasattr(s, "updates"):
        s.updates.check = False
    view = s.view
    view.tab = "stores"
    view.regionals.expanded = [3]
    view.stores.open_details = [101]
    view.stores.history_open = [101]
    view.products.picked_picture = "https://example.test/img/op18.webp"
    view.map.center_latitude, view.map.center_longitude, view.map.zoom = 42.24, -8.72, 9.5
    view.map.shared_events = [1, 2]
    assign(view.alerts, "open", [3])


repo = JsonSettingsRepository(Path(sys.argv[2]))
repo.update(change)
close = getattr(repo, "close", None)
if close is not None:
    close()
"""


def _source_of(version: str, into: Path) -> Path:
    """The ``src`` folder of the release ``version``, taken from its tag."""
    archive = subprocess.run(
        ["git", "archive", "--format=tar", f"v{version}", "src"], cwd=ROOT, check=True, capture_output=True
    ).stdout
    with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
        tar.extractall(into / version, filter="data")
    return into / version / "src"


def write_settings(scratch: Path) -> None:
    """Each version's settings file, written by that version's own code."""
    for version in VERSIONS:
        source = _source_of(version, scratch)
        target = FIXTURE / f"settings_{version}.json"
        target.unlink(missing_ok=True)
        env = {k: v for k, v in os.environ.items() if k not in ("PYTHONPATH", "BOUNTY_BOARD_HOME")}
        env["BOUNTY_BOARD_HOME"] = str(scratch / "home")
        script = scratch / "write_settings.py"
        script.write_text(WRITE_SETTINGS, encoding="utf-8")
        subprocess.run([*OLD_PYTHON, str(script), str(source), str(target)], check=True, env=env)
        print(f"wrote {target.relative_to(ROOT)}")


def write_pictures() -> None:
    """A small picture for every URL the database names, under the Python app's name for it."""
    from PIL import Image

    from bounty_board.adapters.picture_files import HttpPictureFiles

    colours = [(200, 60, 40), (40, 120, 200), (60, 170, 90), (230, 180, 40)]
    folders = [("product_pictures", PRODUCT_PICTURES), ("prize_pictures", PRIZE_PICTURES)]
    picked = iter(colours)
    for folder, urls in folders:
        files = HttpPictureFiles(FIXTURE / folder, client=None)  # type: ignore[arg-type]  # only names files
        for url in urls:
            path = files.path_for(url)
            path.parent.mkdir(parents=True, exist_ok=True)
            Image.new("RGB", (24, 16), next(picked)).save(path, format="WEBP", lossless=True)
            print(f"wrote {path.relative_to(ROOT)}")


def write_log(scratch: Path) -> None:
    """A run's lines, as the Python app's own log setup writes them."""
    from bounty_board.bootstrap.logging_setup import setup_logging

    logs = FIXTURE / "logs"
    for old in logs.glob("*.log*"):
        old.unlink()
    app = setup_logging(logs, "INFO")
    app.info("==== Bounty Board 0.19.0 ====")
    logging.getLogger("bounty_board.startup").info("Bounty Board started")
    logging.getLogger("bounty_board.ui.app").info("window ready (hidden=False, licensed=True)")
    logging.getLogger("bounty_board.scheduler").warning("the check of the official site failed: demo")
    logging.getLogger("bounty_board.startup").info("Bounty Board stopped after 12.3 s")
    for handler in logging.getLogger().handlers[:]:
        handler.close()
        logging.getLogger().removeHandler(handler)
    print(f"wrote {logs.relative_to(ROOT)}")


def build_fixture() -> None:
    with tempfile.TemporaryDirectory() as scratch:
        write_settings(Path(scratch))
        write_pictures()
        write_log(Path(scratch))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Build the data folder of the last 0.x the hand-over tests open.")
    parser.add_argument("--build-fixture", action="store_true", help=f"write {FIXTURE.relative_to(ROOT)}")
    if not parser.parse_args(sys.argv[1:]).build_fixture:
        parser.print_help()
        sys.exit(2)
    build_fixture()
