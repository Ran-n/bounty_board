<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/23 08:06:33.820947
+ Revised: 	2026/12/24 19:21:30.311958
-->

# Rust + gpui rewrite: plan

Status: **approved** (2026-11-23). Phase 1 (scaffold) built on 2026-12-15 except the shared controls, which
start phase 3 instead. Phase 2 (everything under the window: the rules, the database,
the network, Windows) was built by 2026-12-20, in the batches of [`rust-port-map.md`](rust-port-map.md). Phase 3 (the
window and every tab) was built by 2026-12-21, and phase 4 (a person's run on the real services, packaging, the
release, the data hand-over and the bridge) by 2026-12-22. Phase 5, the parity sign-off, waits only for what the
release gate does (["Parity checklist"](#parity-checklist)); 1.0.0 shipped with some of its lines still open, and 1.1.0 with two: the live tests of the Tixr page (green since 2026-12-24), and the release keys in KeePass. Departures from this plan are recorded in [`design-decisions.md`](design-decisions.md).

1.0.0, the Rust app, merged into `main` and was released on 2026-12-23; the Python app left `main` the same day and
is kept on branch `python`. This plan is the record of how the rewrite was done: its paths to `src/` and `tests/` name
files on that branch, and those to the rewrite's Python scripts (`scripts/rust_goldens.py`, `scripts/goldens/`,
`scripts/rust_port*.py`) files at tag `v1.0.0`, the last commit with both.

Decisions already taken (2026-11-23):

- The rewrite lives on a `rust` branch of this repo. Python stays on `main` and keeps shipping (0.x).
- It ships to users only at **full parity**, as **1.0.0**. The Python updater installs it; the user's database,
  settings and TCG+ sessions carry over untouched.
- The open TODO items (27–54) fold into this plan: Python-only fixes are dropped; the rest become requirements of
  the Rust build (listed under [Folded TODO items](#folded-todo-items)). Item 26 was fixed in Python first.
- Planned here, executed as a multi-agent workflow, crate by crate, after this plan is approved.
- **Platforms:** Windows only, as the spec says.
- **Look:** free to refine. Same features, themes and words, but layout and controls may improve where gpui
  makes it easy; `docs/user-guide.md` is updated to match.
- **`main` during the rewrite:** bug fixes only, each ported to `rust` in the same go. 0.19.0 is the bridge
  release, cut from `main` before `rust` branches.
- **Commits:** local commits on the `rust` branch, one per wave of a phase; nothing is pushed unless the user asks.
  Since 2026-12-15 the work runs through every phase without stopping for a go-ahead: open points are settled by this
  plan and the Python app's behaviour and recorded in [`design-decisions.md`](design-decisions.md).
- **Workflow size:** batches of at most 4 builders, each with its checker.
- **Keys:** a new minisign key pair (signing and backup), made 2026-12-20 with `bounty-board-sign keygen`. The signing
  key is GPG-encrypted in `~/.release-keys`; the user keeps both in KeePass, the backup nowhere else. The old Ed25519 key signs only the
  bridge files for 0.x copies.
- **Live tests:** skipped during development (fixtures and differential goldens only); run once at the 1.0
  release gate, through Tor or a proxy the user starts.
- **TCG+ sign-in:** proven with a local fake page that sets `userToken`; no real sign-in before 1.0.
- **Baselines:** every new rendered baseline is reviewed by eye before its wave is committed (the user handed this
  over on 2026-12-15).
- **Ship gate:** when the parity checklist is green, the build is tried on a copy of the user's data (never the
  real data folder), then `rust` merges into `main` and 1.0.0 is released on all forges. The user gave this go in
  advance on 2026-12-20.
- **The Python app's last code** is kept on the branch `python` (from 0.19.0, moved to `main`'s last Python commit
  just before the merge) and pushed with the 1.0 release; it is never deleted.

## Goal

A Windows desktop app, `bounty-board.exe`, that does everything the Python 0.x app does, looks the same (same
themes, layout, words in all 7 languages), and keeps every piece of the user's data. Measured by: every
behaviour in `docs/user-guide.md` works, the parity checklist below is ticked, and the ported test suite is green
with coverage ≥ 99 % of lines in `model/` and `platform/` crates.

## Layout

The approved Rust + gpui skeleton (`~/.claude/memory/feedback_source_organization.md`), with the deviation it
requires (group folders inside `crates/`) recorded in `docs/design-decisions.md` on the branch.

```
bounty_board/
├── Cargo.toml                      workspace: members = ["crates/*/*"]; shared version, deps, lints
├── crates/
│   ├── app/
│   │   └── bounty-board/           main, composition (the use cases on the adapters given), demo (the UI tests'
│   │                               world, a feature), logging, startup, shutdown, single instance, CLI
│   ├── model/                      no gpui, no ui/, no platform/: rules and ports (traits)
│   │   ├── core/                   dates, places, tournament types and their diff, prices, clock, fan-out, failures
│   │   ├── events/                 tournaments, Regionals, official-site rules, change detection
│   │   ├── stores/                 store events, venues, distance, radius, favourites, event types
│   │   ├── entries/                store entries, questionnaire, refusals, arming, auto-entry timer and rules
│   │   ├── players/                players, fields, attendance, TCG+ accounts
│   │   ├── alerts/                 alert kinds, policy, timed alerts, dispatch, per-player channels, pictures
│   │   ├── products/               products, prices, ticket pages, product pictures
│   │   ├── check/                  scheduler, site check, batches, failures, diagnostics
│   │   ├── licence/                Clavren licence rules (key format, claims, lock)
│   │   ├── settings/               preferences, view state, persistence rules
│   │   ├── i18n/                   the 7 locale files (include_str!), t(), plurals, number/date formats
│   │   ├── map/                    the map's pure layout: projection, dot sizes, clusters, labels
│   │   └── update/                 minisign updater rules (from orin-update): check, verify, install steps
│   ├── platform/                   OS and outside services: the model's ports implemented
│   │   ├── database/               rusqlite: schema, migrations, Alembic hand-over, repositories
│   │   ├── http/                   one ureq client: identity, retry, limits, Tor/proxy hooks
│   │   ├── tcg-plus/               TCG+ API client and parser (one write at a time: firewall)
│   │   ├── official-site/          en.onepiece-cardgame.com scraper (scraper crate)
│   │   ├── notify/                 Telegram, SMTP (lettre), Windows toasts
│   │   ├── vault/                  Windows Credential Manager (called directly, in python-keyring's layout), same entries
│   │   ├── sign-in/                TCG+ sign-in and visit window: wry/WebView2 in a child process
│   │   ├── geocode/                Nominatim (1 request/s)
│   │   ├── clavren/                licence server client
│   │   ├── map-tiles/              Esri canvas tiles: fetch, disk cache, decode
│   │   ├── pictures/               prize, product and alert pictures: download, check, keep
│   │   ├── releases/               GitHub and GitLab release feeds and downloads
│   │   └── windows/                tray (tray-icon), autostart, browsers, self-launch, socket close
│   ├── ui/                         gpui entities, one-way data flow
│   │   ├── shared/                 themes, controls, fields, icons, flags, pictures, messages, background work, links;
│   │   │                           the UI tests' driver and harness (features, never in a user's build)
│   │   ├── workspace/              window, navigation rail, header, placement, what one tab asks of another
│   │   ├── tournaments/  events/  stores/  products/  map/  players/  alerts/  settings/   one tab each
│   │   └── licence/                the licence screen
│   └── tools/
│       └── release/                bounty-board-sign (keygen, public, sign, verify, keys) and
│                                   bounty-board-asset-name (from orin's tools/release)
├── assets/                         icons, fonts, Breren logo, flags
├── docs/  packaging/windows/  .github/workflows/  .gitlab-ci.yml
```

Dependency direction (decided 2026-12-15, [`design-decisions.md`](design-decisions.md), "Dependency direction"):
`app/` → all; `ui/` → `model/`, gpui (inside `ui/`: a part → `ui/shared` only, `ui/workspace` → the parts);
`platform/` → `model/`, `platform/`, the OS and third-party crates; `model/` → `model/` only; `tools/` → `model/`,
`platform/`. Ports are traits in the model crates, implemented in `platform/`; `app/` wires them. Checked by
`crates/app/bounty-board/tests/component_boundaries.rs`. Package names `bounty-board`, `bounty-board-<name>`,
`bounty-board-ui-<name>`.

### Python → Rust map

| Python (`src/bounty_board/`) | Lines | Goes to |
|---|---:|---|
| `domain/` | 3,534 | `model/*` (pure rules, one crate per domain) |
| `application/` | 6,056 | `model/*` (use cases next to their rules; ports become traits in the model crate, implemented in `platform/`) |
| `adapters/sqlite` | ~2,000 | `platform/database` |
| `adapters/tcg_plus`, `official_site`, `nominatim`, `clavren`, `notifiers`, `windows`, … | ~6,300 | the matching `platform/*` crate |
| `ui/` | 10,532 | `ui/*` (one crate per tab) |
| `bootstrap/` | 569 | `app/bounty-board` |
| `i18n/` + locales | 200 + 7 × 774 keys | `model/i18n` (locale JSON files kept byte for byte) |

## Choices with reasons

- **gpui `=0.2.2`**, pinned, as Orin. Orin runs it on Windows today; its `ui/shared` controls (inputs, menus,
  theme) are the starting point, copied, not depended on (separate repos).
- **HTTP: `ureq` 3 + rustls**, as Orin: blocking calls on background threads, matching the Python design
  (bounded fan-out, `fan_out.py`). No async runtime: gpui has its own executor and none of the APIs need
  thousands of connections.
- **SQLite: `rusqlite` (bundled)**, schema in SQL migrations run by the app; foreign keys on; the BCNF notes from
  `adapters/sqlite/tables.py` move to the schema file.
- **Time zones: `jiff`** with its bundled tzdb, because store weekdays and openings are in the store's own zone
  whatever the PC's.
- **HTML: `scraper`** for the official site; **JSON: `serde`** for TCG+.
- **Sign-in window: `wry`** (WebView2, the same engine as pywebview today) in a child process
  (`bounty-board.exe sign-in …`), talking over stdin/stdout JSON lines. gpui has no web view, and keeping the
  browser engine out of the main process means a WebView2 crash can't take the app down.
- **Toasts: the WinRT API through the `windows` crate**, with the app's own AppUserModelID registered by the
  installer (the Python app borrows PowerShell's). Clicking opens the link, as today.
- **Map: drawn by the app** (a gpui element: tile images from `platform/map-tiles`, pan, zoom, the dots, labels
  and clusters of `map_dots.py`/`map_clusters.py`, which move to `model/map` as pure layout rules). There is no
  gpui map widget; the clustering and label placement are already pure Python and port as is.
- **Tray: `tray-icon`**; **Credential Manager** called directly through `windows-sys`, in python-keyring's
  layout (target `bounty_board` with the entry name as user, the previous one moved to `<name>@bounty_board`), with
  the same entries (`telegram_token`, `smtp_password`, `tcg_plus_token_<id>`, `tcg_plus_account_<id>`), so secrets
  and sessions carry over. keyring-rs names entries `<user>.<service>` and can't write that layout
  (design-decisions.md).
- **Logging: `tracing`** with one subscriber; module targets under `bounty_board::…`; files rotated in the data
  folder as today; no `propagate` question (item 48 resolved by construction).
- **Updater: Orin's `orin-update`**, split along the dependency direction: `model/update` keeps the rules (which
  release is newer, the minisign signature and BLAKE3 proof before anything is used, the install steps);
  `platform/releases` checks GitHub and GitLab and downloads; `platform/windows` swaps the one program
  file and restarts, with steps of its own that put the old program back when one fails (not the `self-replace` crate,
  which can't: design-decisions.md). This resolves items 28–33.

## Data hand-over (the user keeps everything)

1. **Database.** On first start, `platform/database` opens the Python app's `bounty_board.db`. If it carries
   Alembic's `alembic_version` at the last Python revision (`0015`, what 0.19 leaves), the Rust schema baseline is
   that exact schema: the app records `schema_version = 1` in its own table, drops `alembic_version`, and continues
   with its own migrations. At `0013` (what 0.14 to 0.18 leave: 0.14, 0.15, 0.16.x, 0.17, 0.18)
   or `0014`, the same transaction first creates what the Python app's later migrations create (only tables and
   indexes: `auto_entry` and its index for 0014; `auto_entry_rule`, `auto_entry_rule_day`, `auto_entry_rule_kind`,
   `auto_entry_skip` and their indexes for 0015), statement for statement as `schema.sql` holds them
   (`platform/database/src/revision_0014.sql`, `revision_0015.sql`), so the result is the database a 0015 one
   becomes. A 0.x copy's updater sees only the newest release, so 0.17 and 0.18 update themselves straight to 1.0:
   refusing them would strand them. Any other revision (older than 0013, or unknown): the app refuses with a message asking
   to install and open 0.19 first. A test builds a database with the Python migrations at the last revision from
   demo data (fixture committed), opens it with the Rust app and compares every table row by row; the 0013 and 0014
   cases are that fixture with the later revisions' tables dropped, taken over with the same schema and rows (the
   later tables empty) (`tests/handover/older.rs`).
2. **Settings.** `settings.json` keeps its format; the Rust `serde` structs read every field the Python app
   writes, and a test reads files written by each 0.x version since 0.15 (fixtures).
3. **Secrets.** Same Credential Manager names; nothing to move.
4. **Pictures, logs, caches.** Same folders under the data folder; caches the Rust app can't read are deleted and
   refetched, never migrated.

*Status (2026-12-21):* built and tested end to end (wave 12, H). The data folder the last 0.x leaves is put together from
fixtures (`crates/app/bounty-board/tests/handover/check.rs`): C1's database, and the settings file of every 0.x since
0.15 (0.15.0, 0.16.0, 0.16.1, 0.17.0, 0.18.0, 0.19.0; the database at 0013 for all but 0.19), its pictures and a log, each written by that release's own code
(`scripts/goldens/h_fixture.py`, the settings by each tag's own `JsonSettingsRepository`), with what the Python app
reads from each settings file in `crates/app/bounty-board/goldens/handover_settings.json` (`scripts/goldens/h.py`).
The real composition opened on it takes the database over with every row as Python reads it, the arms for automatic
entries included, and reads the settings as Python does (`tests/handover.rs`; it never starts the auto-entry timer);
a person's run of the release build on it does the same, keeps a whole copy of
the 0.x file, the pictures and the log (which goes on after the 0.x lines), saves the settings back unchanged but for
where the window was, and opens the folder as its own the next time (`tests/desktop/handover.rs`, opt-in); a revision
older than 0013 is refused before anything changes, said in the error output and, when nothing reads it, in a box asking in
the system's language to update the 0.x copy first (the same file, the box with the release build). For the runs of
the executable (here and the 0.19 tests) the folder's arms for automatic entries are dropped first
(`tests/handover/logged.rs`): all are for events of autumn 2026, long started, and a run would drop them at its start
and alert each player, which a person's run does through the user's own credential store.

## Bridge from the Python updater

Python 0.x copies install updates from `bounty-board-<v>-windows.zip`, its `.b3` and a raw Ed25519 `.sig` over the
BLAKE3 hex (`adapters/release_signing.py`), swapping the whole folder and starting `bounty-board.exe`. So:

- The last Python release (0.19.x) is the **bridge release**: everything 0.x needs to reach 1.0 safely. It ships
  item 26 (done) and nothing else new.
- Every Rust release for at least 6 months also publishes `bounty-board-<v>-windows.zip` (a folder holding the
  one Rust `bounty-board.exe`), its `.b3` and the old-format `.sig` signed with the 0.x key, next to the new
  `bounty-board-<v>-windows-x86_64-portable.exe`, `…-setup.exe`, `.b3` and `.minisig` files.
  `bounty-board-asset-name` names both sets; a test checks both are attached before a release is published.
- Installed copies (Inno Setup, per-user until 1.1.1): the 1.0 installer keeps the same `AppId`, so it upgrades in place and
  keeps the uninstall entry.
- A desktop test installs 0.19 into a scratch folder, points its feed at a local fake serving 1.0's bridge files,
  updates, and checks that the Rust app starts on the same data.

*Status (2026-12-21):* built and tested end to end (P4C, then wave 12's H). The desktop test above runs a real 0.19:
built from the `python` branch at `fd6a6c2` by its own `scripts/build_windows.py` in a scratch worktree, the release key
in its `adapters/release_signing.py` swapped for the public half of `signature::test_keys` (never the real key), and
installed by its own installer compiled under the test-only names (`crates/tools/release/tests/installer/bridge.rs`,
opt-in, development.md "Packaging"). Its feed points at a fake on 127.0.0.1 serving the bridge zip of the release build
with its `.b3` and a `.sig` made with the test key; its own code checks, downloads, checks the signature (before the zip
is asked for), unpacks and starts the helper, as Install and Restart to update do (`driver_0x.py`: only the window is
left out, since an unlicensed 0.19 shows the licence screen, which offers no update); the helper swaps the app folder
and the Rust app starts on the same data folder, takes it over, deletes the 0.19 folder kept aside and quits by its
cross. The 1.0 installer upgrading an install of that real 0.19 is `zero_nineteen.rs`, the Rust app then taking its
data over. Both passed again on 2026-12-22 after their last edits, on a 0.19 rebuilt at `fd6a6c2` with the test key and
this branch's release build (`bounty-board-package build`).

## Port order

Each step ends green (cargo test, clippy with the clean-code limits, rendered tests where there is UI) before the
next one starts; steps inside a phase run in parallel.

1. **Scaffold** (one agent; **built 2026-12-15, controls deferred to phase 3's first step**): workspace, lints (`reference_lint_configs.md`: Clippy limits,
   `deny(warnings)` in CI), CI on GitHub and GitLab (not Codeberg: see design-decisions.md), `docs/design-decisions.md`, `model/i18n` with the 7 locale files, `ui/shared`
   theme and controls from Orin, an empty window that opens and closes cleanly on every quit path, logging.
2. **Model and platform**, in the waves and batches of [`rust-port-map.md`](rust-port-map.md), which maps every
   Python source and test file to its crate and batch (checked by `scripts/rust_port_map_check.py`). The step that
   opens the phase (2026-12-15) built every crate's skeleton, `platform/http` and the boundaries test; then:
   - wave 2, A0: `model/core` (dates, places, tournament types and their diff, prices, the clock, the fan-out, the
     failure kinds, the transaction port) + `model/settings`, the base every other batch imports
   - wave 3: A1 `model/licence` + `platform/vault` + `platform/clavren`; A2 `model/events` + `model/products` +
     `platform/official-site` + `platform/pictures`; A3 `model/stores` + `platform/tcg-plus` (read side) +
     `platform/geocode`
   - wave 4: A4 `model/alerts` + `model/players` + `platform/notify`; B2 `model/update` + `tools/release` +
     `platform/releases` + `platform/windows`; B3 `model/map` + `platform/map-tiles`
   - wave 5: B1 `model/entries` + `platform/tcg-plus` (write side) + `platform/sign-in` (starting with the
     WebView2 spike)
   - wave 6: C1 `platform/database` (schema, Alembic hand-over, every repository) and C2 `model/check` (scheduler,
     site check, board, diagnostics), side by side
3. **UI** (**built 2026-12-21**), in the batches of [`rust-port-map.md`](rust-port-map.md) ("Phase 3: the window"): U0 the shared controls, the
   window's frame and the app on the UI tests' demo world; then the tabs in parallel (U1 to U7), each tested on pages of
   its own and seen in the whole window; then U8, which plugs the finished tabs into the window and tests them together.
4. **Integration** (**built 2026-12-22**: wave 11 on 2026-12-21, wave 12 on 2026-12-22): the real adapters under `app/bounty-board`'s
   composition, so that a person can run it (until then only the tests can), data hand-over end to end, packaging
   (portable one-file exe, per-user installer, its build and test scripts), tag-driven draft release on all forges, the
   bridge. Wave 11 is three batches side by side (P4A the composition, P4B a person's start, P4C packaging and the
   release), then their plug-in; wave 12 is the data hand-over end to end and the bridge from a real 0.19 copy (H),
   the last `desktop_real` tests and the workflow that runs them (R), and the parity evidence (S), then their plug-in
   ("Phase 4 as built").
5. **Parity sign-off**: the checklist below ticked with evidence, live tests through Tor, a build tried on a copy
   of the user's data, then `rust` merges to `main` as 1.0.0 (the user's go was given on 2026-12-20).

### Phase 1 as built (2026-12-15)

- Workspace, `clippy.toml` limits, pinned toolchain, CI (`.github/workflows/rust.yml`, the `rust` job in
  `.gitlab-ci.yml`).
- `model/i18n`: the 7 catalogs (byte-for-byte copies), `t`, plurals, dates, decimals; the Python i18n tests ported.
- `ui/shared`: the 10 themes and their colour arithmetic, kept equal to Python's by a golden. The controls are
  deferred to the first step of phase 3 (design-decisions.md).
- `ui/workspace`: the window (Python's default and least size), its theme following the system, cloaked for the
  test driver, Windows' session end answered after the shutdown steps.
- `app/bounty-board`: options (`--minimized` kept), data folder, Python-format logs, run header, panic logging,
  single instance with the 0.x protocol, the installer's mutex, console Ctrl+C/close/sign-out/shutdown, one
  shutdown that every quit path runs once, start failures shown in a message box.
- Test harness: desktop tests on the real executable (every quit path, second launch, `LOG_LEVEL`), rendered
  baselines of the empty window dark and light, `scripts/rust_goldens.py`, `scripts/rust_port.py` (ported-test
  report, the user guide's checklist, now in `docs/parity.md`), the coverage gate (`cargo coverage`, 99 % of lines).

### Phase 2 as built (2026-12-20)

- `model/*`: every rule of the Python app's `domain` and `application` in 13 crates, ports as traits; `model/check` is
  the site check and its scheduler.
- `platform/*`: HTTP, the official site, TCG+ (read and write), sign-in and page windows (WebView2 in a child
  process), pictures, geocoding, map tiles, alerts (toasts, Telegram, email), Clavren, the vault, releases and
  updates, Windows itself, and the database, which takes a 0.x file over in place after a backup.
- `tools/release`: `bounty-board-sign` and the bridge files for 0.x copies.
- Proof: 2,507 tests pass, 99.47 % of lines covered, every golden equal to Python's. Of 2,747 Python test functions
  1,691 are ported and 83 exempt with a reason; the 973 left belong to the window (phase 3) and to wiring and
  packaging (phase 4). 11 tests against the live sites are ignored until the release gate.
- Left for phase 4, the wiring (`app/bounty-board`) and the packaging:
  - Register the AppUserModelID (without it Windows may drop toasts silently), pass `scheduler::STOP_TIMEOUT` when the
    app closes, and wire the scheduler's lookups as `bootstrap/container.py` does. *Done (P4B, 2026-12-21):* the
    AppUserModelID, named for the process and registered under `HKCU\Software\Classes\AppUserModelId` at each
    person's start (`start/app_id.rs`), its key deleted by the uninstaller. `composition::hold` passes `scheduler::STOP_TIMEOUT`; the lookups are P4A's
    (below).
  - **After an update:** at start, before anything else starts a process, read `BOUNTY_BOARD_WAIT_PID` and
    `BOUNTY_BOARD_UPDATED_FROM` and remove both from the environment, so no child process inherits them
    (`platform/windows`' `packaged::waits_for` and `updated_from` do both); then wait for the old process (`update::wait::wait_for_exit`)
    **before** taking the instance lock, or the new version finds the lock held and quits. *Done (P4B):* `start::Handed`
    takes the three variables (the 0.x `BOUNTY_BOARD_MINIMIZED` too) out of the environment first thing in `main`, and
    `start::app` waits for the old process (`pc::wait_for_old`) before the lock.
  - **Start at logon:** call `RegistryAutostart::carry_over` once at start, with the app's folder: it rewrites a 0.x
    entry, which would start a program that no longer exists. *Done (P4B):* `pc::settle` at a person's start
    (`start/logon.rs`); a refusal is logged in Python's words and the app still starts, as is a refused sync.
  - **The bridge zip's helper:** a 0.x copy starts the new version's `pythonw.exe -m bounty_board --finish-update …`, so
    the bridge zip needs a program of that name that reads its arguments with `update::helper::FinishArgs::parse` and
    runs `update::finish::finish`. *Done (P4C):* `app/bounty-board/src/bin/pythonw.rs` on `bridge_helper.rs` (its tests
    in `tests/bridge_helper.rs`), built by `bounty-board-package build` and packed into the bridge zip beside the app;
    the installer test's 0.x update through the bridge runs it. A 0.x copy starts it with no console and no standard
    streams, so what its log can't hold is said in the start's box (`failure::report_to`), in the system's language: a
    data folder it can't use ends the run before anything moves (`startup.update_no_data_folder`), and a log it couldn't
    open is said once the swap is done (`startup.update_unlogged`), so the update never waits for a click; the box says
    only that the update's details weren't logged, since `updates/result.json` is still written and the next start
    reports the outcome.
  - **The real adapters:** `start::services` refuses a person's run; build `composition::Adapters` from `platform/` there
    as `bootstrap/container.py` does, and call `i18n::configure` with the system's language first. Stop the reads' retries
    (`platform/http`'s `Stopper`) as a shutdown step before the scheduler's, and close the page window before it too.
    *Done (P4A, 2026-12-21):* `composition::Adapters::real` and `composition::open` (`composition/real*`), the system's
    language through `follow_language`, the shutdown's "page window" and "read retries" steps (`Adapters::halts`), the
    scheduler's lookups as the container's (`first`: TCG+ entries, `also`: product pictures). *Done (P4B):*
    `start::Real` builds them for a person's run (`composition::open`) instead of refusing.
  - **Detailed log:** done in phase 3 (`logging::apply_level`, `follow_detailed_log`): the switch changes the running log
    and writes "detailed log on"/"off", unless `LOG_LEVEL` set the level. `test_persistence.py`'s case of the line at the
    next start is still U8's.
  - **Showing a folder:** the real `FolderOpener` (Explorer) in `platform/windows`, given to `composition::System::folders`;
    the demo has a made-up one. *Done (P4A):* `ExplorerFolders`.
  - **One running mark:** `app/bounty-board/src/running_mark.rs` holds the installer's mutex with code of its own; use
    `platform/windows`' `RunningMark` and delete the copy, keeping a name of its own for a driven run. *Done (P4B):*
    `pc::Mark` on `RunningMark`, `running_mark.rs` deleted, a driven run's mark named `BountyBoard.Running.test-<pid>`.
  - **Signing:** `bounty-board-sign`: `sign` for the portable executable and the installer (`.b3` and `.minisig`),
    `sign-bridge` for the bridge zip (`.b3` and the `.sig` 0.x copies check), then `verify`. *Done (P4C), not in CI:* the
    release workflow (`release.yml`, the GitLab `release` job) holds no key and signs nothing; it builds, checks and
    drafts the release, and the maintainer signs the draft's files on their own machine with `bounty-board-sign` or
    `bounty-board-package sign`, which does all three (development.md, "Releases" steps 1-4; design-decisions.md,
    "Signing is a step of its own, on the maintainer's machine").
  - **The licence:** `Licence::activate` and `Licence::check` panic where Python raised an unexpected exception
    (design-decisions.md); catch it around each call made by hand and show it as an unexpected failure. *Done:* the
    licence screen's background jobs catch it and say `failure.bug` (design-decisions.md, "The real adapters").
  - **Pictures not saved yet:** give `composition::Pictures::unsaved` the `platform/pictures`' `HttpPictureReader` on the app's
    client (the demo world draws them). *Done (P4A).*
  - **One HTTP client:** `NominatimGeocoder::new` takes the app's client, as every other service does. *Done (P4A).*
  - **The header's problems** are kept as failures and worded when shown (`model/check`'s `Problem`). *Done (P4A).*
- The release key pair is made and its public halves are in `RELEASE_KEYS` and the README. Left for the user: save both
  secret halves in KeePass, after which the plain files are shredded.

### Phase 3 as built (2026-12-21)

- U0: the shared controls, the window's frame and the app on the demo world (`--test-driver`).
- Wave 8 (U1–U4): the cards two tabs share, the All events, Products, Players and Settings tabs and the licence screen, each
  tested on pages of its own, then wired into the app (`app/bounty-board/src/window.rs`) on the demo world's use cases and
  real database, with whole-app tests and five reviewed baselines per tab in `crates/app/bounty-board/tests/desktop/<tab>/`.
- Wave 9 (U5–U7): the Stores, Map, Tournaments and Alerts tabs, each tested on pages of its own, then wired into the app
  the same way (2026-12-21): Stores and Map share one set of store event cards (one gate for the TCG+ pages read at once),
  the Map tab is the window's `MapDoor` (a Map button looks at a place there, or goes to Google Maps for one it can't
  place; "Pick on map" in Settings waits for a click on it), and every tab of the window is now a real one. Their whole-app
  tests port the Map buttons, home picked on the map and details read once for both tabs.
- The shutdown waits for a save to the vault or the database still under way, up to `scheduler::STOP_TIMEOUT`
  (design-decisions.md); a field still being typed in is saved when the window closes or the session ends.
- U8: the whole window in the app: the tray (its menu by posted commands, `--minimized` opening in it), closing,
  hiding and quitting on every path (the cross quits through the app), the licence screen coming and going while the app
  runs, updates (notice, install, an unsigned or damaged release refused, restart, "Updated to"), restarts that keep
  every tab and filter, automatic entries across tabs, an empty database, and the opt-in `desktop_real` group. Pictures
  now land on the same pixels in every run, and the stand-ins for an empty or loading list sit in the middle of their room.
- Phase 3 closed (2026-12-21): what U8's review left open is done. A licence revoked while the app runs is tested on the
  whole app (`Twist::RevokedLater`: the licence screen says it was revoked, what was typed is saved first, and a window
  in the tray shows itself); the shell's save of every tab's filters is tested with hidden tabs that could not save
  themselves; a failed shutdown step is logged in Python's words; the Japanese input method check turns the IME on
  itself and waits for each key's effect, and real input waits for no time (the `desktop_real` group is still to be
  run). Every state of every tab was looked at in at least one of its looks, all five kinds of look among them, and
  every gate ran three times in a row without a failure. `rust_port.py tests` lists only phase 4's files (P4):
  `test_main.py`, `bootstrap/`, `adapters/windows/` start-up and single instance, the installer and the build.

### Phase 4 as built (2026-12-22, waves 11 and 12)

- P4A, the composition: `composition::Adapters::real` builds every adapter of `platform/` on one HTTP client that follows
  the proxy variables (`composition/real*`), as `bootstrap/container.py` does; the shutdown stops the page window and the
  reads' retries before the scheduler; the system's language is spoken until the settings are read.
- P4B, a person's start (`start/`): what an update handed over taken out of the environment first, the wait for the old
  version before the lock, one running mark, the 0.x logon entry carried over, the AppUserModelID registered, and a
  data folder or log that can't be used told in a box in the system's language (`startup.no_data_folder`).
- P4C, packaging and the release: `bounty-board-package` (build, check, notes, sign), the 1.0 installer beside the
  0.19 one it upgrades, the bridge zip and its `pythonw.exe` helper, `release.yml` and the GitLab `release` job, which
  hold no key: the maintainer signs the draft (development.md, "Releases").
- The plug-in, end to end: the release build `bounty-board-package build` makes runs as a person's on a scratch data
  folder and profile with every request sent to 127.0.0.1:9 (`tests/desktop/release.rs`, opt-in with
  `BOUNTY_BOARD_RELEASE_TEST_BINARY`): it shows the licence screen, also when started for the tray, hands a second
  launch over, and quits by its cross, the tray's Quit and the end of the session through every shutdown step, its only
  warnings the update check the proxy refused, as Python warns of it. The installer compiled around that build under the
  test names upgrades a 0.19 install, starts it as a person's run the same way, installs again over itself and
  uninstalls (`crates/tools/release/tests/installer/release.rs`, with `BOUNTY_BOARD_INSTALLER_TEST_BINARY`). Each
  deletes the AppUserModelID key a person's start writes when it wasn't there before.
- Proof: 4,288 tests pass (51 ignored: the live sites, `desktop_real`, and the release build's runs, which need a
  build named in a variable and were run on one: 5 person's runs and 17 installer tests), 99.45 % of lines covered,
  every golden equal to Python's. Of 2,747 Python test functions 2,622 are ported and 125 exempt with a reason:
  `rust_port.py tests` lists nothing. A release build without the keys signs nothing and says so. The app's tests run
  in a cargo run of their own (`--workspace --exclude bounty-board`, then `-p bounty-board`): in one run of the whole
  workspace the ui crates' dev-dependency on gpui's `test-support` reaches the app's executable, whose quit then can't
  wait for its hooks and logs an error, which the desktop tests catch.
- Left for wave 12 (batch H of the port map, no Python test left to it):
  - **The data hand-over end to end:** a data folder the last 0.x wrote (its database, `settings.json` and pictures),
    opened by a person's run of the release build and compared row by row with what the Python app reads from it.
    The pieces are tested on their own (C1's take-over of the database fixture, A0's settings goldens). *Done (wave
    12, H):* "Data hand-over", its status.
  - **The bridge from a real 0.19 copy:** a 0.19 install updating through a local fake feed to 1.0's bridge zip, then
    starting the Rust app on the same data. A 0.19 build checks the `.sig` with the real 0.x key, which is never used
    here: it needs a 0.19 build that trusts a test key. Until then the swap is proven by the installer test's 0.x
    update through the bridge (`finish` on a real install) and the `pythonw.exe` entry-point tests. *Done (wave 12,
    H):* "Bridge from the Python updater", its status; also the 1.0 installer over an install of that real 0.19.
  - One run of the real `bounty-board.exe sign-in` against the local test site (WebView2 in the child after
    `SetDefaultDllDirectories`), and whether a real toast shows under `com.breren.BountyBoard`: both need a window in
    sight, so they join the opt-in `desktop_real` group. *Done (wave 12, R):* `real::sign_in` (the app's own program on
    `bounty_board_sign_in::test_site`, `userToken` read back, the banner turned down, no token or error in its log;
    passed here cloaked) and `real::toast` (the id registered by `start::register_app_id`, a toast sent by
    `ToastNotifier::windows`, found in Windows' notification history for the id with its link, then cleared, and the
    id's own key, `AppUserModelId\com.breren.BountyBoard`, deleted when it wasn't there before: never its parent, which
    holds every app's id; passed here once). The TCG+ window wears the app's own look (`composition::sign_in_look`). The
    whole `desktop_real` group runs where nobody is at the PC: `.github/workflows/desktop-real.yml`, by hand
    (`workflow_dispatch`), on `windows-2022`, which first makes the desktop 1920 x 1080 and checks it is at 96 dpi
    (asked from a DPI-aware thread: Windows tells PowerShell, which isn't, 96 at any scale), puts every tray icon in
    sight and adds the Microsoft IME for Japanese, then runs the app's group, the IME check and `platform/windows`'
    Explorer test in steps of their own, and uploads their output and any `.actual.png`. A step fails when a
    `desktop_real` test is outside the groups it runs. Not dispatched yet: the maintainer runs it after the wave and
    fixes what the runner shows.
  - Release gate, on a forge: actionlint on the workflows, a first tag run (Inno Setup and `fxc.exe` on
    `windows-latest`), and the release key's two secret halves saved in KeePass.
- Wave 12 put together (2026-12-22): H's hand-over and bridge tests, R's `desktop_real` workflow and S's parity
  evidence name the same tests and the same release-gate steps (the list under ["Parity checklist"](#parity-checklist)).
  The release workflow now runs the hand-over's opt-in runs (`handover::`) beside `release::` on every tag, and skips
  the two tests of a real 0.19, which need a 0.19 built to trust the test key and would otherwise fail there for want of
  it; the installer tests' person's run builds the AppUserModelID's key from the app's own id, as the uninstaller tests
  do. Every opt-in test that needs a build was run again here on fresh ones after its builders' last edits: the
  release build's 5 person's runs and 3 hand-over runs, the 17 installer tests with that build, and both tests of a real
  0.19 (rebuilt at `fd6a6c2` with the test key, never the real one).
- Proof (2026-12-22): 4,390 tests pass in the two cargo runs (59 ignored: the windows the rendered tests' harness
  starts and the screenshot writer, the live sites and `desktop_real`, which wait for the release gate, and the 12 runs
  that need a build named in a variable, all 12 green here on fresh builds), 99.45 % of lines covered over model,
  platform and tools, every golden equal to Python's, fmt and clippy clean on the whole workspace. Of 2,747 Python test
  functions 2,622 are ported and 125 exempt with a reason. Left: phase 5's release gate.

## Tests (parity proof)

- **Ported suite.** Every Python test (4,353 today) is ported to its crate, case by case, with the same name in
  snake case; a script lists Python test names without a Rust counterpart and the list must be empty or each entry
  justified (a Flet-only detail). Types kept: unit, property (`proptest`), regression, golden/contract, real
  database, migrations, i18n parity, logging, lifecycle, entry points.
- **Differential goldens.** For every parser and pure rule with fixtures (`tests/fixtures/`, the 18 HTML/JSON
  files, plus `tests/adapters/golden` and `tests/domain/golden`), the Python app writes its output as JSON once; the
  Rust tests must produce identical JSON. This catches every silent difference in scraping and rules.
- **Rendered UI** (`feedback_tests_rendered_ui.md`, Orin's `tests/rendered` driver as the base): a driver process
  on a scratch demo database, posted input, `PrintWindow`, the window cloaked unless
  `BOUNTY_BOARD_SHOW_TEST_WINDOW=1`, reviewed baselines per tab in dark and light, at minimum width and in the
  longest locale, scratch folders outside the user profile (items 36–38).
- **Real input** (`desktop_real`, opt-in): title-bar drag, border resize, wheel, Ctrl+A/C/V/Z, drag and drop,
  hover tooltips, Tab order, tray click, first click on an unfocused window (item 39).

## Parity checklist

Ticked only with evidence (a test name or a screenshot), which [`parity.md`](parity.md) gives line by line (batch S of
phase 4, 2026-12-21; `tests/parity.rs` fails when a test it names is gone, or a guide line, alert kind, refusal code or
setting has no evidence):

- [x] Every section of `docs/user-guide.md`, paragraph by paragraph (the checklist is generated from its headings
      and bold terms: `scripts/rust_port.py checklist` writes it into `parity.md`, section 1).
- [x] Every alert kind in `domain/alerts.py` delivered on every channel (Windows, Telegram, e-mail) (section 2).
- [x] Every TCG+ refusal code in `adapters/tcg_plus/refusals.py` worded in all 7 languages (section 3).
- [x] Every setting in `domain/preferences.py` read, shown, saved and remembered (section 4).
- [x] Every thread and shutdown step in `docs/architecture.md` has its Rust counterpart and stops on every quit
      path, including Windows sign-out and shutdown (item 27) (section 5).
- [x] Data hand-over and bridge tests green (batch H of phase 4, 2026-12-21; the evidence is in [`parity.md`](parity.md),
      above section 1). On every run: `golden_the_settings_file_of_every_0x_since_0_15_loads_as_the_python_app_reads_it`,
      `golden_a_0x_data_folder_is_wired_as_the_python_app_left_it`,
      `entry_point_a_person_run_refuses_a_0x_database_at_an_older_revision_and_changes_nothing`. Opt-in, green on
      2026-12-22 on this branch's release build, and run again on the build that ships (the release workflow runs the
      first three on every tag; the two of a real 0.19 wait for the release gate, below):
      `release_a_persons_run_takes_over_the_data_folder_of_every_0x_since_0_15`,
      `release_the_next_run_on_a_folder_taken_over_opens_it_as_its_own`,
      `release_a_persons_run_on_an_older_0x_revision_asks_in_a_box_to_update_0x_first`, and, on a real 0.19 built at
      `fd6a6c2` with the test key trusted,
      `entry_point_a_0_19_install_updates_itself_through_the_bridge_and_this_app_takes_its_data_over` and
      `entry_point_the_release_setup_upgrades_a_real_0_19_install_and_takes_its_data_over`.
- [x] Start-up time and memory measured against 0.19 on the same data, and not worse (section 6: about a third of
      0.19's time and memory).

Phase 5 waits for the release gate, which runs where the work so far could not (no live service, no real input, no
release key here). Each is ticked with its evidence when it is done:

- [x] Live tests green through Tor or a proxy the user starts: every `live_*` test of the workspace, the two live
      licence tests with `BOUNTY_BOARD_LICENCE_TEST_KEY` set. *(2026-12-22, through Tor: 7 of 10 green; the other 3
      were refused by the sites at Tor's exits — TCG+ answers 403 and Tixr's DataDome blocks them — not a change on
      the sites. Rerun them through a proxy that isn't a Tor exit to tick this. 2026-12-23, on
      1.1.0: 8 of 10 green, TCG+ among them; the two of Tixr's page are still refused at Tor's exits.
      2026-12-24, on 1.1.1's code: those two green, with `NO_PROXY` sending only Tixr and DataDome's hosts straight out
      and the rest through Tor.)*
- [x] The `desktop_real` group green on the runner: push, then Actions, desktop-real, Run workflow
      (`.github/workflows/desktop-real.yml`); fix what it shows (most likely the display, IME or tray steps, or the
      toast history check), and tick this with the run's link. *(2026-12-23: green in
      https://github.com/Ran-n/bounty_board/actions/runs/51242456543, both jobs; the Japanese IME check runs on
      windows-2025, because on windows-2022 leaving the IME waits 600 s for a service the image turns off.)* Never run whole here: the tray click, Ctrl+A, the wheel,
      the title-bar drag, the Japanese IME and the Explorer test take the real mouse, keyboard or focus.
- [x] The two tests of a real 0.19 copy rerun on the build that ships
      (`entry_point_a_0_19_install_updates_itself_through_the_bridge_and_this_app_takes_its_data_over`,
      `entry_point_the_release_setup_upgrades_a_real_0_19_install_and_takes_its_data_over`; development.md,
      "Packaging"). The release workflow runs the other opt-in ones (`release::`, `handover::`, the installer's) on
      every tag.
      *Done (2026-12-23):* both passed (2 passed, 170.9 s) with the shipped v1.0.0 portable executable and bridge zip
      downloaded from the GitHub release (`.b3` checked) and a 0.19 test build from branch `python` (`ee5aa6f`).
- [x] Actionlint on the workflows and a first tag run on a forge (Inno Setup and `fxc.exe` on `windows-latest`).
      *Done:* actionlint 1.x on `.github/workflows/*.yml` reports nothing (at `9c115a1`, and again on 2026-12-23 after
      `ci.yml` and the `goldens` job went); the release workflow's run on the tag `v1.0.0` succeeded
      (https://github.com/Ran-n/bounty_board/actions/runs/51222398927).
- [x] The release first look: each file of the draft installed and started, its icon everywhere, a cold start looked
      at frame by frame, and `docs/screenshots/map.svg` retaken from the Rust app with real tiles (the demo's tiles
      are made up; the picture is still the Python app's). *(2026-12-23: the shipped portable build started on a
      scratch PC with every request through Tor: its icon in the title bar, the first frame captured (0.8 s) already
      the finished licence screen, no white or default splash, a clean quit by the sign-out path. The setup was not
      installed here, because it carries the real AppId and would upgrade the user's own 0.19; the release workflow's
      installer test and the two real 0.19 tests above cover it. The map picture was retaken on 2026-12-23 by
      `docs_screenshot_of_the_map_with_real_tiles`, the demo with the `real-tiles` twist, its tiles fetched through
      Tor. The setup was installed on a GitHub runner with 1.1.0's files, over 1.0.0: icons, shortcuts and entry right,
      cold starts filmed in both looks with no white frame, nothing left after uninstalling.)*
- [x] A build tried on a copy of the user's data (never the real data folder). *(2026-12-22: the release-gate trial
      on a copy: taken over row for row, a live check through Tor with no errors, clean quits.)*
- [ ] The release key's two secret halves saved in KeePass, then the plain files shredded.
- [x] At the merge, the Python app's CI goes with `src/`: `.github/workflows/ci.yml`, GitLab's `check` job and the
      `python`, `python-lint` and `goldens` jobs of `scripts/ci.sh` (with `rust_goldens.py`, `rust_port.py` and their
      call in `rust.yml`), and the no-argument run of `ci.sh` becomes `rust` (Windows) or `rust-lint`. The Rust jobs
      already run on `main`: `rust.yml` on pushes there, GitLab's `rust` job on `main` and on merge requests.
      *Done (2026-12-23):* the Python app (`src/`, `tests/`, `pyproject.toml`, `uv.lock`, the Python-only scripts) and
      its CI left `main` after 1.0.0; its code stays on branch `python`. The goldens are fixed reference data now,
      checked by the crates' tests in the Rust jobs (development.md, "Goldens").

## Folded TODO items

| Item | Becomes |
|---|---|
| 27 sign-out/shutdown | shutdown requirement in step 1 and the checklist |
| 28–31 minisign, signing tool, key custody, limits, wording | `model/update` + `tools/release`, from Orin |
| 32 one-file portable, self-replace | packaging in step 4 |
| 33 build names from one function | `bounty-board-asset-name` |
| 34 tag-driven CI release | step 4 |
| 35 installer fixes | `packaging/windows/` in step 4 |
| 36–39 test window, scratch, baselines, real input | test harness in steps 1 and 3 |
| 40, 49 schema guard, notification kind, rule order | `platform/database` schema and tests |
| 41–47 lint limits, file splits, long functions, flags, quiet excepts | Clippy config from day one; obsolete for Python |
| 48 logger tree | `tracing` setup in step 1 |
| 50 About section | `ui/settings` |
| 51–54 README, CONTRIBUTING, CHANGELOG, design decisions | docs in step 4 (53 can be done on `main` now) |

When this plan is approved, those items are deleted from `TODO.md` (they live here) and item 53 stays.

## Risks

| Risk | Why | Mitigation |
|---|---|---|
| Map drawing | No gpui map widget; tiles, pan/zoom and labels by hand | Port the pure layout code first with its tests; build the element in step 3 early; Orin's custom elements as reference |
| WebView2 sign-in | `wry` in a child process is new to these projects | Spike in step 2 before the rest of `entries`: sign in, read `userToken`, cookie banner, visit with a token, log writes |
| Text input | gpui 0.2.2 ships no stock text field | Orin's input control; real-input tests for Ctrl shortcuts |
| TCG+ firewall | Bursts of writes get 403 | One write at a time, as in Python; never probe live writes (memory: `project_tcg_plus_probing.md`) |
| Silent scraping differences | Hand-ported parsers drift | Differential goldens against the Python output |
| Data loss at hand-over | One-way migration | Refuse unknown revisions; back up the database file before the first Rust start (`bounty_board.db.0x-backup`); hand-over test on a real-shaped copy |
| Size of the job | ~29k lines of Python, 4,353 tests | Workflow per crate with verification; parity checklist gates the merge |

## Workflow shape

Per phase, one agent per row of the port order, each in its own crate folders of the `rust` working tree, with: the
crate's section of this plan, the Python files it replaces, the Python tests to port, and the goldens. Each agent's
work is checked by a second agent (tests run, clippy clean, ported-test list empty, file and function sizes) before
it is accepted. Nothing is committed: each phase ends with a stop for the user (baselines to review, commit if
asked). Phase 2 is 10 builders in 5 waves after its opening step
([`rust-port-map.md`](rust-port-map.md)) and phase 3 about 11, run in batches of at most 4, each builder followed by
its checker.
