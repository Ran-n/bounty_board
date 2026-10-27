#!/usr/bin/env bash
# ------------------------------------------------------------------------------
#+ Authors: 	Ran# <ran.hash@proton.me>
#+ Created: 	2026/10/27 12:11:17.661545
#+ Revised: 	2026/10/27 12:11:17.661545
# ------------------------------------------------------------------------------

# The checks every CI (GitHub, GitLab, Codeberg) runs, and the same ones to run locally before pushing:
# locked install, format, lint, then the default test run with the coverage gate from pyproject.toml.
# The app and its tests are Windows-only (winreg, toasts, the tray), so the Linux runners pass "lint"
# to stop after the lint; the GitHub job runs on Windows and does it all.
set -euo pipefail

uv sync --locked
uv run ruff format --check src tests
uv run ruff check src tests
if [[ "${1:-}" == "lint" ]]; then
    exit 0
fi
uv run pytest --cov
