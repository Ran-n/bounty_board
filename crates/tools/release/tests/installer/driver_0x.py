#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/12/21 21:25:05.646647
Revised: 2026/12/21 22:02:17.033575

A 0.19 copy's own code, run from its install by its own ``pythonw.exe`` without its window: the installer tests use it
to have a real 0.x copy open its data folder (``open``) or update itself (``update``), as a person's click on Install
and then on Restart to update does (``UpdateInstall.prepare`` is what Install runs on its thread). Only the window is
left out: an unlicensed 0.19 shows the licence screen, which offers no update. Everything else is the copy's own:
the container ``bootstrap/container.py`` builds (its database migrations, settings and log), its feed, download,
signature check against the keys it was built to trust, and its helper start.

``pythonw.exe driver_0x.py <result file> open|update``: what happened goes to the result file as JSON, a failure as
its traceback (``pythonw.exe`` has no output to say it on).
"""

import json
import sys
import traceback
from pathlib import Path


def run(services, mode: str) -> dict:
    if mode == "open":
        return {"version": services.updates.current_version}
    status = services.updates.check()
    if status.offered is None:
        return {"offered": None, "error": str(status.error)}
    state = services.installs.prepare(status.offered)
    restarted = services.installs.restart(lambda: True)
    return {"offered": str(status.offered.version), "state": str(state.phase), "restarted": restarted}


def main() -> None:
    result, mode = Path(sys.argv[1]), sys.argv[2]
    try:
        from bounty_board.bootstrap import container, logging_setup, paths

        logging_setup.setup_logging(paths.log_dir())
        built = container.build(paths.data_dir(), paths.db_path(), paths.settings_path())
        try:
            said = run(built.services, mode)
        finally:
            built.close()
    except BaseException:
        said = {"error": traceback.format_exc()}
    result.write_text(json.dumps(said), encoding="utf-8")


main()
