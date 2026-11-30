#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/13 13:08:52.063056
Revised: 2026/11/23 08:01:43.521815

Settings → Updates: the running version, the Check for new versions switch, what the last check found (up to
date, a new version out, skipped, or why it couldn't check), and Check now, Release notes, Skip this version
and Don't skip. In the packaged app a new version with its zip also gets Install, which downloads it (with
its progress) and then becomes Restart to update. Redrawn in place (``render``) when something changes,
here, in the header, or on a background thread.

``UpdateActions`` is what the header's notice and this section share: the label the notice shows, and Install
and Restart to update, so both always say and do the same.
"""

import logging
from collections.abc import Callable

import flet as ft

from bounty_board.application.failures import Source, failure_text
from bounty_board.application.ports.updates import UpdateProblem
from bounty_board.application.services import AppServices
from bounty_board.application.updates import InstallPhase, InstallState, UpdateStatus
from bounty_board.i18n import t
from bounty_board.ui import toolkit as tk
from bounty_board.ui.background import run_off_ui, unexpected_text
from bounty_board.ui.formatting import relative_time
from bounty_board.ui.views.settings.fields import saver, section, switch_setting

logger = logging.getLogger("bounty_board.ui.views.settings.updates")

CHECK_THREAD = "bounty-board-update-check"
UPDATES_KEY = ft.ScrollKey("settings-updates")
"""The key of the Settings column's holder of this section, so the header's notice can scroll to it. It goes on a
holder that outlives the section: Flet freezes a rebuilt control matched by key, and then the section could
never be redrawn in place again."""


def problem_text(state: InstallState) -> str:
    """Why preparing or installing ``state.version`` failed, in words."""
    problem = state.problem or UpdateProblem.COPY
    if problem == UpdateProblem.NOT_WRITABLE:
        return t("settings.updates.problem.not_writable", folder=str(state.folder or "?"))
    return t(f"settings.updates.problem.{problem}")


class UpdateActions:
    def __init__(
        self,
        page: ft.Page,
        services: AppServices,
        quit_app: Callable[[], bool] = lambda: False,
        on_change: Callable[[], None] = lambda: None,
    ) -> None:
        """``quit_app`` quits the app the clean way (after the update helper started); ``on_change`` redraws the
        header and the section after anything here changed what they show."""
        self._page = page
        self._s = services
        self._quit = quit_app
        self.on_change = on_change
        self._told: InstallState | None = None
        """The failure already shown as a message, so a redraw doesn't show it again."""

    def tell_failure(self) -> None:
        """Show why preparing an update failed, once per failure: it may have been started from the header, far
        from the Settings line that also says so."""
        state = self._s.installs.state
        if state.phase != InstallPhase.FAILED or state.problem == UpdateProblem.CANCELLED or state is self._told:
            return
        self._told = state
        text = t("settings.updates.install_failed", version=state.version, error=problem_text(state))
        tk.show_message(self._page, text, error=True)

    def installable(self) -> bool:
        """A new version is offered and can be installed from inside the app."""
        return self._s.installs.offers(self._s.updates.status.offered)

    def header_label(self) -> str | None:
        """What the header's notice says now; ``None`` when there is nothing to tell."""
        state, offered = self._s.installs.state, self._s.updates.status.offered
        if state.phase == InstallPhase.READY:
            return t("shell.update_restart")
        if state.busy:
            if state.percent is None:
                return t("shell.update_downloading_mb", mb=state.megabytes)
            return t("shell.update_downloading", percent=state.percent)
        if offered is None:
            return None
        if self.installable() and state.phase == InstallPhase.IDLE:
            return t("shell.update_install", version=str(offered.version))
        return t("shell.update_out", version=str(offered.version))

    def act_from_header(self) -> bool:
        """Install or Restart to update, when that is what the header offers; ``False`` when it only tells (the
        caller opens Settings instead: release notes, or why an install failed)."""
        phase = self._s.installs.state.phase
        if phase == InstallPhase.READY:
            self.restart()
            return True
        if phase == InstallPhase.IDLE and self.installable():
            self.install()
            return True
        return False

    def install(self) -> None:
        offered = self._s.updates.status.offered
        if offered is None:
            logger.warning("install asked with no version offered")
            return
        logger.info("install of %s requested", offered.version)
        self._s.installs.install(offered)
        self.changed()

    def restart(self) -> None:
        logger.info("restart to update requested")
        if not self._s.installs.restart(self._quit):
            self.tell_failure()
            self.changed()

    def changed(self) -> None:
        self.on_change()
        self._page.update()


class UpdatesSection:
    def __init__(self, page: ft.Page, services: AppServices, actions: UpdateActions | None = None) -> None:
        self._page = page
        self._s = services
        self._actions = actions or UpdateActions(page, services)
        self._result = ft.Text(size=13)
        self._install_line = ft.Text(size=13, visible=False)
        self._primary = ft.Row(visible=False)
        self._check_now = ft.FilledTonalButton(t("settings.updates.check_now"), icon=ft.Icons.REFRESH)
        self._check_now.on_click = lambda _: self.check_now()
        self._actions_row = ft.Row(spacing=6, wrap=True)
        self._busy = False
        self.control = section(
            t("settings.updates.title"),
            switch_setting(
                t("settings.updates.check"),
                services.settings.current.updates.check,
                saver(services.settings, "updates.check"),
            ),
            ft.Text(t("settings.updates.version", version=services.updates.current_version), size=13),
            self._result,
            self._primary,
            self._install_line,
            self._actions_row,
            note=t("settings.updates.note"),
        )
        self.render()

    def render(self) -> None:
        """Fill the result line and the buttons from the checker's and the install's state (no page update)."""
        status, state = self._s.updates.status, self._s.installs.state
        self._result.value, self._result.color = self._result_text(status)
        self._render_install(state)
        self._check_now.disabled = self._busy or status.checking
        actions: list[ft.Control] = [self._check_now]
        if status.newer and status.latest is not None:
            page_url = status.latest.page_url
            actions.append(
                ft.TextButton(
                    t("settings.updates.notes"),
                    icon=ft.Icons.OPEN_IN_NEW,
                    on_click=lambda _: tk.open_url(self._page, self._s.browsers, page_url),
                )
            )
        if status.offered is not None:
            version = str(status.offered.version)
            actions.append(
                ft.TextButton(
                    t("settings.updates.skip"), icon=ft.Icons.SKIP_NEXT, on_click=lambda _: self._skip(version)
                )
            )
        elif status.skipped:
            actions.append(ft.TextButton(t("settings.updates.unskip"), icon=ft.Icons.UNDO, on_click=self._unskip))
        self._actions_row.controls = actions

    def _render_install(self, state: InstallState) -> None:
        """The primary button on a row of its own (Install, Downloading…, Restart to update) and the line under it."""
        button: ft.FilledButton | None = None
        line, colour = "", tk.MUTED
        offered = self._s.updates.status.offered
        if state.phase == InstallPhase.READY:
            button = ft.FilledButton(
                t("settings.updates.restart"),
                icon=ft.Icons.RESTART_ALT,
                on_click=lambda _: self._act(self._actions.restart),
            )
            line = t("settings.updates.ready", version=state.version)
        elif state.busy:
            if state.phase == InstallPhase.CHECKING_FOLDER:
                label = t("settings.updates.preparing", version=state.version)
            elif state.percent is None:
                label = t("settings.updates.downloading_mb", version=state.version, mb=state.megabytes)
            else:
                label = t("settings.updates.downloading", version=state.version, percent=state.percent)
            button = ft.FilledButton(label, icon=ft.Icons.DOWNLOAD, disabled=True)
        elif offered is not None and self._actions.installable():
            button = ft.FilledButton(
                t("settings.updates.install", version=str(offered.version)),
                icon=ft.Icons.DOWNLOAD,
                on_click=lambda _: self._act(self._actions.install),
            )
        if state.phase == InstallPhase.FAILED and state.problem != UpdateProblem.CANCELLED:
            line = t("settings.updates.install_failed", version=state.version, error=problem_text(state))
            colour = tk.color("danger")
        self._primary.controls = [button] if button is not None else []
        self._primary.visible = button is not None
        self._install_line.value, self._install_line.color = line, colour
        self._install_line.visible = bool(line)

    def _result_text(self, status: UpdateStatus) -> tuple[str, str]:
        if self._busy or status.checking:
            return t("settings.updates.checking"), tk.MUTED
        if status.error is not None:
            return t("settings.updates.failed", error=failure_text(status.error, Source.RELEASES)), tk.color("danger")
        if status.offered is not None:
            return t("settings.updates.out", version=str(status.offered.version)), tk.color("accent")
        if status.no_build is not None:
            return t("settings.updates.no_build", version=str(status.no_build.version)), tk.MUTED
        if status.skipped and status.latest is not None:
            return t("settings.updates.out_skipped", version=str(status.latest.version)), tk.MUTED
        if status.checked_at is None:
            return t("settings.updates.not_checked"), tk.MUTED
        ago = relative_time(status.checked_at, self._s.board.now())
        return t("settings.updates.up_to_date", version=self._s.updates.current_version, ago=ago), tk.MUTED

    def check_now(self) -> None:
        """Ask for a new version now, switch or no switch: the user asked for this one."""
        logger.info("update check requested from Settings")
        self._busy = True
        self.render()
        self._page.update()

        def done(_: object, error: Exception | None) -> None:
            self._busy = False
            if error is not None:  # a bug: the check keeps feed failures in its status
                tk.show_message(self._page, unexpected_text(error), error=True)
            self._changed()

        run_off_ui(self._page, CHECK_THREAD, self._s.updates.check, done)

    def _skip(self, version: str) -> None:
        logger.info("version %s skipped", version)
        if tk.save_settings(self._page, self._s.settings, lambda s: setattr(s.updates, "skipped", version)):
            self._changed()

    def _unskip(self, _) -> None:
        logger.info("skipped version cleared")
        if tk.save_settings(self._page, self._s.settings, lambda s: setattr(s.updates, "skipped", "")):
            self._changed()

    def _act(self, action: Callable[[], None]) -> None:
        """Run Install or Restart to update, then redraw (the header follows through the actions)."""
        action()
        self.render()
        self._page.update()

    def _changed(self) -> None:
        self.render()
        self._actions.changed()


def announce_update(page: ft.Page, services: AppServices, updated_from: str | None) -> None:
    """At start: "Updated to <version>" once after an update, or why the last one failed; then, in the
    background, delete what earlier updates left."""
    installs = services.installs
    failed = installs.last_result()
    if updated_from is not None:
        logger.info("updated from %s to %s", updated_from, services.updates.current_version)
        tk.show_message(page, t("settings.updates.updated", version=services.updates.current_version))
    elif failed is not None:
        error = problem_text(InstallState(InstallPhase.FAILED, failed.version, problem=failed.problem))
        tk.show_message(page, t("settings.updates.failed_install", version=failed.version, error=error), error=True)
    installs.clean_up()
