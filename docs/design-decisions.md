<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.829004
+ Revised: 	2026/12/15 10:34:30.049892
-->

# Design decisions

Where the Rust rewrite departs from the usual project layout or from the plan's first wording
([`rust-rewrite.md`](rust-rewrite.md)), and why. One entry per decision, newest last.

## Crates in group folders (2026-12-15)

The approved Rust + gpui skeleton puts crates in `crates/{app,model,ui,platform,tools}/<crate>`. Bounty Board
keeps it, with a workspace `members = ["crates/*/*"]`, so a crate's group is its folder: the dependency direction
(`app` → all; `ui` → `model`, `platform`; `model` → `model`, `platform`; `platform` → the OS) can be read from
the paths.

## The Python app stays on the branch until 1.0 (2026-12-15)

`src/`, `tests/` and `pyproject.toml` stay on `rust` until the parity sign-off. The differential goldens
(`scripts/rust_goldens.py`), the ported-test report (`scripts/rust_port.py`), the byte-for-byte locale check and
the bridge test all read the Python app; they are removed with it when `rust` merges as 1.0.0.

## Locale files copied, checked byte for byte (2026-12-15)

`crates/model/i18n/locales/*.json` are copies of `src/bounty_board/i18n/locales/*.json`, embedded with
`include_str!`. A test fails when a copy differs from the Python file while that exists, and `.gitattributes`
keeps both from line-ending conversion. Copies (rather than including the Python files) keep the crate whole
once the Python app is gone.

## Logs, single instance and data folder as the Python app (2026-12-15)

An updated copy opens the 0.x user's data as it is, and both versions may meet on one computer (a run from source
beside the installed app). So the Rust app keeps the Python app's data folder (`%LOCALAPPDATA%\bounty_board`,
`BOUNTY_BOARD_HOME`), log folder, file names, rotation (5 MB, 3 old files) and line format (with the home folder
written as `~`), `LOG_LEVEL`, the instance lock protocol (`instance.lock`, `instance.port`, `show\n`), the
installer's mutex (`BountyBoard.Running`) and the `--minimized` option the start-at-logon entry runs. Checked by
hand on 2026-12-15 against the Python `SingleInstance`: each copy refuses to start while the other holds the lock
(Python locks one byte, Rust the whole file; the ranges overlap), and each one's `show` reaches the other. Phase
4's bridge test checks it on every build. Log targets
are `bounty_board::…`, written with dots like the Python loggers' names.

## Ten themes, not twelve (2026-12-15)

The plan said "the 12 themes"; the Python app has 10 (`ui/themes.py`), with 14 palettes. The Rust catalogue has
the same 10, generated from the Python file, and a golden keeps every colour, tint and badge colour equal.

## Rendered baselines per display scale (2026-12-15)

The same window has other pixels at another scale, so a baseline's name carries the DPI it was captured at
(`…@96dpi.png`). A run at a scale with no baseline writes one and fails until it is reviewed.

## CI on GitHub and GitLab only (2026-12-15)

The plan listed Codeberg CI too; Codeberg's hosted runners stop a job after at most 10 minutes and are meant for
free/libre projects, so Codeberg Actions stay off (the user's standing choice, 2026-11-15). GitHub's Windows job
runs everything; GitLab's Linux runners can't build the window, so they lint and test the crates that need none.

## Formatting at rustfmt's defaults (2026-12-15)

As Orin: no `rustfmt.toml`, so lines wrap at 100. The Python code's 120 is ruff's setting and stays there.

## Controls arrive with the first tab, not the scaffold (2026-12-15)

The plan's phase 1 lists "`ui/shared` theme and controls from Orin". Phase 1 built the theme only. Orin's
controls are tied to Orin's own crates and theme, and with no screen to use them yet their API would be guessed.
They are ported as the **first step of phase 3**, before the tab builders start: button and press handling,
checkbox, text input (a named risk), menu, scrolling and the keymap, each with dark and light rendered baselines
of a controls page. Until then phase 1 is "built, controls deferred", not done.

## A console in development builds only (2026-12-15)

A release build is a windowless program (`windows_subsystem = "windows"`), so no console ever opens. A development
build keeps its console, as the Python app run from source does: its log shows in the terminal and Ctrl+C, Ctrl+Break
and the console closing reach the shutdown steps (`console.rs`). In a release build, sign-out and shutdown reach the
window instead (`session_end`).
