<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/10/04 16:55:58.244221
+ Revised: 	2026/12/22 12:13:51.079167
-->

# Architecture

Bounty Board is a single-process desktop app with a hexagonal (ports and adapters) layout. The business rules don't know about Flet, SQLite, HTTP or Windows, so any of those can be replaced. The most likely replacement is a FastAPI backend for a future multi-user version.

---

## Layers

```
src/bounty_board/
  domain/        pure rules and value objects; no I/O, no framework imports
  application/   use cases + the ports (interfaces) they need
    ports/       site, products, store_events, store_entries, store, notify, geocoding, tickets, pictures, settings, system,
                 browsers, licence, updates
  adapters/      implementations of the ports
    official_site/   httpx client + HTML parser          → EventSource (tournaments + prize table and pictures)
                     product list parser (products.py)    → ProductSource (every page of /products/, one product's page)
    tcg_plus/        Bandai TCG+ event search JSON        → StoreEventSource (store events near home)
                     one event's page (details.py)        → StoreEventDetailSource (entrants, format, notes…)
                     the user's TCG+ account (account.py) → TcgPlusAccountApi (token sign-in, enter, cancel, entries)
                     refusal codes in words (refusals.py, TCG+'s own catalog in messages/) for account.py
                     sign-in window (sign_in_window.py)   → SignInWindow (pywebview, in a second process)
    clavren/         the licence server (Clavren): HTTPS API (server.py), Ed25519 tokens and device key + BLAKE3 device hash (crypto.py, with the server's trusted token keys), licence.dat under DPAPI (store.py) → LicenceServer, LicenceCrypto, LicenceStore
    ed25519_keys.py  Ed25519 keys as text (unpadded base64url), read and refused the same way by clavren/crypto.py and release_signing.py
    release_signing.py the pinned release keys (TRUSTED_RELEASE_KEYS) and the `.sig` check: the downloader verifies a release's signed checksum before the zip is fetched; the build signs with it → ReleaseVerifier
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
    windows/         Run-key autostart, tray, single instance, icon, the app's own start command (self_launch.py), the Flet-built app's executable, version and logon flag (packaged.py), what the app shares with its installer (installed.py: the mutex Setup looks for while the app runs, the installed version kept true after an in-app update), installed browsers (StartMenuInternet) → BrowserCatalog, a pywebview window's second process (window_process.py: start, one-time secret, answer over 127.0.0.1, end)
  ui/            Flet views (a driving adapter); talks to application/ only; background.py runs a handler's slow call (network, SMTP) off the UI loop (`run_off_ui`, optionally gated); monitors.py lists the screens so a saved window position off every screen is dropped; toolkit.save_settings shows a write that failed. The app has no modal dialogs: pictures enlarge in place (`picture_stage`), and dates are typed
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
| `UpdateChecker` | Ask the release feed (`ReleaseFeed`: `adapters.github_releases`, GitHub's `/releases/latest`, which finds the zip, its `.b3` and its `.sig` by name; `BOUNTY_BOARD_RELEASES_URL` replaces it) for the latest release, at start and every 24 hours on the scheduler's thread while **Check for new versions** is on, and on **Check now**. Versions compare as numbers (`domain.updates`); what is offered is newer than the running version and than `settings.updates.skipped`, read live, so Skip needs no new check. A failure (offline, 403/429 rate limit, a malformed answer) is logged at WARNING and kept in the status for Settings, never the header. |
| `UpdateInstall` | In the packaged app, for a release with its Windows zip, `.b3` and `.sig`: check the app folder can be written, then the `.b3`'s digest must carry a signature by a pinned release key (`adapters.release_signing`), or the release is refused (`UpdateProblem.UNSIGNED`) before the zip is requested; download, check (BLAKE3) and unpack it into `<data>/updates/<version>/app` (`adapters.update_download`), any other error on the download thread (a bug) ends it as failed (`UpdateProblem.UNEXPECTED`, traceback in the log) so **Install** works again; then on **Restart to update** start the helper (`adapters.windows.update_install`) and quit the clean way. A prepared version is found again at the next start; the helper's `updates/result.json` (a failed swap) is read once; the old version's folder and stale prepared versions are deleted in the background at every start. |
| `CheckSite` | Fetch the event list and every Regionals page, diff against storage, store changes (including a changed prize table, as an `event_page_change` row with field `prizes`), build alerts per the preferences (`alert_policy`), dispatch. The first run sends one summary. Store events and the product list are read in the same run, at the same time as the event list, so an official-site outage doesn't hold their alerts back; each stores what it read itself, so a bug in one (anything but a `SourceError`, logged in full) is reported as that source's problem and the others' alerts still go out, and a bug reading the event list still sends them and closes the run as failed. |
| `StoreEvents` | Search TCG+ around home (the wider of the radius in settings and the Stores tab's, `Settings.store_search_radius_km`, 1–500 km, sent as is: the API takes any radius though the TCG+ website offers 5–50 km; next 60 days), diff by TCG+ ID, store changes, and alert about new / changed / cancelled / removed events of the alerting types (`StoreEventSettings.alert_kinds`) at favourite stores or within the alert radius. An event counts as new only when TCG+ says it was listed after the previous search, so events that merely come into range are stored quietly. Also the clock-driven store reminders and registration openings (`due`; with `alerts.reminders_entered_only`, reminders only for events `EntryBook.entered_by_anyone`, i.e. `StoreEntries`, says a signed-in player is entered in), favourite stores, and whether the last search this run `covers` a radius around the current home. |
| `Products` | Read every page of the official product list in the same check (after store events, before the event list, so an event list outage doesn't hold its alerts back) and diff it (`domain.products.diff_products`): a product is its link + title; a new title alone on its link on both sides is a rename. Nothing is ever reported removed: the paged list's order shifts between pages, so any read misses a few products. The first read is stored quietly. After that a product seen for the first time is news only when `is_announcement` says so: put up since the previous read (the day in its picture's path, when the list has one, with a day of slack) or, without that day, not out yet. Only news alerts (`alerts.new_products`) and shows as NEW; changed title, category, release date or price alert under `alerts.changes`. Also the clock-driven release alerts (`due`, under `alerts.product_releases`): a reminder `release_remind_days_before` days ahead and one on release day, each once per release date. `details(link)` reads a product's own page (description, facts, fine print, every picture) when the user opens the product, kept in memory for the session and never stored. |
| `StoreEntries` | Each saved player's own TCG+ account: sign in with the session token read from the sign-in window (`SignInWindow`), or one the user copies from the TCG+ site (Bandai Namco ID only returns to its own registered pages, so the app can't receive the sign-in itself); keep the token per player in the `SecretVault` (`tcg_plus_token_<player id>`, the account beside it); refuse an account another player already uses (`AccountTakenError`, by the Bandai Namco ID in the token); renew a token once when TCG+ turns it down, sign that player out when that fails. Sessions of deleted players are ignored and signed out on delete. Register a player only after reading the event's entry conditions (`domain.store_entries.entry_blocker`: store takes entries itself, not open, closed, team/ID check, a questionnaire with a question type or follow-up questions the app can't show, logged as a WARNING; a questionnaire it can show (`Questionnaire`: text, number, one or several choices) is handed back by `enter` and answered in place, then `register` reads the conditions again and refuses with `MISSING_ANSWERS` while a required question is unanswered, before sending the answers as the site does (`questionnaire_items`, sorted by question id), counted in the log, never written there; TCG+'s refusal codes go through `adapters/tcg_plus/refusals`: a code meaning a known outcome becomes it (`EVEventAppliedUser002`, an entry in another event within 2 hours, is `TIME_CLASH`; already applying is `ALREADY_ENTERED`), the ones players meet have the app's own words (`tcg_plus_refusal.*`), the rest TCG+'s own text from the catalog its site ships (`adapters/tcg_plus/messages/`, refreshed with `scripts/tcg_plus_messages.py`), an unknown one a "not known yet" text with the code, logged; never a bare code, and TCG+'s own sentences only to the log; a `TIME_CLASH` names the player's entry starting within `CLASH_WINDOW` (2 h) when it is among the stored store events, after reading the entries again; a cancel TCG+ finds no entry for, `EVUserCheckinCode002`, is `NOT_ENTERED` and unmarks the entry); cancel (every call asks for API version `v1` as the site's script does, `X-Accept-Version`, which since October 2026 is the only one with a withdraw route; the adapter withdraws by the event's ID, then by its entry's own `id` from the entry list when TCG+ has no route for the first; `CANCEL_ON_SITE` when neither has one; `cancel_on_site` then shows the event's TCG+ page in the same window as the sign-in (`SignInWindow.visit`: the player's token put in the site's local storage first, the token the site holds at the end kept, as TCG+ may renew it) and reads the entries again once it closes: `CANCELLED` or `STILL_ENTERED`); each player's entered events, read after sign-in and as a scheduler lookup. Enters only when asked: a chip click, or an arm made ahead of time (`AutoEntries`, through `warm_up` and `fire`). Tokens are never logged. |
| `AutoEntries` | Arm a signed-in player for a store event whose registration hasn't opened (the chip's ⏰): the event's conditions are read first and an event the app couldn't enter at the opening is refused then (`domain.auto_entries.arm_refusal`: a questionnaire, `ARM_NEEDS_ANSWERS`, since answers are never kept; entries at the store; a step for the TCG+ site); an event already open is entered at once instead. Arms live in `auto_entry` and are read into memory for the chips after every change. Its thread runs `AutoEntryTimer.tick`: 90 s before the opening (`WARM_UP`) it reads the event with each armed player's session (`StoreEntries.warm_up`, renewing the session then) and measures TCG+'s clock from the answer's `Date` header (`TcgPlusAccountApi.server_clock`, kept per thread; whole seconds, so the middle of the second is taken); a blocker found then drops that arm. At the opening by that clock (`fire_at`) it sends each armed player's entry with no other call (`StoreEntries.fire`), one after another in the order armed; `NOT_OPEN`, or `CLOSED` within 10 s of the opening, is tried again a second later, at most `FIRE_TRIES` (5) calls per player. Each call is logged with its try, outcome and latency. One `AUTO_ENTRY` alert per event lists each player's outcome and goes to every player it names (`Alert.player_ids`, read by `PlayerAlerts`). An opening missed (app closed, PC asleep) fires once when the app is back if within `LATE_LIMIT` (24 h) and the event hasn't started (the alert says late); otherwise, and on removed, cancelled or started events, the arm is dropped with an alert saying why. |
| `AutoEntryRules` | Each player's automatic entry rules (`domain.auto_entry_rules`: a place, weekdays in the store's own zone, event types by `alert_kind`, so a new season of a type matches with nothing to do and an unknown kind counts as "Other"), edited in place from the Players tab (`ui.views.auto_entry_rules`) or added from a store event's details (`add_habit`, `ui.views.entry_habits`). `apply` runs on the `bounty-board-auto-entry` thread after a rule change and after every scheduler notice (a check may have listed new events), but never within `RULES_QUIET` (90 s + 1 min) of an armed opening, so its TCG+ calls can't hold up an entry: for each signed-in player, every tracked event that a ready rule matches, not removed or cancelled, opening later, not entered, armed or disarmed by hand (`auto_entry_skip`, written by `AutoEntries.disarm`) is armed through `AutoEntries.arm`. Clashing matches (`CLASH_WINDOW`, 2 h) keep the more specific rule's (store, favourites, radius), then the earlier (`pick`). A refused arming is logged once and not asked again while the app runs; one TCG+ couldn't be asked about waits `RETRY_AFTER` (10 min). |
| `StoreEventPages` | One store event's full TCG+ page (`domain.store_event_details`), read without an account when the user opens its Details, and for the players-in badge on every card of an event that can still be entered (`EventDetails.load_counts`, when the card is shown, at most once per `COUNT_FRESH_FOR`, 15 minutes; a failure keeps the places badge with the reason in its tooltip and is tried again after as long): status, entrants out of places, entry method, registration window, formats (named from TCG+'s master data, read once per run, and again only for a format it hasn't named yet), team size, identity checks, phone, the organiser's conditions and notes, the series' description and TCG+'s own change log. Kept in memory for `FRESH_FOR` (5 minutes) so the Stores tab and the Map tab share one read; never stored, tracked or alerted on. The UI unfolds it in two steps: players in (count, places and a filling bar), status, entry, registration and format first; the rest under "More details". Which events have their details open, and which the second step, is UI state (`StoreFilters.open_details` and `more_details`, the latest 200 each). |
| `TimedAlerts` | Reminders N days before an event (with `alerts.reminders_entered_only`, only for tournaments a saved player is going to) and registration-opening alerts, plus other clock-driven sources passed as `also` (store events, product releases). Each one is deduplicated against the notification log since the last change of the relevant field. |
| `Dispatcher` | Log alerts, then send one batched message per enabled channel (all channels side by side, each one's messages in order; a notifier's bug is logged and recorded as a failed delivery like a refusal), or one per alert on a `per_alert` channel (Telegram, so each alert can carry its picture, `Alert.image`: a product's own, or a tournament page's top prize filled in by `AlertPictures` via `prizes.cover`); record each message's result on the alerts it held (`batches.deliver`). Then `PlayerAlerts` sends each player with contacts (`Player.contacts`) the alerts about their own events (a tournament they're going to, a store event `StoreEntries` says they're entered in), through the same email account and bot (`PersonalNotifier.send_to`). Each address gets its alerts once: players sharing one are merged, and an address equal to the channel's own (`main_address`, while it is on) is skipped. Those deliveries are recorded as `<channel> → #<id>[, …]`, ids only, so no name reaches the log or the database; the Alerts tab and test results put the names in when shown (`formatting.channel_label`), and older rows with names still read as they were. `Dispatcher.test_player` (Send test on a player's card) logs a test alert and sends it to that player's contacts only, the main address included. |
| `GeocodeVenues` | Fill the venue cache (coordinates and country) in the background, asking again for venues located before countries were kept, and set the home location. |
| `TicketPrices` | Read each upcoming tournament's ticket page in the background (schema.org offers first, following Eventbrite links when the page has none) and keep the likeliest entry price (`domain.pricing`), `PAGES_AT_ONCE` (4) pages at once, each price stored as its page comes in. A page behind a bot wall (Tixr's DataDome, Cloudflare) is read again in the hidden page window (`adapters.page_window`), one at a time. Prices only come from ticket pages. |
| `PrizePictures`, `ProductPictures` | Save a local copy of every stored prize picture, every product's list picture and the pictures of product pages read this session, in the background (`prize_pictures\`, `product_pictures\` in the data folder, named by the URL's BLAKE3 hash; shared logic in `SavedPictures`). The UI shows the saved copy, by its file path, when there is one, else the URL: a path lets the window read the file itself, where the bytes would go through the app (a tab of 200 product pictures, 13 MB, didn't render). Prize copies are never deleted; a product copy nothing shows any more (the site changes the pictures' query strings) is deleted after a check that listed the products (`SavedPictures::clear_out`). |
| `Licence` + `LicenceChecks` | The licence from Clavren (`../clavren`), a port of its Rust `clavren-client` with the same behaviour and test vectors (`domain.licence`: key normalisation, the check message, the saved state with how far the clock was set back). `status()` answers from the saved state without network or disk, so the window asks it at start and the scheduler before every iteration (`allowed`): until it says licensed, the window shows the licence screen (`ui.views.licence`) and the scheduler checks, alerts and looks up nothing. `activate(key)` saves a device key first, then binds the key to it; `check()` signs a one-time challenge with it and renews the token. Tokens (EdDSA JWTs, 30 days) are verified against the keys the app ships, by the server's time (measured from the signed `iat`), so a wrong clock works and a clock set back gains nothing; set back more than an hour in all, the licence needs an online check. A definitive refusal (revoked, reset, expired, withdrawn) is kept until a new activation; anything else changes nothing. `LicenceChecks` checks when due (daily; 1, 5, 15, 60 min backoff after a failure, longer when the server asks), saves the time seen every 10 minutes, and tells the window when the outcome's kind changes, which then locks or unlocks. Keys, tokens and device keys are never logged. |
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

SQLite, schema owned by Alembic (`adapters/sqlite/migrations`, applied at start-up; Alembic is only loaded when the database is behind). Migrations run in one transaction with foreign keys off (`db.migration_connection`), because SQLite alters a table by re-creating it and dropping the old one with foreign keys on cascades into the tables pointing at it; the transaction is opened explicitly (`BEGIN`), so table changes roll back with the data, and `PRAGMA foreign_key_check` runs before the commit: a reference the migration broke rolls it all back, while ones broken before it are only logged. A database at a revision the migration files don't have was upgraded by a newer version: `migrate` raises `DatabaseTooNewError` before touching it, and `__main__` shows a start-up failure (no window yet) in a Windows message box (`adapters/windows/startup_error.py`), only in the packaged app. Every reference column of `notification` is indexed.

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
| `auto_entry` | (`player_id`, `store_event_id`) | armed_at (orders who is entered first); the opening time is the event's `registration_opens_at`, never copied; both keys cascade on delete |
| `auto_entry_rule` | `id` | player_id, scope (`store` / `favourites` / `radius`, checked), store_id (set exactly for `store`, checked), position (order on the card); cascades with the player and the store |
| `auto_entry_rule_day` | (`rule_id`, `weekday`) | (none: 0 = Monday … 6, checked) |
| `auto_entry_rule_kind` | (`rule_id`, `kind`) | (none: an event type as the alert settings name it) |
| `auto_entry_skip` | (`player_id`, `store_event_id`) | (none: that player was disarmed for that event by hand, so no rule arms it again) |

**BCNF.** In every table, each non-trivial functional dependency has a superkey as its determinant. Values that could be derived are not stored:

- a Regional's start/end dates come from `date_text`;
- the registration opening comes from `registration_note`;
- "last changed" comes from `MAX(regional_change.detected_at)`;
- "reminder already sent" comes from the notification log;
- a player's dialling code comes from `phone_country` (`domain.phone_countries`); the country is stored, not the code, because several countries share one (+1, +44, +7).

`notification.title`/`body` are a historical record of what was actually sent, not copies of current event data, so they depend only on the notification's own key. `venue_location` caches an external system's answer keyed on its own query string. `check_run`'s counts (`pages_found`, `regionals_found`, `store_events_found`, `alerts`) are likewise a record of what that run saw at that moment, not totals of rows stored now (events come and go afterwards), so they depend only on the run's own key. Prizes and their pictures belong to the tournament page (every event on it shares them), so they hang off `event_page`, not `regional`, and each item or image is its own row rather than a list in one column. A tournament's type (Regional, Treasure Cup, Extra Grand Battle) is derived from its page's title (`domain.events.tournament_type`), never stored. Likewise an event page's level (`domain.events.event_level`) and dated period (`domain.dates.parse_period`) are derived from its title, tags and period text for the All events tab, never stored. The `regional` table and `Regional` class keep their original name although they now hold every tournament type. A CHECK keeps `ticket_price.amount_minor` and `currency` both set or both NULL. A store's name and link depend on the store alone, so they live in `store`, not on each `store_event`; CHECKs keep a store event's fee amount/currency and latitude/longitude pairs both set or both NULL. The time of the latest store search is `MAX(store_event.last_seen)`, not a stored value. A product has two candidate keys, our `id` and (`link`, `title`); every other column depends on either. Its shop tags are rows of `product_tag`, not a list in one column. The day a product was put up is read from its picture's path at read time and not stored (it would depend on `image`, which is no key); `announced` keeps the decision made with it, which can't be made again later. The time of the latest product read is `MAX(product.last_seen)`.

## Threads and shutdown

This is the Rust app's (the `rust` branch); the Python app's threads and steps, and which Rust thread or step stands for
each, are in [`parity.md`](parity.md), "Threads and shutdown". Every thread keeps the Python name, so a log reads the same.

Independent work runs side by side through `model/core`'s `fan_out` (bounded worker threads): outcomes come back in the
items' own order, so alerts and problems keep the site's order; each failure stays with its item, the expected ones logged
and skipped, a panic kept as a bug and raised once the rest are done; a stop skips the items not started. Each caller sets
its own cap beside the reason for it: official-site pages 6 (`check_site::PAGES_AT_ONCE`), pictures 8
(`pictures::DOWNLOADS_AT_ONCE`), ticket pages 4 (`ticket_prices::PAGES_AT_ONCE`: sellers' bot walls), players' addresses 4
(`player_alerts::RECIPIENTS_AT_ONCE`: one mail account and Telegram bot). Two things stay one at a time on purpose:
Nominatim (one request a second) and the TCG+ entries per player (its firewall locks everyone out after a burst). Each
worker opens its own transaction; SQLite serialises the writes (WAL, 30 s busy timeout).

| Thread | Owner |
|---|---|
| the window (gpui's main thread) | `ui/workspace`'s `Workspace` and the tabs. Nothing on it waits on I/O: work goes to a thread through `ui/shared`'s `background::run`, whose outcome comes back to the view on the window's executor. |
| `bounty-board-scheduler` | `model/check`'s `Scheduler`: the checks; also reads the product list on its own when the Products tab asks, and searches the store events when the Stores tab's radius is widened past the area searched; after an iteration, the automatic new-version check when it is due |
| `bounty-board-auto-entry` | `model/entries`' `AutoEntries`: the players' rules when due, then the passes over the armed players (warm-up 90 s before an opening, the entries at the opening second by TCG+'s clock, one player after another, "too early" tried again a second later, at most 5 calls per player, the `AUTO_ENTRY` alert); looks at the wall clock at least every 30 s; nothing while the licence is locked; stopped at shutdown |
| `bounty-board-licence` | `model/licence`'s `LicenceChecks`: the daily licence check; tells the window when the licence locks or unlocks |
| `bounty-board-licence-activation`, `bounty-board-licence-check` | `ui/licence`'s screen (**Activate**, **Check now**); a panic in either is caught and said as a bug |
| `bounty-board-lookups` | `model/check`'s lookups, started by the scheduler at start-up and after each check: the TCG+ entries, geocoding, ticket prices, prize and product pictures side by side (`bounty-board-lookup_*`); asked again while a round runs, one more round follows on the same thread; told to stop, each ends after the item in hand |
| `<name>_<n>` | short-lived `fan_out` workers inside a check, a lookup or a dispatch (`site-check`, `tournament-page`, `alert-channel`, `player-alert`, …); joined before it returns |
| `bounty-board-alerts-test`, `bounty-board-player-test`, `bounty-board-telegram-detect`, `bounty-board-geocode-home`, `bounty-board-sign-in-token`, `bounty-board-save-secret` | `background::run` from a Send test, Detect, Locate, a pasted TCG+ token or a password typed in Settings, the button dimmed meanwhile |
| `bounty-board-update-check`, `bounty-board-update-<forge>` | **Check now** in Settings; each forge (GitHub, GitLab) read on a thread of its own |
| `bounty-board-update-download` | `model/update`'s install while it downloads and checks a new version; tells the window how far it got; stopped at shutdown, the partial file deleted |
| `bounty-board-update-cleanup` | at every start: deletes the program an update moved aside and prepared versions no newer than the running one |
| `bounty-board-update-restart`, `bounty-board-update-result` | **Restart to update** (the swap, below), and reading how the last update went at start |
| `bounty-board-sign-in-window`, `bounty-board-sign-in-close` | `ui/players` while a TCG+ sign-in window is open, and while **Cancel** closes it (ending its process can take seconds) |
| `bounty-board-window-work`, `bounty-board-window-reader` | `platform/sign-in`: the web window (WebView2) runs in a child process of the app (`bounty-board.exe sign-in` or `read-page`); these drive it and read its pipe |
| `bounty-board-calendar-write` | **Export .ics** writing the chosen file |
| `bounty-board-entry`, `bounty-board-cancel-window` | `ui/shared`'s store event requests: a chip click registering or withdrawing a player, and the TCG+ window shown to cancel on |
| `bounty-board-store-event` | `ui/shared`'s details: a store event's TCG+ page (Details opened, or a card's players-in count), at most 4 at once |
| `bounty-board-product-page`, `bounty-board-product-pictures`, `bounty-board-picture` | an opened product's page, the pictures of the products shown that aren't saved yet, any other picture not saved yet |
| `bounty-board-tiles` | `ui/map`: the map's tiles, from the disk cache or Esri |
| `bounty-board-diagnostics`, `bounty-board-open-folder` | **Save diagnostics…** writing the zip; opening a folder in Explorer |
| `bounty-board-load` | `ui/shared`'s `loader`: one read at a time per view (the database, the credential store); asked again while it runs, one more read follows with the newest arguments and the older result is dropped |
| `bounty-board-settings-writer` | `model/settings`' `SettingsWriter`: writes `settings.json` in the order changes were made, a burst as one write of the newest state; a failed write is told to the window; joined at shutdown |
| `bounty-board-rule-save`, `bounty-board-going`, `bounty-board-player-save`, `bounty-board-player-switch`, `bounty-board-player-add`, `bounty-board-player-delete`, `bounty-board-sign-out`, `bounty-board-alerts-read`, `bounty-board-start-at-logon` | database, credential-store and registry writes from a click or a field, the control dimmed meanwhile; the view reads again when they finish, and a failure puts the screen back as stored and says why |
| `bounty-board-tray` | `platform/windows`' `TrayIcon` |
| `bounty-board-ipc` | `app/bounty-board`'s `instance`: a second launch asks this copy to show its window |

Views and settings (the UI never waits on I/O): a view reads its data through `ui/shared`'s `Loader`. Its `load` is a
function of arguments the view captured on the window's thread (for example the set of open cards); it reads the
database on `bounty-board-load` and returns a snapshot it owns, and `show` puts the snapshot on the page. Until the first
snapshot arrives the view draws `controls::loading_state` (a spinner and **Loading…**); a later refresh keeps the content
on screen until the new snapshot arrives. A request made while a read runs does not start a second one: one more read
follows with the newest arguments, and the older result is dropped. A failed read is logged in full by
`background::run` (every cause, at error level) and shown as a message in words, the content on screen left as it was.
Filter clicks and other in-memory changes re-render from the snapshot without reading again. Every settings change
(`ui/shared`'s `settings::save` and `settings::update`) changes the settings in memory at once, so the next read sees it,
and queues the file write on `bounty-board-settings-writer`; a write that fails later reaches the window through
`subscribe_write_failed` (`ui/workspace`'s `news.rs`) and is shown with `settings.save_error`. Other writes from a
handler (marking alerts read, a player's fields, going, adding or deleting a player, signing out, the logon entry) run
through `background::run` with their control dimmed, then the view reads again; a failure puts the screen back as stored
and shows the reason. A field's validation (`model/players`' `field_error`) still runs on the window's thread, since it
reads nothing, so the field can say why at once. Unlike the Python app, the installed-browser list (registry reads) is
read off the window too, through a `Loader`, and the system section names no browser as missing until it has been read.
The tests: `ui/shared`'s `tests/loading.rs` (`unit_a_result_shows_on_the_view_and_a_later_request_keeps_it_meanwhile`,
`test_asks_made_during_a_read_coalesce_into_one_more_read`, `regression_a_failed_read_is_logged_and_told_in_words`),
`tests/settings.rs` and `ui/players`' `tests/fields.rs`.

Every quit path goes through one `Shutdown` (`app/bounty-board/src/shutdown.rs`), which runs its steps once: the window's
cross (the window quits through the app), the tray's Quit, **Restart to update**, the end of the session (sign-out or
Windows shutting down: `WM_QUERYENDSESSION` and `WM_ENDSESSION` are answered only once the steps are done, since Windows
ends the process right after), and, in a development build, Ctrl+C, Ctrl+Break and the console closed (`console.rs`). A
second path that arrives meanwhile waits for the first to finish. A quit asked before the window opened is kept and
honoured as soon as it opens; a failed start lets go of what it held. Each step runs even when one before it failed or
panicked (logged in the words of the Python step it ports), and each says it is done at debug level. Window close and the
tray's Quit first save the window placement, the open tab and every tab's filters as one settings change, and a field still
being typed in is saved.

1. `tray`: stop the tray icon;
2. `services` (`composition::running::close`), which lets go of, in order: the `saves under way` (a save to the vault or
   the database a click began, waited for up to `scheduler::STOP_TIMEOUT`); the TCG+ `sign-in window` (ending its process);
   the `page window` (ending its process and refusing further reads); the `read retries` (the waits between tries of a
   read, through `platform/http`'s `Stopper`); the `scheduler` and its lookups (joined with a timeout, logged if one hangs);
   the `auto entries` (an entry call in flight ends with the HTTP client's own timeout; arms not fired stay for the next
   start); the `licence checks`; an `update download`; then the `settings` still queued (the writer writes what is
   pending and is joined, a hang logged). The HTTP client and the database close when the services are dropped;
3. `instance lock`: release it, stopping the second-launch listener (waited for at most 3 s);
4. `running mark`: let go of the mark the installer looks for (`RunningMark`), last.

**Restart to update** quits through the same path, then swaps the program (`platform/windows`' `WindowsUpdateInstaller`):
it moves the running `bounty-board.exe` aside to `bounty-board.exe.previous` (Windows lets a running program be renamed,
not overwritten), copies the new version in, records it under Installed apps when the installer put the app there, and
starts it with `BOUNTY_BOARD_UPDATED_FROM` and `BOUNTY_BOARD_WAIT_PID` set. The new version takes both out of its
environment first thing, waits for the old process to end before it takes the instance lock, says **Updated to X.Y.Z**,
and deletes what was moved aside. Any failure puts the old program back where it was, and the app says why. A 0.x copy
updates through the bridge zip instead, whose `pythonw.exe` (a Rust program of the app crate) does the 0.x helper's folder
swap.

Closing the window quits, unless the "close to tray" setting is on; then it only hides the window. The header's Hide to
tray button takes the same path (save the state, then hide) whatever that setting says.

## Logging

`bootstrap/logging_setup.py` puts the console and the two rotating files (`bounty_board.log`, and `bounty_board-errors.log` from WARNING up) on the root logger, every line with milliseconds and the thread name, and the user's home folder written as `~` wherever it appears, tracebacks included (`HomeAsTilde`), so a shared log or diagnostics zip doesn't carry the Windows user name. Third parties (Flet, asyncio, `py.warnings` from `logging.captureWarnings`) reach the files at WARNING and up; the `bounty_board` tree logs at INFO, at DEBUG while `Settings.debug_log` (Settings → System → Detailed log) is on, applied at once by a settings listener (`container.follow_debug_log` → `apply_level`), or at whatever `LOG_LEVEL` says, which always wins (a value that names no level is ignored with a warning). A second setup replaces only its own handlers, so pytest's `caplog` survives. `bootstrap/crash_hooks.py` routes exceptions that escape a thread, the main program or a finaliser (`threading.excepthook`, `sys.excepthook`, `sys.unraisablehook`) and failures in the window's event loop (`DesktopApp(on_loop=install_asyncio)`) into `bounty_board.crash`, then calls the original hooks (but not the event loop's own handler, which would only log the same failure a second time on `asyncio`). `bootstrap/run_header.py` writes the block each run starts with (version, Python, Flet, Windows, source or packaged, data folder written from `~` so the user name isn't in it, log level, pid); the diagnostics zip reuses it. The last line gives the uptime.

On Windows the Flet client can reset its socket as the window is destroyed. The standard library's proactor transport then fails in `sock.shutdown()` before detaching from Flet's server, and `ft.run()` would wait for that server forever. `adapters.windows.socket_close.install()` runs just before `ft.run()` and swaps in a copy of that clean-up that logs the reset on one line and finishes.

## Languages

`i18n/` holds one JSON catalog per language (`en` is the source and the fallback for any missing key). Nested objects become dotted keys; a leaf with `one`/`other` is a plural, picked by `tn()` with each language's rule (French counts 0 as singular, Japanese has no plural). `format_date()` takes a style (`day_month`, `stamp`, `weekday_long`...) whose pattern each catalog sets, with month and weekday names from the catalog, so dates never depend on the OS locale. Values that are names of things (regions, tracked fields, "Other" store events) go through `label()`, which keeps unknown names as they are. Official names (Regional, Treasure Cup, store event series, country names copied into registration forms) and site data stay as published.

The language is process-wide. `bootstrap.container` reads the Windows display language (`adapters/system_locale.py`), applies `Settings.language` (empty = follow the system) and subscribes to settings changes before the window does, so the language has switched by the time `DesktopApp` rebuilds the whole shell. Filters and the open tab are restored from settings, as on start-up. Flet's own texts (date picker) follow through `page.locale_configuration`; the tray menu is rebuilt (`TrayIcon.relabel`) after every settings change, since pystray builds it once on Windows.

Alerts are written in the language in use when made, and the notification log keeps that text. Store event and product change records are stored in a language-neutral form (`STORE_EVENT_FIELDS`, `PRODUCT_FIELDS`: ISO dates, category keys), so switching language is never a change; each module's `shown_value()` turns them into the language in use for the history and alerts. Product categories are the site's keys (`boosters`, `decks`, `others`) shown through `label("product_category", …)`; product titles, prices and shop tags stay as published. TCG+ refusals are codes (`EVEventAppliedUser002`); `adapters/tcg_plus/refusals` turns them into the app's own words (`tcg_plus_refusal.*`) or TCG+'s own text from the catalog its website ships (`adapters/tcg_plus/messages/`, English, French, Japanese: TCG+'s Spanish is half English, so Spanish reads its English). `scripts/tcg_plus_messages.py` refreshes that catalog from the site; the `live` test `test_the_shipped_catalogs_match_the_live_site` fails when it is out of date. `tests/i18n/` checks every catalog has the English keys, uses only the placeholders the code fills, has 7 weekdays and 12 months, and formats every date style.

## Rendering speed

Flet sends the window every control it hasn't seen before, so the UI keeps what it already sent. The shell keeps each tab in the page once it has been opened and only toggles which one is visible, so going back to a tab sends just what changed. Flet diffs the whole page on every `page.update()`, so a hidden tab is marked isolated (`_isolated`), which the diff skips: a click or keystroke costs only the header and the visible tab, and changes made in a hidden tab go out when it is shown again. Containers that hold cached cards (the Products tab's grids) are kept between renders too, since cards under a new parent are sent again in full. List tabs (Tournaments, Stores, Events, Products, Players, map pins) reuse each card through `views/card_cache.CardCache` until something it shows changes. Map pins look the same at every zoom: a dot on the venue with a one-line label beside it (`views/map_dots`). `map_clusters.stack` groups venues whose dots would sit on top of each other into one dot at their Web Mercator `centroid`, and `map_clusters.place_labels` then puts each label right of its dot, or else left, where it covers no dot, no label placed before it (the selected pin first, then the soonest) and stays inside the map on screen; labels with no room are left off, so a venue is never hidden behind a cluster. Both look up their neighbours through a grid over the projected pixels instead of every pair, with the same result as the plain greedy pass (a property test compares them). Venues that stay on one dot at the closest zoom are listed in the side panel instead of zoomed on. The Map tab re-lays the pins on each camera move and only updates the window when pins merge or split, or labels come, go or change sides; neither the map nor its tiles are rebuilt. Country menus (`views/phone_country.CountryPicker`) build their rows, one flag picture per country, only while open. Filtering by player (the Tournaments tab's who's going, the Stores tab's registered on TCG+) shares `views/player_filter.PlayerFilter`: everything, anyone, or one player, falling back to everything when the picked player is gone. The Stores tab's radius is `views/radius_filter.RadiusFilter`: a slider over fixed stops plus the radius in settings, filtering live through `Board.store_events(radius_km)` while it moves and saving `StoreFilters.radius_km` (`None` = the one in settings) when let go. Filters over a changing set of options share `views/option_filter.OptionFilter` ("All" or an explicit set, saved as `None` or a list); `ChipFilter` draws it as a row of chips (regions, tournament types, product categories), `CheckMenu` as one dropdown checklist with a count per option (store event types, whose list grows with each kind of event TCG+ lists), changing its rows in place so a click on an open menu isn't lost.

## Keyboard

The shell owns the page's one keyboard handler (`page.on_keyboard_event`) and hands each key to the tab shown when that tab takes keys (`ui.shell.TakesKeys`: an `on_key(event) -> bool` method), updating the page when it was taken; a tab setting the page's handler itself would silently replace another's. The Products tab is the only one today: Left and Right go round the open product's pictures, the enlarged one too, and are left alone with Ctrl, Alt, Shift or Meta held. Only taken keys are logged (DEBUG, the key's name), never what is typed.

## Accessibility

Every picture has a translated label saying what it is (`picture.prize_of`, `picture.product_of`, `picture.banner_of`, `picture.flag_of`), given as the image's `semantics_label`. Everything a click opens is a real focusable control, so the keyboard reaches it (Tab, then Enter or Space): tournament, store, product and event cards, store names, picture thumbnails and the store banner are built with `toolkit.plain_button`, an `OutlinedButton` styled as the box around it, and the alert rows have a focusable expand button in their header. Remaining limitations: the map's venue pins are `flet_map` markers, which take no keyboard focus in Flet 0.85 (`map_dots` keeps its `GestureDetector`); each venue is still reached from the keyboard through the Tournaments and Stores **Map** buttons, which select its pin and open its panel. A picture enlarged in place closes by its close button (focusable) as well as by a click on it.

## Theming

`ui/themes.py` defines palettes and builds the Material `ColorScheme` from them, setting every role (containers, dim/bright surfaces, surface tint) so nothing falls back to colours seeded from `primary`. Surfaces step up from the page (`bg`) to cards (`surface`) to panels inside cards (`surface_high`). `primary` marks selection and the main action, as a soft tint (`primary_soft`) for selected chips, the selected tab and tonal buttons; card text buttons use the text colour with a primary icon. Status colours (NEW, CHANGED, …) are palette *roles* (`toolkit.color("new")`), never literals, and appear as tonal badges (`Palette.tint` background, `Palette.ink` text pushed to WCAG AA contrast). The tournament type is an outlined `toolkit.tag`, so it never shares a colour with a status. Text on a solid fill (map pins, the error message) uses `Palette.on(fill)`, the better-contrasting of `bg` and `fg`. Changing the theme re-applies it and rebuilds the visible tab. SnackBars get literal palette colours because Flet's SnackBar ignores custom ColorScheme roles.
