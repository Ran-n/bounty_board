[//]: # ( ---------------------------------------------------------------------- )
[//]: # (+ Authors: 	Ran# <ran.hash@proton.me> )
[//]: # (+ Created: 	2026/10/04 16:55:58.244221 )
[//]: # (+ Revised: 	2026/11/08 14:11:50.501521 )
[//]: # ( ---------------------------------------------------------------------- )

# Architecture

Bounty Board is a single-process desktop app with a hexagonal (ports and adapters) layout. The business rules don't know about Flet, SQLite, HTTP or Windows, so any of those can be replaced. The most likely replacement is a FastAPI backend for a future multi-user version.

---

## Layers

```
src/bounty_board/
  domain/        pure rules and value objects; no I/O, no framework imports
  application/   use cases + the ports (interfaces) they need
    ports/       site, products, store_events, store_entries, store, notify, geocoding, tickets, pictures, settings, system
  adapters/      implementations of the ports
    official_site/   httpx client + HTML parser          → EventSource (tournaments + prize table and pictures)
                     product list parser (products.py)    → ProductSource (every page of /products/, one product's page)
    tcg_plus/        Bandai TCG+ event search JSON        → StoreEventSource (store events near home)
                     one event's page (details.py)        → StoreEventDetailSource (entrants, format, notes…)
                     the user's TCG+ account (account.py) → TcgPlusAccountApi (token sign-in, enter, cancel, entries)
                     refusal codes in words (refusals.py, TCG+'s own catalog in messages/) for account.py
                     sign-in window (sign_in_window.py)   → SignInWindow (pywebview, in a second process)
    ticket_pages.py  organizers' ticket pages             → TicketPages
    page_window.py   a page behind a bot wall, in a hidden pywebview window (second process), for ticket_pages
    picture_files.py prize pictures saved on disk          → PictureFiles (checked to be a picture, at most 20 MB, before saving)
    http_identity.py the app's User-Agents, one place (the geocoder's names the installed version)
    http_retry.py    reads tried again (3 attempts, 1 s then 2 s; Retry-After on 429, at most 10 s) after a dropped connection, a timeout or 502/503/504/429; writes go out once
    http_errors.py   error text for a failed request, the address shown without its query (`safe_url`: the store search sends home's coordinates)
    html_text.py     HTML → plain text, shared by the page readers
    sqlite/          SQLAlchemy tables, Alembic, repos    → UnitOfWork + repositories
    notifiers/       toast (PowerShell/WinRT; the toast's XML goes in an environment variable, never into the script), SMTP, Telegram → Notifier; photos: saved product/prize pictures (fetched when not saved yet) as JPEG uploads for Telegram
    nominatim/       OpenStreetMap geocoding              → Geocoder
    settings_json.py                                      → SettingsRepository
    keyring_vault.py                                      → SecretVault
    system_locale.py Windows display language (else the process locale) → i18n.configure
    windows/         Run-key autostart, tray, single instance, icon, the app's own start command (self_launch.py), installed browsers (StartMenuInternet) → BrowserCatalog, a pywebview window's second process (window_process.py: start, one-time secret, answer over 127.0.0.1, end)
  ui/            Flet views (a driving adapter); talks to application/ only; background.py runs a handler's slow call (network, SMTP) off the UI loop (`run_off_ui`, optionally gated); monitors.py lists the screens so a saved window position off every screen is dropped; toolkit.save_settings shows a write that failed
  i18n/          translations: t()/tn()/format_date(), JSON catalogs in locales/ (shared kernel)
  bootstrap/     composition root: paths, logging (crash_hooks.py, run_header.py), wiring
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
| `CheckSite` | Fetch the event list and every Regionals page, diff against storage, store changes (including a changed prize table, as an `event_page_change` row with field `prizes`), build alerts per the preferences (`alert_policy`), dispatch. The first run sends one summary. Store events and the product list are read in the same run, at the same time as the event list, so an official-site outage doesn't hold their alerts back; each stores what it read itself, so a bug in one (anything but a `SourceError`, logged in full) is reported as that source's problem and the others' alerts still go out, and a bug reading the event list still sends them and closes the run as failed. |
| `StoreEvents` | Search TCG+ around home (the wider of the radius in settings and the Stores tab's, `Settings.store_search_radius_km`, 1–500 km, sent as is: the API takes any radius though the TCG+ website offers 5–50 km; next 60 days), diff by TCG+ ID, store changes, and alert about new / changed / cancelled / removed events of the alerting types (`StoreEventSettings.alert_kinds`) at favourite stores or within the alert radius. An event counts as new only when TCG+ says it was listed after the previous search, so events that merely come into range are stored quietly. Also the clock-driven store reminders and registration openings (`due`; with `alerts.reminders_entered_only`, reminders only for events `EntryBook.entered_by_anyone`, i.e. `StoreEntries`, says a signed-in player is entered in), favourite stores, and whether the last search this run `covers` a radius around the current home. |
| `Products` | Read every page of the official product list in the same check (after store events, before the event list, so an event list outage doesn't hold its alerts back) and diff it (`domain.products.diff_products`): a product is its link + title; a new title alone on its link on both sides is a rename. Nothing is ever reported removed: the paged list's order shifts between pages, so any read misses a few products. The first read is stored quietly. After that a product seen for the first time is news only when `is_announcement` says so: put up since the previous read (the day in its picture's path, when the list has one, with a day of slack) or, without that day, not out yet. Only news alerts (`alerts.new_products`) and shows as NEW; changed title, category, release date or price alert under `alerts.changes`. Also the clock-driven release alerts (`due`, under `alerts.product_releases`): a reminder `release_remind_days_before` days ahead and one on release day, each once per release date. `details(link)` reads a product's own page (description, facts, fine print, every picture) when the user opens the product, kept in memory for the session and never stored. |
| `StoreEntries` | Each saved player's own TCG+ account: sign in with the session token read from the sign-in window (`SignInWindow`), or one the user copies from the TCG+ site (Bandai Namco ID only returns to its own registered pages, so the app can't receive the sign-in itself); keep the token per player in the `SecretVault` (`tcg_plus_token_<player id>`, the account beside it); refuse an account another player already uses (`AccountTakenError`, by the Bandai Namco ID in the token); renew a token once when TCG+ turns it down, sign that player out when that fails. Sessions of deleted players are ignored and signed out on delete. Register a player only after reading the event's entry conditions (`domain.store_entries.entry_blocker`: store takes entries itself, not open, closed, team/ID check, a questionnaire with a question type or follow-up questions the app can't show, logged as a WARNING; a questionnaire it can show (`Questionnaire`: text, number, one or several choices) is handed back by `enter` and answered in place, then `register` reads the conditions again and refuses with `MISSING_ANSWERS` while a required question is unanswered, before sending the answers as the site does (`questionnaire_items`, sorted by question id), counted in the log, never written there; TCG+'s refusal codes go through `adapters/tcg_plus/refusals`: a code meaning a known outcome becomes it (`EVEventAppliedUser002`, an entry in another event within 2 hours, is `TIME_CLASH`; already applying is `ALREADY_ENTERED`), the ones players meet have the app's own words (`tcg_plus_refusal.*`), the rest TCG+'s own text from the catalog its site ships (`adapters/tcg_plus/messages/`, refreshed with `scripts/tcg_plus_messages.py`), an unknown one a "not known yet" text with the code, logged; never a bare code, and TCG+'s own sentences only to the log; a `TIME_CLASH` names the player's entry starting within `CLASH_WINDOW` (2 h) when it is among the stored store events, after reading the entries again; a cancel TCG+ finds no entry for, `EVUserCheckinCode002`, is `NOT_ENTERED` and unmarks the entry); cancel (every call asks for API version `v1` as the site's script does, `X-Accept-Version`, which since October 2026 is the only one with a withdraw route; the adapter withdraws by the event's ID, then by its entry's own `id` from the entry list when TCG+ has no route for the first; `CANCEL_ON_SITE` when neither has one; `cancel_on_site` then shows the event's TCG+ page in the same window as the sign-in (`SignInWindow.visit`: the player's token put in the site's local storage first, the token the site holds at the end kept, as TCG+ may renew it) and reads the entries again once it closes: `CANCELLED` or `STILL_ENTERED`); each player's entered events, read after sign-in and as a scheduler lookup. Never enters anything on its own. Tokens are never logged. |
| `StoreEventPages` | One store event's full TCG+ page (`domain.store_event_details`), read without an account when the user opens its Details, and for the players-in badge on every card of an event that can still be entered (`EventDetails.load_counts`, when the card is shown, at most once per `COUNT_FRESH_FOR`, 15 minutes; a failure keeps the places badge with the reason in its tooltip and is tried again after as long): status, entrants out of places, entry method, registration window, formats (named from TCG+'s master data, read once per run, and again only for a format it hasn't named yet), team size, identity checks, phone, the organiser's conditions and notes, the series' description and TCG+'s own change log. Kept in memory for `FRESH_FOR` (5 minutes) so the Stores tab and the Map tab share one read; never stored, tracked or alerted on. The UI unfolds it in two steps: players in (count, places and a filling bar), status, entry, registration and format first; the rest under "More details". Which events have their details open, and which the second step, is UI state (`StoreFilters.open_details` and `more_details`, the latest 200 each). |
| `TimedAlerts` | Reminders N days before an event (with `alerts.reminders_entered_only`, only for tournaments a saved player is going to) and registration-opening alerts, plus other clock-driven sources passed as `also` (store events, product releases). Each one is deduplicated against the notification log since the last change of the relevant field. |
| `Dispatcher` | Log alerts, then send one batched message per enabled channel (all channels side by side, each one's messages in order; a notifier's bug is logged and recorded as a failed delivery like a refusal), or one per alert on a `per_alert` channel (Telegram, so each alert can carry its picture, `Alert.image`: a product's own, or a tournament page's top prize filled in by `AlertPictures` via `prizes.cover`); record each message's result on the alerts it held (`batches.deliver`). Then `PlayerAlerts` sends each player with contacts (`Player.contacts`) the alerts about their own events (a tournament they're going to, a store event `StoreEntries` says they're entered in), through the same email account and bot (`PersonalNotifier.send_to`). Each address gets its alerts once: players sharing one are merged, and an address equal to the channel's own (`main_address`, while it is on) is skipped. Those deliveries are recorded as `<channel> → #<id>[, …]`, ids only, so no name reaches the log or the database; the Alerts tab and test results put the names in when shown (`formatting.channel_label`), and older rows with names still read as they were. `Dispatcher.test_player` (Send test on a player's card) logs a test alert and sends it to that player's contacts only, the main address included. |
| `GeocodeVenues` | Fill the venue cache (coordinates and country) in the background, asking again for venues located before countries were kept, and set the home location. |
| `TicketPrices` | Read each upcoming tournament's ticket page in the background (schema.org offers first, following Eventbrite links when the page has none) and keep the likeliest entry price (`domain.pricing`), `PAGES_AT_ONCE` (4) pages at once, each price stored as its page comes in. A page behind a bot wall (Tixr's DataDome, Cloudflare) is read again in the hidden page window (`adapters.page_window`), one at a time. Prices only come from ticket pages. |
| `PrizePictures`, `ProductPictures` | Save a local copy of every stored prize picture, every product's list picture and the pictures of product pages read this session, in the background (`prize_pictures\`, `product_pictures\` in the data folder, named by the URL's BLAKE3 hash; shared logic in `SavedPictures`). The UI shows the saved copy, by its file path, when there is one, else the URL: a path lets the window read the file itself, where the bytes would go through the app (a tab of 200 product pictures, 13 MB, didn't render). Copies are never deleted. |
| `Players` | The saved players copied into registration forms, and who's going to which tournament; validates each field as it is saved and never logs the values. |
| `Board` + `board_filters` | Read side for the UI: enriched Regional views (with price, prizes, the venue's country and who's going; "last changed" and the history include the page's changes such as prizes), filtering, month and venue grouping, `.ics`. |
| `NotificationSetup`, `StartAtLogon` | Settings actions that touch secrets or the OS. |
| `Diagnostics` | **Save diagnostics…**: one zip with every log file, `about.txt` (the run header, theme, language, `debug_log`, and row counts from the unit of work's `stats.counts()`, never rows) and `settings.json` with the personal values in `diagnostics.MASKED` shown as `<set>`/`<empty>`. The database is never included; a log that can't be read is skipped and noted. |
| `Browsers` | Which installed browser opens links (`BrowserCatalog`); none saved, or the saved one uninstalled, means the Windows default. The UI's `toolkit.open_url` asks it first and falls back to Flet's `launch_url`. Only `http(s)` links with a host are ever opened (`domain.web_links.is_web_link`, also checked by the browser adapter and the toast's click): a scraped `file:` or `-flag` link is refused with a message. |
| `failures` | What to tell the user when reading a source failed, in the language in use (`failure_text(error, Source)`), by the kind of error, never its text: `RefusedError` (the source's own reason, in words), `SignedOutError`, `MissingError` (HTTP 404: `official_site.client.PageMissingError`), `SiteLayoutError`, any other `SourceError` (unreachable), `SecretVaultError`, anything else a bug ("details in the log"); `unexpected_failure_text(error)` words a failure no source explains (the vault, else a bug). Every view and use case that reports a failure to the user goes through it (entry chips, sign-in, event details, product pages, the check's and store search's problems, the scheduler's error line); the exception itself goes to the log. `os_failure_text(OSError)` does the same for files and folders (calendar export, diagnostics zip, Explorer, start at logon): `PermissionError`, `FileNotFoundError`, a full disk (`ENOSPC`, Windows 39/112), anything else. The notifiers raise `NotifyError` with a translated reason the same way (email: `SMTPAuthenticationError`, refused addresses, unreachable, refused; Telegram by `error_code`: bad token 401/404, blocked 403, busy 429, chat not found; toasts), logging the library's own error, never the Telegram URL with its token. |
| `Scheduler` | Worker thread: check when due (sooner after a failure, and at start-up when tournaments are stored but no prizes at all, or a check has run but no product list is stored, as after the upgrades that started reading them), timed alerts every minute, background lookups after checks and at start-up, all side by side so a slow one (bot-walled ticket pages) holds back no other: those passed as `first` (the user's TCG+ entries), geocoding, ticket prices, prize pictures, and those passed as `also` (product pictures), each refreshing the window when it is done (listeners are called one at a time, whichever thread finishes). Reads the product list (`trigger_products_check`) or searches the store events (`trigger_stores_check`, flagged `checking_stores` at once) on their own when asked; a requested one is served by a full check too. |

## Change detection

Regionals have no ID on the site. Identity is inferred per page in tiers:

1. same organizer + date + venue (unchanged);
2. same organizer + venue (the date moved);
3. same organizer + date (the venue moved).

Leftovers are new or removed. A removed event that matches again is *restored*. A Regionals page that suddenly parses as empty is skipped rather than diffed, so a broken parse can never mark everything as removed.

An event page or tournament that leaves the site is said as *ended* when its dates are over by the day of the check (`alerts.ended_on`), the usual reason it comes off the list, and as *removed* otherwise (or when its dates can't be read). `alert_policy` sends the first under `alerts.ended` (off by default) and the second under `alerts.removals`, and every removal alert carries a line saying why it left and what to do.

Store events carry TCG+'s own ID, so they are matched by ID alone and each tracked field is compared in the form it's shown (`domain.store_events.STORE_EVENT_FIELDS`). A missing store event is only reported removed when it should still be listed: not started yet, inside the searched area and window, and the search wasn't cut short.

## Data model

SQLite, schema owned by Alembic (`adapters/sqlite/migrations`, applied at start-up; Alembic is only loaded when the database is behind). Migrations run in one transaction with foreign keys off (`db.migration_connection`), because SQLite alters a table by re-creating it and dropping the old one with foreign keys on cascades into the tables pointing at it; the transaction is opened explicitly (`BEGIN`), so table changes roll back with the data, and `PRAGMA foreign_key_check` runs before the commit: a reference the migration broke rolls it all back, while ones broken before it are only logged. Every reference column of `notification` is indexed.

| Table | Key | Notes |
|---|---|---|
| `event_page` | `url` | title, kind, period, first/last seen, removed_at |
| `event_page_change` | `id` | page_url, field, old/new value, detected_at |
| `regional` | `id` | page_url, region, organizer, date_text, venue, link, registration_note, first/last seen, removed_at |
| `regional_change` | `id` | regional_id, field, old/new value, detected_at |
| `notification` | `id` | kind, title, body, link, optional regional_id / page_url / store_event_id / product_id, read_at |
| `delivery` | (`notification_id`, `channel`) | ok, error, attempted_at |
| `check_run` | `id` | started/finished, ok, counts (pages, tournaments, store events, alerts), error |
| `store` | `id` (TCG+ organizer ID) | name, link |
| `store_event` | `id` (TCG+ event ID) | store_id, series, starts_at (UTC) + timezone, address, latitude/longitude, fee_minor/fee_currency, capacity, lottery, registration_opens_at, cancelled, listed_at, first/last seen, removed_at |
| `store_event_change` | `id` | event_id, field, old/new value (as shown), detected_at |
| `product` | `id` (also unique: `link` + `title`) | category (the site's key), release_date (NULL = not given), price (as published), image, announced (news when first seen), first/last seen |
| `product_tag` | (`product_id`, `position`) | tag ("PREMIUM BANDAI"), unique per product |
| `product_change` | `id` | product_id, field, old/new value (language-neutral: ISO date, category key), detected_at |
| `venue_location` | `query` | latitude/longitude (NULL = looked up, not found), country (ISO code; empty = none given, NULL = looked up before countries were kept) |
| `prize_tier` | (`page_url`, `position`) | label ("Top 8") |
| `prize_item` | (`page_url`, `tier_position`, `position`) | text; FK to its tier |
| `prize_picture` | (`page_url`, `position`) | caption |
| `prize_picture_image` | (`page_url`, `picture_position`, `position`) | url; FK to its picture |
| `player` | `id` | first/last name, bandai_id, username, email, phone_country (ISO code), phone, country (name from `domain.phone_countries`), birth_date (ISO text), email_alerts, alert_email (empty = email), telegram_chat_id, telegram_alerts |
| `ticket_price` | `regional_id` | amount_minor, currency (both NULL = page read, no price), checked_at |
| `attendance` | (`regional_id`, `player_id`) | (none: a row says that player is going) |

**BCNF.** In every table, each non-trivial functional dependency has a superkey as its determinant. Values that could be derived are not stored:

- a Regional's start/end dates come from `date_text`;
- the registration opening comes from `registration_note`;
- "last changed" comes from `MAX(regional_change.detected_at)`;
- "reminder already sent" comes from the notification log;
- a player's dialling code comes from `phone_country` (`domain.phone_countries`); the country is stored, not the code, because several countries share one (+1, +44, +7).

`notification.title`/`body` are a historical record of what was actually sent, not copies of current event data, so they depend only on the notification's own key. `venue_location` caches an external system's answer keyed on its own query string. Prizes and their pictures belong to the tournament page (every event on it shares them), so they hang off `event_page`, not `regional`, and each item or image is its own row rather than a list in one column. A tournament's type (Regional, Treasure Cup, Extra Grand Battle) is derived from its page's title (`domain.events.tournament_type`), never stored. Likewise an event page's level (`domain.events.event_level`) and dated period (`domain.dates.parse_period`) are derived from its title, tags and period text for the All events tab, never stored. The `regional` table and `Regional` class keep their original name although they now hold every tournament type. A CHECK keeps `ticket_price.amount_minor` and `currency` both set or both NULL. A store's name and link depend on the store alone, so they live in `store`, not on each `store_event`; CHECKs keep a store event's fee amount/currency and latitude/longitude pairs both set or both NULL. The time of the latest store search is `MAX(store_event.last_seen)`, not a stored value. A product has two candidate keys, our `id` and (`link`, `title`); every other column depends on either. Its shop tags are rows of `product_tag`, not a list in one column. The day a product was put up is read from its picture's path at read time and not stored (it would depend on `image`, which is no key); `announced` keeps the decision made with it, which can't be made again later. The time of the latest product read is `MAX(product.last_seen)`.

## Threads and shutdown

Independent work runs side by side through `application.fan_out` (a bounded `ThreadPoolExecutor`): outcomes come back in the items' own order, so alerts and problems keep the site's order; each failure stays with its item, the expected ones logged and skipped, any other raised again once the rest are done; a stop skips the items not started. Each caller sets its own cap beside the reason for it: official-site pages 6 (`check_site.PAGES_AT_ONCE`), pictures 8 (`saved_pictures.DOWNLOADS_AT_ONCE`), ticket pages 4 (`ticket_prices.PAGES_AT_ONCE`: sellers' bot walls), players' addresses 4 (`player_alerts.RECIPIENTS_AT_ONCE`: one mail account and Telegram bot). Two things stay one at a time on purpose: Nominatim (one request a second) and the TCG+ entries per player (its firewall locks everyone out after a burst). Each worker opens its own unit of work; SQLite serialises the writes (WAL, 30 s busy timeout).

| Thread | Owner |
|---|---|
| Flet event loop | `ui.app.DesktopApp`. Worker threads reach it only through `page.run_task`. |
| `bounty-board-scheduler` | `application.scheduler.Scheduler`; also reads the product list on its own when the Products tab asks (`trigger_products_check`), and searches the store events on their own when the Stores tab's radius is widened past the area searched (`trigger_stores_check`) |
| `bounty-board-lookups` | started by the scheduler at start-up and after each check; runs the user's TCG+ entries, geocoding, ticket prices, prize pictures and product pictures side by side (`bounty-board-lookup_*`) and returns once all are done; told to stop, each ends after the item in hand |
| `site-check_*`, `tournament-page_*`, `page-location_*`, `ticket-page_*`, `<kind>-picture_*`, `alert-channel_*`, `player-alert_*` | short-lived `application.fan_out` pools inside a check, a lookup or a dispatch; joined before it returns |
| `bounty-board-alerts-test`, `bounty-board-player-test`, `bounty-board-telegram-detect`, `bounty-board-geocode-home`, `bounty-board-sign-in-token` | `ui.background.run_off_ui`: a Send test, Detect, Locate or a pasted TCG+ token, so the window keeps responding (the button greyed out meanwhile); hands the outcome back with `page.run_task` |
| `bounty-board-sign-in-window` | `ui.views.player_account` while a TCG+ sign-in window is open; hands the result back with `page.run_task` |
| `bounty-board-entry` | `ui.views.store_entry` while TCG+ registers or withdraws a player (a chip click), so the window keeps responding; hands the outcome back with `page.run_task`, an unexpected error included (logged, shown as a message) |
| `bounty-board-cancel-window` | `ui.views.store_entry` while the TCG+ window shows an event to cancel on; hands the outcome back with `page.run_task` |
| `bounty-board-store-event` | `ui.views.store_details` while reading a store event's TCG+ page (Details opened, or a card's players-in count), at most `MAX_READING` (4) at once so details left open and every card shown don't all hit TCG+ together; hands the result back with `page.run_task`, an unexpected error included (logged, shown in the panel) |
| `bounty-board-product-page` | `ui.views.products` while reading an opened product's page; hands the result back with `page.run_task` |
| `bounty-board-tray` | `adapters.windows.tray.TrayIcon` |
| `bounty-board-ipc` | `adapters.windows.single_instance.SingleInstance` (second launch → show window) |

Every quit path (window closed, tray Quit, Ctrl+C, fatal error, and SIGTERM or SIGBREAK, which Windows sends on Ctrl+Break and when the console is closed: `quit_on_signals` turns them into a tray Quit) goes through the same `finally` in `__main__.run()`. Window close and tray Quit first save the window placement, the open tab and every tab's filters in one `settings.json` write.

1. stop the tray;
2. close the TCG+ window (sign-in or cancelling) if one is open (`StoreEntries.close_sign_in_window`, ending its process), and the page window (`PageWindow.close`, ending its process and refusing further reads);
3. stop the scheduler and the lookup thread (joined with a timeout, logged if one hangs);
4. close the HTTP client and the database engine;
5. release the instance lock.

Closing the window quits, unless the "close to tray" setting is on; then it only hides the window. The header's Hide to tray button (`DesktopApp.hide`) takes the same path (`_hide`: save the state, then hide) whatever that setting says.

## Logging

`bootstrap/logging_setup.py` puts the console and the two rotating files (`bounty_board.log`, and `bounty_board-errors.log` from WARNING up) on the root logger, every line with milliseconds and the thread name. Third parties (Flet, asyncio, `py.warnings` from `logging.captureWarnings`) reach the files at WARNING and up; the `bounty_board` tree logs at INFO, at DEBUG while `Settings.debug_log` (Settings → System → Detailed log) is on, applied at once by a settings listener (`container.follow_debug_log` → `apply_level`), or at whatever `LOG_LEVEL` says, which always wins. A second setup replaces only its own handlers, so pytest's `caplog` survives. `bootstrap/crash_hooks.py` routes exceptions that escape a thread, the main program or a finaliser (`threading.excepthook`, `sys.excepthook`, `sys.unraisablehook`) and failures in the window's event loop (`DesktopApp(on_loop=install_asyncio)`) into `bounty_board.crash`, then calls the original hooks. `bootstrap/run_header.py` writes the block each run starts with (version, Python, Flet, Windows, source or packaged, data folder written from `~` so the user name isn't in it, log level, pid); the diagnostics zip reuses it. The last line gives the uptime.

On Windows the Flet client can reset its socket as the window is destroyed. The standard library's proactor transport then fails in `sock.shutdown()` before detaching from Flet's server, and `ft.run()` would wait for that server forever. `adapters.windows.socket_close.install()` runs just before `ft.run()` and swaps in a copy of that clean-up that logs the reset on one line and finishes.

## Languages

`i18n/` holds one JSON catalog per language (`en` is the source and the fallback for any missing key). Nested objects become dotted keys; a leaf with `one`/`other` is a plural, picked by `tn()` with each language's rule (French counts 0 as singular, Japanese has no plural). `format_date()` takes a style (`day_month`, `stamp`, `weekday_long`...) whose pattern each catalog sets, with month and weekday names from the catalog, so dates never depend on the OS locale. Values that are names of things (regions, tracked fields, "Other" store events) go through `label()`, which keeps unknown names as they are. Official names (Regional, Treasure Cup, store event series, country names copied into registration forms) and site data stay as published.

The language is process-wide. `bootstrap.container` reads the Windows display language (`adapters/system_locale.py`), applies `Settings.language` (empty = follow the system) and subscribes to settings changes before the window does, so the language has switched by the time `DesktopApp` rebuilds the whole shell. Filters and the open tab are restored from settings, as on start-up. Flet's own texts (date picker) follow through `page.locale_configuration`; the tray menu is rebuilt (`TrayIcon.relabel`) after every settings change, since pystray builds it once on Windows.

Alerts are written in the language in use when made, and the notification log keeps that text. Store event and product change records are stored in a language-neutral form (`STORE_EVENT_FIELDS`, `PRODUCT_FIELDS`: ISO dates, category keys), so switching language is never a change; each module's `shown_value()` turns them into the language in use for the history and alerts. Product categories are the site's keys (`boosters`, `decks`, `others`) shown through `label("product_category", …)`; product titles, prices and shop tags stay as published. TCG+ refusals are codes (`EVEventAppliedUser002`); `adapters/tcg_plus/refusals` turns them into the app's own words (`tcg_plus_refusal.*`) or TCG+'s own text from the catalog its website ships (`adapters/tcg_plus/messages/`, English, French, Japanese: TCG+'s Spanish is half English, so Spanish reads its English). `scripts/tcg_plus_messages.py` refreshes that catalog from the site; the `live` test `test_the_shipped_catalogs_match_the_live_site` fails when it is out of date. `tests/i18n/` checks every catalog has the English keys, uses only the placeholders the code fills, has 7 weekdays and 12 months, and formats every date style.

## Rendering speed

Flet sends the window every control it hasn't seen before, so the UI keeps what it already sent. The shell keeps each tab in the page once it has been opened and only toggles which one is visible, so going back to a tab sends just what changed. Flet diffs the whole page on every `page.update()`, so a hidden tab is marked isolated (`_isolated`), which the diff skips: a click or keystroke costs only the header and the visible tab, and changes made in a hidden tab go out when it is shown again. Containers that hold cached cards (the Products tab's grids) are kept between renders too, since cards under a new parent are sent again in full. List tabs (Tournaments, Stores, Events, Products, Players, map pins) reuse each card through `views/card_cache.CardCache` until something it shows changes. Map pins look the same at every zoom: a dot on the venue with a one-line label beside it (`views/map_dots`). `map_clusters.stack` groups venues whose dots would sit on top of each other into one dot at their Web Mercator `centroid`, and `map_clusters.place_labels` then puts each label right of its dot, or else left, where it covers no dot, no label placed before it (the selected pin first, then the soonest) and stays inside the map on screen; labels with no room are left off, so a venue is never hidden behind a cluster. Both look up their neighbours through a grid over the projected pixels instead of every pair, with the same result as the plain greedy pass (a property test compares them). Venues that stay on one dot at the closest zoom are listed in the side panel instead of zoomed on. The Map tab re-lays the pins on each camera move and only updates the window when pins merge or split, or labels come, go or change sides; neither the map nor its tiles are rebuilt. Country menus (`views/phone_country.CountryPicker`) build their rows, one flag picture per country, only while open. Filtering by player (the Tournaments tab's who's going, the Stores tab's registered on TCG+) shares `views/player_filter.PlayerFilter`: everything, anyone, or one player, falling back to everything when the picked player is gone. The Stores tab's radius is `views/radius_filter.RadiusFilter`: a slider over fixed stops plus the radius in settings, filtering live through `Board.store_events(radius_km)` while it moves and saving `StoreFilters.radius_km` (`None` = the one in settings) when let go. Filters over a changing set of options share `views/option_filter.OptionFilter` ("All" or an explicit set, saved as `None` or a list); `ChipFilter` draws it as a row of chips (regions, tournament types, product categories), `CheckMenu` as one dropdown checklist with a count per option (store event types, whose list grows with each kind of event TCG+ lists), changing its rows in place so a click on an open menu isn't lost.

## Keyboard

The shell owns the page's one keyboard handler (`page.on_keyboard_event`) and hands each key to the tab shown when that tab takes keys (`ui.shell.TakesKeys`: an `on_key(event) -> bool` method), updating the page when it was taken; a tab setting the page's handler itself would silently replace another's. The Products tab is the only one today: Left and Right go round the open product's pictures, or the zoomed view's (`toolkit.PictureViewer`) while it is open, and are left alone with Ctrl, Alt, Shift or Meta held. Only taken keys are logged (DEBUG, the key's name), never what is typed.

## Theming

`ui/themes.py` defines palettes and builds the Material `ColorScheme` from them, setting every role (containers, dim/bright surfaces, surface tint) so nothing falls back to colours seeded from `primary`. Surfaces step up from the page (`bg`) to cards (`surface`) to panels inside cards (`surface_high`). `primary` marks selection and the main action, as a soft tint (`primary_soft`) for selected chips, the selected tab and tonal buttons; card text buttons use the text colour with a primary icon. Status colours (NEW, CHANGED, …) are palette *roles* (`toolkit.color("new")`), never literals, and appear as tonal badges (`Palette.tint` background, `Palette.ink` text pushed to WCAG AA contrast). The tournament type is an outlined `toolkit.tag`, so it never shares a colour with a status. Text on a solid fill (map pins, the error message) uses `Palette.on(fill)`, the better-contrasting of `bg` and `fg`. Changing the theme re-applies it and rebuilds the visible tab. SnackBars get literal palette colours because Flet's SnackBar ignores custom ColorScheme roles.
