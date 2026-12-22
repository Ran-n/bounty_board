#!/usr/bin/env bash
# ------------------------------------------------------------------------------
#+ Authors: 	Ran# <ran.hash@proton.me>
#+ Created: 	2026/10/27 12:11:17.661545
#+ Revised: 	2026/12/22 15:32:16.320404
# ------------------------------------------------------------------------------

# The checks every CI (GitHub, GitLab; Codeberg runs none: docs/design-decisions.md, "CI on GitHub and GitLab
# only") runs, and the same ones to run locally before pushing: `bash scripts/ci.sh` before a push. The workflows
# pass the job they run (only runner setup, such as the toolchain, the build cache and the desktop of the window
# tests, stays in their YAML); no argument runs every job this OS can run.
#
#   python       the Python app: locked install, format, lint, the type check and the tests with the coverage gate
#   python-lint  the Python format and lint only: the Linux runners, whose install lacks the Windows-only packages
#                that the type check and the tests import (winreg, toasts, the tray)
#   lint         Rust format and lint at the clean-code limits, and every interface crate in a ui shard
#   domain       the model, platform and tools tests, once, under the coverage gate (99 % of their lines)
#   ui-1 … ui-4  the interface crates' tests (their rendered tests open the window), in the shards of UI_SHARDS
#   app          the app's tests and its desktop tests, on their own: built with the other crates' tests, the app's
#                executable gets gpui's test support (docs/development.md)
#   goldens      the differential goldens equal to what the Python app computes, and the ported-tests report
#   rust         every Rust job above, one after the other
#   rust-lint    the Rust checks that need no window: format, and clippy and the tests of bounty-board-i18n. The
#                Linux runners run it
#
# No argument: on Windows the python and rust jobs, elsewhere python-lint and rust-lint.
set -euo pipefail

# The interface crates in four shards that run side by side on CI (rust.yml's ui job runs ui-1 to ui-4).
UI_SHARDS=(
    "-p bounty-board-ui-shared"
    "-p bounty-board-ui-settings -p bounty-board-ui-alerts -p bounty-board-ui-licence"
    "-p bounty-board-ui-map -p bounty-board-ui-players -p bounty-board-ui-events"
    "-p bounty-board-ui-products -p bounty-board-ui-stores -p bounty-board-ui-tournaments -p bounty-board-ui-workspace"
)

is_windows() {
    case "$(uname -s)" in
        MINGW* | MSYS* | CYGWIN*) return 0 ;;
        *) return 1 ;;
    esac
}

needs_windows() {
    if ! is_windows; then
        echo "the $1 job needs Windows (the app's window, gpui on Windows): run 'bash scripts/ci.sh rust-lint' here" >&2
        exit 1
    fi
}

python_lint() {
    uv sync --locked
    uv run ruff format --check src tests scripts
    uv run ruff check src tests scripts
}

python_job() {
    python_lint
    uv run pyright
    uv run pytest --cov
}

rust_lint() {
    cargo fmt --all -- --check
    cargo clippy --locked -p bounty-board-i18n --all-targets -- -D warnings
    cargo test --locked -p bounty-board-i18n
}

lint_job() {
    cargo fmt --all -- --check
    cargo clippy --locked --workspace --all-targets -- -D warnings
    local crate name
    for crate in crates/ui/*/; do
        name="$(grep -m1 -oE '^name = "[^"]+"' "$crate/Cargo.toml" | cut -d'"' -f2)"
        if ! printf '%s\n' "${UI_SHARDS[@]}" | grep -qE -- "-p $name( |$)"; then
            echo "$name is in no ui shard: add it to UI_SHARDS in scripts/ci.sh" >&2
            exit 1
        fi
    done
}

domain_job() {
    needs_windows domain
    if ! cargo llvm-cov --version >/dev/null 2>&1; then
        echo "cargo-llvm-cov is missing: cargo install cargo-llvm-cov --version 0.9.1 --locked" >&2
        exit 1
    fi
    # The gate: 99 % of lines in model, platform and tools (.cargo/config.toml).
    cargo coverage --no-fail-fast
}

ui_job() {
    needs_windows "ui-$1"
    # The Credits test reads the whole workspace's dependencies with `cargo tree --offline`, also the ones a shard
    # doesn't build.
    cargo fetch --locked
    # shellcheck disable=SC2086 # the shard is a list of -p arguments
    cargo test --locked ${UI_SHARDS[$(($1 - 1))]} --no-fail-fast
}

app_job() {
    needs_windows app
    cargo test --locked -p bounty-board --no-fail-fast
}

goldens_job() {
    uv sync --locked
    uv run python scripts/rust_goldens.py --check
    # Report only until the parity sign-off: prints the Python tests with no Rust counterpart yet.
    uv run python scripts/rust_port.py tests
}

rust_job() {
    lint_job
    domain_job
    local shard
    for shard in 1 2 3 4; do ui_job "$shard"; done
    app_job
    goldens_job
}

case "${1:-}" in
    "")
        if is_windows; then
            python_job
            rust_job
        else
            python_lint
            rust_lint
        fi
        ;;
    python) python_job ;;
    python-lint) python_lint ;;
    lint) lint_job ;;
    domain) domain_job ;;
    ui-1 | ui-2 | ui-3 | ui-4) ui_job "${1#ui-}" ;;
    app) app_job ;;
    goldens) goldens_job ;;
    rust) rust_job ;;
    rust-lint) rust_lint ;;
    *)
        echo "usage: bash scripts/ci.sh [python | python-lint | lint | domain | ui-1 … ui-4 | app | goldens | rust | rust-lint]" >&2
        exit 2
        ;;
esac
