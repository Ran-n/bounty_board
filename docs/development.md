[//]: # ( ---------------------------------------------------------------------- )
[//]: # (+ Authors: 	Ran# <ran.hash@proton.me> )
[//]: # (+ Created: 	2026/10/05 09:28:45.849212 )
[//]: # (+ Revised: 	2026/10/07 10:06:26.076449 )
[//]: # ( ---------------------------------------------------------------------- )

# Development

## Setup

```powershell
uv sync
uv run bounty-board
```

Set `BOUNTY_BOARD_HOME` to a scratch folder to keep test runs away from your real data.

## Tests

```powershell
uv run pytest            # everything
uv run pytest --cov      # with coverage
uv run pytest -m ui      # only the Flet widget-tree tests
uv run pytest -m live    # contract test against the real official site (needs the network; not in "everything")
```

| Kind | Where | What |
|---|---|---|
| Unit + property | `tests/domain/` | parsing, diffing, calendar, preferences (hypothesis for dates, registration notes and diff invariants) |
| Adapter | `tests/adapters/` | parser against saved real pages in `tests/fixtures/`, SQLite repositories on a real migrated database, notifiers with mocked SMTP/HTTP, Windows pieces with fakes |
| Use case | `tests/application/` | check site, timed alerts, dispatch, board, scheduler, wired to a real database and fake ports |
| UI | `tests/ui/` | real Flet control trees built against a fake page |
| Architecture | `tests/test_architecture.py` | layer dependency rules |

When the official site changes, save fresh copies of the pages into `tests/fixtures/` and update the parser tests.

The parser never fails quietly. `venue_count` counts the venues a page names (every `Venue:` label, every **Location** / **Venue** entry) independently of the event parsing; when it finds more than became tournaments, the check logs a warning, marks the run with **some pages failed**, and alerts once per page. `test_every_venue_a_saved_page_names_becomes_an_event` holds every fixture to that, and `uv run pytest -m live` does the same against every page on the real site: run it before a release and whenever the app reports unread venues. A new layout is then a new fixture, a parser branch and an entry in that test.

## Lint and format

```powershell
uv run ruff format src tests
uv run ruff check src tests
```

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

`flet build` reads `[tool.flet]` in `pyproject.toml` and runs `src/main.py`, which starts the same app as `bounty-board`:

```powershell
uv run flet build windows
```

## Database migrations

The app upgrades its database on start-up. To add a migration after changing `adapters/sqlite/tables.py`:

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
