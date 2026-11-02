#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/01 16:26:29.419382
Revised: 2026/11/02 08:41:06.458777

``ToastNotifier``: the message reaches PowerShell outside the script, so no title can break out of it.
"""

import os
import subprocess
import sys
from unittest.mock import MagicMock

import pytest

from bounty_board.adapters.notifiers.toast import _SCRIPT, XML_VARIABLE, ToastNotifier, toast_xml
from bounty_board.application.ports.notify import Message
from bounty_board.domain.preferences import Settings

HOSTILE = Message("Luffy’s Deck’; Write-Output INJECTED; ‘", ("it's ‘quoted’ ‚here‛",), "", "")


def _sent(message: Message) -> tuple[list[str], dict[str, str]]:
    runner = MagicMock(return_value=MagicMock(returncode=0, stderr=""))
    ToastNotifier(runner).send(message, Settings())
    args, kwargs = runner.call_args
    return args[0], kwargs["env"]


@pytest.mark.regression
def test_nothing_from_the_message_goes_into_the_script():
    """A typographic quote (’) closed PowerShell's single-quoted string: the toast failed, and could run code."""
    argv, env = _sent(HOSTILE)
    script = argv[-1]
    assert "Luffy" not in script and "INJECTED" not in script and "’" not in script
    assert env[XML_VARIABLE] == toast_xml(HOSTILE)


def test_the_rest_of_the_environment_is_kept():
    _argv, env = _sent(HOSTILE)
    assert {k: v for k, v in env.items() if k != XML_VARIABLE} == dict(os.environ)


def test_the_script_is_the_same_whatever_the_message():
    assert _sent(HOSTILE)[0] == _sent(Message("plain", ("line",), "", ""))[0]


@pytest.mark.regression
@pytest.mark.skipif(sys.platform != "win32", reason="Windows PowerShell")
def test_powershell_reads_a_hostile_title_as_plain_text():
    """Runs the script up to the toast itself (not shown): the XML loads and nothing injected runs."""
    script = _SCRIPT.format(variable=XML_VARIABLE, app="unused").split("$n =")[0] + "$x.GetXml()"
    result = subprocess.run(
        ["powershell", "-NoProfile", "-NonInteractive", "-Command", script],
        env={**os.environ, XML_VARIABLE: toast_xml(HOSTILE)},
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=60,
        check=False,
    )
    assert result.returncode == 0, result.stderr
    assert "INJECTED\n" not in result.stdout.replace("\r", "") and "Write-Output INJECTED" in result.stdout
