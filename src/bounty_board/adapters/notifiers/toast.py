#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.083079
Revised: 2026/11/01 17:05:13.440958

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
import subprocess  # nosec B404 -- fixed argument list, no shell
import sys

from bounty_board.application.ports.notify import Message, NotifyError
from bounty_board.domain.preferences import Settings
from bounty_board.i18n import t

logger = logging.getLogger("bounty_board.adapters.notifiers.toast")

POWERSHELL_APP_ID = "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe"
MAX_LINES = 4
MAX_BODY = 250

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
                ["powershell", "-NoProfile", "-NonInteractive", "-Command", script],
                env={**os.environ, XML_VARIABLE: toast_xml(message)},
                capture_output=True,
                text=True,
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


def toast_xml(message: Message) -> str:
    lines = list(message.headlines[:MAX_LINES])
    if len(message.headlines) > MAX_LINES:
        lines.append(t("notify.more", count=len(message.headlines) - MAX_LINES))
    body = "\n".join(lines)[:MAX_BODY]
    launch = f' activationType="protocol" launch="{html.escape(message.link)}"' if message.link else ""
    return (
        f'<toast{launch}><visual><binding template="ToastGeneric">'
        f"<text>{html.escape(message.title)}</text><text>{html.escape(body)}</text>"
        "</binding></visual></toast>"
    )
