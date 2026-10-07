[//]: # ( ---------------------------------------------------------------------- )
[//]: # (+ Authors: 	Ran# <ran.hash@proton.me> )
[//]: # (+ Created: 	2026/10/04 16:55:58.244221 )
[//]: # (+ Revised: 	2026/10/07 16:17:23.759791 )
[//]: # ( ---------------------------------------------------------------------- )

# Architecture

Bounty Board is a single-process desktop app with a hexagonal (ports and adapters) layout. The business rules don't know about Flet, SQLite, HTTP or Windows, so any of those can be replaced. The most likely replacement is a FastAPI backend for a future multi-user version.

---

## Layers

```
src/bounty_board/
  domain/        pure rules and value objects; no I/O, no framework imports
  application/   use cases + the ports (interfaces) they need
    ports/       site, store_events, store, notify, geocoding, tickets, pictures, settings, system
  adapters/      implementations of the ports
    official_site/   httpx client + HTML parser          → EventSource (tournaments + prize table and pictures)
    tcg_plus/        Bandai TCG+ event search JSON        → StoreEventSource (store events near home)
    ticket_pages.py  organizers' ticket pages             → TicketPages
    picture_files.py prize pictures saved on disk          → PictureFiles
    html_text.py     HTML → plain text, shared by the page readers
    sqlite/          SQLAlchemy tables, Alembic, repos    → UnitOfWork + repositories
    notifiers/       toast (PowerShell/WinRT), SMTP, Telegram → Notifier
    nominatim/       OpenStreetMap geocoding              → Geocoder
    settings_json.py                                      → SettingsRepository
    keyring_vault.py                                      → SecretVault
    system_locale.py Windows display language (else the process locale) → i18n.configure
    windows/         Run-key autostart, tray, single instance, icon
  ui/            Flet views (a driving adapter); talks to application/ only
  i18n/          translations: t()/tn()/format_date(), JSON catalogs in locales/ (shared kernel)
  bootstrap/     composition root: paths, logging, wiring
  __main__.py    entry point and shutdown
```

### Dependency rules

Enforced by `tests/test_architecture.py`:

| Package | May import |
|---|---|
| `i18n` | nothing from the app (a shared kernel every layer may use) |
| `domain` | `i18n`; no flet/sqlalchemy/httpx/keyring/pystray/alembic/smtplib/subprocess/socket |
| `application` | `domain`, `i18n` |
| `adapters` | `domain`, `application` (to implement its ports), `i18n` |
| `ui` | `domain`, `application`, `i18n` |
| `bootstrap`, `__main__` | everything |

Inside each layer, modules are named after the domain (Screaming Architecture): `check_site`, `timed_alerts`, `dispatch`, `board`, rather than `services` or `utils`.

## Use cases

| Use case | What it does |
|---|---|
| `CheckSite` | Fetch the event list and every Regionals page, diff against storage, store changes (including a changed prize table, as an `event_page_change` row with field `prizes`), build alerts per the preferences (`alert_policy`), dispatch. The first run sends one summary. Store events are updated first in the same run, so an official-site outage doesn't hold their alerts back. |
| `StoreEvents` | Search TCG+ around home (radius 1–50 km, next 60 days), diff by TCG+ ID, store changes, and alert about new / changed / cancelled / removed events at favourite stores or within the alert radius. An event counts as new only when TCG+ says it was listed after the previous search, so events that merely come into range are stored quietly. Also the clock-driven store reminders and registration openings (`due`), and favourite stores. |
| `TimedAlerts` | Reminders N days before an event and registration-opening alerts, plus other clock-driven sources passed as `also` (store events). Each one is deduplicated against the notification log since the last change of the relevant field. |
| `Dispatcher` | Log alerts, then send one batched message per enabled channel; record each channel's result. |
| `GeocodeVenues` | Fill the venue cache (coordinates and country) in the background, asking again for venues located before countries were kept, and set the home location. |
| `TicketPrices` | Read each upcoming tournament's ticket page in the background (schema.org offers first, following Eventbrite links when the page has none) and keep the likeliest entry price (`domain.pricing`). Prices only come from ticket pages. |
| `PrizePictures` | Save a local copy of every stored prize picture in the background (`prize_pictures\` in the data folder, named by the URL's BLAKE3 hash); the UI shows the saved copy when there is one, else the URL. Copies are never deleted. |
| `Players` | The saved players copied into registration forms, and who's going to which tournament; validates each field as it is saved and never logs the values. |
| `Board` + `board_filters` | Read side for the UI: enriched Regional views (with price, prizes, the venue's country and who's going; "last changed" and the history include the page's changes such as prizes), filtering, month and venue grouping, `.ics`. |
| `NotificationSetup`, `StartAtLogon` | Settings actions that touch secrets or the OS. |
| `Scheduler` | Worker thread: check when due (sooner after a failure, and at start-up when tournaments are stored but no prizes at all, as after the upgrade that started reading them), timed alerts every minute, background lookups (geocoding, ticket prices, then prize pictures) after checks. |

## Change detection

Regionals have no ID on the site. Identity is inferred per page in tiers:

1. same organizer + date + venue (unchanged);
2. same organizer + venue (the date moved);
3. same organizer + date (the venue moved).

Leftovers are new or removed. A removed event that matches again is *restored*. A Regionals page that suddenly parses as empty is skipped rather than diffed, so a broken parse can never mark everything as removed.

Store events carry TCG+'s own ID, so they are matched by ID alone and each tracked field is compared in the form it's shown (`domain.store_events.STORE_EVENT_FIELDS`). A missing store event is only reported removed when it should still be listed: not started yet, inside the searched area and window, and the search wasn't cut short.

## Data model

SQLite, schema owned by Alembic (`adapters/sqlite/migrations`, applied at start-up).

| Table | Key | Notes |
|---|---|---|
| `event_page` | `url` | title, kind, period, first/last seen, removed_at |
| `event_page_change` | `id` | page_url, field, old/new value, detected_at |
| `regional` | `id` | page_url, region, organizer, date_text, venue, link, registration_note, first/last seen, removed_at |
| `regional_change` | `id` | regional_id, field, old/new value, detected_at |
| `notification` | `id` | kind, title, body, link, optional regional_id / page_url / store_event_id, read_at |
| `delivery` | (`notification_id`, `channel`) | ok, error, attempted_at |
| `check_run` | `id` | started/finished, ok, counts (pages, tournaments, store events, alerts), error |
| `store` | `id` (TCG+ organizer ID) | name, link |
| `store_event` | `id` (TCG+ event ID) | store_id, series, starts_at (UTC) + timezone, address, latitude/longitude, fee_minor/fee_currency, capacity, lottery, registration_opens_at, cancelled, listed_at, first/last seen, removed_at |
| `store_event_change` | `id` | event_id, field, old/new value (as shown), detected_at |
| `venue_location` | `query` | latitude/longitude (NULL = looked up, not found), country (ISO code; empty = none given, NULL = looked up before countries were kept) |
| `prize_tier` | (`page_url`, `position`) | label ("Top 8") |
| `prize_item` | (`page_url`, `tier_position`, `position`) | text; FK to its tier |
| `prize_picture` | (`page_url`, `position`) | caption |
| `prize_picture_image` | (`page_url`, `picture_position`, `position`) | url; FK to its picture |
| `player` | `id` | first/last name, bandai_id, username, email, phone_country (ISO code), phone, country (name from `domain.phone_countries`), birth_date (ISO text) |
| `ticket_price` | `regional_id` | amount_minor, currency (both NULL = page read, no price), checked_at |
| `attendance` | (`regional_id`, `player_id`) | (none: a row says that player is going) |

**BCNF.** In every table, each non-trivial functional dependency has a superkey as its determinant. Values that could be derived are not stored:

- a Regional's start/end dates come from `date_text`;
- the registration opening comes from `registration_note`;
- "last changed" comes from `MAX(regional_change.detected_at)`;
- "reminder already sent" comes from the notification log;
- a player's dialling code comes from `phone_country` (`domain.phone_countries`); the country is stored, not the code, because several countries share one (+1, +44, +7).

`notification.title`/`body` are a historical record of what was actually sent, not copies of current event data, so they depend only on the notification's own key. `venue_location` caches an external system's answer keyed on its own query string. Prizes and their pictures belong to the tournament page (every event on it shares them), so they hang off `event_page`, not `regional`, and each item or image is its own row rather than a list in one column. A tournament's type (Regional, Treasure Cup, Extra Grand Battle) is derived from its page's title (`domain.events.tournament_type`), never stored. The `regional` table and `Regional` class keep their original name although they now hold every tournament type. A CHECK keeps `ticket_price.amount_minor` and `currency` both set or both NULL. A store's name and link depend on the store alone, so they live in `store`, not on each `store_event`; CHECKs keep a store event's fee amount/currency and latitude/longitude pairs both set or both NULL. The time of the latest store search is `MAX(store_event.last_seen)`, not a stored value.

## Threads and shutdown

| Thread | Owner |
|---|---|
| Flet event loop | `ui.app.DesktopApp`. Worker threads reach it only through `page.run_task`. |
| `bounty-board-scheduler` | `application.scheduler.Scheduler` |
| `bounty-board-lookups` | started by the scheduler after each check: geocoding, ticket prices, then prize pictures; stops between lookups when told to |
| `bounty-board-tray` | `adapters.windows.tray.TrayIcon` |
| `bounty-board-ipc` | `adapters.windows.single_instance.SingleInstance` (second launch → show window) |

Every quit path (window closed, tray Quit, Ctrl+C, fatal error) goes through the same `finally` in `__main__.run()`. Window close and tray Quit first save the window placement, the open tab and every tab's filters in one `settings.json` write.

1. stop the tray;
2. stop the scheduler and the lookup thread (joined with a timeout, logged if one hangs);
3. close the HTTP client and the database engine;
4. release the instance lock.

Closing the window quits, unless the "close to tray" setting is on; then it only hides the window.

## Languages

`i18n/` holds one JSON catalog per language (`en` is the source and the fallback for any missing key). Nested objects become dotted keys; a leaf with `one`/`other` is a plural, picked by `tn()` with each language's rule (French counts 0 as singular, Japanese has no plural). `format_date()` takes a style (`day_month`, `stamp`, `weekday_long`...) whose pattern each catalog sets, with month and weekday names from the catalog, so dates never depend on the OS locale. Values that are names of things (regions, tracked fields, "Other" store events) go through `label()`, which keeps unknown names as they are. Official names (Regional, Treasure Cup, store event series, country names copied into registration forms) and site data stay as published.

The language is process-wide. `bootstrap.container` reads the Windows display language (`adapters/system_locale.py`), applies `Settings.language` (empty = follow the system) and subscribes to settings changes before the window does, so the language has switched by the time `DesktopApp` rebuilds the whole shell. Filters and the open tab are restored from settings, as on start-up. Flet's own texts (date picker) follow through `page.locale_configuration`; the tray menu reads its labels each time it opens.

Alerts are written in the language in use when made, and the notification log keeps that text. Store event change records are stored in a language-neutral form (`STORE_EVENT_FIELDS`), so switching language is never a change; `shown_value()` turns them into the language in use for the history and alerts. `tests/i18n/` checks every catalog has the English keys, uses only the placeholders the code fills, has 7 weekdays and 12 months, and formats every date style.

## Theming

`ui/themes.py` defines palettes and builds the Material `ColorScheme` from them, setting every role (containers, dim/bright surfaces, surface tint) so nothing falls back to colours seeded from `primary`. Surfaces step up from the page (`bg`) to cards (`surface`) to panels inside cards (`surface_high`). `primary` marks selection and the main action, as a soft tint (`primary_soft`) for selected chips, the selected tab and tonal buttons; card text buttons use the text colour with a primary icon. Status colours (NEW, CHANGED, …) are palette *roles* (`toolkit.color("new")`), never literals, and appear as tonal badges (`Palette.tint` background, `Palette.ink` text pushed to WCAG AA contrast). The tournament type is an outlined `toolkit.tag`, so it never shares a colour with a status. Text on a solid fill (map pins, the error message) uses `Palette.on(fill)`, the better-contrasting of `bg` and `fg`. Changing the theme re-applies it and rebuilds the visible tab. SnackBars get literal palette colours because Flet's SnackBar ignores custom ColorScheme roles.
