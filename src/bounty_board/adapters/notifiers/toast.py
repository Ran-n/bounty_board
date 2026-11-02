#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.083079
Revised: 2026/11/02 08:40:58.146168

Windows toast notifications through the WinRT API, driven by PowerShell.

PowerShell's AppUserModelID is used as the sender because a toast needs a
registered app identity and an unpackaged Python app has none. Clicking the
toast opens ``Message.link`` in the browser.

The toast's XML (titles and lines from scraped pages) reaches PowerShell in an
environment variable, never inside the script: PowerShell also takes the
typographic quotes (‘ ’ ‚ ‛) as string delimiters, so a product named
"Luffy’s Deck" broke out of a quoted string, and could run code.
"""

import html
import logging
import os
import re
import subprocess  # nosec B404 -- fixed argument list, no shell
import sys
from pathlib import Path

from bounty_board.application.ports.notify import Message, NotifyError
from bounty_board.domain.preferences import Settings
from bounty_board.domain.web_links import is_web_link
from bounty_board.i18n import t

logger = logging.getLogger("bounty_board.adapters.notifiers.toast")

POWERSHELL_APP_ID = "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe"
MAX_LINES = 4
MAX_BODY = 250

_XML_INVALID = re.compile("[^\u0009\u000a\u000d\u0020-\ud7ff\ue000-\ufffd\U00010000-\U0010ffff]")
"""Characters XML 1.0 can't carry (control characters, lone surrogates, U+FFFE/U+FFFF): ``LoadXml`` refuses the
whole toast over one, and ``html.escape`` leaves them alone."""

XML_VARIABLE = "BOUNTY_BOARD_TOAST_XML"
_SCRIPT = """
$ErrorActionPreference = 'Stop'
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null
[Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] > $null
$x = New-Object Windows.Data.Xml.Dom.XmlDocument
$x.LoadXml($env:{variable})
$n = [Windows.UI.Notifications.ToastNotification]::new($x)
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{app}').Show($n)
"""


class ToastNotifier:
    channel = "toast"
    per_alert = False

    def __init__(self, runner=subprocess.run) -> None:
        self._run = runner

    def is_enabled(self, settings: Settings) -> bool:
        return settings.toast_enabled and sys.platform == "win32"

    def send(self, message: Message, settings: Settings) -> None:
        # the script is a constant: the message only travels in the environment
        script = _SCRIPT.format(variable=XML_VARIABLE, app=POWERSHELL_APP_ID)
        try:
            result = self._run(
                [powershell_path(), "-NoProfile", "-NonInteractive", "-Command", script],
                env={**os.environ, XML_VARIABLE: toast_xml(message)},
                capture_output=True,
                text=True,
                encoding=_console_encoding(),
                errors="replace",  # PowerShell's stderr is in the console code page: a strict decode raised
                timeout=30,
                check=False,
                creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
            )
        except (OSError, subprocess.TimeoutExpired) as ex:
            logger.error("starting PowerShell for a toast failed: %s", ex)
            raise NotifyError(t("notify.toast.no_powershell")) from ex
        if result.returncode != 0:
            logger.error(
                "PowerShell exited with %d showing a toast: %s", result.returncode, result.stderr.strip()[:300]
            )
            raise NotifyError(t("notify.toast.failed"))
        logger.info("toast shown: %s", message.title)


def powershell_path() -> str:
    """Windows PowerShell by absolute path (a ``powershell`` earlier on PATH would run instead); the bare name
    when the system folder is unknown or lacks it."""
    root = os.environ.get("SYSTEMROOT")
    if root:
        exe = Path(root) / "System32" / "WindowsPowerShell" / "v1.0" / "powershell.exe"
        if exe.is_file():
            return str(exe)
    logger.warning("Windows PowerShell not found in the system folder; relying on PATH")
    return "powershell"


def _console_encoding() -> str:
    """The code page PowerShell writes its output in (the OEM one on Windows), utf-8 elsewhere."""
    return "oem" if sys.platform == "win32" else "utf-8"


def _xml_text(text: str) -> str:
    return html.escape(_XML_INVALID.sub("", text))


def toast_xml(message: Message) -> str:
    lines = list(message.headlines[:MAX_LINES])
    if len(message.headlines) > MAX_LINES:
        lines.append(t("notify.more", count=len(message.headlines) - MAX_LINES))
    body = "\n".join(lines)[:MAX_BODY]
    link = message.link
    if link and not is_web_link(link):  # a toast click hands the link to Windows, whatever its scheme
        logger.warning("toast without its link: it is not an http(s) address")  # never the link itself
        link = ""
    launch = f' activationType="protocol" launch="{_xml_text(link)}"' if link else ""
    return (
        f'<toast{launch}><visual><binding template="ToastGeneric">'
        f"<text>{_xml_text(message.title)}</text><text>{_xml_text(body)}</text>"
        "</binding></visual></toast>"
    )
