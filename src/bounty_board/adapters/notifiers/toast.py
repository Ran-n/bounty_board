#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.083079
Revised: 2026/10/04 16:55:58.685728

Windows toast notifications through the WinRT API, driven by PowerShell.

PowerShell's AppUserModelID is used as the sender because a toast needs a
registered app identity and an unpackaged Python app has none. Clicking the
toast opens ``Message.link`` in the browser.
"""

import html
import logging
import subprocess  # nosec B404 -- fixed argument list, no shell
import sys

from bounty_board.application.ports.notify import Message, NotifyError
from bounty_board.domain.preferences import Settings

logger = logging.getLogger("bounty_board.adapters.notifiers.toast")

POWERSHELL_APP_ID = "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe"
MAX_LINES = 4
MAX_BODY = 250

_SCRIPT = """
$ErrorActionPreference = 'Stop'
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null
[Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] > $null
$x = New-Object Windows.Data.Xml.Dom.XmlDocument
$x.LoadXml('{xml}')
$n = [Windows.UI.Notifications.ToastNotification]::new($x)
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{app}').Show($n)
"""


class ToastNotifier:
    channel = "toast"

    def __init__(self, runner=subprocess.run) -> None:
        self._run = runner

    def is_enabled(self, settings: Settings) -> bool:
        return settings.toast_enabled and sys.platform == "win32"

    def send(self, message: Message, settings: Settings) -> None:
        script = _SCRIPT.format(xml=_ps_quote(toast_xml(message)), app=_ps_quote(POWERSHELL_APP_ID))
        try:
            result = self._run(
                ["powershell", "-NoProfile", "-NonInteractive", "-Command", script],
                capture_output=True,
                text=True,
                timeout=30,
                check=False,
                creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
            )
        except (OSError, subprocess.TimeoutExpired) as ex:
            raise NotifyError(f"could not start PowerShell: {ex}") from ex
        if result.returncode != 0:
            raise NotifyError(f"PowerShell exited with {result.returncode}: {result.stderr.strip()[:300]}")
        logger.info("toast shown: %s", message.title)


def toast_xml(message: Message) -> str:
    lines = list(message.headlines[:MAX_LINES])
    if len(message.headlines) > MAX_LINES:
        lines.append(f"+{len(message.headlines) - MAX_LINES} more")
    body = "\n".join(lines)[:MAX_BODY]
    launch = f' activationType="protocol" launch="{html.escape(message.link)}"' if message.link else ""
    return (
        f'<toast{launch}><visual><binding template="ToastGeneric">'
        f"<text>{html.escape(message.title)}</text><text>{html.escape(body)}</text>"
        "</binding></visual></toast>"
    )


def _ps_quote(text: str) -> str:
    """Escape for a single-quoted PowerShell string."""
    return text.replace("'", "''")
