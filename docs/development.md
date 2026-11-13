[//]: # ( ---------------------------------------------------------------------- )
[//]: # (+ Authors: 	Ran# <ran.hash@proton.me> )
[//]: # (+ Created: 	2026/10/05 09:28:45.849212 )
[//]: # (+ Revised: 	2026/11/13 19:12:01.469861 )
[//]: # ( ---------------------------------------------------------------------- )

# Development

## Setup

```powershell
uv sync
uv run bounty-board
```

Set `BOUNTY_BOARD_HOME` to a scratch folder to keep test runs away from your real data, and `BOUNTY_BOARD_RELEASES_URL` to an address serving a release JSON of your own (the shape of GitHub's `/releases/latest`: `tag_name`, `html_url`, `assets` with `name` and `browser_download_url`) to try the new-version notice and the in-app update without GitHub.

## Backlog

[`TODO.md`](../TODO.md) is the backlog. Each item holds everything needed to implement it (behaviour, files, tests, docs, done-when), so it can be picked up and finished from the item alone; delete it once done.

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

## Lint and format

```powershell
uv run ruff format src tests
uv run ruff check src tests
```

## Continuous integration

`scripts/ci.sh` runs the checks every CI runs: a locked install (`uv sync --locked`), format, lint, then the test suite with the coverage gate. Run `bash scripts/ci.sh` before pushing to see what CI will say. GitHub (`.github/workflows/ci.yml`) runs all of it on Windows; GitLab (`.gitlab-ci.yml`) and Codeberg (`.forgejo/workflows/ci.yml`, once Actions is enabled in the repository settings) only have Linux runners, where the Windows-only app can't be imported, so they run `scripts/ci.sh lint`: everything up to the tests.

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
uv run python scripts/build_windows.py   # → dist\bounty-board-<version>-windows.zip, …-windows-setup.exe and their .b3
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

The built app runs on the Python Flet bundles (3.12 with Flet 0.85, `python312.dll` in `build\windows`), not the one you develop on, so the project stays on that version: `requires-python`, `.python-version`, ruff's `target-version` and the CI images all say 3.12, and `tests/test_bundled_python.py` holds them and every source to it. A newer Flet with a newer Python moves all of them together. The build sets no `sys.frozen` and installs no package metadata: `adapters.windows.packaged` knows the packaged app by `bounty-board.exe` beside the bundled Python and reads its version from that executable's version resource, which `flet build` writes from `pyproject.toml`. Before shipping, start `build\windows\bounty-board.exe` and check that its log opens with the run header naming the version and "run from the packaged executable"; a start-up crash is written only to `%LOCALAPPDATA%\Ran#\Bounty Board\console.log`.

The TCG+ sign-in window and the hidden page window are pywebview (Edge WebView2 through pythonnet), which must own its process's main thread. Flet already owns the app's, so the app starts itself again with `--tcg-plus-sign-in` or `--read-page` (`adapters.windows.self_launch.app_argv`: `pythonw -m bounty_board`). The built executable reads any argument as a Flet server's address, so the packaged app starts the `pythonw.exe` shipped beside it, which inherits the executable's `PYTHONHOME` and `PYTHONPATH` (but not `PYTHONINSPECT`, which would keep it running after its window closes). Start at logon can't pass `--minimized` to the executable either: its Run-key command has that `pythonw.exe` start the executable with `BOUNTY_BOARD_MINIMIZED=1`. That copy takes no instance lock and shows only the window. The same window, started with a `visit` (token and page) in its settings, shows an event's TCG+ page signed in as a player, to cancel an entry TCG+ won't take from the app. After packaging, check that **Sign in** on a player's card opens the window from the built executable too.

After packaging, check a real update too. Build version N, then bump to N+1 and build again, keeping both zips. Unzip N into a scratch folder, serve a release JSON for N+1 whose assets point at N+1's zip and `.b3` (`python -m http.server` in `dist`), start N with `BOUNTY_BOARD_RELEASES_URL` set to it, then **Install** and **Restart to update**: N+1 must start and say "Updated to N+1", the folder must hold only N+1's files, and `<folder>.previous` must be gone after that start. With an Explorer window open inside the folder the swap must fail, N start again and say why. The helper runs the new version's `pythonw.exe` with its own `PYTHONHOME`/`PYTHONPATH` (`update_install.helper_env`), importing the app's code from `data\flutter_assets\app\app.zip`; a `flet build` that moves that zip breaks updates, which this check catches.

Ticket pages behind a bot wall are read the same way, in a hidden window started with `--read-page` (`adapters.page_window`). Both copies share `adapters.windows.window_process`. After packaging, check that a Tixr Regional's page is read (`read https://www.tixr.com/… in the page window` in the log) from the built executable too.

## Database migrations

The app upgrades its database on start-up. A database already at the newest revision is recognised by comparing its `alembic_version` with the `revision`/`down_revision` lines of the migration files, without loading Alembic; keep those two lines as plain string literals (`revision: str = "0013"`), or every start falls back to Alembic and logs a warning. To add a migration after changing `adapters/sqlite/tables.py`:

```powershell
uv run alembic -x db=path\to\bounty_board.db revision --autogenerate -m "describe change"
```

Then review the generated file in `src/bounty_board/adapters/sqlite/migrations/versions/`:
- use plain `sa.DateTime()`, not the app's `UtcDateTime`, so migrations never import app code;
- keep the schema in BCNF (see [architecture](architecture.md#data-model)).

## Code layout

See [architecture.md](architecture.md). In short:
- `domain/` is pure;
- `application/` holds the use cases and the ports they need;
- `adapters/` implement those ports;
- `ui/` only talks to `application/`;
- `bootstrap/` wires everything together.
