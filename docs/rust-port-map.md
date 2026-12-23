<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:50.556010
+ Revised: 	2026/12/23 15:00:31.120294
-->

# Rust port map (phases 2 to 4)

*A record now: the rewrite is done (1.0.0). The Python files named here are on branch `python`, and the checker
(`scripts/rust_port_map_check.py`) at tag `v1.0.0` (design-decisions.md, "The Python app leaves main").*

Where every piece of the Python app's model, adapters and window goes in the Rust rewrite, and in which build batch
([`rust-rewrite.md`](rust-rewrite.md), "Port order"). The tables below are the one source of
truth: `scripts/rust_port_map_check.py` reads them and fails when a Python file is missing or listed twice, when
an import would run against the batch order or the dependency direction
([`design-decisions.md`](design-decisions.md), "Dependency direction"), or when the crate-to-crate graph has a cycle.
`--write` regenerates the [per-batch lists](#batches-generated) at the end from the tables.

At tag `v1.0.0` only (the scripts left `main` with the Python app):

```powershell
uv run python scripts/rust_port_map_check.py           # check the map
uv run python scripts/rust_port_map_check.py --write   # and rewrite the generated section
uv run python scripts/rust_port.py tests --path "tests/adapters/tcg_plus/*"   # what is still unported there
```

## How to read it

- **Sources** are relative to `src/bounty_board/`, **tests** to `tests/`. Every `.py` file under `domain/`,
  `application/`, `adapters/` and `ui/` is in the sources table (the Alembic migrations folder is one row); every `.py`
  file under `tests/` is in the tests table, helpers and fixtures files included.
- **Crate** is the folder under `crates/` (`model/core` is package `bounty-board-core`).
- **Batch** is who builds it. Batches in one wave run side by side (at most 4 builders, each with its checker); a
  wave starts when the one before it is accepted.
- A file is ported whole by its batch unless the **Moves** table sends one of its names elsewhere: the moved name
  is built by the batch named there, and imports of that name are checked against it.
- **Import exemptions** are imports of the Python code that the Rust design drops (the reason is given); the
  checker ignores exactly those. A test named `tests/<path>` there has cases that are ported later, with the
  module they import.
- One Moves row may name several of a file's tests; the generated lists count each where it goes.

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
| 7 | U0 | phase 3: controls, formatting, background work, messages, the window's frame, the app on the demo world | phase 2 |
| 8 | U1, U2, U3, U4 | tournament and store event cards; All events and Products; Players; Settings and the licence screen | U0 |
| 9 | U5, U6, U7 | Stores; Map; Tournaments and Alerts | U1, U2 |
| 10 | U8 | the whole window: the tabs in the shell, tray, updates, restarts | U0–U7 |
| 11 | P4 | phase 4, built as three batches side by side: P4A the real composition (`composition/real*`), P4B a person's start on this PC (`start/`), P4C packaging and the release (`tools/release`'s `package`, the installer, the bridge helper); the remaining entry point tests | U8 |
| 12 | H | phase 4's last round: the data hand-over end to end (a database and settings the Python app wrote, opened by a person's run and compared row by row) and the bridge from a real 0.19 copy through a local feed; no Python test is left to it. Beside it, two batches that home no Python file and so are not in this map's tables: R, the `desktop_real` group's last tests (the TCG+ window and a real toast) and the workflow that runs the group on a GitHub runner, and the parity sign-off (named S in its own notes, not wave 1's S), `docs/parity.md` and `tests/parity.rs` | P4 |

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
| U0 | ui/shared, ui/workspace, app/bounty-board, model/core, model/alerts, model/check, model/settings | the demo world; baselines of a controls page and of the frame | — | — |
| U1 | ui/shared, model/entries, model/stores | baselines of the cards | the cards' services | — |
| U2 | ui/events, ui/products, model/check | baselines of both tabs | each tab's `…Data` | — |
| U3 | ui/players, model/players | baselines of the tab | `PlayersData` | — |
| U4 | ui/settings, ui/licence, model/settings, model/licence, model/update | baselines of both screens | `SettingsData`, `LicenceData` | — |
| U5 | ui/stores, model/check | baselines of the tab | `StoresData` | — |
| U6 | ui/map, model/map | baselines of the tab on made-up tiles | `MapData` | — |
| U7 | ui/tournaments, ui/alerts, model/alerts, model/events | baselines of both tabs | `TournamentsData`, `AlertsData` | — |
| U8 | ui/workspace, app/bounty-board | baselines of every tab in the whole window | — | every tab's services, on the model |
| P4 | app/bounty-board, tools/release (P4C: the release build and the installer tests) | — | — | — |
| H | app/bounty-board, tools/release | a data folder the last 0.x wrote (database, settings, pictures) and a 0.19 install whose updater trusts a test key | — | — |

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

## Phase 3: the window

How the window is made, for the builders of U0 to U8. What is marked *built* exists since this phase's opening step;
the rest is the contract: U0 writes the shared parts with these names, and a later batch that needs one to change says
so instead of making a second one. U0 to U8 are built (2026-12-21): every Python test of their rows is ported or
exempt. P4 (wave 11, 2026-12-21) ported or exempted the rest: `scripts/rust_port.py tests` lists nothing, and wave 12 (H)
ports no Python test.

### The crates

| Crate | Holds |
|---|---|
| `ui/shared` | themes (*built*), controls, icons, flags, messages, background work, links, clipboard, file pickers, the cards two tabs share (U1), and the tests' driver and harness (*built*) |
| `ui/tournaments`, `ui/events`, `ui/stores`, `ui/products`, `ui/map`, `ui/players`, `ui/alerts`, `ui/settings` | one tab each, an entity with its own state |
| `ui/licence` | the licence screen, shown instead of the tabs |
| `ui/workspace` | the window: rail, header, the tabs and who talks to whom, placement, theme, language, quitting |
| `app/bounty-board` | builds the model and hands it to the window; the tray and everything else of `platform/` |

A tab uses `model/` and `ui/shared`, never another tab, the shell or `platform/` (`component_boundaries.rs`, and
`rust_port_map_check.py` for the Python imports). What two tabs draw is in `ui/shared`; what can be decided without
drawing is in a model crate, where the coverage gate counts it: the notes of the Sources table name that crate for each
file. A view's function that takes data and returns text, a number, an order or a choice belongs there.

Saved IDs stay: the Tournaments tab is `regionals` in `settings.json` (`view.tab`).

### Who owns which state

| State | Owner | Saved |
|---|---|---|
| open tab, window placement, header figures (last check, unread), what is being checked | `workspace::Workspace` | `view.tab`, `view.window` |
| theme in use | global `theme::Active`, set by `Workspace` only | `theme` |
| language in use | `bounty_board_i18n`, set by the app's settings listener only | `language` |
| messages on screen | entity `shared::messages::Messages`, drawn by `Workspace` over everything | no |
| a tab's filters, order, open cards, picked picture, camera | that tab's entity | `view.<tab>` |
| text being typed | the `TextInput` entity the tab holds | when the field is left, Enter is pressed, or the shell takes it off the screen |
| the rows shown | the tab's entity, as last read | no |
| an update's progress, whether the header offers it | entity `ui_settings::UpdateActions`, made by `Workspace`, given to Settings | `updates.*` |
| players' entries under way, questionnaires, details read | `shared::store_event` entities, one set per tab | `open_details`, `more_details` |

The file is the model's: a view holds an `Arc<dyn SettingsRepository>`, reads `current()` (cheap) and changes it with
`shared::settings::save(...)`. No view caches a setting, so a setting changed in one tab is right in all.

### One way round

1. A control's handler, on the UI thread, changes the entity's own state, calls `cx.notify()` and, when something is to
   be read or written outside, starts a job: `background::run`. It never waits: no database, network, vault, registry or
   file is touched from a handler, `render` or `refresh` (Python's test guard, `GuardedUnitOfWork`, becomes a test fake
   that refuses calls from the UI thread).
2. The job runs a model use case on a thread of its own, named as in Python (the log shows it).
3. Its outcome comes back on the UI thread as `Result<T, JobError<E>>` and changes the entity again.
4. What the model changes by itself (a check, an armed entry, an install's progress, the licence) reaches the window
   through the model's `subscribe`: the listener, on whatever thread, only sends on a channel; a task of `Workspace`
   receives and calls `refresh` on the tab shown. Bursts become one refresh. A hidden tab is read again when shown.
5. `render` is a function of the entity's state, the theme and the language, and changes nothing.

Never call `settings.update` while holding another entity's `update` that its listener needs: listeners run on the
calling thread, so they too only send on a channel.

```rust
// ui/shared, U0. `E` is the use case's own error.
pub enum JobError<E> { Expected(E), Bug }          // Bug: it panicked; logged in full, shown as `failure.bug`
pub struct Job { pub name: &'static str, pub label: Option<String>, pub gate: Option<Gate>, pub failures: Failures,
                pub at_quit: AtQuit }
pub enum AtQuit { Left, Awaited }                  // Awaited (`Job::awaited_at_quit`): a save the shutdown waits for
pub enum Failures { Foreseen, Bugs }               // an `Err` is logged as a warning (the default), or as an error in full
pub mod background {
    /// `work` on a thread called `job.name`; then `done` on the view, unless it or the window is gone (logged).
    pub fn run<V: 'static, T: Send + 'static, E: Display + Send + 'static>(
        job: Job, cx: &mut Context<V>,
        work: impl FnOnce() -> Result<T, E> + Send + 'static,
        done: impl FnOnce(&mut V, Result<T, JobError<E>>, &mut Context<V>) + 'static);
}
/// A view's reading: one at a time; asked again meanwhile, one more follows with the newest arguments and the older
/// result is dropped. A failure is told as a message and what is shown stays.
pub struct Loader<A, T> { /* held by the view */ }
impl<A, T> Loader<A, T> { pub fn request<V>(…, args: A, cx: &mut Context<V>); pub fn loaded(&self) -> bool; }
```

`Failures::Bugs` is for work whose use case has no error of its own to foresee, as Python's `run_off_ui` without
`expected`: every `Loader` reads so.

**A field that saves slowly.** A `SavingField` whose save goes to the vault or the network answers `Outcome::UnderWay`,
does the work with `background::run` and hands the outcome to `SavingField::settle`, exactly once, in `done`. One value
at a time is on its way: what is typed and left meanwhile is saved after the answer, and an answer is told only while
the field still holds the value it was for. `settle` must come whatever happens, or the field never saves again.
Who puts a value in a field and says that it was saved (a chat found) uses `SavingField::fill_then`, which tells how
that very value's save went once it is known; `error()` right after a `fill` knows nothing of a save under way.
A field that is picked and never typed (a player's country) settles a refusal with `SavingField::put_back`: it shows
what is saved again, and why.

### How a tab gets the model

Each tab names what it needs in its `services.rs`: a struct of `Arc`s. What is one type in the model is passed as it
is (`Arc<Browsers>`, `Arc<StoreEventPages>`, `Arc<StartAtLogon>`, `Arc<UpdateChecker>`, `UpdateInstall`,
`Arc<dyn SettingsRepository>`, `Arc<dyn Clock>`). The use cases generic over the database
(`Board<F>`, `ProductWatch<F>`, `StoreEntries<F>`, `Scheduler<F>`…) sit behind one trait of the tab with the few
functions it calls, under the model's own names and signatures; the same file implements it for the model, so the batch
that writes the tab proves it fits, and the app only builds the struct:

```rust
// ui/products/src/services.rs
pub trait ProductsData: Send + Sync {                        // called from background jobs, except `checking`
    fn listing(&self) -> Result<Vec<ProductView>, StoreError>;
    fn details(&self, link: &str) -> Result<ProductDetails, SourceError>;
    fn check_now(&self);
    fn checking(&self) -> bool;
}
pub struct FromModel<F> { pub watch: Arc<ProductWatch<F>>, pub scheduler: Arc<Scheduler<F>> }
impl<F: UnitOfWorkFactory + 'static> ProductsData for FromModel<F> where F::Work: SchedulerWork + … { /* one line each */ }

#[derive(Clone)]
pub struct Services { pub data: Arc<dyn ProductsData>, pub settings: Arc<dyn SettingsRepository>, pub browsers: Arc<Browsers>, … }
```

Tests give the tab a fake of its trait, filled with demo data. No generic parameter reaches a view.

### What a tab is to the shell

```rust
// ui/shared/src/tab.rs, U0
pub enum TabId { Regionals, Stores, Events, Products, Map, Players, Alerts, Settings }   // in the rail's order
pub trait Tab: Render + EventEmitter<Request> {
    fn refresh(&mut self, cx: &mut Context<Self>);            // shown, or its data may have changed: read again
    fn refreshes_itself(&self) -> bool { true }                // Players, Settings: false (a field in use is never replaced)
    fn save_into(&self, view: &mut ViewState);                 // filters and open cards, when hiding or quitting
    fn on_key(&mut self, key: &Keystroke, cx: &mut Context<Self>) -> Taken { Taken::No }
}
/// What a tab asks of the window; it never reaches another tab itself.
pub enum Request {
    ShowOnMap(MapTarget), PickHomeOnMap, OpenUpdates, RefreshHeader, CheckNow,
}
pub enum MapTarget {
    Tournament { id: i64, located: bool, address: String },
    Store { id: i64, located: bool, address: String },
}
// every tab crate
impl ProductsTab { pub fn new(services: Services, window: &mut Window, cx: &mut Context<Self>) -> Self }
```

`Workspace` holds the tabs as a list of `Box<dyn AnyTab>` (a small adapter over `Entity<T: Tab>`: `workspace::tab(id,
entity)`), so U0 builds and tests the frame on made-up tabs and U8 hands it the real ones; no tab batch edits
`ui/workspace`. The licence screen is a `Box<dyn AnyLock>` the same way (`workspace::lock(entity)`), which in the tests'
build says what the screen shows (`lock` in the window's state). The app builds both in `app/bounty-board/src/window.rs`
(*built*: every tab and the licence screen; the Map tab's door in `window/places.rs`). With them come the two doors the shell knocks on, traits too (`workspace::Parts`): `MapDoor` (look at a
place, pick the home) and `UpdateNotice` (what the header offers, what a click on it does). Until a tab is built its
place holds `workspace::empty`, its icon alone (since wave 9 only the shell's own tests use it). Every tab entity is
made with the window and lives with it; only the one shown is drawn.

**Map buttons.** A Map button emits `Request::ShowOnMap`. The shell, in one place: located → `MapTab::focus(target)`
and the Map tab opens; not located → a message (`shell.venue_not_on_map`, `shell.store_not_on_map`) and Google Maps
for the address. No tab opens Google Maps itself. "Pick on map" in Settings is `Request::PickHomeOnMap`.

### Remembered state

A filter, order or open card is saved when it changes (`shared::settings::save`, written in the background); typing and
the map's camera when the field is left or the window hides or quits (`Tab::save_into`, called once by the shell, in one
write with the placement). The shell finishes the field in use itself (`shared::fields::finish_editing`) before the window
closes, hides or quits, the session ends, it opens another tab or the licence screen: the field hears `InputEvent::Left`,
as when the user leaves it, and what it saves is saved before the other tab is read and before the shutdown steps run.
So a tab saves on `Left` and needs nothing of its own for these; it listens with `cx.subscribe`, not `subscribe_in`, which
says nothing once the window is gone. A save that goes to the vault, the database's slow paths or the network
(`Outcome::UnderWay`) is started by then, as a job marked `Job::awaited_at_quit`: the first shutdown step waits for it, up
to `scheduler::STOP_TIMEOUT`, and logs a warning if it is still under way then (design-decisions.md). IDs of things that are gone are dropped then, but only once the tab has read its data
(`remembered(ids, existing)`). A saved value that is no longer offered falls back to the default without being erased by
opening the tab. A refused save puts the control back and says why.

### Theme and language

`theme::active(cx)` gives the palette. `Workspace` sets it from the setting and the system's appearance and calls
`cx.refresh_windows()`; nothing is rebuilt, so what is open, typed or scrolled stays. No view keeps a colour.

Every text is made in `render` with `t()`, `tn()`, `label()`, `format_date()`. No entity, message queue excepted, keeps
a translated text: it keeps the fact (an enum, a number, an error) and words it when drawn, so a new language is right on
the next frame. The app's settings listener calls `i18n::choose`, then the window redraws and the tray relabels.

### How a failure is told

- A failed read: a message at the bottom, and what was on screen stays.
- A failed action: words beside the control that started it, which works again. With no place for words, a message.
- One that would repeat on every redraw (a locked vault, the map's tiles): once, until it works again
  (`FailureNotice`).
- A settings file that can't be written: told by the shell, from `subscribe_write_failed`.
- Background checks: the header's status line (`Scheduler::last_error`).

Words come from `failure_text(error, source)`, `os_failure_text` or the crate's own catalog keys, never from an
error's own text. Every failure is logged where it is caught: an expected one as a warning, a bug in full.

### Drawing

- **Icons**: the Material icon font the Python app draws with (`MaterialIcons-Regular.otf`, Apache 2.0; on this PC in
  `~/.flet/client/flet-desktop-full-0.85.3/flet/data/flutter_assets/fonts/`), cut down to the glyphs used, embedded and
  loaded with `cx.text_system().add_fonts`; `shared::icon(Icon::Refresh)` names each. Add its licence to the credits.
- **Flags**: the PNGs of `src/bounty_board/ui/_flags/`, copied to `ui/shared/assets/flags/`, embedded. They
  are decoded as they are first drawn (`Image::to_image_data`): an `Arc<Image>` given to `img` is decoded in the
  background, draws an empty box until then, and the tests' captures don't wait for it.
- **Long lists** use gpui's `list` (cards of unequal height) or `uniform_list` (rows alike), so only what is in sight is
  drawn. An open dropdown, checklist or menu is one too: its rows are one line high, as wide as `popover` reckons from
  their letters, and only those in sight have a name in the state. Never `AnyView::cached`: a cached view doesn't record its elements' places, and the tests would miss them.
- **Pictures**: a `Picture` shows the saved copy, or else what `core::pictures::PictureReader` reads at its address: the
  app hands the reader in (`workspace::Services::pictures`), a page of the UI tests with `pictures::read_with` and the
  fake `FakePictureReader`; without one, the mark of a missing picture. A picture lands on the same pixels in every run
  (`pictures/paint.rs`): gpui samples a stretched picture's outermost pixels partly from what lies beside it in the
  graphics card's memory, so those pixels are clipped away and its corners drawn rounder to stay as round.
  Whether a picture has a saved copy is asked of the disk, so it is found with the tab's read, on its worker, and
  kept as at the last read: Products' `images`, the tournament panels' `prize_images` (`TournamentPanels::show_images`);
  `render` only looks in what was kept.
- **Text to copy**: what Python draws with `selectable=True` is a `controls::SelectableText` (a change of the history, an
  address, the support email, the data folder, an alert's words). It wraps, takes the style of what holds it, and has a
  selection of its own: a drag, a double or triple click, Ctrl+A, Shift with the arrows, Ctrl+C. Pressing on it never
  clicks what it lies on.
- **No dialogs**: pictures enlarge in place, deletes ask in place. The two file pickers (calendar, diagnostics) are the
  system's own, through `shared::pick::save_file`, which in a driven window answers the path the test named.
- **A window of the app's own over this one** (the sign-in window): `shared::native::app_area(window)` is the
  `Option<Area>` its ports take, in screen pixels. gpui's `Window::bounds` is neither that nor the whole frame.
- **Dimmed**: one `disabled` look for every control, from the palette, in `shared::controls`.

### The UI tests (built)

`bounty_board_ui_shared::{driver, harness}`, behind the features `test-driver` and `test-harness`, which a crate turns on
in its dev-dependencies only: a build for the user holds neither, and refuses `--test-driver`. Every tab crate has a
feature `test-driver` of its own, on for its own tests and, through the shell's, for the app's: its `impl Inspect` is
under `#[cfg(feature = "test-driver")]`, since the shell asks each tab what it shows.

The window runs in a process of its own, cloaked, never focused. Input is posted as Windows' own messages; checks read
the state the window answers, not pixels; looks are compared with baselines. Two kinds of window:

- **a page**: one view of a crate on fakes, served by the crate's own test binary. Every tab batch tests this way,
  without the app.
- **the app**: `Launch::app(env!("CARGO_BIN_EXE_bounty-board"))`, in `app/bounty-board/tests/desktop` (U0's frame, U8),
  on the demo world (`app/bounty-board/src/demo.rs`). `App::show` asks it for a tab, theme, look, language and width.

[`development.md`](development.md), "A rendered test", shows how to write one.

```rust
// crates/ui/products/tests/products.rs (one file per subject under tests/products/)
#[test]
#[ignore = "the window the other tests start"]
fn page() { driver::serve("page", |window, cx| ProductsTab::new(demo_services(), window, cx)); }

#[test]
fn rendered_a_category_chip_narrows_the_tiles() {
    let app = App::page("page");                       // the test's full path: "list::page" inside a module
    app.click("category-starter-deck");               // by name, never by position
    app.wait_for("the decks alone", |state| state.page()["shown"] == 3);
    app.assert_looks(env!("CARGO_MANIFEST_DIR"), "products_filtered_dark");
    app.close();                                       // WM_CLOSE, and the process must end well
}
```

- **In the view**: `.located("category-starter-deck")` as the last call on each element a test clicks, types in or looks
  for (a no-op for the user's build); `impl Inspect` saying what it shows as JSON; a window's root view calls
  `begin_frame(window, cx)` first (`serve` does it for a page). A name used twice in one frame fails the test.
- **When it fails**, the test prints the window's state, the log and the error output, a panic's words included.
- **What works**, each proven in `crates/ui/shared/tests/driver/` by the state the page answers: `click`, `click_at`,
  `hover`, `drag`, `type_text` (any character, surrogate pairs included), `press(Key)`, `shortcut("ctrl-a")`,
  `wheel(name, Notches)`, `resize`; `double_click(point)`; `hold` and `release` are a drag in two halves; `maximize`,
  `minimize` and `restore` are the title bar's own buttons (proven in `tests/desktop/shell.rs`); `only_up(Key)` is a
  release whose press an input method kept. All are posted messages through gpui's own handling, except two commands of the
  driver: `shortcut`, because gpui reads Ctrl, Shift and Alt from the real keyboard (`GetKeyState`), which a posted message
  can't press; and `resize`. Besides the page's own words, a state has `messages()`, `hints()` (the hint under the
  pointer, half a second after a `hover`), `picture(name)` (what a `Picture` is drawn from, and its label), `clipboard()`,
  `links()`, `offered()`, `text(name)` (what a text field shows), `composing(name)` (what an input method is composing
  in it) and `selected()` (the controls drawn as the one picked, such as the rail's open tab).
- **Mind**: a posted message can arrive after the next question, so wait for its effect, never for a time. A field takes
  characters only once a frame was drawn with it focused: wait for the page to say so after the click, or the first
  letters are lost. A state is of one drawn frame, its page's words included, so a change that forgets `cx.notify()`
  never shows in it. `shortcut` goes another way than posted input and can overtake it: wait for what a click or a
  `press` before it did, or send a plain key as a `shortcut` too.
- **Captures**: `assert_looks` and `picture` first wait until everything posted before was handled and its frame was
  handed over (gpui does that only once no input waits), then for two equal ones. Never capture another way.
  A wheel notch scrolls as far as the user's Windows setting says: check what came into sight, not a distance. After
  a `hover` gpui asks Windows to say when the pointer leaves, and the real one is elsewhere, so a hover look may not
  last until a capture: a baseline of one is for `desktop_real`.
- **Scale**: 100 % only; the harness refuses a window at any other. Baselines are
  `<crate>/tests/baselines/<name>@96dpi.png`: dark and light, at 1180 x 820 and at the least width (760), and Spanish
  at the least width, of every state with words of its own (an open list, a refused field, a message), as
  `assert_every_look` of the gallery does. A pixel may be 8 off per channel and 60 pixels more than that. A caret, a spinner or an
  animation stands still in a driven window (`shared::motion`, U0, tells), or a capture never settles.
- **Nothing of the user's**: `shared::clipboard` and `shared::links` keep what they were given in the state instead of
  touching the clipboard or a browser when the window is driven; a page's services are fakes; data folders are
  `harness::scratch()`.
- **`desktop_real`** (`#[ignore]`, opt-in): what only real input shows, in the app crate (`tests/desktop/real/`),
  through `harness::RealInput` (`SendInput`): a title drag, the wheel, Ctrl+A, a click on the tray icon and a Japanese
  input method's Enter. Run alone, with nobody at the computer:
  `cargo test -p bounty-board --test desktop -- --ignored --test-threads=1 real::`. The Japanese check needs the
  Microsoft IME among the user's input languages and fails, saying so, before switching anything when it isn't (a bare
  `kbdjpn` layout types plain letters); `App::input_language` gives the window back the input language it had, waited
  for, and unloads a layout it had to load, so nothing stays in the user's language bar. `App::input_method_on` turns
  the input method itself on in Hiragana, whatever the user left it in, through its window's `WM_IME_CONTROL`, and back
  as it was afterwards (the `KANJI` key only flips it). Real input waits for no time either: what `SendInput` queues is
  handled in order, a test waits for each key's effect (a composition shown, then ended) before the next, and a title
  drag waits for Windows' move loop to start and end.
- **The tray** (`harness::Tray`): a test finds the icon's hidden window by its process and posts it what the menu would
  send (`TrayEntry`: `muda` numbers the entries from 1000 in the order they are made). A posted left click on the icon
  isn't delivered while it sits in the overflow area, where Windows tells it no place, so that click is `desktop_real`'s.

`--appearance dark|light` picks the look the app opens in; the driver's `look` (a page) and `show` (the app) change it, so
one process takes every baseline.

### The batches

U0 alone, then U1–U4, U5–U7, U8. The files of `ui/` phases 1 and 2 already ported (`themes.py`, `map_clusters.py`, the
sizes of `map_dots.py`, and their tests) keep the batch that did it, P1 or B3.

No two of a wave share a crate (checked), but they build on each other's: U2 to U4 compile against `ui/shared` while U1
adds the cards to it, and `model/check` against the model crates U1, U3 and U4 add to. So inside a wave a batch only
adds to a crate others use: it never changes or removes a function that was there when the wave began, and never leaves
it not compiling. A build that fails in someone else's crate is waited out, not fixed.

 Besides its crates a batch may edit:
`scripts/rust_port_exempt/<batch>.txt`; a catalog key it needs, added to all 7 locales of both copies by inserting lines,
never by rewriting the file; the root `Cargo.toml` for a new third-party crate, the same way.

The Python tests of `tests/ui` were assigned one by one, by what each builds. Those of `test_store_entry.py`,
`test_store_details.py` and `test_store_entry_arming.py` go through the Stores tab in Python but test the card's parts,
so they are U1's, on a page of those parts. A test that needs two tabs, the tray, a restart or the composition root is
U8's, in the app on the demo world: the model on its real database and settings file in a scratch folder, with only the
network, the vault, the registry and the browsers faked (`tests/desktop/world.py`). The real adapters, the hand-over
of 0.x data and packaging stay phase 4's.

U8 needs of the harness what nothing before it does: `App::window` finds visible windows only, so a window hidden to the
tray must be asked for before it is hidden (its handle stays good) or found another way. A restart on the same folder is
`App::close_and_keep`, then `App::start_in`. The shell hides and shows itself (`workspace::visibility`).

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
| application/services.py | app/bounty-board | U0 | `composition`: the use cases wired together on whatever adapters it is given: the demo world (`demo`) here, the real ones in phase 4 |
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
| ui/__init__.py | ui/shared | U0 | |
| ui/app.py | ui/workspace | U0 | the window: placement, theme, language; U8 adds the licence screen, the tray, quitting and "Updated to" |
| ui/background.py | ui/shared | U0 | `background::run` |
| ui/calendar_export.py | ui/tournaments | U7 | the file name and the dated ones: `model/events`; the save dialog: `ui/shared`'s `pick` |
| ui/flags.py | ui/shared | U0 | the PNGs of `_flags/`, embedded |
| ui/formatting.py | model/core | U0 | pure text; the channel names go to `model/alerts` (Moves) |
| ui/loader.py | ui/shared | U0 | `loader::Loader` |
| ui/monitors.py | ui/workspace | U0 | gpui lists the displays (`App::displays`); the rule is pure |
| ui/picture_stage.py | ui/shared | U0 | which picture of a set is enlarged: `model/core` |
| ui/shell.py | ui/workspace | U0 | the frame on any set of tabs; U8 puts the real ones in and wires the update notice |
| ui/themes.py | ui/shared | P1 | built in phase 1; U0 ports the four tests of how buttons and surfaces use it |
| ui/toolkit.py | ui/shared | U0 | badges, messages, links, clipboard, settings writes, the notice that speaks once; `app_area` is `native::app_area` |
| ui/views/__init__.py | ui/shared | U0 | |
| ui/views/alerts.py | ui/alerts | U7 | which entries are open and the icon of each kind: `model/alerts` |
| ui/views/auto_entry_rules.py | ui/players | U3 | |
| ui/views/card_cache.py | ui/shared | U0 | no counterpart needed: gpui draws a frame from state and only what is in sight (`uniform_list`, `list`) |
| ui/views/check_menu.py | ui/shared | U0 | |
| ui/views/chip_filter.py | ui/shared | U0 | |
| ui/views/entry_chips.py | ui/shared | U1 | which look a chip has: `model/entries` |
| ui/views/entry_habits.py | ui/shared | U1 | |
| ui/views/entry_questionnaire.py | ui/shared | U1 | the answers and the step shown (`Form`): `model/entries` |
| ui/views/event_bits.py | ui/shared | U1 | the card frame, badges, prize table and players' strip of tournaments and store events |
| ui/views/events.py | ui/events | U2 | the two orders and the filter: `model/check` |
| ui/views/licence.py | ui/licence | U4 | `status_text`: `model/licence` |
| ui/views/list_controls.py | ui/shared | U0 | |
| ui/views/map.py | ui/map | U6 | pins, labels, framing and what a shared pin lists: `model/map` |
| ui/views/map_stores.py | ui/map | U6 | the stores' places and their labels: `model/map` |
| ui/views/option_filter.py | model/core | U0 | the selection rules behind the chips and the checklist |
| ui/views/phone_country.py | ui/players | U3 | the search of the countries: `model/players` |
| ui/views/player_account.py | ui/players | U3 | |
| ui/views/player_alerts_row.py | ui/players | U3 | |
| ui/views/player_filter.py | ui/shared | U0 | |
| ui/views/players.py | ui/players | U3 | initials and the identity line: `model/players` |
| ui/views/product_page.py | ui/products | U2 | |
| ui/views/products.py | ui/products | U2 | the two orders, the search and the filter: `model/check` |
| ui/views/radius_filter.py | ui/stores | U5 | the slider's stops: `model/check` |
| ui/views/regional_card.py | ui/tournaments | U7 | the badges and the date block's words: `model/check` (`regional_card`) |
| ui/views/regionals.py | ui/tournaments | U7 | the filter, the month lines, what is listed by and the open cards: `model/check` (`board_filters`, `regional_list`); the distances, region chips and calendar export: `model/events` (`tournament_list`) |
| ui/views/settings/__init__.py | ui/settings | U4 | |
| ui/views/settings/appearance.py | ui/settings | U4 | |
| ui/views/settings/channels.py | ui/settings | U4 | |
| ui/views/settings/fields.py | ui/shared | U0 | fields and switches that save themselves; the Players tab uses them too; `switch_grid` is U4's (Moves) |
| ui/views/settings/following.py | ui/settings | U4 | |
| ui/views/settings/place_system.py | ui/settings | U4 | |
| ui/views/settings/stores.py | ui/settings | U4 | |
| ui/views/settings/updates.py | ui/settings | U4 | `UpdateActions` is an entity the shell shares; what the header says: `model/update` |
| ui/views/store_bits.py | ui/shared | U1 | |
| ui/views/store_details.py | ui/shared | U1 | the summary, the places and which pages to read: `model/stores` |
| ui/views/store_entry.py | ui/shared | U1 | |
| ui/views/stores.py | ui/stores | U5 | days, sections, the filter and the note on alerts: `model/check` |
| ui/views/telegram_chat.py | ui/shared | U0 | |
| ui/views/test_result.py | ui/shared | U0 | the words: `model/alerts` |
| ui/views/tournament_panels.py | ui/shared | U1 | |
| ui/views/map_clusters.py | model/map | B3 | pure layout: projection, label placement, stacks, fit |
| ui/views/map_dots.py | model/map | B3 | the sizes only; drawing the pin is U6's (Moves) |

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
| bootstrap/test_container.py | app/bounty-board | P4 | wave 8 ported test_a_settings_change_follows_language_and_detailed_log (tests/following.rs) |
| bootstrap/test_crash_hooks.py | app/bounty-board | P4 | phase 1 ported part of it |
| bootstrap/test_logging_setup.py | app/bounty-board | P4 | phase 1 ported part of it; wave 8 the four of the Detailed log switch (src/logging/tests.rs) |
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
| test_build_windows.py | tools/release | P4 | P4C: the release build, `bounty-board-package` (src/package, its tests in src/tests/package); the Flet, bundled Python and build-time signing cases exempt (P4C.txt) |
| test_bundled_python.py | tools/release | P4 | P4C: exempt, the Rust app bundles no Python (P4C.txt) |
| test_installer.py | tools/release | P4 | P4C: tests/installer.rs, real installs under test-only names |
| test_main.py | app/bounty-board | P4 | |
| test_update_world.py | app/bounty-board | U8 | the desktop tests' fake update |
| desktop/app_data.py | ui/shared | U0 | `App::home`, `App::wait_for_log`; what a click saved is read by the test |
| desktop/baseline.py | ui/shared | U0 | `harness::baseline` (built by the opening step) |
| desktop/board.py | ui/shared | U0 | named elements instead of positions: `Located` (built by the opening step) |
| desktop/conftest.py | ui/shared | U0 | `harness::App` (built by the opening step) |
| desktop/harness.py | app/bounty-board | U0 | the app started on the demo world |
| desktop/real_input.py | app/bounty-board | U8 | the opt-in `desktop_real` group |
| desktop/remote.py | ui/shared | U0 | the driver (built by the opening step; a posted wheel turn scrolls, so it has no scroll command) |
| desktop/test_alerts.py | ui/alerts | U7 | |
| desktop/test_auto_entry.py | app/bounty-board | U8 | the timer, the chip and the alert together |
| desktop/test_auto_entry_rules.py | app/bounty-board | U8 | a rule of one tab arms an event of another |
| desktop/test_country_picker.py | ui/players | U3 | |
| desktop/test_entry_refusals.py | ui/shared | U1 | |
| desktop/test_events.py | ui/events | U2 | |
| desktop/test_licence.py | app/bounty-board | U8 | |
| desktop/test_map.py | ui/map | U6 | |
| desktop/test_persistence.py | app/bounty-board | U8 | |
| desktop/test_players.py | ui/players | U3 | |
| desktop/test_products.py | ui/products | U2 | |
| desktop/test_real_input.py | app/bounty-board | U8 | `desktop_real` |
| desktop/test_settings.py | ui/settings | U4 | |
| desktop/test_shell.py | app/bounty-board | U8 | |
| desktop/test_store_entry.py | ui/shared | U1 | |
| desktop/test_stores.py | ui/stores | U5 | |
| desktop/test_tournaments.py | ui/tournaments | U7 | |
| desktop/test_tray.py | app/bounty-board | U8 | |
| desktop/test_update_install.py | app/bounty-board | U8 | |
| desktop/test_update_unsigned.py | app/bounty-board | U8 | |
| desktop/test_updates.py | app/bounty-board | U8 | |
| desktop/tray.py | app/bounty-board | U8 | posted messages to the tray icon |
| desktop/window.py | ui/shared | U0 | `harness::input`, `harness::capture` (built by the opening step) |
| desktop/world.py | app/bounty-board | U0 | `src/demo.rs`; U8 adds the twists its update and questionnaire tests need |
| ui/conftest.py | ui/shared | U0 | the fake page: each crate serves its own page on fakes (`driver::serve`) |
| ui/test_accessibility_guards.py | ui/shared | U0 | split, see Moves |
| ui/test_alerts_view.py | ui/alerts | U7 | |
| ui/test_app.py | ui/workspace | U0 | split, see Moves |
| ui/test_auto_entry_rules_view.py | ui/players | U3 | split, see Moves |
| ui/test_background_work.py | ui/players | U3 | split, see Moves |
| ui/test_browser.py | ui/shared | U0 | split, see Moves |
| ui/test_calendar_export.py | ui/tournaments | U7 | |
| ui/test_delivery_labels.py | model/alerts | U0 | split, see Moves |
| ui/test_events.py | ui/events | U2 | |
| ui/test_flags.py | ui/shared | U0 | |
| ui/test_formatting.py | model/core | U0 | |
| ui/test_going.py | ui/tournaments | U7 | split, see Moves |
| ui/test_language.py | ui/workspace | U0 | split, see Moves |
| ui/test_licence_view.py | ui/licence | U4 | split, see Moves |
| ui/test_list_controls.py | ui/shared | U0 | |
| ui/test_loader.py | ui/shared | U0 | split, see Moves |
| ui/test_map_clusters.py | model/map | B3 | |
| ui/test_map_dots.py | model/map | B3 | split, see Moves |
| ui/test_map_fixes.py | ui/map | U6 | split, see Moves |
| ui/test_map_stores.py | ui/map | U6 | split, see Moves |
| ui/test_picture_stage.py | ui/shared | U0 | |
| ui/test_player_filter.py | ui/shared | U0 | |
| ui/test_products.py | ui/products | U2 | split, see Moves |
| ui/test_regional_card.py | ui/tournaments | U7 | |
| ui/test_remembered_open_state.py | ui/tournaments | U7 | split, see Moves |
| ui/test_save_failures_and_log_privacy.py | ui/map | U6 | split, see Moves |
| ui/test_settings_sections.py | ui/settings | U4 | split, see Moves |
| ui/test_store_details.py | ui/shared | U1 | split, see Moves |
| ui/test_store_entry.py | ui/shared | U1 | split, see Moves |
| ui/test_store_entry_arming.py | ui/shared | U1 | |
| ui/test_stores.py | ui/stores | U5 | split, see Moves |
| ui/test_themes.py | ui/shared | P1 | split, see Moves |
| ui/test_tournament_panels.py | ui/shared | U1 | |
| ui/test_types_players_prizes.py | ui/players | U3 | split, see Moves |
| ui/test_ui_fixes.py | ui/shared | U0 | split, see Moves |
| ui/test_updates_view.py | ui/settings | U4 | split, see Moves |
| ui/test_views.py | ui/settings | U4 | split, see Moves |
| ui/test_views_state_and_map.py | ui/map | U6 | split, see Moves |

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
| tests/i18n/test_translated.py::test_formatting_in_the_language_in_use, test_store_event_kinds_keep_official_names_and_translate_other | model/core | U0 | the window's formatting |
| ui/formatting.py::player_names, channel_label | model/alerts | U0 | a delivery channel's name lists players by ID: it needs alerts and players, which core may not use |
| ui/views/stores.py::kind_label | model/core | U0 | the Settings tab names the store event kinds too |
| ui/views/store_bits.py::toggle_favourite_store | ui/shared | U0 | the Settings tab takes favourites away too, in the wave `store_bits.py` is built in |
| ui/views/event_bits.py::history_panel | ui/shared | U0 | the Products tab shows a history too, in the wave `event_bits.py` is built in |
| ui/views/phone_country.py::flag_image | ui/shared | U0 | the language picker of the Settings tab shows flags too |
| ui/views/licence.py::licence_lines | ui/settings | U4 | only the Settings tab shows them |
| ui/views/settings/fields.py::switch_grid, SWITCH_COLUMNS | ui/settings | U4 | only the Settings tab lays switches out so (`following.py`): 1 column, 2 from a window 768 wide, 3 from 1200 (Flet's `md` and `xl`), filled left to right; gpui's `grid` and `grid_cols` do it |
| ui/views/map_dots.py::venue_pin | ui/map | U6 | drawing the pin; its sizes are `model/map`'s |
| tests/ui/test_accessibility_guards.py::test_gesture_detectors_are_only_the_map_pins | ui/map | U6 | phase 3 split |
| tests/ui/test_app.py::test_close_quits_by_default_and_saves_state, test_close_hides_to_the_tray_when_asked, test_quit_runs_once, test_a_failed_save_does_not_block_quitting, test_window_hooks_post_to_the_page_loop, test_no_hook_reaches_the_page_once_quitting, test_hooks_before_the_window_exists_are_skipped, test_hide_saves_state_and_hides_the_window, test_hide_works_with_close_to_tray_off, test_hide_still_hides_when_saving_fails, test_show_after_hide_brings_the_window_back, test_closing_to_the_tray_logs_the_close, test_hide_posts_to_the_page_loop, test_hide_after_quit_is_skipped, test_main_hands_the_running_loop_to_on_loop, test_main_without_on_loop_still_runs, test_quitting_always_destroys_the_window_even_if_the_save_raises, test_hiding_still_hides_when_the_save_raises_a_bug, test_the_first_start_after_an_update_says_updated_to, test_restart_to_update_quits_the_way_the_tray_does, test_quitting_releases_everything_before_the_window_closes, test_hiding_releases_nothing, test_a_failed_release_is_logged_and_the_window_still_closes, test_a_session_that_ends_with_the_window_is_not_an_error, test_quit_asked_before_the_window_opened_closes_it_once_it_has, test_a_window_nobody_asked_to_quit_stays_open, test_a_licence_confirmed_twice_builds_the_tabs_once, test_every_quit_path_saves_the_window_state_before_the_close_step | app/bounty-board | U8 | phase 3 split |
| tests/ui/test_auto_entry_rules_view.py::test_the_store_shortcut_adds_a_weekly_rule | ui/shared | U1 | phase 3 split |
| tests/ui/test_background_work.py::test_work_runs_on_a_named_thread_and_the_outcome_comes_back_on_the_page_loop, test_a_bug_in_the_work_is_logged_in_full_and_still_reported, test_an_expected_failure_is_a_warning_without_a_traceback, test_a_closed_window_is_logged_not_raised, test_a_coloured_button_dims_when_disabled, test_no_button_in_the_ui_sets_a_fixed_colour_next_to_disabled, test_a_failure_notice_speaks_once_until_a_success_in_between | ui/shared | U0 | phase 3 split |
| tests/ui/test_background_work.py::test_the_header_check_sets_checking_before_it_asks_the_scheduler | ui/workspace | U0 | phase 3 split |
| tests/ui/test_background_work.py::test_the_stores_tab_says_why_nobody_is_signed_in_when_the_vault_is_locked | ui/shared | U1 | phase 3 split |
| tests/ui/test_background_work.py::test_the_products_check_sets_checking_before_it_asks_the_scheduler | ui/products | U2 | phase 3 split |
| tests/ui/test_background_work.py::test_set_home_looks_the_place_up_off_the_ui_with_the_button_dimmed, test_set_home_with_a_bug_in_the_lookup_says_so_and_undims_the_button, test_detecting_the_chat_asks_telegram_off_the_ui_with_the_button_dimmed, test_detecting_the_chat_with_a_bug_says_so_and_undims_the_button | ui/settings | U4 | phase 3 split |
| tests/ui/test_background_work.py::test_the_alerts_tab_sends_its_test_off_the_ui_with_the_button_dimmed | ui/alerts | U7 | phase 3 split |
| tests/ui/test_browser.py::test_the_list_starts_with_the_default_then_browsers_by_name, test_picking_a_browser_saves_it_and_the_default_saves_empty, test_the_missing_note_shows_only_when_the_saved_browser_is_gone | ui/settings | U4 | phase 3 split |
| tests/ui/test_delivery_labels.py::test_the_alerts_chip_shows_the_players_name_again, test_the_alerts_chip_of_a_deleted_player | ui/alerts | U7 | phase 3 split |
| tests/ui/test_going.py::test_map_panel_marks_who_is_going_from_the_strip | ui/map | U6 | phase 3 split |
| tests/ui/test_language.py::test_every_language_has_a_bundled_flag | ui/shared | U0 | phase 3 split |
| tests/ui/test_language.py::test_language_picker_saves_the_choice_and_system_again, test_language_picker_shows_each_language_flag | ui/settings | U4 | phase 3 split |
| tests/ui/test_licence_view.py::test_settings_show_a_permanent_licence_and_how_long_it_runs_offline, test_settings_show_a_test_licence_until_its_date, test_settings_warn_when_the_offline_days_are_running_out, test_settings_say_when_the_licence_doesnt_hold, test_the_settings_licence_has_an_icon, test_a_licence_without_an_offline_date_shows_no_offline_line | ui/settings | U4 | phase 3 split |
| tests/ui/test_licence_view.py::test_unlicensed_the_window_holds_the_licence_screen, test_unlicensed_the_window_shows_even_when_started_for_the_tray, test_licensed_and_started_for_the_tray_the_window_stays_hidden, test_activating_opens_the_tabs_and_lets_the_scheduler_run, test_a_licence_revoked_while_running_brings_the_screen_back, test_a_licence_confirmed_in_the_background_opens_the_tabs, test_a_change_that_changes_nothing_rebuilds_nothing, test_a_language_change_relabels_the_licence_screen, test_a_theme_change_rebuilds_the_licence_screen, test_closing_from_the_licence_screen_quits_cleanly | app/bounty-board | U8 | phase 3 split |
| tests/ui/test_loader.py::test_the_first_paint_shows_loading_and_the_next_one_keeps_the_content, test_a_refresh_keeps_what_is_shown_until_the_new_read_arrives, test_the_handler_returns_before_the_read_happens | ui/tournaments | U7 | phase 3 split |
| tests/ui/test_map_dots.py::test_the_fill_and_outline_follow_the_palette, test_the_tooltip_lists_the_venues, test_a_tap_calls_on_tap | ui/map | U6 | phase 3 split |
| tests/ui/test_map_fixes.py::test_failed_tiles_say_so_once_and_log_one_warning, test_a_rebuilt_map_forgets_the_tile_failure, test_a_venue_without_coordinates_is_refused_by_the_map | model/map | B3 | phase 3 split |
| tests/ui/test_map_stores.py::test_card_cache_reuses_cards_with_the_same_key | ui/shared | U0 | phase 3 split |
| tests/ui/test_map_stores.py::test_stores_map_button_focuses_the_store_in_the_app, test_store_without_coordinates_falls_back_to_google_maps | app/bounty-board | U8 | phase 3 split |
| tests/ui/test_products.py::test_the_shell_hands_keys_to_the_tab_shown_only, test_a_tab_that_takes_no_keys_ignores_them | ui/workspace | U0 | phase 3 split |
| tests/ui/test_products.py::test_shell_has_a_products_tab | app/bounty-board | U8 | phase 3 split |
| tests/ui/test_remembered_open_state.py::test_every_language_names_the_delivery_channels, test_channel_label_translates_the_channel_and_keeps_where_it_went, test_a_test_result_names_the_channels_in_words | model/alerts | U0 | phase 3 split |
| tests/ui/test_remembered_open_state.py::test_long_messages_are_cut_at_a_word_with_an_ellipsis, test_remembered_ids_are_sorted_and_only_the_existing_ones | model/core | U0 | phase 3 split |
| tests/ui/test_remembered_open_state.py::test_a_rejected_edit_put_back_to_the_saved_value_loses_its_error | ui/shared | U0 | phase 3 split |
| tests/ui/test_remembered_open_state.py::test_the_details_footer_leaves_out_the_read_time_when_there_is_none | ui/shared | U1 | phase 3 split |
| tests/ui/test_remembered_open_state.py::test_the_picture_picked_on_a_product_is_remembered | ui/products | U2 | phase 3 split |
| tests/ui/test_remembered_open_state.py::test_the_store_radius_fields_use_the_catalog_unit | ui/settings | U4 | phase 3 split |
| tests/ui/test_remembered_open_state.py::test_open_store_event_histories_are_remembered_and_bounded | ui/stores | U5 | phase 3 split |
| tests/ui/test_remembered_open_state.py::test_the_map_camera_and_open_panel_are_remembered, test_without_a_saved_camera_the_map_frames_every_pin, test_a_focused_event_wins_over_the_saved_camera, test_an_open_panel_of_a_tournament_that_is_gone_is_not_restored | ui/map | U6 | phase 3 split |
| tests/ui/test_remembered_open_state.py::test_expanded_alerts_are_remembered_and_dropped_once_gone, test_a_delivery_to_a_player_shows_the_channel_in_words | ui/alerts | U7 | phase 3 split |
| tests/ui/test_save_failures_and_log_privacy.py::test_the_delivery_constants_are_the_applications | model/alerts | U0 | phase 3 split |
| tests/ui/test_save_failures_and_log_privacy.py::test_link_origin_keeps_scheme_and_host_only, test_links_are_logged_by_host_only | ui/shared | U0 | phase 3 split |
| tests/ui/test_save_failures_and_log_privacy.py::test_settings_remove_favourite_failure_is_shown_and_keeps_the_chip, test_settings_remove_favourite_works | ui/settings | U4 | phase 3 split |
| tests/ui/test_save_failures_and_log_privacy.py::test_stores_tab_favourite_failure_is_shown, test_stores_tab_favourite_toggle_works | ui/stores | U5 | phase 3 split |
| tests/ui/test_settings_sections.py::test_a_section_shows_a_note_only_when_given_one | ui/shared | U0 | phase 3 split |
| tests/ui/test_store_details.py::test_every_card_has_a_details_button, test_cards_are_rebuilt_only_when_their_details_change, test_store_page_cards_have_details_too, test_every_upcoming_card_shows_its_players_in_without_details, test_a_count_read_rebuilds_only_its_card | ui/stores | U5 | phase 3 split |
| tests/ui/test_store_details.py::test_map_store_panel_has_details, test_map_panel_cards_show_players_in | ui/map | U6 | phase 3 split |
| tests/ui/test_store_details.py::test_details_opened_on_the_stores_tab_show_on_the_map_too | app/bounty-board | U8 | phase 3 split |
| tests/ui/test_store_entry.py::test_each_player_card_has_its_own_tcg_plus_row, test_pasted_token, test_pasted_token_of_another_player, test_sign_in_window, test_sign_in_window_opens_over_the_app, test_sign_in_window_closed_first, test_sign_in_window_that_cannot_open, test_sign_in_window_with_another_players_account, test_cancel_closes_the_sign_in_window, test_sign_out_one_player, test_deleting_a_player_signs_them_out, test_delete_keeps_the_player_when_the_vault_fails, test_account_state_sits_in_the_card_header, test_token_field_opens_under_the_header, test_sign_in_is_disabled_while_a_window_is_open, test_an_unexpected_sign_in_error_is_logged_and_sign_in_works_again, test_sign_in_window_token_refused, test_sign_in_window_with_tcg_plus_down, test_sign_in_window_finished_after_the_app_closed_is_logged, test_a_second_sign_in_while_one_window_is_open_does_nothing, test_sign_in_window_without_the_app_position, test_an_empty_token_does_nothing, test_a_token_with_tcg_plus_down, test_closing_the_token_field, test_sign_out_with_the_vault_locked_says_so, test_players_tab_with_the_vault_locked_says_so, test_the_sign_in_window_is_dressed_in_the_current_themes_colours_and_words, test_a_signed_in_account_is_named_when_tcg_plus_gives_a_name_and_not_otherwise, test_a_token_being_typed_survives_another_players_sign_in, test_a_token_field_closed_and_opened_again_starts_empty | ui/players | U3 | phase 3 split |
| tests/ui/test_store_entry.py::test_registered_filter_lists_signed_in_players_only, test_registered_filter_is_greyed_out_with_nobody_signed_in, test_registered_filter_keeps_one_players_events, test_registered_filter_anyone, test_registered_filter_counts_unknown_as_not_registered, test_registered_filter_combines_with_search_and_types, test_cancelling_while_filtered_removes_the_card, test_registered_filter_is_remembered_and_falls_back_when_signed_out, test_registered_filter_empty_state_text, test_store_page_ignores_the_registered_filter | ui/stores | U5 | phase 3 split |
| tests/ui/test_store_entry.py::test_the_map_panel_registers_too | ui/map | U6 | phase 3 split |
| tests/ui/test_stores.py::test_settings_store_event_type_chips_sit_with_the_other_alert_settings, test_settings_store_event_type_chips_toggle_alerts, test_settings_section_saves_radii_and_lists_favourites, test_a_new_radius_in_settings_is_the_stores_tabs_again, test_settings_switches_save | ui/settings | U4 | phase 3 split |
| tests/ui/test_stores.py::test_every_store_alert_kind_has_an_icon | ui/alerts | U7 | phase 3 split |
| tests/ui/test_themes.py::test_no_surface_is_darker_than_the_page_in_dark_themes, test_card_text_buttons_use_the_text_colour_with_an_accent_icon, test_disabled_text_buttons_are_dimmed, test_other_button_kinds_keep_materials_own_disabled_look | ui/shared | U0 | phase 3 split |
| tests/ui/test_types_players_prizes.py::test_chip_filter_all_none_and_back, test_chip_filter_ignores_saved_options_that_no_longer_exist | ui/shared | U0 | phase 3 split |
| tests/ui/test_types_players_prizes.py::test_a_prize_panel_with_every_picture_claimed_has_no_more_pictures_section | ui/shared | U1 | phase 3 split |
| tests/ui/test_types_players_prizes.py::test_settings_tournament_type_chips_choose_what_alerts | ui/settings | U4 | phase 3 split |
| tests/ui/test_types_players_prizes.py::test_map_type_chips_filter_pins, test_map_panel_register_shows_players, test_map_panel_prize_pictures_enlarge_in_place, test_shared_pin_names_every_type_there | ui/map | U6 | phase 3 split |
| tests/ui/test_types_players_prizes.py::test_tournaments_type_chips_filter_and_are_remembered, test_card_prizes_enlarge_the_picture_in_place, test_an_enlarged_picture_gets_small_again_by_its_close_button_or_a_click, test_a_single_enlarged_picture_has_no_navigation, test_register_shows_saved_players_to_copy, test_register_without_players_points_to_the_players_tab, test_saved_prize_pictures_show_from_disk_and_still_open_online, test_register_offers_the_full_phone_with_its_dialling_code | ui/tournaments | U7 | phase 3 split |
| tests/ui/test_types_players_prizes.py::test_background_refresh_leaves_the_players_tab_alone | app/bounty-board | U8 | phase 3 split |
| tests/ui/test_ui_fixes.py::test_lists_are_joined_the_way_each_language_writes_them | model/core | U0 | phase 3 split |
| tests/ui/test_ui_fixes.py::test_the_language_picker_goes_back_when_it_cannot_be_saved, test_setting_home_in_settings_searches_the_store_events_now, test_setting_home_leaves_the_search_alone_when_store_events_are_off, test_a_place_that_is_not_found_searches_nothing, test_the_diagnostics_zip_is_built_off_the_ui_with_the_button_dimmed, test_a_diagnostics_bug_is_said_in_words_and_frees_the_button | ui/settings | U4 | phase 3 split |
| tests/ui/test_ui_fixes.py::test_a_tab_filter_that_cannot_be_saved_is_shown_not_raised | ui/tournaments | U7 | phase 3 split |
| tests/ui/test_ui_fixes.py::test_a_map_button_with_no_map_wired_never_opens_google_maps | app/bounty-board | U8 | phase 3 split |
| tests/ui/test_updates_view.py::test_the_header_shows_nothing_until_a_version_is_out, test_the_header_shows_the_new_version_in_the_accent_colour, test_a_skipped_version_leaves_the_header, test_an_unsigned_new_version_leaves_the_header_empty, test_clicking_the_notice_opens_settings_scrolled_to_updates, test_skipping_in_settings_hides_the_header_notice_at_once, test_a_background_check_redraws_the_open_updates_section, test_the_header_offers_install_and_starts_it, test_the_header_restarts_when_ready, test_after_a_failed_install_the_header_opens_settings_to_say_why, test_from_source_the_header_only_tells_and_opens_settings, test_a_failed_install_is_told_once_however_often_the_window_redraws, test_a_download_stopped_by_quitting_is_not_told | app/bounty-board | U8 | phase 3 split |
| tests/ui/test_views.py::test_badges_use_active_theme_colours, test_tournament_type_is_an_outlined_tag_not_a_status_colour, test_copying_to_the_clipboard_sets_it_and_says_so | ui/shared | U0 | phase 3 split |
| tests/ui/test_views.py::test_shell_navigates_and_shows_status, test_visited_tabs_stay_in_the_page_and_only_the_open_one_shows, test_hidden_tabs_are_left_out_of_page_updates, test_a_refresh_redraws_the_open_tab_unless_it_is_edited_in_place, test_the_header_says_which_background_read_is_running, test_a_background_error_shows_in_the_header_in_the_warning_colour, test_a_failed_last_check_shows_when_and_why, test_the_last_check_counts_store_events_and_notes_pages_that_failed | ui/workspace | U0 | phase 3 split |
| tests/ui/test_views.py::test_events_view_cards_and_search | ui/events | U2 | phase 3 split |
| tests/ui/test_views.py::test_map_shows_every_region_and_counts_unlocated, test_map_frames_all_pins_and_home, test_map_without_pins_has_no_camera_fit | ui/map | U6 | phase 3 split |
| tests/ui/test_views.py::test_alerts_view_lists_and_sends_test, test_alerts_entry_expands_in_place | ui/alerts | U7 | phase 3 split |
| tests/ui/test_views.py::test_regionals_list_filters_and_chips, test_regionals_distance_filter_disabled_without_home, test_regional_card_actions | ui/tournaments | U7 | phase 3 split |
| tests/ui/test_views.py::test_every_view_builds_on_an_empty_database | app/bounty-board | U8 | phase 3 split |
| tests/ui/test_views_state_and_map.py::test_page_updates_skip_hidden_tabs_and_send_their_changes_once_shown, test_shell_ignores_an_unknown_saved_tab | ui/workspace | U0 | phase 3 split |
| tests/ui/test_views_state_and_map.py::test_events_filters_are_saved_and_restored | ui/events | U2 | phase 3 split |
| tests/ui/test_views_state_and_map.py::test_settings_without_a_shell_has_no_pick_on_map, test_settings_close_to_tray_switch_saves | ui/settings | U4 | phase 3 split |
| tests/ui/test_views_state_and_map.py::test_regionals_filters_are_saved_and_restored, test_regionals_distance_filter_is_remembered_when_home_is_set, test_card_prizes_expand_in_place, test_cards_offer_no_way_to_type_a_price, test_price_badge_shows_only_a_known_price_and_where_it_came_from, test_the_all_chip_selects_every_region_then_clears_them, test_the_export_button_saves_the_listed_tournaments_and_a_card_saves_just_its_own | ui/tournaments | U7 | phase 3 split |
| tests/ui/test_views_state_and_map.py::test_settings_pick_on_map_opens_the_map_in_picking_mode, test_card_map_button_opens_the_map_tab_on_that_event, test_map_button_on_an_unlocated_venue_falls_back_to_google_maps, test_shell_restores_the_last_tab_and_saves_every_filter | app/bounty-board | U8 | phase 3 split |
| tests/desktop/test_settings.py::test_pick_on_map_opens_the_map_and_a_click_sets_home, test_a_theme_card_recolours_the_window, test_the_language_menu_relabels_the_window_and_the_tray, test_the_start_at_logon_switch_is_saved, test_the_detailed_log_switch_is_saved | app/bounty-board | U8 | needs the whole app; the click on the detailed log switch must change the log's level too (`detailed log on` in the log), which U4's page can't show |
| tests/desktop/test_stores.py::test_the_map_button_opens_the_map_tab_on_the_store | app/bounty-board | U8 | needs the whole app |
| tests/desktop/test_tournaments.py::test_the_map_button_opens_the_map_tab_on_the_venue | app/bounty-board | U8 | needs the whole app |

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
| ui/* | application/services.py | each part of the window says what it needs in a struct of its own ("Phase 3: the window") |
| ui/shell.py | ui/views/alerts.py | U0 builds the frame on any set of tabs; U8 puts this one in |
| ui/shell.py | ui/views/events.py | U0 builds the frame on any set of tabs; U8 puts this one in |
| ui/shell.py | ui/views/map.py | U0 builds the frame on any set of tabs; U8 puts this one in |
| ui/shell.py | ui/views/players.py | U0 builds the frame on any set of tabs; U8 puts this one in |
| ui/shell.py | ui/views/products.py | U0 builds the frame on any set of tabs; U8 puts this one in |
| ui/shell.py | ui/views/regionals.py | U0 builds the frame on any set of tabs; U8 puts this one in |
| ui/shell.py | ui/views/settings/__init__.py | U0 builds the frame on any set of tabs; U8 puts this one in |
| ui/shell.py | ui/views/settings/updates.py | U0 builds the frame on any set of tabs; U8 puts this one in |
| ui/shell.py | ui/views/stores.py | U0 builds the frame on any set of tabs; U8 puts this one in |
| ui/app.py | ui/views/licence.py | U8 puts it in |
| ui/app.py | ui/views/settings/updates.py | U8 puts it in |
| ui/formatting.py | application/player_alerts.py | the channel names move to `model/alerts` |
| ui/formatting.py | domain/players.py | the same |
| tests/i18n/test_translated.py | ui/formatting.py | the case that uses it is U0's (Moves) |
| tests/i18n/test_translated.py | ui/views/stores.py | the same |

<!-- generated: batches -->

## Batches (generated)

Python lines of the sources and `def test_*` functions of the tests, per batch.

| Batch | Wave | Crates | Source files | Python lines | Test files | Test functions |
|---|---|---|---|---|---|---|
| P1 | 0 | app/bounty-board, ui/shared | 3 | 506 | 2 | 36 |
| S | 1 | app/bounty-board, platform/http | 5 | 223 | 6 | 45 |
| A0 | 2 | model/core, model/settings | 25 | 2,175 | 15 | 127 |
| A1 | 3 | model/licence, platform/clavren, platform/vault | 9 | 1,239 | 7 | 112 |
| A2 | 3 | model/events, model/products, platform/official-site, platform/pictures | 18 | 1,980 | 18 | 216 |
| A3 | 3 | model/stores, platform/geocode, platform/tcg-plus | 12 | 1,064 | 9 | 118 |
| A4 | 4 | model/alerts, model/players, platform/notify | 16 | 1,781 | 14 | 181 |
| B2 | 4 | model/update, platform/releases, platform/windows, tools/release | 18 | 1,898 | 12 | 229 |
| B3 | 4 | model/map, platform/map-tiles | 2 | 311 | 3 | 35 |
| B1 | 5 | model/entries, platform/sign-in, platform/tcg-plus | 14 | 3,153 | 15 | 325 |
| C1 | 6 | platform/database | 19 | 2,654 | 5 | 110 |
| C2 | 6 | model/check | 8 | 1,583 | 15 | 218 |
| U0 | 7 | app/bounty-board, model/alerts, model/check, model/core, model/settings, ui/shared, ui/workspace | 21 | 2,274 | 32 | 139 |
| U1 | 8 | model/entries, model/stores, ui/shared | 8 | 1,714 | 10 | 96 |
| U2 | 8 | model/check, ui/events, ui/products | 3 | 911 | 8 | 71 |
| U3 | 8 | model/players, ui/players | 5 | 1,272 | 6 | 87 |
| U4 | 8 | model/licence, model/settings, model/update, ui/licence, ui/settings | 8 | 1,385 | 14 | 126 |
| U5 | 9 | model/check, ui/stores | 2 | 616 | 6 | 55 |
| U6 | 9 | model/map, ui/map | 2 | 1,073 | 13 | 99 |
| U7 | 9 | model/alerts, model/events, ui/alerts, ui/tournaments | 4 | 703 | 15 | 75 |
| U8 | 10 | app/bounty-board, ui/workspace | 0 | 0 | 26 | 108 |
| P4 | 11 | app/bounty-board, tools/release | 0 | 0 | 12 | 139 |
| H | 12 | app/bounty-board, tools/release | 0 | 0 | 0 | 0 |

### P1
Sources: `adapters/windows/single_instance.py` (140), `adapters/windows/startup_error.py` (29), `ui/themes.py` (337).

Tests: `i18n/test_i18n.py` (22), `ui/test_themes.py` (14).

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

Tests: `adapters/official_site/test_live_site.py` (5), `adapters/official_site/test_parser.py` (27), `adapters/official_site/test_parser_links_and_prizes.py` (8), `adapters/official_site/test_products.py` (22), `adapters/official_site/test_source.py` (14), `adapters/test_html_text.py` (3), `adapters/test_picture_files.py` (13), `adapters/test_picture_files_concurrency.py` (3), `adapters/test_ticket_pages.py` (22), `adapters/test_ticket_pages_resilience.py` (7), `application/test_prize_pictures.py` (9), `application/test_ticket_prices.py` (7), `domain/test_calendar.py` (13), `domain/test_phone_countries.py` (16), `domain/test_prizes.py` (9), `domain/test_products.py` (18), `domain/test_registration.py` (13), `domain/test_world_regions.py` (7).

### A3
Sources: `adapters/nominatim/__init__.py` (6), `adapters/nominatim/geocoder.py` (100), `adapters/tcg_plus/__init__.py` (6), `adapters/tcg_plus/details.py` (233), `adapters/tcg_plus/parser.py` (151), `adapters/tcg_plus/source.py` (67), `application/geocode_venues.py` (85), `application/ports/geocoding.py` (20), `application/ports/store_events.py` (31), `application/store_event_details.py` (94), `domain/store_event_details.py` (83), `domain/store_events.py` (188).

Tests: `adapters/tcg_plus/test_details.py` (35), `adapters/tcg_plus/test_live_details.py` (1), `adapters/tcg_plus/test_robustness.py` (8), `adapters/tcg_plus/test_tcg_plus.py` (13), `adapters/test_nominatim.py` (10), `adapters/test_nominatim_privacy.py` (5), `application/test_store_event_details.py` (9), `domain/test_store_event_details.py` (3), `domain/test_store_events.py` (34).

### A4
Sources: `adapters/notifiers/__init__.py` (6), `adapters/notifiers/email_smtp.py` (84), `adapters/notifiers/photos.py` (82), `adapters/notifiers/telegram.py` (174), `adapters/notifiers/toast.py` (125), `application/alert_pictures.py` (36), `application/alert_policy.py` (80), `application/batches.py` (60), `application/dispatch.py` (148), `application/notification_setup.py` (55), `application/player_alerts.py` (171), `application/players.py` (79), `application/ports/notify.py` (59), `application/timed_alerts.py` (116), `domain/alerts.py` (337), `domain/players.py` (169).

Tests: `adapters/notifiers/test_notifiers.py` (40), `adapters/notifiers/test_photos.py` (6), `adapters/notifiers/test_photos_errors.py` (5), `adapters/notifiers/test_telegram_updates.py` (3), `adapters/notifiers/test_toast.py` (4), `adapters/notifiers/test_toast_safety.py` (9), `application/test_alert_pictures.py` (3), `application/test_alert_policy.py` (8), `application/test_dispatch.py` (14), `application/test_player_alerts.py` (21), `application/test_players.py` (12), `application/test_timed_alerts.py` (10), `domain/test_alerts.py` (28), `domain/test_players.py` (18).

### B2
Sources: `adapters/app_version.py` (37), `adapters/github_releases.py` (74), `adapters/release_signing.py` (68), `adapters/system_locale.py` (42), `adapters/update_download.py` (214), `adapters/windows/__init__.py` (6), `adapters/windows/autostart.py` (75), `adapters/windows/browsers.py` (109), `adapters/windows/icon.py` (110), `adapters/windows/installed.py` (92), `adapters/windows/packaged.py` (96), `adapters/windows/self_launch.py` (26), `adapters/windows/socket_close.py` (71), `adapters/windows/tray.py` (52), `adapters/windows/update_install.py` (255), `application/ports/updates.py` (101), `application/updates.py` (380), `domain/updates.py` (90).

Tests: `adapters/test_app_version.py` (5), `adapters/test_github_releases.py` (15), `adapters/test_release_signing.py` (13), `adapters/test_update_download.py` (35), `adapters/windows/test_installed.py` (12), `adapters/windows/test_packaged.py` (12), `adapters/windows/test_socket_close.py` (12), `adapters/windows/test_update_install.py` (28), `adapters/windows/test_windows.py` (34), `application/test_updates.py` (43), `domain/test_updates.py` (14), `i18n/test_translated.py` (6).

### B3
Sources: `ui/views/map_clusters.py` (206), `ui/views/map_dots.py` (105).

Tests: `ui/test_map_clusters.py` (26), `ui/test_map_dots.py` (6), `ui/test_map_fixes.py` (3).

### B1
Sources: `adapters/page_window.py` (180), `adapters/tcg_plus/account.py` (457), `adapters/tcg_plus/refusals.py` (159), `adapters/tcg_plus/sign_in_window.py` (526), `adapters/windows/window_process.py` (179), `application/auto_entries.py` (193), `application/auto_entry_rules.py` (219), `application/auto_entry_timer.py` (291), `application/entry_text.py` (35), `application/ports/store_entries.py` (98), `application/store_entries.py` (437), `domain/auto_entries.py` (100), `domain/auto_entry_rules.py` (100), `domain/store_entries.py` (179).

Tests: `adapters/tcg_plus/test_account.py` (69), `adapters/tcg_plus/test_refusals.py` (16), `adapters/tcg_plus/test_sign_in_window.py` (50), `adapters/test_live_page_window.py` (2), `adapters/test_page_window.py` (16), `adapters/windows/process_fakes.py` (0), `adapters/windows/test_window_process.py` (24), `application/auto_entry_world.py` (0), `application/test_auto_entries.py` (8), `application/test_auto_entry_rules.py` (13), `application/test_auto_entry_timer.py` (20), `application/test_store_entries.py` (74), `domain/test_auto_entries.py` (6), `domain/test_auto_entry_rules.py` (14), `domain/test_store_entries.py` (13).

### C1
Sources: `adapters/sqlite/__init__.py` (6), `adapters/sqlite/db.py` (160), `adapters/sqlite/migrations/` (983), `adapters/sqlite/repositories/__init__.py` (6), `adapters/sqlite/repositories/attendance.py` (35), `adapters/sqlite/repositories/auto_entries.py` (39), `adapters/sqlite/repositories/auto_entry_rules.py` (82), `adapters/sqlite/repositories/events.py` (161), `adapters/sqlite/repositories/notifications.py` (98), `adapters/sqlite/repositories/players.py` (60), `adapters/sqlite/repositories/prices.py` (37), `adapters/sqlite/repositories/prizes.py` (77), `adapters/sqlite/repositories/products.py` (123), `adapters/sqlite/repositories/runs.py` (54), `adapters/sqlite/repositories/stats.py` (32), `adapters/sqlite/repositories/store_events.py` (163), `adapters/sqlite/repositories/venues.py` (43), `adapters/sqlite/tables.py` (418), `adapters/sqlite/unit_of_work.py` (77).

Tests: `adapters/sqlite/test_auto_entry_rule_store.py` (8), `adapters/sqlite/test_auto_entry_store.py` (5), `adapters/sqlite/test_defects.py` (13), `adapters/sqlite/test_migrations.py` (20), `adapters/sqlite/test_repositories.py` (64).

### C2
Sources: `application/board.py` (248), `application/board_filters.py` (81), `application/check_site.py` (334), `application/diagnostics.py` (128), `application/product_pictures.py` (28), `application/products.py` (185), `application/scheduler.py` (356), `application/store_events.py` (223).

Tests: `application/test_board.py` (11), `application/test_check_site.py` (42), `application/test_diagnostics.py` (8), `application/test_prize_pictures.py` (1), `application/test_product_pictures.py` (6), `application/test_products.py` (26), `application/test_scheduler_licence.py` (5), `application/test_scheduler_robustness.py` (21), `application/test_services_misc.py` (40), `application/test_store_entries.py` (2), `application/test_store_events.py` (40), `application/test_tournament_types.py` (5), `conftest.py` (0), `fakes.py` (0), `i18n/test_translated.py` (11).

### U0
Sources: `application/services.py` (62), `ui/__init__.py` (6), `ui/app.py` (348), `ui/background.py` (92), `ui/flags.py` (31), `ui/formatting.py` (148), `ui/loader.py` (67), `ui/monitors.py` (103), `ui/picture_stage.py` (168), `ui/shell.py` (339), `ui/toolkit.py` (265), `ui/views/__init__.py` (6), `ui/views/card_cache.py` (38), `ui/views/check_menu.py` (119), `ui/views/chip_filter.py` (33), `ui/views/list_controls.py` (66), `ui/views/option_filter.py` (62), `ui/views/player_filter.py` (52), `ui/views/settings/fields.py` (170), `ui/views/telegram_chat.py` (64), `ui/views/test_result.py` (35).

Tests: `desktop/app_data.py` (0), `desktop/baseline.py` (0), `desktop/board.py` (0), `desktop/conftest.py` (0), `desktop/harness.py` (0), `desktop/remote.py` (0), `desktop/window.py` (0), `desktop/world.py` (0), `i18n/test_translated.py` (2), `ui/conftest.py` (0), `ui/test_accessibility_guards.py` (3), `ui/test_app.py` (31), `ui/test_background_work.py` (8), `ui/test_browser.py` (4), `ui/test_delivery_labels.py` (10), `ui/test_flags.py` (2), `ui/test_formatting.py` (7), `ui/test_language.py` (4), `ui/test_list_controls.py` (3), `ui/test_loader.py` (5), `ui/test_map_stores.py` (1), `ui/test_picture_stage.py` (9), `ui/test_player_filter.py` (6), `ui/test_products.py` (2), `ui/test_remembered_open_state.py` (6), `ui/test_save_failures_and_log_privacy.py` (3), `ui/test_settings_sections.py` (1), `ui/test_themes.py` (4), `ui/test_types_players_prizes.py` (2), `ui/test_ui_fixes.py` (13), `ui/test_views.py` (11), `ui/test_views_state_and_map.py` (2).

### U1
Sources: `ui/views/entry_chips.py` (94), `ui/views/entry_habits.py` (85), `ui/views/entry_questionnaire.py` (154), `ui/views/event_bits.py` (284), `ui/views/store_bits.py` (85), `ui/views/store_details.py` (416), `ui/views/store_entry.py` (483), `ui/views/tournament_panels.py` (113).

Tests: `desktop/test_entry_refusals.py` (1), `desktop/test_store_entry.py` (3), `ui/test_auto_entry_rules_view.py` (1), `ui/test_background_work.py` (1), `ui/test_remembered_open_state.py` (1), `ui/test_store_details.py` (29), `ui/test_store_entry.py` (48), `ui/test_store_entry_arming.py` (5), `ui/test_tournament_panels.py` (6), `ui/test_types_players_prizes.py` (1).

### U2
Sources: `ui/views/events.py` (208), `ui/views/product_page.py` (264), `ui/views/products.py` (439).

Tests: `desktop/test_events.py` (4), `desktop/test_products.py` (8), `ui/test_background_work.py` (1), `ui/test_events.py` (8), `ui/test_products.py` (47), `ui/test_remembered_open_state.py` (1), `ui/test_views.py` (1), `ui/test_views_state_and_map.py` (1).

### U3
Sources: `ui/views/auto_entry_rules.py` (170), `ui/views/phone_country.py` (170), `ui/views/player_account.py` (295), `ui/views/player_alerts_row.py` (195), `ui/views/players.py` (442).

Tests: `desktop/test_country_picker.py` (5), `desktop/test_players.py` (4), `ui/test_auto_entry_rules_view.py` (7), `ui/test_background_work.py` (9), `ui/test_store_entry.py` (30), `ui/test_types_players_prizes.py` (32).

### U4
Sources: `ui/views/licence.py` (198), `ui/views/settings/__init__.py` (76), `ui/views/settings/appearance.py` (113), `ui/views/settings/channels.py` (143), `ui/views/settings/following.py` (193), `ui/views/settings/place_system.py` (268), `ui/views/settings/stores.py` (115), `ui/views/settings/updates.py` (279).

Tests: `desktop/test_settings.py` (4), `ui/test_background_work.py` (4), `ui/test_browser.py` (3), `ui/test_language.py` (2), `ui/test_licence_view.py` (22), `ui/test_remembered_open_state.py` (1), `ui/test_save_failures_and_log_privacy.py` (2), `ui/test_settings_sections.py` (23), `ui/test_stores.py` (5), `ui/test_types_players_prizes.py` (1), `ui/test_ui_fixes.py` (6), `ui/test_updates_view.py` (39), `ui/test_views.py` (12), `ui/test_views_state_and_map.py` (2).

### U5
Sources: `ui/views/radius_filter.py` (97), `ui/views/stores.py` (519).

Tests: `desktop/test_stores.py` (6), `ui/test_remembered_open_state.py` (1), `ui/test_save_failures_and_log_privacy.py` (2), `ui/test_store_details.py` (5), `ui/test_store_entry.py` (10), `ui/test_stores.py` (31).

### U6
Sources: `ui/views/map.py` (939), `ui/views/map_stores.py` (134).

Tests: `desktop/test_map.py` (6), `ui/test_accessibility_guards.py` (1), `ui/test_going.py` (1), `ui/test_map_dots.py` (3), `ui/test_map_fixes.py` (21), `ui/test_map_stores.py` (14), `ui/test_remembered_open_state.py` (4), `ui/test_save_failures_and_log_privacy.py` (5), `ui/test_store_details.py` (2), `ui/test_store_entry.py` (1), `ui/test_types_players_prizes.py` (4), `ui/test_views.py` (3), `ui/test_views_state_and_map.py` (34).

### U7
Sources: `ui/calendar_export.py` (61), `ui/views/alerts.py` (207), `ui/views/regional_card.py` (148), `ui/views/regionals.py` (287).

Tests: `desktop/test_alerts.py` (2), `desktop/test_tournaments.py` (5), `ui/test_alerts_view.py` (9), `ui/test_background_work.py` (1), `ui/test_calendar_export.py` (6), `ui/test_delivery_labels.py` (2), `ui/test_going.py` (9), `ui/test_loader.py` (3), `ui/test_regional_card.py` (10), `ui/test_remembered_open_state.py` (6), `ui/test_stores.py` (1), `ui/test_types_players_prizes.py` (8), `ui/test_ui_fixes.py` (1), `ui/test_views.py` (5), `ui/test_views_state_and_map.py` (7).

### U8
Sources: none.

Tests: `desktop/real_input.py` (0), `desktop/test_auto_entry.py` (1), `desktop/test_auto_entry_rules.py` (1), `desktop/test_licence.py` (3), `desktop/test_persistence.py` (3), `desktop/test_real_input.py` (3), `desktop/test_settings.py` (5), `desktop/test_shell.py` (7), `desktop/test_stores.py` (1), `desktop/test_tournaments.py` (1), `desktop/test_tray.py` (8), `desktop/test_update_install.py` (4), `desktop/test_update_unsigned.py` (1), `desktop/test_updates.py` (6), `desktop/tray.py` (0), `test_update_world.py` (2), `ui/test_app.py` (28), `ui/test_licence_view.py` (10), `ui/test_map_stores.py` (2), `ui/test_products.py` (1), `ui/test_store_details.py` (1), `ui/test_types_players_prizes.py` (1), `ui/test_ui_fixes.py` (1), `ui/test_updates_view.py` (13), `ui/test_views.py` (1), `ui/test_views_state_and_map.py` (4).

### P4
Sources: none.

Tests: `adapters/windows/test_single_instance_robustness.py` (5), `adapters/windows/test_startup_error.py` (2), `bootstrap/test_container.py` (18), `bootstrap/test_crash_hooks.py` (8), `bootstrap/test_logging_setup.py` (16), `bootstrap/test_paths.py` (5), `bootstrap/test_run_header.py` (10), `i18n/test_translated.py` (1), `test_build_windows.py` (32), `test_bundled_python.py` (2), `test_installer.py` (9), `test_main.py` (31).

### H
Sources: none.

Tests: none.

<!-- end generated -->
