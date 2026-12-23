<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/10/04 16:55:58.244221
+ Revised: 	2026/12/22 18:28:16.013308
-->

# Architecture

Bounty Board is a single-process desktop app (gpui) with a ports and adapters layout. The rules don't know about gpui,
SQLite, HTTP or Windows: they ask for what they need through traits, so any of those can be replaced (a test does it
with fakes, the UI tests' demo world with made-up services). The Python app in `src/bounty_board/` is the 0.x reference
until 1.0 ships ([`parity.md`](parity.md) maps each part to its Rust counterpart; [`rust-port-map.md`](rust-port-map.md)
each Python file to its crate).

---

## Layers

Every crate is `crates/<group>/<name>`, named `bounty-board-<name>` (`bounty-board-ui-<name>` in `ui/`, and the app
`bounty-board`). The workspace's `Cargo.toml` lists every crate and every third-party crate once; a crate's manifest
names them with `x.workspace = true`.

```
crates/
  model/            the rules, the use cases and the ports (traits) they need; no I/O, no framework crate
    core/           dates, places, tournament types and their diff, prices, store event kinds, web links, the clock
                    (Clock), the bounded fan-out (fan_out), the failure kinds and their words (failures.rs), saved
                    pictures (PictureFiles, PictureReader) and the transaction every repository shares (UnitOfWork,
                    UnitOfWorkFactory, RunLog, StatsStore), the app's Windows identity (identity.rs)
    events/         tournaments, event pages, prizes, registration openings, the calendar export → EventSource,
                    EventStore, PrizeStore; PrizePictures
    stores/         store events, venues, distance, details, geocoding → StoreEventSource, StoreEventDetailSource,
                    Geocoder, StoreEventStore, VenueCache; GeocodeVenues, StoreEventPages
    entries/        entering and withdrawing on TCG+, questionnaires, refusals, arming, the automatic entry timer
                    and rules → TcgPlusAccountApi, SignInWindow, AutoEntryStore, AutoEntryRuleStore; StoreEntries,
                    AutoEntries, AutoEntryRules
    players/        players, their fields and alert switches, attendance → PlayerStore, AttendanceStore; SavedPlayers
    alerts/         alert kinds and words, the policy (policy.rs), timed alerts, dispatch, batches, per-player
                    channels, pictures → Notifier, PersonalNotifier, ChatFinder, NotificationLog; TimedAlerts,
                    Dispatcher, PlayerAlerts, AlertPictures, NotificationSetup
    products/       products, release dates, ticket prices → ProductSource, ProductStore, TicketPages,
                    TicketPriceStore; TicketPrices
    check/          what ties them together: CheckSite, StoreWatch, ProductWatch, ProductPictures, the Scheduler
                    and its lookups, the Board (the window's read model) and the lists each tab shows, Diagnostics
    licence/        the Clavren licence: key format, claims, the lock → LicenceServer, LicenceStore, LicenceCrypto;
                    Licence, LicenceChecks
    settings/       every preference and its defaults, the view state, settings.json in every 0.x format since 0.12
                    (JsonSettingsRepository) → SettingsRepository, SecretVault, Autostart, BrowserCatalog,
                    FolderOpener; Browsers, StartAtLogon
    update/         which release is newer, the minisign signature and BLAKE3 proof, the install steps, the build
                    names → ReleaseFeed, ReleaseFiles, UpdateDownloader, UpdateInstaller; UpdateChecker, UpdateInstall
    map/            the map's pure layout: Web Mercator projection, dot and label sizes, clusters, labels → TileSource
    i18n/           the 7 locale catalogs (include_str!), translations, plurals, number and date formats; a shared
                    kernel every crate may use
  platform/         the model's ports implemented, on the OS and outside services
    database/       rusqlite: schema.sql, migrate.rs (migrations, the hand-over from Alembic), one repository per
                    store port, all on one Work (UnitOfWork) from Database (UnitOfWorkFactory)
    http/           the one HTTP client (ureq + rustls): User-Agent, timeouts, retries of reads, body limits, the route
                    out (Route::Direct or a socks5h:// / http:// proxy), stopped at shutdown through its Stopper
    official-site/  the official site (scraper)               → EventSource, ProductSource (OfficialSite);
                    organizers' ticket pages                  → TicketPages (HttpTicketPages)
    tcg-plus/       TCG+ search and one event's page          → StoreEventSource, StoreEventDetailSource;
                    a player's account, one write at a time   → TcgPlusAccountApi (TcgPlusAccounts)
    sign-in/        wry/WebView2 in a child process (`bounty-board.exe sign-in` / `read-page`): the TCG+ sign-in
                    and visit window → SignInWindow (AppSignInWindow), the hidden page reader for bot-walled shops
    clavren/        the licence server's HTTPS API, Ed25519 tokens, licence.dat under DPAPI → LicenceServer
                    (HttpLicenceServer), LicenceCrypto (Ed25519Crypto), LicenceStore (FileLicenceStore)
    notify/         Telegram, SMTP (lettre), Windows toasts (WinRT) → Notifier, PersonalNotifier, ChatFinder
    vault/          Windows Credential Manager in python-keyring's layout → SecretVault (KeyringVault)
    geocode/        Nominatim, one request a second → Geocoder (NominatimGeocoder)
    pictures/       prize, product and alert pictures: download, check, keep → PictureFiles, PictureReader
    map-tiles/      Esri canvas tiles: fetch, disk cache, decode → TileSource (EsriTiles)
    releases/       GitHub's and GitLab's release feeds, side by side → ReleaseFeed (ForgeFeed); downloads →
                    ReleaseFiles, UpdateDownloader
    windows/        tray (tray-icon), start at logon → Autostart, installed browsers → BrowserCatalog, Explorer →
                    FolderOpener, the one-file update swap → UpdateInstaller (WindowsUpdateInstaller), the system
                    language, how the app was installed
  ui/               gpui views, one-way data flow; talks to model/ only
    shared/         themes, controls, fields, icons, flags, pictures, messages, background work (background::run,
                    Loader), settings saves, links; the UI tests' driver and harness (features, never in a user's build)
    workspace/      the one window: placement, navigation, header, theme, every way it closes; the only crate that
                    knows the tabs
    tournaments/ events/ stores/ products/ map/ players/ alerts/ settings/   one tab each
    licence/        the licence screen, shown in place of the tabs until the app is licensed
  app/
    bounty-board/   the composition root: main and the command line (options.rs), the data folder, logging and
                    crash hooks, the start (start.rs), the one running copy (instance.rs), the shutdown (shutdown.rs),
                    the bridge zip's pythonw.exe (bridge_helper), the demo world (demo.rs, a feature) and
                    composition/, which builds the use cases on the adapters it is given: Adapters::real for a
                    person's run, the demo's for the UI tests
  tools/
    release/        bounty-board-sign, bounty-board-asset-name and bounty-board-package (build, check, notes, sign)
```

### Dependency rules

Decided in [`design-decisions.md`](design-decisions.md), "Dependency direction", and held by
`crates/app/bounty-board/tests/component_boundaries.rs` (every crate in a group and named after its folder, the layer
dependencies, no I/O or framework crate in `model/`, only `ui/workspace` knowing the tabs):

| Group | May depend on |
|---|---|
| `model/` | other `model/` crates only; never gpui, `ui/` or `platform/`, nor ureq, rusqlite, keyring, lettre, tray-icon, wry, scraper, the Windows crates or another I/O or framework crate |
| `platform/` | `model/` (to implement its ports), other `platform/` crates (every reader builds on `platform/http`), the OS and third-party crates |
| `ui/` | `model/`, gpui and `ui/shared`; a tab never uses another tab, and only `ui/workspace` knows them all |
| `tools/` | `model/`, `platform/` |
| `app/` | everything: it wires each port to its adapter |

Inside each crate, modules are named after the domain (Screaming Architecture): `check_site`, `timed`, `dispatch`,
`board`, rather than `services` or `utils`. Each module's own documentation (`//!`) says which Python module it ports.

## Use cases

Each use case is a type of a model crate, built once in `app/bounty-board`'s `composition` (`Services` holds what the
window uses) on the adapters it is given, and ported from the Python use case of the same name (its behaviour is the
parity reference; the module documentation gives the details).

| Use case | Crate, file | What it does |
|---|---|---|
| `UpdateChecker` | `model/update`, `checker.rs` | Ask GitHub's and GitLab's latest-release feeds (`ReleaseFeed`, both at once; `BOUNTY_BOARD_RELEASES_URL` and `BOUNTY_BOARD_GITLAB_RELEASES_URL` replace them) at start and every 24 hours on the scheduler's thread while **Check for new versions** is on, and on **Check now**. What is offered is newer than the running version and than the skipped one, read live, so Skip needs no new check. A failure is logged and kept for Settings, and comes due again sooner. |
| `UpdateInstall` | `model/update`, `install.rs` | In a release build, for a release with its portable program, `.b3` and `.minisig`: check the app's folder can be written and the `.minisig` is by a release key before the program is downloaded, then download it and prove it with BLAKE3; on **Restart to update**, quit the clean way and let `platform/windows` swap the program ("Threads and shutdown"). A build from source never installs. |
| `CheckSite` | `model/check`, `check_site.rs` | Fetch the event list and every Regionals page, diff against storage, store the changes (a changed prize table included), build alerts per the settings (`model/alerts`' `policy`) and dispatch them. The first run sends one summary. Store events and the product list are read in the same run, side by side, each storing what it read itself, so one source's failure holds back no other's alerts. |
| `StoreWatch` | `model/check`, `store_events.rs` | Search TCG+ around home (the wider of the settings' radius and the Stores tab's; the next 60 days), diff by TCG+ ID, store the changes, and alert about new, changed, cancelled and removed events of the alerting types at favourite stores or within the alert radius. An event is new only when TCG+ listed it after the previous search. Also the store reminders and registration openings (`DueAlerts`). |
| `ProductWatch` | `model/check`, `products.rs` | Read every page of the official product list in the same check and diff it: the first read is stored quietly; later a product seen for the first time is news only when it was put up since the previous read or isn't out yet; changed titles, categories, release dates or prices alert as changes; nothing is ever reported removed. Also the release reminders (`DueAlerts`). A product's own page is read when it is opened, kept for the session, never stored. |
| `StoreEntries` | `model/entries`, `store_entries.rs` | Each saved player's own TCG+ account (`TcgPlusAccountApi`): sign in through the sign-in window (`SignInWindow`) or a pasted token, kept per player in the `SecretVault`; refuse an account another player already uses; enter after reading the event's conditions (a questionnaire the app can show is answered in place), withdraw, or show the event's TCG+ page to cancel on when TCG+ has no route; every refusal in words. Tokens are never logged. |
| `AutoEntries` | `model/entries`, `arming.rs` | Arm a signed-in player for a store event whose registration hasn't opened; 90 s before the opening read the event with each armed player's session and measure TCG+'s clock; at the opening by that clock send each entry, one player after another, "too early" tried again a second later, at most 5 calls per player; one `AUTO_ENTRY` alert per event to every player it names. A missed opening fires late within 24 hours, else the arm is dropped with an alert. |
| `AutoEntryRules` | `model/entries`, `rules.rs` | Each player's automatic entry rules (a place, weekdays in the store's zone, event types), applied after a rule change and after each check, never within 90 s + 1 min of an armed opening: every matching event that opens later is armed through `AutoEntries`, unless it was disarmed by hand. |
| `StoreEventPages` | `model/stores`, `pages.rs` | One store event's full TCG+ page (`StoreEventDetailSource`), read without an account when its Details open and for the players-in badge, kept in memory for 5 minutes (the counts 15) so the Stores and Map tabs share one read; never stored or alerted on. |
| `TimedAlerts` | `model/alerts`, `timed.rs` | Reminders N days before an event and registration openings, plus the other clock-driven sources (store events, product releases), each one deduplicated against the notification log since the relevant field last changed. |
| `Dispatcher`, `PlayerAlerts` | `model/alerts`, `dispatch.rs`, `player_alerts.rs` | Log the alerts, then send one batched message per channel that is on (channels side by side), or one per alert on Telegram so each can carry its picture (`AlertPictures`); record each delivery. Then each player with contacts gets the alerts about their own events, each address once, recorded by player ids only. |
| `GeocodeVenues` | `model/stores`, `geocode_venues.rs` | Fill the venue cache (coordinates and country) in the background, and set the home location (`Geocoder`). |
| `TicketPrices` | `model/products`, `ticket_prices.rs` | Read each upcoming tournament's ticket page in the background, 4 at once (a bot-walled page in the hidden page window, one at a time), and keep the likeliest entry price. |
| `PrizePictures`, `ProductPictures` | `model/events`, `prize_pictures.rs`; `model/check`, `product_pictures.rs` | Keep a local copy of every prize picture and every product picture shown (`core`'s `SavedPictures`), named by the address's BLAKE3 hash; the window shows the saved copy when there is one. Product copies nothing shows any more are deleted after a check that listed the products. |
| `Licence`, `LicenceChecks` | `model/licence`, `licence.rs`, `checks.rs` | The Clavren licence: `status` from the saved state alone, never waiting on a save (`Licence::write` saves with the state unlocked; the window and the scheduler ask it; until licensed the licence screen shows and nothing is checked or sent), activation on a device key, the daily check with backoff, tokens verified by the server's time so a clock set back gains nothing. Keys and tokens are never logged. |
| `SavedPlayers` | `model/players`, `saved.rs` | The players copied into registration forms and who's going to which tournament; each field checked as it is saved, the values never logged. |
| `Board` | `model/check`, `board.rs` | The window's read model: tournaments with price, prizes, country and who's going, store events, filtering, grouping, the `.ics` export; each tab's list (`regional_list`, `store_list`, `event_list`, `product_list`) on top of it. |
| `NotificationSetup`, `StartAtLogon` | `model/alerts`, `setup.rs`; `model/settings`, `startup.rs` | Settings actions that touch secrets (`SecretVault`) or Windows (`Autostart`). |
| `Diagnostics` | `model/check`, `diagnostics.rs` | **Save diagnostics…**: one zip with every log, the run header and row counts (never rows), and `settings.json` with the personal values masked; never the database. |
| `Browsers` | `model/settings`, `browsers.rs` | Which installed browser opens links (`BrowserCatalog`), the Windows default when none is saved or the saved one is gone; only `http(s)` links with a host are opened. |
| failure words | `model/core`, `failures.rs` | What to tell the user when a source failed, in the language in use, by the kind of error, never its text (`failure_text`, `unexpected_failure_text`, `os_failure_text`); the error itself goes to the log. |
| `Scheduler` | `model/check`, `scheduler.rs` | The `bounty-board-scheduler` thread: a check when due (sooner after a failure), timed alerts every minute, the lookups after checks and at start-up side by side (`Lookups`), the product list or a store search on their own when a tab asks, and the new-version check when due. |

## Change detection

Regionals have no ID on the site. Identity is inferred per page in tiers:

1. same organizer + date + venue (unchanged);
2. same organizer + venue (the date moved);
3. same organizer + date (the venue moved).

Leftovers are new or removed. A removed event that matches again is *restored*. A Regionals page that suddenly parses as empty is skipped rather than diffed, so a broken parse can never mark everything as removed.

An event page or tournament that leaves the site is said as *ended* when its dates are over by the day of the check (`model/alerts`' `page_alerts::ended_on`), the usual reason it comes off the list, and as *removed* otherwise (or when its dates can't be read). The alert policy (`model/alerts`' `policy`) sends the first under `alerts.ended` (off by default) and the second under `alerts.removals`, and every removal alert carries a line saying why it left and what to do.

Store events carry TCG+'s own ID, so they are matched by ID alone and each tracked field is compared in the form it's shown (`model/stores`' `STORE_EVENT_FIELDS`). A missing store event is only reported removed when it should still be listed: not started yet, inside the searched area and window, and the search wasn't cut short.

## Data model

SQLite through rusqlite (`platform/database`). `schema.sql` is the schema the Python app's Alembic migrations built up
to their last revision (`0015`), statement for statement, so a database the app creates and one it took over are the
same; it is version 1 of the app's own migrations (`migrate.rs`, `MIGRATIONS`), and `schema_version` keeps the version a
database is at. A database opens in one of these states:

- **new** (no tables): every migration runs;
- **the Python app's at its last revision, or at 0013 or 0014** (`TAKEN_OVER_REVISIONS`; 0.17 and 0.18 update
  themselves straight to 1.0; 0.14 to 0.18 leave revision 0013): copied aside first (`bounty_board.db.0x-backup`), then in one transaction the tables and
  indexes of the Python revisions after it are created (`revision_0014.sql`, `revision_0015.sql`, the end of
  `schema.sql`), `schema_version` records version 1 and `alembic_version` goes, and the later migrations follow;
- **the Python app's at any other revision**: refused untouched, asking to install and open 0.19 first
  (`startup.database_older`);
- **the app's own**: the migrations past its version run; a version past the newest was written by a newer app and is
  refused untouched (`startup.database_newer`), told in a box when nothing reads the error output;
- **tables but neither version table**: not this app's database, refused untouched.

Migrations run in one transaction with foreign keys off, because SQLite changes a table's columns by rebuilding it;
`PRAGMA foreign_key_check` runs before the commit: a reference the migration broke rolls it all back, ones broken
before it are only logged. Foreign keys are on for the app itself; connections use WAL and a busy timeout, and each
transaction (`Work`, the `UnitOfWork`) begins with `BEGIN IMMEDIATE`. Times are UTC text as SQLAlchemy wrote them
(`time.rs`), booleans 0 and 1. Every reference column of `notification` is indexed.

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
| `player` | `id` | first/last name, bandai_id, username, email, phone_country (ISO code), phone, country (name from `model/events`' `phone_countries`), birth_date (ISO text), email_alerts, alert_email (empty = email), telegram_chat_id, telegram_alerts |
| `ticket_price` | `regional_id` | amount_minor, currency (both NULL = page read, no price), checked_at |
| `attendance` | (`regional_id`, `player_id`) | (none: a row says that player is going) |
| `auto_entry` | (`player_id`, `store_event_id`) | armed_at (orders who is entered first); the opening time is the event's `registration_opens_at`, never copied; both keys cascade on delete |
| `auto_entry_rule` | `id` | player_id, scope (`store` / `favourites` / `radius`, checked), store_id (set exactly for `store`, checked), position (order on the card); cascades with the player and the store |
| `auto_entry_rule_day` | (`rule_id`, `weekday`) | (none: 0 = Monday … 6, checked) |
| `auto_entry_rule_kind` | (`rule_id`, `kind`) | (none: an event type as the alert settings name it) |
| `auto_entry_skip` | (`player_id`, `store_event_id`) | (none: that player was disarmed for that event by hand, so no rule arms it again) |
| `schema_version` | `id` (always 1) | version: the app's schema version (`version_table.sql`) |

**BCNF** (the notes are also at the top of `schema.sql`). In every table, each non-trivial functional dependency has a superkey as its determinant. Values that could be derived are not stored:

- a Regional's start/end dates come from `date_text`;
- the registration opening comes from `registration_note`;
- "last changed" comes from `MAX(regional_change.detected_at)`;
- "reminder already sent" comes from the notification log;
- a player's dialling code comes from `phone_country` (`model/events`' `phone_countries`); the country is stored, not the code, because several countries share one (+1, +44, +7).

`notification.title`/`body` are a historical record of what was actually sent, not copies of current event data, so they depend only on the notification's own key. `venue_location` caches an external system's answer keyed on its own query string. `check_run`'s counts (`pages_found`, `regionals_found`, `store_events_found`, `alerts`) are likewise a record of what that run saw at that moment, not totals of rows stored now (events come and go afterwards), so they depend only on the run's own key. Prizes and their pictures belong to the tournament page (every event on it shares them), so they hang off `event_page`, not `regional`, and each item or image is its own row rather than a list in one column. A tournament's type (Regional, Treasure Cup, Extra Grand Battle) is derived from its page's title (`model/core`'s `events::tournament_type`), never stored. Likewise an event page's level (`events::event_level`) and dated period (`period::parse_period`, both `model/core`) are derived from its title, tags and period text for the All events tab, never stored. The `regional` table and `Regional` class keep their original name although they now hold every tournament type. A CHECK keeps `ticket_price.amount_minor` and `currency` both set or both NULL. A store's name and link depend on the store alone, so they live in `store`, not on each `store_event`; CHECKs keep a store event's fee amount/currency and latitude/longitude pairs both set or both NULL. The time of the latest store search is `MAX(store_event.last_seen)`, not a stored value. A product has two candidate keys, our `id` and (`link`, `title`); every other column depends on either. Its shop tags are rows of `product_tag`, not a list in one column. The day a product was put up is read from its picture's path at read time and not stored (it would depend on `image`, which is no key); `announced` keeps the decision made with it, which can't be made again later. The time of the latest product read is `MAX(product.last_seen)`.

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
| `bounty-board-progress` | at a start on data a newer version wrote, while the update downloads: drives Windows' progress dialog (its own COM apartment) and hears its Cancel |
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
first it checks the prepared program again against the `.b3` line and `.minisig` kept beside it
(`UpdateDownloader::recheck`; one that fails is deleted and nothing starts), then moves the running program aside under
its own name (`bounty-board.exe`, or the portable download's `bounty-board-<version>-windows-x86_64-portable.exe`) to
`<name>.previous` (Windows lets a running program be renamed, not overwritten), copies the new version in and starts it
with `BOUNTY_BOARD_UPDATED_FROM` and `BOUNTY_BOARD_WAIT_PID` set. Only once it has started is the new version recorded
under Installed apps, when the installer put the app there (`installed::record_version`); every start also rewrites a
record that names another version than the running one (`installed::refresh_record`, through `UpdateInstaller::settle`).
The new version takes the two variables out of its environment first thing, waits for the old process to end before it takes the instance lock, says **Updated to X.Y.Z**,
and deletes what was moved aside. Any failure puts the old program back where it was, and the app says why. A 0.x copy
updates through the bridge zip instead, whose `pythonw.exe` (a Rust program of the app crate) does the 0.x helper's folder
swap.

Closing the window quits, unless the "close to tray" setting is on; then it only hides the window. The header's Hide to
tray button takes the same path (save the state, then hide) whatever that setting says.

## Logging

*This section and the ones after it still describe the Python 0.x app (`src/bounty_board/`); the Rust app keeps
its behaviour (log files, levels and line format: design-decisions.md, "Logs, single instance and data folder as the
Python app"), and [`parity.md`](parity.md) names the Rust counterpart of each part.*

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
