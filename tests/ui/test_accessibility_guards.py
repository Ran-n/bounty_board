#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/14 18:05:28.391244
Revised: 2026/11/15 00:18:27.461963

Source-level guards for the rules the UI keeps by construction: no modal dialogs (pictures enlarge in place, dates
are typed), every picture labelled for screen readers, and no click-only ``Container`` where the keyboard should
reach (a real button instead). Each exception is named, so a new one is a decision, not an accident."""

import ast
from pathlib import Path

import pytest

UI = Path(__file__).resolve().parents[2] / "src" / "bounty_board" / "ui"
MODAL_CONTROLS = {"AlertDialog", "DatePicker", "TimePicker", "BottomSheet", "CupertinoAlertDialog"}
CLICKABLE_CONTAINERS = {
    "picture_stage.py": "an enlarged picture closes on a click; its Close button is focusable",
    "alerts.py": "an alert's row expands on a click; its header's expand button is focusable",
}
"""Files whose ``ft.Container`` may take a click, and why: the keyboard has another control for the same action."""
POINTER_ONLY_DETECTORS = {"map_dots.py": "flet_map markers take no keyboard focus (see docs/architecture.md)"}


def _calls(name: str):
    """Every call to ``ft.<name>`` or ``<name>`` in the UI, with the file and the call's keyword names."""
    for path in sorted(UI.rglob("*.py")):
        for node in ast.walk(ast.parse(path.read_text(encoding="utf-8"))):
            if isinstance(node, ast.Call):
                func = node.func
                called = func.attr if isinstance(func, ast.Attribute) else getattr(func, "id", None)
                if called == name:
                    yield path.name, node, {k.arg for k in node.keywords}


def test_no_view_opens_a_modal_dialog():
    """The owner's rule: edit and show in place. Pictures enlarge in place, dates are typed."""
    opened = [f"{file}:{node.lineno}" for name in MODAL_CONTROLS for file, node, _ in _calls(name)]
    assert opened == []


def test_every_picture_says_what_it_is():
    """Each ``ft.Image`` carries a translated ``semantics_label``, so a screen reader names it."""
    unlabelled = [f"{file}:{node.lineno}" for file, node, keys in _calls("Image") if "semantics_label" not in keys]
    assert unlabelled == []


@pytest.mark.regression
def test_a_click_only_container_is_named_here_with_its_keyboard_alternative():
    """Store names, product tiles, event cards and picture thumbnails were click-only Containers, so the keyboard
    could not open them. Each one is a real button now; a Container may still take a click only where it is listed
    with the focusable control that does the same."""
    clickable = {file for file, _, keys in _calls("Container") if "on_click" in keys}
    assert clickable <= set(CLICKABLE_CONTAINERS)


def test_gesture_detectors_are_only_the_map_pins():
    detectors = {file for file, _, _ in _calls("GestureDetector")}
    assert detectors <= set(POINTER_ONLY_DETECTORS)
