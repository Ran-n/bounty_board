<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:50.556010
+ Revised: 	2026/12/20 00:19:21.969029
-->

# Rust port map (phase 2)

Where every piece of the Python app's model and adapters goes in the Rust rewrite, and in which build batch
([`rust-rewrite.md`](rust-rewrite.md), phase 2 "Model and platform"). The tables below are the one source of
truth: `scripts/rust_port_map_check.py` reads them and fails when a Python file is missing or listed twice, when
an import would run against the batch order or the dependency direction
([`design-decisions.md`](design-decisions.md), "Dependency direction"), or when the crate-to-crate graph has a cycle.
`--write` regenerates the [per-batch lists](#batches-generated) at the end from the tables.

```powershell
uv run python scripts/rust_port_map_check.py           # check the map
uv run python scripts/rust_port_map_check.py --write   # and rewrite the generated section
uv run python scripts/rust_port.py tests --path "tests/adapters/tcg_plus/*"   # what is still unported there
```

## How to read it

- **Sources** are relative to `src/bounty_board/`, **tests** to `tests/`. Every `.py` file under `domain/`,
  `application/` and `adapters/` is in the sources table (the Alembic migrations folder is one row), plus the two
  pure map layout files of `ui/views/`. Every `.py` file under `tests/` except `tests/ui/` and `tests/desktop/`
  (phases 3 and 4) is in the tests table, helpers and fixtures files included.
- **Crate** is the folder under `crates/` (`model/core` is package `bounty-board-core`).
- **Batch** is who builds it. Batches in one wave run side by side (at most 4 builders, each with its checker); a
  wave starts when the one before it is accepted.
- A file is ported whole by its batch unless the **Moves** table sends one of its names elsewhere: the moved name
  is built by the batch named there, and imports of that name are checked against it.
- **Import exemptions** are imports of the Python code that the Rust design drops (the reason is given); the
  checker ignores exactly those. A test named `tests/<path>` there has cases that are ported later, with the
  module they import.

## Waves and batches

The batches are the ones planned, with three changes the Python imports force (each checked by the script):

1. **A foundation batch, A0, comes first.** The dates, places, the tournament types and their diff, prices, the
   store event kinds, the clock, the fan-out, the failure kinds and the transaction port are imported by every
   other part (`domain/diff.py` by events, stores and products alike; `application/ports/store.py` by all), and the
   settings (`domain/preferences.py`, `application/ports/settings.py`) by 25 modules across every batch. A0 builds
   `model/core` and `model/settings`, so A1–A3 can run side by side on top of them.
2. **A4 runs in the next wave, and `model/players` moves into it.** `domain/alerts.py` builds the product and
   store event alerts (it imports `domain/products.py` and `domain/store_events.py`, built by A2 and A3), and the
   dispatcher (`application/dispatch.py` → `player_alerts.py`) needs `domain/players.py`. B2 and B3 need nothing
   from A4, so they run beside it.
3. **B1 follows A4** (the automatic entries build alerts: `application/auto_entry_timer.py`), and **C1 and C2
   run side by side**: `model/check` tests on fakes and needs no database, and the database implements no trait
   of `model/check` (the run log and the counts are `model/core`'s).

| Wave | Batches | Builds | Needs |
|---:|---|---|---|
| 0 | P1 | phase 1 (done): `model/i18n`, `app/bounty-board` (logs, single instance, shutdown) | — |
| 1 | S | this step: every crate skeleton, `platform/http`, the boundaries test | P1 |
| 2 | A0 | `model/core`, `model/settings` | S |
| 3 | A1, A2, A3 | licence; events and products; stores | A0 |
| 4 | A4, B2, B3 | alerts and players; update, release tools and Windows; the map | A1–A3 (B2: A0, A1) |
| 5 | B1 | store entries, TCG+ write side, sign-in | A4 |
| 6 | C1, C2 | the database; the check | everything above |
| — | P4 | phase 4: the composition root, packaging, the remaining entry point tests | phase 3 |

### What each batch builds

| Batch | Crates | Fixtures and goldens | Ports (traits) defined | Ports implemented |
|---|---|---|---|---|
| S | platform/http, app/bounty-board (the boundaries test only) | — | — (a client, not a port: platform crates use it directly) | — |
| A0 | model/core, model/settings | `tests/adapters/golden/settings_*.json` (5 files: every 0.x format since 0.12) | core: `Clock`, `UnitOfWork`/`UnitOfWorkFactory` (a transaction; each repository trait lives in its own crate, see Moves), `PictureFiles`, the failure kinds (`SourceError`, `SiteLayoutError`, `MissingError`, `RefusedError`, `SignedOutError`, `SecretVaultError`), `RunLog`, `StatsStore`; settings: `SettingsRepository`, `SecretVault`, `Autostart`, `BrowserCatalog` | settings: `SettingsRepository` (the JSON file) |
| A1 | model/licence, platform/vault, platform/clavren | `tests/domain/golden/licence_state.json` | `LicenceStore`, `LicenceServer`, `LicenceCrypto` | vault: `SecretVault`; clavren: `LicenceServer`, `LicenceStore`, `LicenceCrypto` |
| A2 | model/events, model/products, platform/official-site, platform/pictures | `tests/fixtures/*.html` (13 files), `tests/domain/golden/calendar.ics`; differential goldens of the parsers (`scripts/rust_goldens.py`) | events: `EventSource`, `EventStore`, `PrizeStore`; products: `ProductSource`, `ProductStore`, `TicketPriceStore`, `TicketPages` | official-site: `EventSource`, `ProductSource`, `TicketPages` (with a `Browser` trait of its own for the bot-wall fallback, implemented by sign-in in B1); pictures: `PictureFiles` |
| A3 | model/stores, platform/tcg-plus (read side), platform/geocode | `tests/fixtures/tcg_plus_events.json`, `tcg_plus_event.json`, `tcg_plus_masterdata.json`; differential goldens of the parser | `StoreEventSource`, `StoreEventDetailSource`, `Geocoder`, `StoreEventStore`, `VenueCache` | tcg-plus: `StoreEventSource`, `StoreEventDetailSource`; geocode: `Geocoder` |
| A4 | model/alerts, model/players, platform/notify | — | alerts: `Notifier`, `PersonalNotifier`, `ChatFinder`, `NotificationLog`; players: `PlayerStore`, `AttendanceStore` | notify: `Notifier`, `PersonalNotifier`, `ChatFinder` (Telegram, e-mail, toasts), the Telegram photo source (on `PictureFiles`) |
| B1 | model/entries, platform/tcg-plus (write side), platform/sign-in | `tests/fixtures/tcg_plus_questionnaire.json`, `tcg_plus_apply_answers.json` | `TcgPlusAccountApi`, `SignInWindow`, `AutoEntryStore`, `AutoEntryRuleStore` | tcg-plus: `TcgPlusAccountApi`; sign-in: `SignInWindow`, official-site's `Browser`. Starts with the wry/WebView2 child-process spike (plan, "Risks") |
| B2 | model/update, platform/releases, platform/windows, tools/release | — | `ReleaseFeed`, `UpdateDownloader`, `UpdateInstaller` | releases: `ReleaseFeed` (GitHub, GitLab), `UpdateDownloader`; windows: `UpdateInstaller`, `Autostart`, `BrowserCatalog` |
| B3 | model/map, platform/map-tiles | the map layout tests of `tests/ui/test_map_clusters.py`, `tests/ui/test_map_dots.py` and the pure cases of `tests/ui/test_map_fixes.py` (outside this map's exactly-once set; phase 3 ports the rest of `tests/ui`) | `TileSource` (new: the Python app let Flet fetch tiles) | map-tiles: `TileSource` (Esri tiles, disk cache, decode) |
| C1 | platform/database | a database built by the Python migrations at the last revision from demo data, committed under `crates/platform/database/fixtures/` (plan, "Data hand-over") | — | every repository trait (A0–B1) and `UnitOfWorkFactory` |
| C2 | model/check | the `wired` world of `tests/conftest.py` on fakes | — | — |

## Repositories and the transaction

`application/ports/store.py` is one file in Python and one owner here (`model/core`), but its repositories move to
the crates of their types (Moves). Every batch writes its repository traits to the same shape, so C1 can implement
them all on one transaction and C2 can ask for several at once:

```rust
// model/core: the transaction and the one error a repository raises.
pub trait UnitOfWork { fn commit(self) -> Result<(), StoreError>; }   // dropped without commit: rolled back
pub trait UnitOfWorkFactory { type Work: UnitOfWork; fn begin(&self) -> Result<Self::Work, StoreError>; }

// model/products (and so on in each crate): the repository, and the accessor `uow.products` becomes.
pub trait ProductStore { fn tracked(&self) -> Result<Vec<TrackedProduct>, StoreError>; /* … */ }
pub trait Products { fn products(&mut self) -> &mut dyn ProductStore; }

// A use case names exactly the repositories it uses:
fn check<F: UnitOfWorkFactory>(uow: &F) -> Result<(), StoreError>
where F::Work: Products + Notifications {
    let mut work = uow.begin()?;
    let tracked = work.products().tracked()?;
    /* … */
    work.commit()
}

// platform/database: one `Work<'_>` (a rusqlite transaction) implements `UnitOfWork` and every accessor trait.
```

Each model crate keeps in-memory fakes of its own ports in a `testing` module (behind a `test-support` feature)
for the crates above it; `tests/fakes.py` is split that way.

**Tests on a real database.** No model crate may depend on `platform/database`, dev-dependencies included (the
boundaries test counts them), so the model is tested on those fakes. The repositories are tested on SQLite in C1
(`tests/adapters/sqlite`). The Python `wired` world of `tests/conftest.py`, every use case on a migrated SQLite
file, comes back end to end in phase 4 in `app/bounty-board` (the only crate that may use both); C1 and C2 stay
side by side because neither needs the other.

## Sources

| Python source | Crate | Batch | Note |
|---|---|---|---|
| adapters/__init__.py | platform/http | S | |
| adapters/app_version.py | platform/windows | B2 | the packaged executable's version; Rust compiles its version in |
| adapters/clavren/__init__.py | platform/clavren | A1 | |
| adapters/clavren/crypto.py | platform/clavren | A1 | |
| adapters/clavren/server.py | platform/clavren | A1 | |
| adapters/clavren/store.py | platform/clavren | A1 | |
| adapters/ed25519_keys.py | platform/clavren | A1 | also read by tools/release for the 0.x bridge signature |
| adapters/github_releases.py | platform/releases | B2 | HTTP, so not in model/update |
| adapters/html_text.py | platform/official-site | A2 | shared by the site parser and the ticket pages |
| adapters/http_errors.py | platform/http | S | |
| adapters/http_identity.py | platform/http | S | |
| adapters/http_retry.py | platform/http | S | |
| adapters/keyring_vault.py | platform/vault | A1 | |
| adapters/nominatim/__init__.py | platform/geocode | A3 | |
| adapters/nominatim/geocoder.py | platform/geocode | A3 | |
| adapters/notifiers/__init__.py | platform/notify | A4 | |
| adapters/notifiers/email_smtp.py | platform/notify | A4 | |
| adapters/notifiers/photos.py | platform/notify | A4 | |
| adapters/notifiers/telegram.py | platform/notify | A4 | |
| adapters/notifiers/toast.py | platform/notify | A4 | |
| adapters/official_site/__init__.py | platform/official-site | A2 | |
| adapters/official_site/client.py | platform/http | S | the page fetch both sites' readers share (`Client::fetch_text`) |
| adapters/official_site/parser.py | platform/official-site | A2 | |
| adapters/official_site/products.py | platform/official-site | A2 | |
| adapters/official_site/source.py | platform/official-site | A2 | |
| adapters/page_window.py | platform/sign-in | B1 | the hidden WebView2 page reader |
| adapters/picture_files.py | platform/pictures | A2 | prize, product and alert pictures: download, check, disk copy |
| adapters/release_signing.py | tools/release | B2 | the 0.x Ed25519 `.sig`: Rust only signs it (bridge files) |
| adapters/settings_json.py | model/settings | A0 | `settings.json` with std file IO only; the serde structs are the hand-over |
| adapters/sqlite/__init__.py | platform/database | C1 | |
| adapters/sqlite/db.py | platform/database | C1 | |
| adapters/sqlite/migrations/ | platform/database | C1 | the Alembic folder (env.py, versions/0001…0015): the schema baseline and the hand-over |
| adapters/sqlite/repositories/__init__.py | platform/database | C1 | |
| adapters/sqlite/repositories/attendance.py | platform/database | C1 | |
| adapters/sqlite/repositories/auto_entries.py | platform/database | C1 | |
| adapters/sqlite/repositories/auto_entry_rules.py | platform/database | C1 | |
| adapters/sqlite/repositories/events.py | platform/database | C1 | |
| adapters/sqlite/repositories/notifications.py | platform/database | C1 | |
| adapters/sqlite/repositories/players.py | platform/database | C1 | |
| adapters/sqlite/repositories/prices.py | platform/database | C1 | |
| adapters/sqlite/repositories/prizes.py | platform/database | C1 | |
| adapters/sqlite/repositories/products.py | platform/database | C1 | |
| adapters/sqlite/repositories/runs.py | platform/database | C1 | |
| adapters/sqlite/repositories/stats.py | platform/database | C1 | |
| adapters/sqlite/repositories/store_events.py | platform/database | C1 | |
| adapters/sqlite/repositories/venues.py | platform/database | C1 | |
| adapters/sqlite/tables.py | platform/database | C1 | its BCNF notes move to the schema file |
| adapters/sqlite/unit_of_work.py | platform/database | C1 | |
| adapters/system_locale.py | platform/windows | B2 | |
| adapters/tcg_plus/__init__.py | platform/tcg-plus | A3 | |
| adapters/tcg_plus/account.py | platform/tcg-plus | B1 | write side; one write at a time (firewall) |
| adapters/tcg_plus/details.py | platform/tcg-plus | A3 | |
| adapters/tcg_plus/parser.py | platform/tcg-plus | A3 | |
| adapters/tcg_plus/refusals.py | platform/tcg-plus | B1 | |
| adapters/tcg_plus/sign_in_window.py | platform/sign-in | B1 | |
| adapters/tcg_plus/source.py | platform/tcg-plus | A3 | |
| adapters/ticket_pages.py | platform/official-site | A2 | organizers' ticket shops the site links to |
| adapters/update_download.py | platform/releases | B2 | HTTP, so not in model/update; the signature proof itself is model/update's |
| adapters/windows/__init__.py | platform/windows | B2 | |
| adapters/windows/autostart.py | platform/windows | B2 | |
| adapters/windows/browsers.py | platform/windows | B2 | |
| adapters/windows/icon.py | platform/windows | B2 | the tray icon (Rust draws from `assets/`) |
| adapters/windows/installed.py | platform/windows | B2 | |
| adapters/windows/packaged.py | platform/windows | B2 | |
| adapters/windows/self_launch.py | platform/windows | B2 | |
| adapters/windows/single_instance.py | app/bounty-board | P1 | built in phase 1 (`instance.rs`) |
| adapters/windows/socket_close.py | platform/windows | B2 | |
| adapters/windows/startup_error.py | app/bounty-board | P1 | built in phase 1 (`failure.rs`) |
| adapters/windows/tray.py | platform/windows | B2 | |
| adapters/windows/update_install.py | platform/windows | B2 | |
| adapters/windows/window_process.py | platform/sign-in | B1 | the child process both web windows run in |
| application/__init__.py | model/core | A0 | |
| application/alert_pictures.py | model/alerts | A4 | |
| application/alert_policy.py | model/alerts | A4 | |
| application/auto_entries.py | model/entries | B1 | |
| application/auto_entry_rules.py | model/entries | B1 | |
| application/auto_entry_timer.py | model/entries | B1 | |
| application/batches.py | model/alerts | A4 | alert batching for the dispatcher and the per-player channels |
| application/board.py | model/check | C2 | the board read model: tournaments, store events, runs and alerts together |
| application/board_filters.py | model/check | C2 | |
| application/browsers.py | model/settings | A0 | the browser choice is a setting |
| application/check_site.py | model/check | C2 | |
| application/clock.py | model/core | A0 | |
| application/diagnostics.py | model/check | C2 | |
| application/dispatch.py | model/alerts | A4 | |
| application/entry_text.py | model/entries | B1 | |
| application/failures.py | model/core | A0 | the failure kinds become one enum; the vault and signed-out errors move here (Moves) |
| application/fan_out.py | model/core | A0 | |
| application/geocode_venues.py | model/stores | A3 | |
| application/licence.py | model/licence | A1 | |
| application/notification_setup.py | model/alerts | A4 | |
| application/player_alerts.py | model/alerts | A4 | |
| application/players.py | model/players | A4 | |
| application/ports/__init__.py | model/core | A0 | |
| application/ports/browsers.py | model/settings | A0 | |
| application/ports/geocoding.py | model/stores | A3 | |
| application/ports/licence.py | model/licence | A1 | |
| application/ports/notify.py | model/alerts | A4 | |
| application/ports/pictures.py | model/core | A0 | |
| application/ports/products.py | model/products | A2 | |
| application/ports/settings.py | model/settings | A0 | |
| application/ports/site.py | model/events | A2 | the failure kinds move to core (Moves) |
| application/ports/store.py | model/core | A0 | split: core keeps the transaction, the run log and the counts; each repository goes to its crate (Moves) |
| application/ports/store_entries.py | model/entries | B1 | |
| application/ports/store_events.py | model/stores | A3 | |
| application/ports/system.py | model/settings | A0 | start at logon is a setting |
| application/ports/tickets.py | model/products | A2 | |
| application/ports/updates.py | model/update | B2 | |
| application/prize_pictures.py | model/events | A2 | |
| application/product_pictures.py | model/check | C2 | asks the products check for the product pages' pictures |
| application/products.py | model/check | C2 | the products check: raises timed and change alerts |
| application/saved_pictures.py | model/core | A0 | the base of prize and product pictures |
| application/scheduler.py | model/check | C2 | |
| application/services.py | app/bounty-board | P4 | the use cases wired together: the composition root |
| application/startup.py | model/settings | A0 | |
| application/store_entries.py | model/entries | B1 | |
| application/store_event_details.py | model/stores | A3 | |
| application/store_events.py | model/check | C2 | the store events check: raises timed and change alerts |
| application/ticket_prices.py | model/products | A2 | |
| application/timed_alerts.py | model/alerts | A4 | |
| application/updates.py | model/update | B2 | |
| domain/__init__.py | model/core | A0 | |
| domain/alerts.py | model/alerts | A4 | |
| domain/auto_entries.py | model/entries | B1 | |
| domain/auto_entry_rules.py | model/entries | B1 | |
| domain/calendar.py | model/events | A2 | |
| domain/dates.py | model/core | A0 | |
| domain/diff.py | model/core | A0 | events, store events and products all diff with it |
| domain/events.py | model/core | A0 | the tournament types every crate names |
| domain/geo.py | model/core | A0 | |
| domain/licence.py | model/licence | A1 | |
| domain/phone_countries.py | model/events | A2 | read by the site parser (regions) and by players (A4) |
| domain/players.py | model/players | A4 | |
| domain/preferences.py | model/settings | A0 | |
| domain/pricing.py | model/core | A0 | store events (A3) and ticket prices (A2) both use `Money` |
| domain/prizes.py | model/events | A2 | the tournament pages' prize tables |
| domain/products.py | model/products | A2 | |
| domain/registration.py | model/events | A2 | |
| domain/store_entries.py | model/entries | B1 | |
| domain/store_event_details.py | model/stores | A3 | |
| domain/store_event_kinds.py | model/core | A0 | the settings (A0) list the kinds |
| domain/store_events.py | model/stores | A3 | |
| domain/tracking.py | model/core | A0 | |
| domain/updates.py | model/update | B2 | |
| domain/view_state.py | model/settings | A0 | |
| domain/web_links.py | model/core | A0 | toasts (A4) and browsers (B2) both open links |
| domain/world_regions.py | model/events | A2 | |
| ui/views/map_clusters.py | model/map | B3 | pure layout: projection, label placement, stacks, fit |
| ui/views/map_dots.py | model/map | B3 | the sizes only; the Flet pin drawing is phase 3's `ui/map` |

## Tests

| Python test | Crate | Batch | Note |
|---|---|---|---|
| adapters/conftest.py | platform/http | S | the recorded retry pauses: `Client::with_pause` |
| adapters/notifiers/test_notifiers.py | platform/notify | A4 | |
| adapters/notifiers/test_photos.py | platform/notify | A4 | |
| adapters/notifiers/test_photos_errors.py | platform/notify | A4 | |
| adapters/notifiers/test_telegram_updates.py | platform/notify | A4 | |
| adapters/notifiers/test_toast.py | platform/notify | A4 | |
| adapters/notifiers/test_toast_safety.py | platform/notify | A4 | |
| adapters/official_site/test_client.py | platform/http | S | |
| adapters/official_site/test_live_site.py | platform/official-site | A2 | live: release gate only |
| adapters/official_site/test_parser.py | platform/official-site | A2 | |
| adapters/official_site/test_parser_links_and_prizes.py | platform/official-site | A2 | |
| adapters/official_site/test_products.py | platform/official-site | A2 | |
| adapters/official_site/test_source.py | platform/official-site | A2 | |
| adapters/sqlite/test_auto_entry_rule_store.py | platform/database | C1 | |
| adapters/sqlite/test_auto_entry_store.py | platform/database | C1 | |
| adapters/sqlite/test_defects.py | platform/database | C1 | |
| adapters/sqlite/test_migrations.py | platform/database | C1 | |
| adapters/sqlite/test_repositories.py | platform/database | C1 | |
| adapters/tcg_plus/test_account.py | platform/tcg-plus | B1 | |
| adapters/tcg_plus/test_details.py | platform/tcg-plus | A3 | |
| adapters/tcg_plus/test_live_details.py | platform/tcg-plus | A3 | live: release gate only |
| adapters/tcg_plus/test_refusals.py | platform/tcg-plus | B1 | every refusal worded in the 7 languages |
| adapters/tcg_plus/test_robustness.py | platform/tcg-plus | A3 | |
| adapters/tcg_plus/test_sign_in_window.py | platform/sign-in | B1 | |
| adapters/tcg_plus/test_tcg_plus.py | platform/tcg-plus | A3 | |
| adapters/test_app_version.py | platform/windows | B2 | |
| adapters/test_clavren.py | platform/clavren | A1 | |
| adapters/test_github_releases.py | platform/releases | B2 | |
| adapters/test_html_text.py | platform/official-site | A2 | |
| adapters/test_http_errors.py | platform/http | S | |
| adapters/test_http_identity.py | platform/http | S | |
| adapters/test_http_retry.py | platform/http | S | |
| adapters/test_keyring_vault.py | platform/vault | A1 | |
| adapters/test_keyring_vault_errors.py | platform/vault | A1 | |
| adapters/test_live_clavren.py | platform/clavren | A1 | live: release gate only |
| adapters/test_live_page_window.py | platform/sign-in | B1 | live: release gate only |
| adapters/test_nominatim.py | platform/geocode | A3 | |
| adapters/test_nominatim_privacy.py | platform/geocode | A3 | |
| adapters/test_page_window.py | platform/sign-in | B1 | |
| adapters/test_picture_files.py | platform/pictures | A2 | |
| adapters/test_picture_files_concurrency.py | platform/pictures | A2 | |
| adapters/test_release_signing.py | tools/release | B2 | |
| adapters/test_settings_golden.py | model/settings | A0 | |
| adapters/test_settings_json.py | model/settings | A0 | |
| adapters/test_settings_json_robustness.py | model/settings | A0 | |
| adapters/test_settings_writer.py | model/settings | A0 | |
| adapters/test_ticket_pages.py | platform/official-site | A2 | |
| adapters/test_ticket_pages_resilience.py | platform/official-site | A2 | |
| adapters/test_update_download.py | platform/releases | B2 | |
| adapters/windows/process_fakes.py | platform/sign-in | B1 | fakes of the window child process |
| adapters/windows/test_installed.py | platform/windows | B2 | |
| adapters/windows/test_packaged.py | platform/windows | B2 | |
| adapters/windows/test_single_instance_robustness.py | app/bounty-board | P4 | phase 1 ported all but one |
| adapters/windows/test_socket_close.py | platform/windows | B2 | |
| adapters/windows/test_startup_error.py | app/bounty-board | P4 | |
| adapters/windows/test_update_install.py | platform/windows | B2 | |
| adapters/windows/test_window_process.py | platform/sign-in | B1 | |
| adapters/windows/test_windows.py | platform/windows | B2 | |
| application/auto_entry_world.py | model/entries | B1 | the automatic entries' test world |
| application/conftest.py | model/core | A0 | the shared clock and settings fixtures |
| application/test_alert_pictures.py | model/alerts | A4 | |
| application/test_alert_policy.py | model/alerts | A4 | |
| application/test_auto_entries.py | model/entries | B1 | |
| application/test_auto_entry_rules.py | model/entries | B1 | |
| application/test_auto_entry_timer.py | model/entries | B1 | |
| application/test_board.py | model/check | C2 | |
| application/test_browsers.py | model/settings | A0 | |
| application/test_check_site.py | model/check | C2 | |
| application/test_diagnostics.py | model/check | C2 | |
| application/test_dispatch.py | model/alerts | A4 | |
| application/test_failures.py | model/core | A0 | |
| application/test_fan_out.py | model/core | A0 | |
| application/test_licence.py | model/licence | A1 | |
| application/test_player_alerts.py | model/alerts | A4 | |
| application/test_players.py | model/players | A4 | |
| application/test_prize_pictures.py | model/events | A2 | |
| application/test_product_pictures.py | model/check | C2 | |
| application/test_products.py | model/check | C2 | |
| application/test_scheduler_licence.py | model/check | C2 | |
| application/test_scheduler_robustness.py | model/check | C2 | |
| application/test_services_misc.py | model/check | C2 | geocoding, notification setup, start at logon and the scheduler through the wired world |
| application/test_store_entries.py | model/entries | B1 | |
| application/test_store_event_details.py | model/stores | A3 | |
| application/test_store_events.py | model/check | C2 | |
| application/test_ticket_prices.py | model/products | A2 | |
| application/test_timed_alerts.py | model/alerts | A4 | |
| application/test_tournament_types.py | model/check | C2 | |
| application/test_updates.py | model/update | B2 | |
| bootstrap/test_container.py | app/bounty-board | P4 | |
| bootstrap/test_crash_hooks.py | app/bounty-board | P4 | phase 1 ported part of it |
| bootstrap/test_logging_setup.py | app/bounty-board | P4 | phase 1 ported part of it |
| bootstrap/test_paths.py | app/bounty-board | P4 | phase 1 ported part of it |
| bootstrap/test_run_header.py | app/bounty-board | P4 | phase 1 ported part of it |
| conftest.py | model/check | C2 | the `wired` world; Rust model crates use fakes (no database below `platform/`) |
| domain/test_alerts.py | model/alerts | A4 | |
| domain/test_auto_entries.py | model/entries | B1 | |
| domain/test_auto_entry_rules.py | model/entries | B1 | |
| domain/test_calendar.py | model/events | A2 | |
| domain/test_dates.py | model/core | A0 | |
| domain/test_diff.py | model/core | A0 | |
| domain/test_events.py | model/core | A0 | |
| domain/test_geo.py | model/core | A0 | |
| domain/test_licence.py | model/licence | A1 | |
| domain/test_phone_countries.py | model/events | A2 | |
| domain/test_players.py | model/players | A4 | |
| domain/test_preferences.py | model/settings | A0 | |
| domain/test_pricing.py | model/core | A0 | |
| domain/test_prizes.py | model/events | A2 | |
| domain/test_products.py | model/products | A2 | |
| domain/test_registration.py | model/events | A2 | |
| domain/test_store_entries.py | model/entries | B1 | |
| domain/test_store_event_details.py | model/stores | A3 | |
| domain/test_store_events.py | model/stores | A3 | |
| domain/test_updates.py | model/update | B2 | |
| domain/test_web_links.py | model/core | A0 | |
| domain/test_world_regions.py | model/events | A2 | |
| fakes.py | model/check | C2 | split: each crate writes the fakes of its own ports; check gathers the rest |
| i18n/test_i18n.py | model/i18n | P1 | |
| i18n/test_translated.py | model/check | C2 | alerts, history and board labels in another language; the window's parts (`test_formatting_in_the_language_in_use`, `test_store_event_kinds_keep_official_names_and_translate_other`) go to phase 3 |
| licence_fakes.py | model/licence | A1 | the in-memory Clavren server |
| test_architecture.py | app/bounty-board | S | becomes `tests/component_boundaries.rs` |
| test_build_windows.py | app/bounty-board | P4 | packaging |
| test_bundled_python.py | app/bounty-board | P4 | packaging (the Rust exe bundles no Python: likely exempt) |
| test_installer.py | app/bounty-board | P4 | packaging |
| test_main.py | app/bounty-board | P4 | |
| test_update_world.py | app/bounty-board | P4 | the desktop tests' fake update |

## Moves

| Python symbol | Crate | Batch | Why |
|---|---|---|---|
| tests/i18n/test_translated.py::test_system_locale_from_the_process_locale_off_windows | platform/windows | B2 | the system's language is read by the crate that asks Windows |
| tests/i18n/test_translated.py::test_system_locale_from_the_environment_last | platform/windows | B2 | the system's language is read by the crate that asks Windows |
| tests/i18n/test_translated.py::test_unknown_system_locale_is_logged | platform/windows | B2 | the system's language is read by the crate that asks Windows |
| tests/i18n/test_translated.py::test_system_locale_from_the_windows_display_language | platform/windows | B2 | the system's language is read by the crate that asks Windows |
| tests/i18n/test_translated.py::test_an_unknown_windows_language_id_is_logged_and_falls_back | platform/windows | B2 | the system's language is read by the crate that asks Windows |
| tests/i18n/test_translated.py::test_windows_display_language_is_a_known_tag | platform/windows | B2 | the system's language is read by the crate that asks Windows |
| tests/i18n/test_translated.py::test_the_language_is_saved_and_applied_on_every_change | app/bounty-board | P4 | the container's wiring |
| tests/application/test_prize_pictures.py::test_background_lookups_save_prize_pictures | model/check | C2 | the file is A2's; this one test drives the scheduler's lookup thread, which C2 builds |
| tests/application/test_store_entries.py::test_the_scheduler_refreshes_entries_in_its_lookups | model/check | C2 | the file is B1's; this test drives the scheduler's lookup thread, which C2 builds |
| tests/application/test_store_entries.py::test_entries_are_read_while_the_slow_lookups_still_run | model/check | C2 | the file is B1's; a scheduler regression test (wait_for_lookups, geocoding.fill_missing) |
| adapters/tcg_plus/account.py::API_BASE_URL | platform/tcg-plus | A3 | the read side (`details.py`) builds its URLs on it |
| application/ports/settings.py::SecretVaultError | model/core | A0 | a failure kind (`failures.py`) |
| application/ports/site.py::MissingError | model/core | A0 | a failure kind every source raises |
| application/ports/site.py::RefusedError | model/core | A0 | a failure kind every source raises |
| application/ports/site.py::SiteLayoutError | model/core | A0 | a failure kind every source raises |
| application/ports/site.py::SourceError | model/core | A0 | a failure kind every source raises |
| application/ports/store.py::AttendanceStore | model/players | A4 | |
| application/ports/store.py::AutoEntryRuleStore | model/entries | B1 | |
| application/ports/store.py::AutoEntryStore | model/entries | B1 | |
| application/ports/store.py::Delivery | model/alerts | A4 | |
| application/ports/store.py::EventStore | model/events | A2 | |
| application/ports/store.py::NewNotification | model/alerts | A4 | |
| application/ports/store.py::NotificationLog | model/alerts | A4 | |
| application/ports/store.py::NotificationRecord | model/alerts | A4 | |
| application/ports/store.py::PlayerStore | model/players | A4 | |
| application/ports/store.py::PrizeStore | model/events | A2 | |
| application/ports/store.py::ProductStore | model/products | A2 | |
| application/ports/store.py::StoreEventStore | model/stores | A3 | |
| application/ports/store.py::TicketPriceStore | model/products | A2 | |
| application/ports/store.py::VenueCache | model/stores | A3 | |
| application/ports/store_entries.py::SignedOutError | model/core | A0 | a failure kind (`failures.py`) |
| application/store_events.py::distance_from | model/stores | A3 | a store event's distance, used by the board and the auto-entry rules |
| application/store_events.py::home_of | model/settings | A0 | the home in the settings, used by the board and the auto-entry rules |

## Import exemptions

| Python file | Imports | Why |
|---|---|---|
| adapters/http_identity.py | adapters/app_version.py | the version is compiled in (`CARGO_PKG_VERSION`) |
| adapters/official_site/client.py | application/ports/site.py | the HTTP client has failure kinds of its own (`Error::is_missing`); the site and TCG+ readers turn them into core's |
| adapters/ticket_pages.py | adapters/page_window.py | the Rust reader defines its own `Browser` trait and error; sign-in implements it |
| adapters/update_download.py | adapters/release_signing.py | the Rust download proves a minisign signature (model/update); the 0.x format is only signed, by tools/release |
| adapters/update_download.py | adapters/windows/packaged.py | the release target is compiled in |
| application/ports/store.py | domain/auto_entries.py | split file: each repository moves to the crate of its types |
| application/ports/store.py | domain/auto_entry_rules.py | split file |
| application/ports/store.py | domain/players.py | split file |
| application/ports/store.py | domain/prizes.py | split file |
| application/ports/store.py | domain/products.py | split file |
| application/ports/store.py | domain/store_events.py | split file |
| application/ports/site.py | domain/prizes.py | `RegionalsPage` stays in model/events with prizes; only the failure kinds move |
| domain/store_event_kinds.py | domain/store_events.py | a type-checking import only |
| ui/views/map_dots.py | ui/themes.py | the colours come from `ui/shared` in phase 3 |
| tests/adapters/test_http_identity.py | adapters/app_version.py | the version is compiled in |
| tests/adapters/test_ticket_pages.py | adapters/page_window.py | the Rust reader's tests fake its own `Browser` trait |
| tests/domain/test_dates.py | domain/registration.py | the registration cases are ported by A2 with `model/events` |
| tests/domain/test_store_events.py | domain/alerts.py | the alert cases are ported by A4 with `model/alerts` |

<!-- generated: batches -->

## Batches (generated)

Python lines of the sources and `def test_*` functions of the tests, per batch.

| Batch | Wave | Crates | Source files | Python lines | Test files | Test functions |
|---|---|---|---|---|---|---|
| P1 | 0 | app/bounty-board | 2 | 169 | 1 | 22 |
| S | 1 | app/bounty-board, platform/http | 5 | 223 | 6 | 45 |
| A0 | 2 | model/core, model/settings | 25 | 2,175 | 15 | 127 |
| A1 | 3 | model/licence, platform/clavren, platform/vault | 9 | 1,239 | 7 | 112 |
| A2 | 3 | model/events, model/products, platform/official-site, platform/pictures | 18 | 1,980 | 18 | 217 |
| A3 | 3 | model/stores, platform/geocode, platform/tcg-plus | 12 | 1,064 | 9 | 118 |
| A4 | 4 | model/alerts, model/players, platform/notify | 16 | 1,781 | 14 | 181 |
| B2 | 4 | model/update, platform/releases, platform/windows, tools/release | 18 | 1,898 | 11 | 223 |
| B3 | 4 | model/map, platform/map-tiles | 2 | 311 | 0 | 0 |
| B1 | 5 | model/entries, platform/sign-in, platform/tcg-plus | 14 | 3,153 | 15 | 327 |
| C1 | 6 | platform/database | 19 | 2,654 | 5 | 110 |
| C2 | 6 | model/check | 8 | 1,583 | 13 | 224 |
| P4 | — | app/bounty-board | 1 | 62 | 12 | 140 |

### P1
Sources: `adapters/windows/single_instance.py` (140), `adapters/windows/startup_error.py` (29).

Tests: `i18n/test_i18n.py` (22).

### S
Sources: `adapters/__init__.py` (6), `adapters/http_errors.py` (36), `adapters/http_identity.py` (27), `adapters/http_retry.py` (105), `adapters/official_site/client.py` (49).

Tests: `adapters/conftest.py` (0), `adapters/official_site/test_client.py` (8), `adapters/test_http_errors.py` (6), `adapters/test_http_identity.py` (1), `adapters/test_http_retry.py` (27), `test_architecture.py` (3).

### A0
Sources: `adapters/settings_json.py` (255), `application/__init__.py` (6), `application/browsers.py` (67), `application/clock.py` (22), `application/failures.py` (79), `application/fan_out.py` (81), `application/ports/__init__.py` (6), `application/ports/browsers.py` (37), `application/ports/pictures.py` (29), `application/ports/settings.py` (62), `application/ports/store.py` (314), `application/ports/system.py` (18), `application/saved_pictures.py` (69), `application/startup.py` (41), `domain/__init__.py` (6), `domain/dates.py` (161), `domain/diff.py` (132), `domain/events.py` (105), `domain/geo.py` (36), `domain/preferences.py` (210), `domain/pricing.py` (141), `domain/store_event_kinds.py` (102), `domain/tracking.py` (31), `domain/view_state.py` (142), `domain/web_links.py` (23).

Tests: `adapters/test_settings_golden.py` (7), `adapters/test_settings_json.py` (15), `adapters/test_settings_json_robustness.py` (6), `adapters/test_settings_writer.py` (10), `application/conftest.py` (0), `application/test_browsers.py` (6), `application/test_failures.py` (8), `application/test_fan_out.py` (9), `domain/test_dates.py` (13), `domain/test_diff.py` (20), `domain/test_events.py` (4), `domain/test_geo.py` (3), `domain/test_preferences.py` (17), `domain/test_pricing.py` (5), `domain/test_web_links.py` (4).

### A1
Sources: `adapters/clavren/__init__.py` (9), `adapters/clavren/crypto.py` (88), `adapters/clavren/server.py` (50), `adapters/clavren/store.py` (116), `adapters/ed25519_keys.py` (46), `adapters/keyring_vault.py` (69), `application/licence.py` (509), `application/ports/licence.py` (78), `domain/licence.py` (274).

Tests: `adapters/test_clavren.py` (23), `adapters/test_keyring_vault.py` (5), `adapters/test_keyring_vault_errors.py` (1), `adapters/test_live_clavren.py` (2), `application/test_licence.py` (57), `domain/test_licence.py` (24), `licence_fakes.py` (0).

### A2
Sources: `adapters/html_text.py` (28), `adapters/official_site/__init__.py` (6), `adapters/official_site/parser.py` (259), `adapters/official_site/products.py` (168), `adapters/official_site/source.py` (99), `adapters/picture_files.py` (115), `adapters/ticket_pages.py` (150), `application/ports/products.py` (26), `application/ports/site.py` (64), `application/ports/tickets.py` (27), `application/prize_pictures.py` (23), `application/ticket_prices.py` (71), `domain/calendar.py` (81), `domain/phone_countries.py` (364), `domain/prizes.py` (105), `domain/products.py` (179), `domain/registration.py` (154), `domain/world_regions.py` (61).

Tests: `adapters/official_site/test_live_site.py` (5), `adapters/official_site/test_parser.py` (27), `adapters/official_site/test_parser_links_and_prizes.py` (8), `adapters/official_site/test_products.py` (22), `adapters/official_site/test_source.py` (14), `adapters/test_html_text.py` (3), `adapters/test_picture_files.py` (13), `adapters/test_picture_files_concurrency.py` (3), `adapters/test_ticket_pages.py` (22), `adapters/test_ticket_pages_resilience.py` (7), `application/test_prize_pictures.py` (10), `application/test_ticket_prices.py` (7), `domain/test_calendar.py` (13), `domain/test_phone_countries.py` (16), `domain/test_prizes.py` (9), `domain/test_products.py` (18), `domain/test_registration.py` (13), `domain/test_world_regions.py` (7).

### A3
Sources: `adapters/nominatim/__init__.py` (6), `adapters/nominatim/geocoder.py` (100), `adapters/tcg_plus/__init__.py` (6), `adapters/tcg_plus/details.py` (233), `adapters/tcg_plus/parser.py` (151), `adapters/tcg_plus/source.py` (67), `application/geocode_venues.py` (85), `application/ports/geocoding.py` (20), `application/ports/store_events.py` (31), `application/store_event_details.py` (94), `domain/store_event_details.py` (83), `domain/store_events.py` (188).

Tests: `adapters/tcg_plus/test_details.py` (35), `adapters/tcg_plus/test_live_details.py` (1), `adapters/tcg_plus/test_robustness.py` (8), `adapters/tcg_plus/test_tcg_plus.py` (13), `adapters/test_nominatim.py` (10), `adapters/test_nominatim_privacy.py` (5), `application/test_store_event_details.py` (9), `domain/test_store_event_details.py` (3), `domain/test_store_events.py` (34).

### A4
Sources: `adapters/notifiers/__init__.py` (6), `adapters/notifiers/email_smtp.py` (84), `adapters/notifiers/photos.py` (82), `adapters/notifiers/telegram.py` (174), `adapters/notifiers/toast.py` (125), `application/alert_pictures.py` (36), `application/alert_policy.py` (80), `application/batches.py` (60), `application/dispatch.py` (148), `application/notification_setup.py` (55), `application/player_alerts.py` (171), `application/players.py` (79), `application/ports/notify.py` (59), `application/timed_alerts.py` (116), `domain/alerts.py` (337), `domain/players.py` (169).

Tests: `adapters/notifiers/test_notifiers.py` (40), `adapters/notifiers/test_photos.py` (6), `adapters/notifiers/test_photos_errors.py` (5), `adapters/notifiers/test_telegram_updates.py` (3), `adapters/notifiers/test_toast.py` (4), `adapters/notifiers/test_toast_safety.py` (9), `application/test_alert_pictures.py` (3), `application/test_alert_policy.py` (8), `application/test_dispatch.py` (14), `application/test_player_alerts.py` (21), `application/test_players.py` (12), `application/test_timed_alerts.py` (10), `domain/test_alerts.py` (28), `domain/test_players.py` (18).

### B2
Sources: `adapters/app_version.py` (37), `adapters/github_releases.py` (74), `adapters/release_signing.py` (68), `adapters/system_locale.py` (42), `adapters/update_download.py` (214), `adapters/windows/__init__.py` (6), `adapters/windows/autostart.py` (75), `adapters/windows/browsers.py` (109), `adapters/windows/icon.py` (110), `adapters/windows/installed.py` (92), `adapters/windows/packaged.py` (96), `adapters/windows/self_launch.py` (26), `adapters/windows/socket_close.py` (71), `adapters/windows/tray.py` (52), `adapters/windows/update_install.py` (255), `application/ports/updates.py` (101), `application/updates.py` (380), `domain/updates.py` (90).

Tests: `adapters/test_app_version.py` (5), `adapters/test_github_releases.py` (15), `adapters/test_release_signing.py` (13), `adapters/test_update_download.py` (35), `adapters/windows/test_installed.py` (12), `adapters/windows/test_packaged.py` (12), `adapters/windows/test_socket_close.py` (12), `adapters/windows/test_update_install.py` (28), `adapters/windows/test_windows.py` (34), `application/test_updates.py` (43), `domain/test_updates.py` (14).

### B3
Sources: `ui/views/map_clusters.py` (206), `ui/views/map_dots.py` (105).

Tests: none.

### B1
Sources: `adapters/page_window.py` (180), `adapters/tcg_plus/account.py` (457), `adapters/tcg_plus/refusals.py` (159), `adapters/tcg_plus/sign_in_window.py` (526), `adapters/windows/window_process.py` (179), `application/auto_entries.py` (193), `application/auto_entry_rules.py` (219), `application/auto_entry_timer.py` (291), `application/entry_text.py` (35), `application/ports/store_entries.py` (98), `application/store_entries.py` (437), `domain/auto_entries.py` (100), `domain/auto_entry_rules.py` (100), `domain/store_entries.py` (179).

Tests: `adapters/tcg_plus/test_account.py` (69), `adapters/tcg_plus/test_refusals.py` (16), `adapters/tcg_plus/test_sign_in_window.py` (50), `adapters/test_live_page_window.py` (2), `adapters/test_page_window.py` (16), `adapters/windows/process_fakes.py` (0), `adapters/windows/test_window_process.py` (24), `application/auto_entry_world.py` (0), `application/test_auto_entries.py` (8), `application/test_auto_entry_rules.py` (13), `application/test_auto_entry_timer.py` (20), `application/test_store_entries.py` (76), `domain/test_auto_entries.py` (6), `domain/test_auto_entry_rules.py` (14), `domain/test_store_entries.py` (13).

### C1
Sources: `adapters/sqlite/__init__.py` (6), `adapters/sqlite/db.py` (160), `adapters/sqlite/migrations/` (983), `adapters/sqlite/repositories/__init__.py` (6), `adapters/sqlite/repositories/attendance.py` (35), `adapters/sqlite/repositories/auto_entries.py` (39), `adapters/sqlite/repositories/auto_entry_rules.py` (82), `adapters/sqlite/repositories/events.py` (161), `adapters/sqlite/repositories/notifications.py` (98), `adapters/sqlite/repositories/players.py` (60), `adapters/sqlite/repositories/prices.py` (37), `adapters/sqlite/repositories/prizes.py` (77), `adapters/sqlite/repositories/products.py` (123), `adapters/sqlite/repositories/runs.py` (54), `adapters/sqlite/repositories/stats.py` (32), `adapters/sqlite/repositories/store_events.py` (163), `adapters/sqlite/repositories/venues.py` (43), `adapters/sqlite/tables.py` (418), `adapters/sqlite/unit_of_work.py` (77).

Tests: `adapters/sqlite/test_auto_entry_rule_store.py` (8), `adapters/sqlite/test_auto_entry_store.py` (5), `adapters/sqlite/test_defects.py` (13), `adapters/sqlite/test_migrations.py` (20), `adapters/sqlite/test_repositories.py` (64).

### C2
Sources: `application/board.py` (248), `application/board_filters.py` (81), `application/check_site.py` (334), `application/diagnostics.py` (128), `application/product_pictures.py` (28), `application/products.py` (185), `application/scheduler.py` (356), `application/store_events.py` (223).

Tests: `application/test_board.py` (11), `application/test_check_site.py` (42), `application/test_diagnostics.py` (8), `application/test_product_pictures.py` (6), `application/test_products.py` (26), `application/test_scheduler_licence.py` (5), `application/test_scheduler_robustness.py` (21), `application/test_services_misc.py` (40), `application/test_store_events.py` (40), `application/test_tournament_types.py` (5), `conftest.py` (0), `fakes.py` (0), `i18n/test_translated.py` (20).

### P4
Sources: `application/services.py` (62).

Tests: `adapters/windows/test_single_instance_robustness.py` (5), `adapters/windows/test_startup_error.py` (2), `bootstrap/test_container.py` (18), `bootstrap/test_crash_hooks.py` (8), `bootstrap/test_logging_setup.py` (16), `bootstrap/test_paths.py` (5), `bootstrap/test_run_header.py` (10), `test_build_windows.py` (32), `test_bundled_python.py` (2), `test_installer.py` (9), `test_main.py` (31), `test_update_world.py` (2).

<!-- end generated -->
