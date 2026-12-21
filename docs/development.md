<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/10/05 09:28:45.849212
+ Revised: 	2026/12/21 12:30:09.896094
-->

# Development

## Setup

```powershell
uv sync
uv run bounty-board
```

Set `BOUNTY_BOARD_HOME` to a scratch folder to keep test runs away from your real data, and `BOUNTY_BOARD_RELEASES_URL` to an address serving a release JSON of your own (the shape of GitHub's `/releases/latest`: `tag_name`, `html_url`, `assets` with `name` and `browser_download_url`) to try the new-version notice and the in-app update without GitHub. The notice works with any such JSON, but the in-app install only installs a zip whose `.sig` was made with the release key (see Packaging): with your own release, **Install** refuses it with *This update isn't signed by Bounty Board, so it wasn't installed.* Leave out a release's `.sig` to see that refusal; to install your own build, sign it with the release key, which only the maintainer has.

Without `BOUNTY_BOARD_HOME`, `uv run bounty-board` uses the installed app's data folder and upgrades its database to the source's newest migration. An installed copy older than that migration then refuses to start (since 0.19.0 with a message box saying to install the newest version; 0.18.0 and older crash with *Can't locate revision*). Use a scratch folder for unreleased migrations, or install the release that ships them.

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
                                            # pinned to the taskbar, out of the overflow area
cargo coverage                              # the gate: 99 % of lines in model/, platform/, tools/
uv run python scripts/rust_goldens.py       # rewrite the goldens after changing Python code a golden reads
uv run python scripts/rust_port.py tests    # Python tests with no Rust counterpart yet
uv run python scripts/rust_port.py tests --path tests/adapters/tcg_plus   # only those under a folder or glob
uv run python scripts/rust_port_map_check.py  # docs/rust-port-map.md still places every Python file (--write: totals)
uv run python scripts/rust_port.py checklist  # refresh docs/parity-checklist.md from the user guide
uv run python scripts/rust_credits.py       # after a change of dependencies: the Credits page's list (needs cargo-about);
                                            # then rewrite and look at the settings_credits_* baselines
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
- **Seeing the window**: until phase 4 a plain `cargo run` is refused, since there are no real adapters yet. The demo
  world, on a folder that is not yours, until its input closes (Ctrl+C):

  ```powershell
  $env:BOUNTY_BOARD_HOME = "$env:PUBLIC\bounty-board-tests\look"; $env:BOUNTY_BOARD_SHOW_TEST_WINDOW = "1"
  cargo run -p bounty-board --features test-driver -- --test-driver
  ```
- **Logs** are the Python app's: the same folder, file names, rotation and line format, and `LOG_LEVEL`.
- **A development build is a console program** (the log shows in the terminal, Ctrl+C quits through the
  shutdown steps); a release build has no console. The desktop tests start it with `CREATE_NO_WINDOW`.
- **Scratch folders** of the desktop tests are under `%PUBLIC%\bounty-board-tests`, outside the user's profile,
  since the app logs its data folder; the helper refuses a path that names the user.
- **CI**: `.github/workflows/rust.yml` (Windows: format, lint, every test, the coverage gate, the goldens) and
  the `rust` job in `.gitlab-ci.yml` (Linux: format, and the crates that need no window). No Codeberg CI.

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
`from-source` (the run can't install an update), `unsigned` and `damaged-download` (a release the app must refuse),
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

`scripts/ci.sh` runs the checks every CI runs: a locked install (`uv sync --locked`), format, lint, then the type check and the test suite with the coverage gate. Run `bash scripts/ci.sh` before pushing to see what CI will say. GitHub (`.github/workflows/ci.yml`) runs all of it on Windows; GitLab (`.gitlab-ci.yml`) and Codeberg (`.forgejo/workflows/ci.yml`, once Actions is enabled in the repository settings) only have Linux runners, where the Windows-only app can't be imported, so they run `scripts/ci.sh lint`: everything up to the tests.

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

`flet build` reads `[tool.flet]` in `pyproject.toml` and runs `src/main.py`, which starts the same app as `bounty-board`. The Flet command line lives in the `build` dependency group, which `uv sync` leaves out: installed, its click/rich/pygments made httpx load its own command line on every start, seconds of a cold start from a spinning disk.

```powershell
$env:BOUNTY_BOARD_SIGNING_KEY = '…'   # the release key, the maintainer's: set for this build only, never committed or logged
uv run python scripts/build_windows.py   # → dist\bounty-board-<version>-windows.zip, …-windows-setup.exe and their .b3 and .sig
uv run python scripts/build_windows.py --installer-only   # the same from the build\windows already there, without the Flet build
```

The installer is compiled by [Inno Setup 6](https://jrsoftware.org/isinfo.php) (`winget install JRSoftware.InnoSetup`; the script finds `ISCC.exe` on the `PATH` or where Inno Setup installs itself, and stops before the Flet build when there is none) from `installer\bounty-board.iss`, with the same files as the zip and an icon drawn by `adapters/windows/icon.py`. A release ships both: the zip is what the app downloads to update itself, so a release without it can't be installed from inside the app.

- **Per user, no administrator rights** (`PrivilegesRequired=lowest`, by default `%LOCALAPPDATA%\Programs\Bounty Board`): the app must be able to write its own folder to update itself.
- **The app's files go in `<install folder>\app`, the uninstaller beside that folder.** An in-app update swaps the whole app folder (`update_install.finish`), which would take an uninstaller inside it along. For the same reason the old version is kept aside in `<install folder>\app.previous`, and both installing and uninstalling delete those two folders whole instead of file by file.
- **`AppId`** is the same for every version (a new installer installs over the old one) and also names the registry entry Windows lists (`HKCU\…\Uninstall\{AppId}_is1`). After an in-app update the helper writes the new version there (`installed.record_version`); a copy from the zip has no entry and is left alone.
- **`AppMutex`**: the running app holds a named mutex (`installed.RunningMark`), so Setup and the uninstaller ask for it to be quit instead of failing on locked files. Second windows and the update helper don't hold it.
- **Uninstalling** also deletes the start-at-logon Run value when it starts this copy, and never touches the data folder.
- **Languages:** one per app locale; `tests/test_installer.py` fails when a locale is added without one. Galician is not shipped with Inno Setup: `installer\Galician.isl` is its unofficial translation from [jrsoftware/issrc](https://github.com/jrsoftware/issrc/tree/main/Files/Languages/Unofficial).

`tests/test_installer.py` holds the script's names to the app's and, where Inno Setup is installed, compiles it around a stand-in build under test-only names and really installs, updates and uninstalls it (skipped without Inno Setup). After packaging, also run the real `…-windows-setup.exe` once: install, start from the Start menu, check **Sign in** opens its window, run the installer again while the app is in the tray (it must ask to quit it), then uninstall from Installed apps.

The script runs `flet build windows` (with UTF-8 output: rich's spinner otherwise fails on the cp1252 console and stops the build), runs `uv sync` to take the build group back out of `.venv`, zips `build\windows` plus `pythonw.exe` beside the executable, and compiles the installer from the same files, each with its BLAKE3 checksum. That `pythonw.exe` goes into the zip and the installer only: a run from source (`uv run bounty-board`, the desktop tests) uses the last `.exe` in `build\windows` as its Flet window, so any other executable there makes it end at once.

The build signs each file it ships (the zip and the installer) with the release key, read from `BOUNTY_BOARD_SIGNING_KEY`: the raw 32 bytes, URL-safe base64 without padding. Without it the build stops before the Flet build starts and says so; the key is never logged, printed or written to disk. Each `.sig` is the Ed25519 signature of the file's BLAKE3 digest (the 64 hex digits in its `.b3`), and the build checks every one against the public key pinned in the app (`TRUSTED_RELEASE_KEYS`, `adapters/release_signing.py`), so a key that isn't the release key fails the build instead of shipping. The app refuses an update whose `.sig` doesn't verify under a pinned key before it downloads the zip; no setting or environment variable turns that off. The tests and the desktop harness sign with keys of their own that they pass in.

The built app runs on the Python Flet bundles (3.12 with Flet 0.85, `python312.dll` in `build\windows`), not the one you develop on, so the project stays on that version: `requires-python`, `.python-version`, ruff's `target-version` and the CI images all say 3.12, and `tests/test_bundled_python.py` holds them and every source to it. A newer Flet with a newer Python moves all of them together. The build sets no `sys.frozen` and installs no package metadata: `adapters.windows.packaged` knows the packaged app by `bounty-board.exe` beside the bundled Python and reads its version from that executable's version resource, which `flet build` writes from `pyproject.toml`. Before shipping, start `build\windows\bounty-board.exe` and check that its log opens with the run header naming the version and "run from the packaged executable"; a start-up crash is written only to `%LOCALAPPDATA%\Ran#\Bounty Board\console.log`.

The TCG+ sign-in window and the hidden page window are pywebview (Edge WebView2 through pythonnet), which must own its process's main thread. Flet already owns the app's, so the app starts itself again with `--tcg-plus-sign-in` or `--read-page` (`adapters.windows.self_launch.app_argv`: `pythonw -m bounty_board`). The built executable reads any argument as a Flet server's address, so the packaged app starts the `pythonw.exe` shipped beside it, which inherits the executable's `PYTHONHOME` and `PYTHONPATH` (but not `PYTHONINSPECT`, which would keep it running after its window closes). Start at logon can't pass `--minimized` to the executable either: its Run-key command has that `pythonw.exe` start the executable with `BOUNTY_BOARD_MINIMIZED=1`. That copy takes no instance lock and shows only the window. The same window, started with a `visit` (token and page) in its settings, shows an event's TCG+ page signed in as a player, to cancel an entry TCG+ won't take from the app. After packaging, check that **Sign in** on a player's card opens the window from the built executable too.

After packaging, check a real update too. Build version N, then bump to N+1 and build again, keeping both zips (both with `BOUNTY_BOARD_SIGNING_KEY` set: N+1's `.sig` must verify under the pinned key or the update is refused). Unzip N into a scratch folder, serve a release JSON for N+1 whose assets point at N+1's zip, `.b3` and `.sig` (`python -m http.server` in `dist`), start N with `BOUNTY_BOARD_RELEASES_URL` set to it, then **Install** and **Restart to update**: N+1 must start and say "Updated to N+1", the folder must hold only N+1's files, and `<folder>.previous` must be gone after that start. With an Explorer window open inside the folder the swap must fail, N start again and say why. The helper runs the new version's `pythonw.exe` with its own `PYTHONHOME`/`PYTHONPATH` (`update_install.helper_env`), importing the app's code from `data\flutter_assets\app\app.zip`; a `flet build` that moves that zip breaks updates, which this check catches.

While the GitHub, GitLab and Codeberg repos are private (since the history rewrite of 2026-11-14), the update check gets a 404 from GitHub and says it couldn't check, so no installed copy sees a new release: each one has to be installed by hand from the forge's release page until the repos are public again.

Ticket pages behind a bot wall are read the same way, in a hidden window started with `--read-page` (`adapters.page_window`). Both copies share `adapters.windows.window_process`. After packaging, check that a Tixr Regional's page is read (`read https://www.tixr.com/… in the page window` in the log) from the built executable too.

### Variables the tests read

None of these change the app; they only steer its test harness.

| Variable | Read by | What it does |
|---|---|---|
| `BOUNTY_BOARD_LICENCE_TEST_KEY` | `tests/adapters/test_live_clavren.py` | a test licence's key for the two live licence tests (skipped without it) |
| `BOUNTY_BOARD_UPDATE_BASELINES` | `tests/desktop/baseline.py`, `ui/shared`'s `harness/baseline.rs` | `1` rewrites the desktop screenshots' baselines: look at each one before committing it |
| `BOUNTY_BOARD_UPDATE_GOLDEN` | `tests/adapters/test_settings_golden.py` | `1` rewrites the newest settings golden file |
| `BOUNTY_BOARD_TEST_UNLICENSED`, `BOUNTY_BOARD_TEST_LANGUAGE`, `BOUNTY_BOARD_TEST_QUESTIONNAIRE`, `BOUNTY_BOARD_TEST_CLASH`, `BOUNTY_BOARD_TEST_UPDATE`, `BOUNTY_BOARD_TEST_INSTALL` | `tests/desktop/world.py` | set by the desktop tests themselves to start their offline world in a given state |
| `BOUNTY_BOARD_SHOW_TEST_WINDOW` | the Rust UI tests (`ui/shared`, `driver/cloak.rs`) | `1` shows the windows under test, which are cloaked |
| `BOUNTY_BOARD_TEST_WORLD` | `crates/app/bounty-board/src/demo.rs` | set by the Rust desktop tests themselves: the demo world's twists, joined by commas (see "A rendered test") |

## Database migrations

The app upgrades its database on start-up. A database already at the newest revision is recognised by comparing its `alembic_version` with the `revision`/`down_revision` lines of the migration files, without loading Alembic; keep those two lines as plain string literals (`revision: str = "0013"`), or every start falls back to Alembic and logs a warning. To add a migration after changing `adapters/sqlite/tables.py`:

```powershell
uv run alembic -x db=path\to\bounty_board.db revision --autogenerate -m "describe change"
```

Then review the generated file in `src/bounty_board/adapters/sqlite/migrations/versions/`:
- use plain `sa.DateTime()`, not the app's `UtcDateTime`, so migrations never import app code;
- keep the schema in BCNF (see [architecture](architecture.md#data-model)).

The app only ever upgrades. A database at a revision the files don't have (a newer version upgraded it) is refused untouched with `DatabaseTooNewError`, which the packaged app shows in a message box. Each migration's `downgrade` exists for the tests and for stepping back while developing, and several of them drop what the upgrade added, data included: 0003 the players, 0007 the store events and their history, 0011 the players' alert contacts, and 0006 can't bring back the ticket prices it removed. Never run a downgrade on a database you want to keep; copy the file first.

## Code layout

See [architecture.md](architecture.md). In short:
- `domain/` is pure;
- `application/` holds the use cases and the ports they need;
- `adapters/` implement those ports;
- `ui/` only talks to `application/`;
- `bootstrap/` wires everything together.
