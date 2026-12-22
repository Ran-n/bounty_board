<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/10/05 09:28:45.849212
+ Revised: 	2026/12/22 17:18:51.567300
-->

# Development

## Setup

You need [rustup](https://rustup.rs/) with the Visual Studio C++ build tools it asks for (it installs the toolchain
`rust-toolchain.toml` pins on the first `cargo` command), and for a `--release` build the Windows SDK, whose `fxc.exe`
gpui compiles its shaders with (`winget install Microsoft.WindowsSDK.10.0.26100`, or `GPUI_FXC_PATH` naming another
`fxc.exe`). The Python app beside it (`uv sync`, `uv run bounty-board`) is the 0.x reference until 1.0 ships.

```powershell
cargo run --release -p bounty-board                  # open the window
cargo run --release -p bounty-board -- --minimized   # start hidden in the tray
```

Set `BOUNTY_BOARD_HOME` to a scratch folder to keep test runs away from your real data (and see "Seeing the window"
below for a run that reaches no live service). To try the new-version notice and the in-app update without the forges,
set both `BOUNTY_BOARD_RELEASES_URL` and `BOUNTY_BOARD_GITLAB_RELEASES_URL` (`platform/releases`, `forge.rs`) to
addresses serving a release JSON of your own: the first in the shape of GitHub's `/releases/latest` (`tag_name`,
`html_url`, `assets[]` with `name` and `browser_download_url`), the second in GitLab's
(`/releases/permalink/latest`: `tag_name`, `_links.self`, `assets.links[]` with `name` and `direct_asset_url`). The
check asks both side by side, so with only the first set it still asks gitlab.com, and a real release there can be
offered over yours. The notice works with any such JSON. **Install** needs the release's
`bounty-board-<version>-windows-x86_64-portable.exe` with its `.b3` and its `.minisig`, signed with the release key,
which only the maintainer has, or, on a debug build only, with the key whose public half (hex) is in
`BOUNTY_BOARD_UPDATE_KEY` (`model/update`, `signature.rs`). Leave out the `.minisig`, or sign with another key, to see
*This update isn't signed by Bounty Board, so it wasn't installed.* A build from source never installs an update: a
debug build acts as a release build when `BOUNTY_BOARD_RELEASE_TARGET=windows-x86_64` is set at run time
(`model/update`, `names.rs`).

Without `BOUNTY_BOARD_HOME`, `cargo run -p bounty-board` is a person's run on the installed app's data folder: it takes a
0.x database over (a copy kept as `bounty_board.db.0x-backup`; rust-rewrite.md, "Data hand-over") and brings the schema
to the source's newest version. An installed copy older than that version then refuses to start
(`startup.database_newer`). Use a scratch folder for unreleased migrations, or install the release that ships them.

## The Rust rewrite (`rust` branch)

The branch rewrites the app in Rust + gpui ([`docs/rust-rewrite.md`](rust-rewrite.md): plan, phases and every
decision; [`docs/design-decisions.md`](design-decisions.md): where it departs from the usual layout). The Python
app stays beside it until 1.0 ships: the goldens, the ported-test report and the bridge test read it.

```powershell
cargo run -p bounty-board --features test-driver -- --test-driver   # the window on demo data, see "Seeing the window"
cargo fmt --all
cargo clippy --locked --workspace --all-targets -- -D warnings   # the clean-code limits (clippy.toml)
cargo test --locked --workspace --exclude bounty-board   # unit, golden and rendered tests of every other crate
cargo test --locked -p bounty-board         # the app's own and its desktop tests, in a cargo run of their own: built
                                            # with the rest, the executable gets gpui's test support, which waits for
                                            # no quit hook and logs an error at every quit (the app says so at start)
cargo test -p bounty-board --test desktop -- --ignored --test-threads=1 real::   # desktop_real: the real mouse and
                                            # keyboard (title drag, wheel, Ctrl+A, tray click, Japanese IME); run alone;
                                            # the IME check needs Japanese with the Microsoft IME in Settings, Language,
                                            # and turns the IME on and back itself; the tray click needs the icon
                                            # pinned to the taskbar, out of the overflow area; also the TCG+ window of
                                            # `bounty-board.exe sign-in` on a local fake site and a real toast. Nobody at
                                            # the PC: Actions, desktop-real, Run workflow (.github/workflows/desktop-real.yml)
                                            # runs the group, the IME check and platform/windows' Explorer test on a
                                            # GitHub runner set up for them, and uploads the output and any .actual.png
cargo test -p bounty-board-windows --lib -- --ignored --test-threads=1 desktop_real   # desktop_real of platform/windows:
                                            # a folder shown in a real Explorer window, which takes the keyboard
$env:BOUNTY_BOARD_RELEASE_TEST_BINARY = "<dist>\bounty-board-<version>-windows-x86_64-portable.exe"
cargo test -p bounty-board --test desktop -- --ignored --test-threads=1 release::   # the release build as a person's
                                            # run (scratch folders, every request to 127.0.0.1:9): licence screen, every
                                            # way out, no error logged; its window shows, so run it alone
cargo test -p bounty-board --test desktop -- --ignored --test-threads=1 handover::   # the same build on the data
                                            # folder the last 0.x left: taken over row for row for each 0.x since 0.15,
                                            # an older revision refused in a box (see "Data hand-over" in rust-rewrite.md)
cargo coverage                              # the gate: 99 % of lines in model/, platform/, tools/
uv run python scripts/rust_goldens.py       # rewrite the goldens after changing Python code a golden reads
uv run python scripts/rust_port.py tests    # Python tests with no Rust counterpart yet
uv run python scripts/rust_port.py tests --path tests/adapters/tcg_plus   # only those under a folder or glob
uv run python scripts/rust_port_map_check.py  # docs/rust-port-map.md still places every Python file (--write: totals)
uv run python scripts/rust_port.py checklist  # refresh the user guide's checklist in docs/parity.md (ticks kept)
$env:BOUNTY_BOARD_WRITE_SCREENSHOTS = '1'; cargo test -p bounty-board --test desktop -- --ignored screenshots::   # retake docs/screenshots from the demo at 100 %
                                            # (all but the Map's); look at every picture before keeping it
uv run python scripts/rust_credits.py       # after a change of dependencies: the third-party licences in About's licence
                                            # fold (needs cargo-about); then rewrite and look at settings_about_licence_*
```

- **Crates** live in `crates/<app|model|platform|ui|tools>/<name>`, named `bounty-board`, `bounty-board-<name>`
  and `bounty-board-ui-<name>`. The toolchain is pinned in `rust-toolchain.toml`. `model/` holds the rules and
  the ports (traits); `platform/` implements them; `app/` wires them (`docs/design-decisions.md`, "Dependency
  direction"; `tests/component_boundaries.rs` checks it). Every crate and every third-party crate is in the root
  `[workspace.dependencies]`: a crate's manifest names them with `x.workspace = true`.
- **The port map** (`docs/rust-port-map.md`) says which crate and build batch each Python file goes to; after
  moving a file between crates, edit its row and run `scripts/rust_port_map_check.py --write`.
- **HTTP** goes through `platform/http` only: one client with the app's User-Agent, timeouts, retries of reads
  (stopped at shutdown through its `Stopper`), body limits and the route out (`Route::Direct` by default, or a
  `socks5h://`/`http://` proxy). Its tests use local servers on 127.0.0.1, never the network.
- **Goldens.** `scripts/rust_goldens.py` writes what the Python app computes to
  `crates/<group>/<crate>/goldens/*.json`; the crate's tests compare their own output with it. CI fails when a
  golden is out of date.
- **Ported tests.** A Python test counts as ported when a Rust test has its name, `test_` taken off, after a type
  prefix (`test_`, `unit_`, `regression_`, `lifecycle_`, `entry_point_`, `property_`, `rendered_`, `golden_`).
  One with no Rust counterpart goes in `scripts/rust_port_exempt/<batch>.txt` (or `rust_port_exempt.txt`, for no batch) with its reason.
- **Desktop and rendered tests** start a real window in a process of its own, cloaked, and drive it without the mouse,
  the keyboard or the focus: see [A rendered test](#a-rendered-test). Those of the whole app
  (`crates/app/bounty-board/tests/desktop`, a folder for each tab, baselines in `tests/baselines/<tab>/`) run on the demo
  world of `crates/app/bounty-board/src/demo.rs`.
- **Features for tests only**: `test-support` (a model crate's fakes), `test-driver` (the window's half of the UI tests,
  and in the app the demo world) and `test-harness` (the tests' half). A crate turns them on in its dev-dependencies,
  `test-driver` through one on itself; a build for the user has none. Check both: `cargo clippy` covers the tests'
  build, `cargo clippy -p bounty-board` the user's.
- **Seeing the window**: the demo world, on a folder that is not yours, until its input closes (Ctrl+C):

  ```powershell
  $env:BOUNTY_BOARD_HOME = "$env:PUBLIC\bounty-board-tests\look"; $env:BOUNTY_BOARD_SHOW_TEST_WINDOW = "1"
  cargo run -p bounty-board --features test-driver -- --test-driver
  ```

  A plain `cargo run -p bounty-board` is a person's run: your own data folder and the live sites, TCG+, Clavren and
  your alert channels. To try it without either, give it a scratch folder and a proxy that answers nothing (the client
  follows the proxy variables), and never sign in there:

  ```powershell
  $env:BOUNTY_BOARD_HOME = "$env:PUBLIC\bounty-board-tests\person"
  $env:HTTPS_PROXY = $env:HTTP_PROXY = $env:ALL_PROXY = "http://127.0.0.1:9"
  cargo run -p bounty-board
  ```

  It still writes to this PC's registry what any start does: the start-at-logon entry when the setting asks for it (and
  a 0.x one carried over), and the app's AppUserModelID (`HKCU\Software\Classes\AppUserModelId\com.breren.BountyBoard`).
  Whole-app tests of a person's run (`tests/desktop/person.rs`) only take paths that end before the window: handing
  over to the copy that runs, the wait after an update, a data folder that can't be used. The release build's window, on
  the licence screen, is `tests/desktop/release.rs`'s, opt-in since it shows (below); it deletes the AppUserModelID's
  key afterwards when it wasn't there before, and only reads the start-at-logon entry. Whether it was there is read
  strictly: any error but "not there" fails the test, since read as missing, a key the installed app wrote would be
  deleted.
- **The start** (`src/start.rs`, Python's `__main__.py`) is a sequence of steps of a `World`: the app's (`start::Real`)
  or the recording one its tests use. `main` first takes what an update handed it out of the environment
  (`BOUNTY_BOARD_WAIT_PID`, `BOUNTY_BOARD_UPDATED_FROM`, `BOUNTY_BOARD_MINIMIZED`) before any thread or child exists;
  `sign-in` and `read-page` run a web window's process only; the app opens its log, installs the crash hooks
  (`crash_hooks.rs`), writes its header, waits for the copy an update replaced, takes the lock, holds the installer's
  mark, builds the use cases, carries a 0.x logon entry over, registers the AppUserModelID, and opens the window. A
  failure before the window is said in a box (`failure.rs`) when nothing reads the error output, in the system's
  language before the settings are read; one before the log exists (a data folder that can't be used, a log that can't
  be opened in it) too, as `startup.no_data_folder` with the reason, which Python only wrote on its console. The
  listener for second launches is stopped at shutdown, waited for at most 3 s (`instance.rs`, Python's
  `join(timeout=3)`), so a wake-up that never reaches it is logged and never keeps the app from quitting.
- **Logs** are the Python app's: the same folder, file names, rotation and line format, and `LOG_LEVEL`.
- **A development build is a console program** (the log shows in the terminal, Ctrl+C quits through the
  shutdown steps); a release build has no console. The desktop tests start it with `CREATE_NO_WINDOW`.
- **The language is the process's**: a unit test of the app crate that chooses it, compares with what it says, or
  builds the app (its use cases follow the settings' language, at once and on every save) holds it with
  `one_language::language_alone()`, or through `one_language::Scratch`, the scratch folder the composition and demo
  tests build on. A second hold on the same thread is the same hold, so the two can nest.
- **Scratch folders** of the desktop tests are under `%PUBLIC%\bounty-board-tests`, outside the user's profile,
  since the app logs its data folder; the helper refuses a path that names the user.
- **CI**: every check is one script, `scripts/ci.sh`, which the workflows call: run `bash scripts/ci.sh rust` (Windows:
  format, lint, every test, the coverage gate, the goldens) before a push, or `bash scripts/ci.sh` for every job this PC
  can run. Its jobs: `lint`, `domain` (model, platform and tools under the coverage gate), `ui-1` to `ui-4` (the
  interface crates in the shards of its `UI_SHARDS`), `app`, `goldens`, and `rust` for all of them; `python`,
  `python-lint` and `rust-lint` (Linux: format, and the crates that need no window). `.github/workflows/rust.yml` runs
  `lint`, `domain`, the four `ui-*`, `app` and `goldens` side by side, each in a job of its own with its build cache,
  on pushes to `main`, `rust` and `ci/**` and on pull requests into `main`, and keeps only the runner's setup
  (toolchain, cache, cargo-llvm-cov, uv, `.github/scripts/desktop.ps1`'s desktop of 1920 x 1080 at 100 %) in its
  YAML; the `rust` job of `.gitlab-ci.yml` calls `rust-lint` on `main`, `rust` and merge requests;
  `.github/workflows/release.yml` on a tag ("Releases"); `.github/workflows/desktop-real.yml`, started by hand, for the
  `desktop_real` group on a runner nobody sits at. The Python app's `.github/workflows/ci.yml` (`python`) and GitLab's
  `check` job (`python-lint`) run on `main` until the Python app goes at the merge. No Codeberg CI (design-decisions.md,
  "CI on GitHub and GitLab only").

### A rendered test

A window under test is either **a page** (one view of a crate on made-up services, served by the crate's own test binary)
or **the app** on its demo world. Test a tab on pages of its own; in the whole app only what needs more than one tab, the
header, a restart or the tray. The rules are in [`rust-port-map.md`](rust-port-map.md), "The UI tests"; this is one test
from start to end, for a Products tab whose chips filter its tiles.

**1. The view names what a test touches and says what it shows.** `.located(name)` is the last call on an element; the
shared controls do it with their ID. `Inspect` tells what a person would see, never how it is drawn, and nothing of the PC.

```rust
// crates/ui/products/src/lib.rs
div().child(tile).located(format!("product-{id}"))

#[cfg(feature = "test-driver")]
impl Inspect for ProductsTab {
    fn inspect(&self, _: &Window, _: &App) -> Value {
        json!({"shown": self.shown().len(), "category": self.category})
    }
}
```

**2. The test binary serves the page**, in an ignored test the others start by its full path:

```rust
// crates/ui/products/tests/products/filtering.rs
#[test]
#[ignore = "the window the other tests start"]
fn page() {
    driver::serve("filtering::page", |window, cx| ProductsTab::new(demo_services(), window, cx));
}
```

**3. A test drives it**, by name, and waits for what it did, never for a time:

```rust
#[test]
fn rendered_a_category_chip_narrows_the_tiles() {
    let app = App::page("filtering::page");
    app.click("category-decks");
    let state = app.wait_for("the decks alone", |state| state.page()["shown"] == 1);
    assert!(state.visible("product-1").is_none());
    app.look("gruvbox", Appearance::Light, "es");
    app.resize(760.0, 820.0);
    app.assert_looks(env!("CARGO_MANIFEST_DIR"), "decks_narrow_spanish");
    app.close();
}
```

**4. The first run fails** and writes `decks_narrow_spanish` (its name ends in the scale, 96 dpi) to the
crate's `tests/baselines`. Open it and look as a user would: cut or overlapping words, uneven gaps, colours that can't be read. Fix the view before keeping it. Later a
capture that differs is saved beside it as `….actual.png` (ignored by git); `BOUNTY_BOARD_UPDATE_BASELINES=1` rewrites
them all, each to be looked at again. Take each look dark and light, at 1180 and at 760 wide, and in Spanish at 760. A
baseline passes with up to 60 pixels changed, which one digit of small text is not over: assert the words on the state.

What a test can ask of `App`:

| To | Call |
|---|---|
| show a tab, a theme, a look, a language, a width | `show(Show { tab: Some("map"), ..Show::default() })` on the app; `look` and `resize` on a page |
| click, hover, drag | `click(name)`, `click_at`, `double_click(point)`, `right_click(name)`, `hover(name)`, `drag(from, to)` |
| type, press a key, a shortcut | `type_text(text)` (into a focused field), `press(Key::Right)`, `shortcut("ctrl-a")` |
| maximize, minimize, go back to the normal place | `maximize()`, `minimize()`, `restore()` |
| scroll | `wheel(name, Notches::Down(3))` |
| know what is shown | `state()`, `wait_for(what, \|state\| …)`: `page()`, `visible(name)`, `label(name)` (a button's words), `messages()`, `links()` |
| compare the look | `assert_looks(env!("CARGO_MANIFEST_DIR"), "events/list_dark")` |
| quit | `close()`, `post_close()` and `exit()`; `close_and_keep()` then `App::start_in` for a restart |

Every answer is checked: a command the window refuses fails the test, and so does a state that holds this PC's user name or
profile folder.

**In the whole app**, start it with `on_tab("products")` (`crates/app/bounty-board/tests/desktop.rs`) in the tab's folder,
`tests/desktop/products/`, and take its looks with `assert_every_look` (`assert_every_look_at` for a part of a page that
has to be scrolled into sight again after each change of look). The clock stands at 2026-10-04 10:00 UTC; there are four
event pages on the official list (and one taken off it), four tournaments, four store events, three products, two players
(Ana is signed in to TCG+ and has a rule of automatic entries) and seven alerts, which a channel that is always on writes
down (port `sent`), as the Python app's desktop world does. `App::errors()` is the log of warnings and errors, empty when
nothing went wrong. The Settings tab shows the data folder as
`D:\Bounty Board demo` (`demo::SHOWN_FOLDER`). What is asked of the world outside is in `outside.jsonl`:
`bounty_board::demo::outside::asked(app.home())`. For another world start it with a `Twist`:
`app().environment(TWISTS_ENV, "new-version")`, several joined by commas: `unlicensed`, `new-version`, `slow-vault` (a save
to the credential store takes two seconds), `tray` (the real tray icon, its menu written down as it is shown),
`from-source` (a build from source: no app folder, so no new version is looked for or offered; every other world is a
release build in its app folder), `unsigned` and `damaged-download` (a release the app must refuse),
`version-later` (the new version comes out once the test writes `version_out`, and the clock moves a day on),
`refused-saves` (settings saves fail while `refuse_saves` says so, or panic when it says `panic`), `broken-step` (a
shutdown step panics), `auto-entry` (the clock runs, and event 101 opens 40 seconds in), `late-window` (the window opens
only once a quit is asked for) and `empty` (a first start on nothing: the site and the shops list nothing and no player
is added). The demo's releases are
signed with the tests' own throwaway key (`signature::test_keys`), never a release key. A new kind of world is a new `Twist`, and new data goes in `src/demo/data.rs`: every name invented,
every address `.test`. Two places can't be put on the map on purpose: the geocoder doesn't know Sydney, and TCG+ gives no
position for Coruña Duel Hall, so their Map buttons go to Google Maps. Every tab is wired to the use cases in
`src/window.rs` (Stores and Map in `src/window/places.rs`, with the door the window opens the Map tab by).

## Backlog

[`TODO.md`](../TODO.md) holds the planned work; ideas not planned yet go in `BACKLOG.md` (created with its first item). Each `TODO.md` item holds everything needed to implement it (behaviour, files, tests, docs, done-when), so it can be picked up and finished from the item alone; delete it once done.

## Tests

```powershell
uv run pytest            # everything
uv run pytest --cov      # with coverage; fails under 99% (fail_under in pyproject.toml: raise it as coverage grows)
uv run pytest -m regression  # the pinned bug fixes (each fails on the code before its fix)
uv run pytest -m ui      # only the Flet widget-tree tests
uv run pytest -m live    # contract test against the real official site, events and product list (needs the network; not in "everything")
                         # with BOUNTY_BOARD_LICENCE_TEST_KEY set to a test licence's key, also activates and checks it on clavren.breren.com
uv run pytest -m desktop      # the real window, every tab, tray and restarts (Windows; your mouse and keyboard stay yours; ~5 min; not in "everything")
uv run pytest -m desktop_real # what only real input shows: title-bar drag, wheel, Ctrl+A (takes over the cursor: run it away from the PC)
```

| Kind | Where | What |
|---|---|---|
| Unit + property | `tests/domain/` | parsing, diffing, calendar, preferences (hypothesis for dates, registration notes and diff invariants) |
| Adapter | `tests/adapters/` | parser against saved real pages in `tests/fixtures/`, SQLite repositories on a real migrated database, notifiers with mocked SMTP/HTTP, Windows pieces with fakes, the TCG+ sign-in window's socket hand-over with a fake process and its page loop with a fake pywebview window |
| Use case | `tests/application/` | check site, timed alerts, dispatch, board, scheduler, wired to a real database and fake ports |
| UI | `tests/ui/` | real Flet control trees built against a fake page |
| Desktop | `tests/desktop/` | the real app (`tests.desktop.harness`: its UI, scheduler and tray over an offline world of tournaments, stores, products and pictures in a throwaway data folder) driven like a person would: every tab's filters, pages and buttons, "Check now", alerts, players, settings (theme, language), the tray menu, close to tray and restarts |
| Architecture | `tests/test_architecture.py` | layer dependency rules |

The licence runs against an in-memory Clavren that signs real Ed25519 tokens (`tests/licence_fakes.py`); every UI and desktop test starts licensed, except the desktop world with `BOUNTY_BOARD_TEST_UNLICENSED` set (`tests/desktop/test_licence.py`). Never write a real licence key in the repository: a test licence works on any number of computers.

When the official site changes, save fresh copies of the pages into `tests/fixtures/` and update the parser tests.

The parser never fails quietly. `venue_count` counts the venues a page names (every `Venue:` label, every **Location** / **Venue** entry) independently of the event parsing; when it finds more than became tournaments, the check logs a warning, marks the run with **some pages failed**, and alerts once per page. `test_every_venue_a_saved_page_names_becomes_an_event` holds every fixture to that, and `uv run pytest -m live` does the same against every page on the real site: run it before a release and whenever the app reports unread venues. A new layout is then a new fixture, a parser branch and an entry in that test.

Desktop tests never touch your mouse or keyboard. Clicks, hovers and keys are posted as window messages straight to the Flutter view (`tests/desktop/window.py`), the tray icon and its menu get theirs the same way (`tray.py`), and screenshots use `PrintWindow`, so the window can sit behind others. Each test module opens its own window on a fresh data folder, filled before the window opens by one check whose venue, price and picture lookups the world waits for before filling anything still missing itself (so two threads never save the same picture); the window shows up on screen but you can keep working. Scrolling is the one exception to driving it like a person: Flutter places a wheel turn at the real cursor, so tests ask the harness to scroll the open tab (`remote.py`), and the `desktop_real` tests check the wheel itself, a title-bar drag (window placement) and a Ctrl chord with the real cursor.

They read pixels, not controls (Flutter only exposes its widgets to UI Automation while a screen reader is on), and check what each click did in the data folder too: `settings.json`, the database, the alerts the world records in `sent.jsonl` and the log (`app_data.py`). Every position a test clicks is named once in `board.py`, in window coordinates for the harness's fixed 1180 x 820 window at 100% scale; a layout change is fixed there. A failing test leaves a PNG of the window next to its data folder (the path is in the report).

## Diagnosing a report

Ask for the zip from Settings → System → **Save diagnostics…** (or just `bounty_board.log` from **Open logs folder**). Each run's log starts with a `==== Bounty Board <version> started ====` block naming the build, Python, Flet, Windows, the data folder and the log level; every line carries the thread name. Errors from window handlers (`flet`), background threads and async tasks (`bounty_board.crash`) are there with their tracebacks. For more detail, have the user turn on **Detailed log** and repeat what went wrong.

## Lint, format and types

```powershell
uv run ruff format src tests scripts
uv run ruff check src tests scripts
uv run pyright
```

Pyright checks the folders listed under `[tool.pyright]` in `pyproject.toml` and must report no errors. A `# pyright: ignore[rule]` needs a reason next to it. Today there are four: two CPython private members in `adapters/windows/socket_close.py`, Flet's private `_isolated` flag that `ui/shell.py` sets on tabs not shown, and the layout keywords `toolkit.plain_button` forwards to Flet unchanged.

## Continuous integration

`scripts/ci.sh` runs the checks every CI runs, one job per argument (the list and the workflows that call each are under
"CI" in [The Rust rewrite](#the-rust-rewrite-rust-branch)). `bash scripts/ci.sh rust` runs the Rust app's: format, lint
at the clean-code limits, the model, platform and tools tests under the coverage gate, the interface crates' shards, the
app's tests and the goldens. `bash scripts/ci.sh` with no argument runs every job the PC can run: on Windows the Python
app's (`python`: a locked install, format, lint, the type check and its tests with the coverage gate) and then all of
`rust`, which takes a while; on Linux `python-lint` and `rust-lint`. GitHub runs everything on Windows; GitLab has only
Linux runners, which can't build the window, so it runs `python-lint` and `rust-lint`. Codeberg runs no CI: its hosted
runners stop a job after 10 minutes and are meant for free/libre projects (design-decisions.md, "CI on GitHub and GitLab
only").

## Translations

Every user-facing text goes through `bounty_board.i18n` (`t`, `tn`, `label`, `format_date`); no literal strings in views or alerts. To add or change a text, edit `src/bounty_board/i18n/locales/en.json` and the same key in every other catalog; `uv run pytest tests/i18n` fails on a missing key or a placeholder the code doesn't fill.

To add a language:
1. copy `en.json` to `<code>.json` (ISO 639-1) and translate every value, keeping `{placeholders}`;
2. set its `date.*` patterns and names and `number.decimal_separator`;
3. add it to `LANGUAGES` in `i18n/__init__.py` (named in itself), and to `_plural_form` if its plural rule isn't English's;
4. run the tests.

## Logo

The app icon is drawn in code (`adapters/windows/icon.py`). After changing it, regenerate the README logo:

```powershell
uv run python -c "from bounty_board.adapters.windows.icon import draw_icon; draw_icon(256).save('docs/logo.png', optimize=True)"
```

## Packaging

The release is built by `bounty-board-package` (`crates/tools/release`, `src/package`), which replaces the 0.x
`scripts/build_windows.py`. That script and its tests (`tests/test_build_windows.py`, `tests/test_installer.py`) stay
as the 0.x reference, run by the Python suite: they build and test the 0.19 script, kept unchanged as
`installer\bounty-board-0.x.iss` beside the 1.0 one (`installer\bounty-board.iss`, the Rust app's). It needs [Inno Setup 6](https://jrsoftware.org/isinfo.php)
(`winget install JRSoftware.InnoSetup`; found on the `PATH` or where Inno Setup installs itself) and the Windows SDK's
`fxc.exe`, which gpui's release build compiles its shaders with (`winget install Microsoft.WindowsSDK.10.0.26100`; the
newest SDK installed is found and passed as `GPUI_FXC_PATH`). Without either it stops before cargo runs and says so.

```powershell
cargo run --locked -p bounty-board-release --bin bounty-board-package -- build   # → dist\, the three files below and their .b3
cargo run --locked -p bounty-board-release --bin bounty-board-package -- build --no-build --dist <folder>   # pack the release build already in target\release
cargo run --locked -p bounty-board-release --bin bounty-board-package -- check   # dist holds exactly those six files, each .b3 true
cargo run --locked -p bounty-board-release --bin bounty-board-package -- notes v1.0.0   # the tag is this version; prints its CHANGELOG section
cargo test --locked -p bounty-board-release --test installer   # real installs under test-only names (skipped without Inno Setup)
```

`build` runs `cargo build --locked --release -p bounty-board --bin bounty-board --bin pythonw` with
`BOUNTY_BOARD_RELEASE_TARGET=windows-x86_64` (a build without it is a build from source and never updates itself), checks
`bounty-board.exe --version` answers this checkout's version, and writes, each with its `.b3` (one `b3sum` line):

| File | What it is |
|---|---|
| `bounty-board-<version>-windows-x86_64-portable.exe` | the one-file program: runs from wherever it is put, and is what the updater downloads |
| `bounty-board-<version>-windows-x86_64-setup.exe` | the per-user installer (Inno Setup, `installer\bounty-board.iss`) |
| `bounty-board-<version>-windows.zip` | the bridge for 0.x copies: `bounty-board.exe`, the `pythonw.exe` they start to finish the update, and `LICENSE` |

Every name comes from `bounty-board-update`'s `names`, the rule the updater uses and `bounty-board-asset-name` prints
(`--setup`, `--bridge`, `--published`). The program carries the app's icon and its version in its version resource
(`crates/app/bounty-board/build.rs`); `tests/release_build.rs` checks both and that it runs alone from an empty folder.

- **Per user, no administrator rights** (`PrivilegesRequired=lowest`, by default `%LOCALAPPDATA%\Programs\Bounty Board`): the app must be able to write its own folder to update itself.
- **The program goes in `<install folder>\app`, the uninstaller beside that folder**, as with 0.x: a 0.x copy's update swaps the whole app folder (the bridge's helper does it the same way), and the uninstaller must outlive that. This app's own update moves `bounty-board.exe` aside to `bounty-board.exe.previous` and copies the new one in; installing and uninstalling delete `app` and `app.previous` whole.
- **`AppId`** is the 0.x installer's: the 1.0 installer upgrades a 0.x install in place (its Python files go) and keeps its entry under Installed apps (`HKCU\…\Uninstall\{AppId}_is1`). Once the new version of an update from inside the app has started, the app writes it there (`installed::record_version`), and every start rewrites an entry that names another version (`installed::refresh_record`); a portable copy has no entry and is left alone.
- **`AppMutex`**: the running app holds `BountyBoard.Running` (`installed::RunningMark`), so Setup and the uninstaller ask for it to be quit instead of failing on a program in use.
- **The Start menu entry carries the app's AppUserModelID** (`com.breren.BountyBoard`), the one its window and toasts carry, so Windows shows toasts in the app's name. A desktop entry is offered, unticked.
- **Start at logon**: installing over a 0.x install rewrites its Run value (which started the 0.x `pythonw.exe`) to `"…\app\bounty-board.exe" --minimized`; uninstalling deletes the value when it starts this copy, and never touches the data folder.
- **Languages:** one per app locale; the installer test fails when a locale is added without one. Galician is not shipped with Inno Setup: `installer\Galician.isl` is its unofficial translation from [jrsoftware/issrc](https://github.com/jrsoftware/issrc/tree/main/Files/Languages/Unofficial).

The installer test compiles the script around a stand-in program under test-only names (its own AppId, mutex, Start menu
name and a Run key under `HKCU\Software\BountyBoardTests`), installs it into a scratch folder, and checks the install,
the refusal while the app runs, both kinds of update, installing again, the upgrade of a 0.19 install
(`installer\bounty-board-0.x.iss`) and uninstalling, which must delete the test AppUserModelID's key
(`com.breren.BountyBoard.test`, which a test AppId gets) and leave the real app's as it was; with `BOUNTY_BOARD_INSTALLER_TEST_BINARY` naming a release
build and `--include-ignored --skip zero_nineteen:: --skip bridge::` (the release workflow's form) it also installs that build and checks it answers the version its entry shows, and
installs it over a 0.19 install, starts it as a person's run (scratch folders, every request to 127.0.0.1:9) on the
licence screen, closes it with no error logged, installs it again over itself and uninstalls it
(`tests/installer/release.rs`; its window shows). With a real 0.19 build (below) named in `BOUNTY_BOARD_0X_TEST_BUILD`
and the bridge zip of the release build in `BOUNTY_BOARD_BRIDGE_TEST_ZIP`, two more ignored tests install that 0.19 with
its own installer under the test names: the 1.0 installer upgrades it and the release build takes its data over
(`zero_nineteen.rs`), and the 0.19 copy updates itself through the bridge from a feed on 127.0.0.1 to the release build,
which starts on the same data (`bridge.rs`); without those two variables both tests fail, so skip them as above. After
packaging, also run the real setup once: install, start from the Start menu, check **Sign in** opens its window, run the
setup again while the app is in the tray (it must ask to quit it), then uninstall from Installed apps.

**The 0.19 build for the bridge tests.** It is the last Python release with one change, made only in a scratch
worktree and never committed: the release key it trusts is the test key's public half, so the tests can sign its update
without the real key. In PowerShell, with `$w` a scratch folder (Flet fetches its Flutter SDK into `~\flutter` on the
first build):

```powershell
git worktree add --detach $w fd6a6c2        # the python branch's 0.19.0
# in $w\src\bounty_board\adapters\release_signing.py:
#   TRUSTED_RELEASE_KEYS = {"t1": "6kpsY-KcUgq-9VB7Ey7F-ZVHdq6-vnuSQh7qaRRG0iw"}   # signature::test_keys' public half
$test = [Convert]::ToBase64String([byte[]](,7 * 32)).TrimEnd('=')   # signature::test_keys' secret: 32 bytes of 7
$env:BOUNTY_BOARD_HOME = "<scratch folder>"; $env:BOUNTY_BOARD_SIGNING_KEY = $test   # this session only
cd $w; uv sync; uv run python scripts/build_windows.py; Remove-Item dist\*-setup.exe*   # that setup has the real names
$env:BOUNTY_BOARD_0X_TEST_BUILD = $w
$env:BOUNTY_BOARD_INSTALLER_TEST_BINARY = "<dist>\bounty-board-<version>-windows-x86_64-portable.exe"
$env:BOUNTY_BOARD_BRIDGE_TEST_ZIP = "<dist>\bounty-board-<version>-windows.zip"
cargo test -p bounty-board-release --test installer -- --ignored --test-threads=1 zero_nineteen:: bridge::
git worktree remove --force $w              # then delete ~\flutter's new SDK if nothing else uses it
```

That key is public in the code (its base64 has no `+` or `/` to swap for base64url): it signs nothing anyone trusts.

### Releases

| Runner | Target | Files |
|---|---|---|
| `windows-latest` | `windows-x86_64` | the portable executable, the installer, the bridge zip, each with `.b3` and, once signed, `.minisig` (the zip: `.sig`) |

Pushing a tag `vX.Y.Z` runs `.github/workflows/release.yml`: the tag must be the workspace version and `CHANGELOG.md`
must have its section; then every check of `rust.yml`; then the build above with the lockfile, the portable program run
alone from an empty folder, `b3sum --check` (pinned 1.8.7) on every `.b3`, `check`, the release build as a person's run
(`release::`) and on the data folder the last 0.x left (`handover::`), the installer test with the release build (all
but the two tests of a real 0.19, which the maintainer runs: "Packaging"), an attestation of where each file came from, and a **draft** release `Bounty Board X.Y.Z` with the CHANGELOG
section as notes. Permissions are read-only but for the attestations and the release; no step holds a key. On GitLab the
`release` job of `.gitlab-ci.yml` makes an upcoming release (GitLab has no drafts: it is dated 2099) with the same
name and notes. GitLab's `/releases/permalink/latest` picks by that date, so while it is upcoming it answers with this
release: the app's GitLab feed (`platform/releases`, `forge.rs`) refuses a release GitLab marks `upcoming_release`, so
until its date is set the update check takes GitHub's answer alone and offers nothing from GitLab.

Then, on the maintainer's machine:

1. Download the draft's files into an empty folder; `b3sum --check` each `.b3`, and `gh attestation verify <file> --repo Ran-n/bounty_board` each file. Sign nothing that fails either.
2. From the tag's checkout, sign them with `bounty-board-sign`, each key piped in, never written to disk: the release key decrypted from `~/.release-keys/bounty-board-release-signing.key.gpg`, the 0.x key (Ed25519, URL-safe base64) from where it is kept, for the bridge zip's `.sig` only:
   ```powershell
   gpg --quiet --decrypt "$HOME\.release-keys\bounty-board-release-signing.key.gpg" | cargo run --locked -q -p bounty-board-release --bin bounty-board-sign -- sign - <folder>\bounty-board-X.Y.Z-windows-x86_64-portable.exe <folder>\bounty-board-X.Y.Z-windows-x86_64-setup.exe
   <the 0.x key> | cargo run --locked -q -p bounty-board-release --bin bounty-board-sign -- sign-bridge - <folder>\bounty-board-X.Y.Z-windows.zip
   cargo run --locked -q -p bounty-board-release --bin bounty-board-sign -- verify <folder>\bounty-board-X.Y.Z-windows-x86_64-portable.exe <folder>\bounty-board-X.Y.Z-windows-x86_64-setup.exe <folder>\bounty-board-X.Y.Z-windows.zip
   ```
   `sign` writes each file's `.b3` again and its `.minisig`, `sign-bridge` the zip's `.sig` in the 0.x format, and `verify` checks each the way the updater and the 0.x copies do. `bounty-board-package sign --dist <folder>` does all three at once with the keys in `BOUNTY_BOARD_MINISIGN_KEY` and `BOUNTY_BOARD_SIGNING_KEY` (this session's environment only); without both, or with one whose public half isn't built into the app, it signs nothing and says why.
3. `bounty-board-package check --signed --dist <folder>`, then upload the `.minisig` and `.sig` files to the draft, and attach the same full set to the GitLab and Codeberg releases (GitLab must carry everything: the updater asks it on every check).
4. Publish the draft, and set the GitLab release's date (to now: no longer upcoming, GitLab offers it too). The updater offers nothing that lacks its `.minisig`, only published releases that aren't pre-releases, and nothing GitLab still marks upcoming.

For at least six months every release also carries the bridge zip, so 0.x copies, which only look at the latest
release, can still update (`docs/rust-rewrite.md`, "Bridge from the Python updater").

While the GitHub, GitLab and Codeberg repos are private (since the history rewrite of 2026-11-14), the update check gets a 404 from GitHub and says it couldn't check, so no installed copy sees a new release: each one has to be installed by hand from the forge's release page until the repos are public again.

### Variables the tests read

Most of these only steer the test harness. The ones the app itself reads say so; each of them only narrows what a run
reaches, or is honoured by a debug build alone.

| Variable | Read by | What it does |
|---|---|---|
| `BOUNTY_BOARD_LICENCE_TEST_KEY` | `crates/platform/clavren/src/tests/live.rs` (and the Python `tests/adapters/test_live_clavren.py`) | a test licence's key for the two live licence tests (skipped without it) |
| `BOUNTY_BOARD_SCRATCH_PC` | the app (`SCRATCH_PC_ENV` in `model/core`'s `identity.rs`), set by `Launch::person` | a run's name: a person's run under test keeps its registry under `HKCU\Software\BountyBoardTests\<run>`, its credentials in the service `bounty_board-test-<run>` and its toasts under `com.breren.BountyBoard.test`, off the user's own (design-decisions.md, "A scratch PC keeps a person's run under test off the user's own places") |
| `BOUNTY_BOARD_RELEASES_URL`, `BOUNTY_BOARD_GITLAB_RELEASES_URL` | the app (`platform/releases`, `forge.rs`) | replace GitHub's and GitLab's latest-release feeds; tests and a developer's run serve their own ("Setup"). Set both, or the other forge is still asked |
| `BOUNTY_BOARD_UPDATE_KEY` | the app, debug builds only (`model/update`, `signature.rs`) | the public key (hex) an update must be signed with instead of the release keys, so tests can sign their own releases; a release build ignores it |
| `BOUNTY_BOARD_RELEASE_TARGET` | the app, at run time in debug builds only (`model/update`, `names.rs`) | `windows-x86_64` makes a debug build act as a release build, which can install updates; a release build is compiled with it |
| `BOUNTY_BOARD_UPDATE_BASELINES` | `tests/desktop/baseline.py`, `ui/shared`'s `harness/baseline.rs` | `1` rewrites the desktop screenshots' baselines: look at each one before committing it |
| `BOUNTY_BOARD_WRITE_SCREENSHOTS` | `tests/desktop/screenshots.rs` | `1` lets `docs_screenshots_of_the_demo` write over `docs/screenshots`; without it the test writes nothing |
| `BOUNTY_BOARD_UPDATE_GOLDEN` | `tests/adapters/test_settings_golden.py` | `1` rewrites the newest settings golden file |
| `BOUNTY_BOARD_TEST_UNLICENSED`, `BOUNTY_BOARD_TEST_LANGUAGE`, `BOUNTY_BOARD_TEST_QUESTIONNAIRE`, `BOUNTY_BOARD_TEST_CLASH`, `BOUNTY_BOARD_TEST_UPDATE`, `BOUNTY_BOARD_TEST_INSTALL` | `tests/desktop/world.py` | set by the desktop tests themselves to start their offline world in a given state |
| `BOUNTY_BOARD_SHOW_TEST_WINDOW` | the Rust UI tests (`ui/shared`, `driver/cloak.rs`) | `1` shows the windows under test, which are cloaked |
| `BOUNTY_BOARD_RELEASE_TEST_BINARY` | `crates/app/bounty-board/tests/desktop/release.rs`, `handover.rs` | the release build the opt-in `release::` and `handover::` tests start as a person's run |
| `BOUNTY_BOARD_INSTALLER_TEST_BINARY` | `crates/tools/release/tests/installer` | the release build the ignored installer tests install under the test names (the release workflow sets it) |
| `BOUNTY_BOARD_0X_TEST_BUILD` | `crates/tools/release/tests/installer/zero_nineteen.rs` | the checkout of a 0.19 built to trust the test key ("Packaging"), which the ignored 0.19 tests install |
| `BOUNTY_BOARD_BRIDGE_TEST_ZIP` | `crates/tools/release/tests/installer/bridge.rs` | the bridge zip of the release build, which the ignored bridge test serves to that 0.19 copy |
| `BOUNTY_BOARD_TEST_WORLD` | `crates/app/bounty-board/src/demo.rs` | set by the Rust desktop tests themselves: the demo world's twists, joined by commas (see "A rendered test") |

## Database migrations

The Rust app's (`platform/database`): `schema.sql` is version 1, the Python app's last schema statement for statement,
and every later change is a new `Migration` appended to `MIGRATIONS` in `migrate.rs`, with `SCHEMA_VERSION` raised to
its version; a database records its version in `schema_version`. Keep the schema in BCNF and add its notes to the top
of `schema.sql` (see [architecture](architecture.md#data-model), which also lists the states a database opens in).
The app only ever upgrades; a version past the newest is refused untouched (`startup.database_newer`).

The rest of this section is the Python 0.x app's, which the Rust app takes over at its last revision (`0015`).
The app upgrades its database on start-up. A database already at the newest revision is recognised by comparing its `alembic_version` with the `revision`/`down_revision` lines of the migration files, without loading Alembic; keep those two lines as plain string literals (`revision: str = "0013"`), or every start falls back to Alembic and logs a warning. To add a migration after changing `adapters/sqlite/tables.py`:

```powershell
uv run alembic -x db=path\to\bounty_board.db revision --autogenerate -m "describe change"
```

Then review the generated file in `src/bounty_board/adapters/sqlite/migrations/versions/`:
- use plain `sa.DateTime()`, not the app's `UtcDateTime`, so migrations never import app code;
- keep the schema in BCNF (see [architecture](architecture.md#data-model)).

The app only ever upgrades. A database at a revision the files don't have (a newer version upgraded it) is refused untouched with `DatabaseTooNewError`, which the packaged app shows in a message box. Each migration's `downgrade` exists for the tests and for stepping back while developing, and several of them drop what the upgrade added, data included: 0003 the players, 0007 the store events and their history, 0011 the players' alert contacts, and 0006 can't bring back the ticket prices it removed. Never run a downgrade on a database you want to keep; copy the file first.

## Code layout

See [architecture.md](architecture.md). In short, under `crates/`:
- `model/` holds the rules, the use cases and the ports (traits) they need, with no I/O, gpui or platform crate;
- `platform/` implements those ports (the database, HTTP, the sites, the notifiers, Windows);
- `ui/` is the window: `ui/shared`'s controls, one crate per tab, and `ui/workspace`, which alone knows the tabs; it
  talks to `model/` only;
- `app/bounty-board` wires everything together (`src/composition`) and owns the start, the shutdown and the CLI;
- `tools/release` builds, signs and checks a release.

`crates/app/bounty-board/tests/component_boundaries.rs` holds these rules. Until 1.0 ships, the Python app's
`src/bounty_board/{domain,application,adapters,ui,bootstrap}` stays beside it as the reference.
