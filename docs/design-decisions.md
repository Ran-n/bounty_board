<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.829004
+ Revised: 	2026/12/27 12:27:42.961512
-->

# Design decisions

[README](../README.md) · [User guide](user-guide.md) · [Development](development.md) · [Architecture](architecture.md) · **Design decisions**

Where the Rust rewrite departs from the usual project layout or from the plan's first wording
([`rust-rewrite.md`](rust-rewrite.md)), and why. One entry per decision, newest last.

## Crates in group folders (2026-12-15)

The approved Rust + gpui skeleton puts crates in `crates/{app,model,ui,platform,tools}/<crate>`. Bounty Board
keeps it, with a workspace `members = ["crates/*/*"]`, so a crate's group is its folder: the dependency direction
(see "Dependency direction" below) can be read from
the paths.

## The Python app stays on the branch until 1.0 (2026-12-15)

*Done: it left `main` after 1.0.0, see "The Python app leaves main" (2026-12-23).*

`src/`, `tests/` and `pyproject.toml` stay on `rust` until the parity sign-off. The differential goldens
(`scripts/rust_goldens.py`), the ported-test report (`scripts/rust_port.py`), the byte-for-byte locale check and
the bridge test all read the Python app; they are removed with it when `rust` merges as 1.0.0.

## Locale files copied, checked byte for byte (2026-12-15)

*The byte-for-byte check went with the Python app (2026-12-23); the catalogs are the app's own now.*

`crates/model/i18n/locales/*.json` are copies of `src/bounty_board/i18n/locales/*.json`, embedded with
`include_str!`. A test fails when a copy differs from the Python file while that exists, and `.gitattributes`
keeps both from line-ending conversion. Copies (rather than including the Python files) keep the crate whole
once the Python app is gone.

## Logs, single instance and data folder as the Python app (2026-12-15)

An updated copy opens the 0.x user's data as it is, and both versions may meet on one computer (a run from source
beside the installed app). So the Rust app keeps the Python app's data folder (`%LOCALAPPDATA%\bounty_board`,
`BOUNTY_BOARD_HOME`), log folder, file names, rotation (5 MB, 3 old files) and line format (with the home folder
written as `~`), `LOG_LEVEL`, the instance lock protocol (`instance.lock`, `instance.port`, `show\n`), the
installer's mutex (`BountyBoard.Running`) and the `--minimized` option the start-at-logon entry runs. Checked by
hand on 2026-12-15 against the Python `SingleInstance`: each copy refuses to start while the other holds the lock
(Python locks one byte, Rust the whole file; the ranges overlap), and each one's `show` reaches the other. Phase
4's bridge test checks it on every build. Log targets
are `bounty_board::…`, written with dots like the Python loggers' names.

## Ten themes, not twelve (2026-12-15)

The plan said "the 12 themes"; the Python app has 10 (`ui/themes.py`), with 14 palettes. The Rust catalogue has
the same 10, generated from the Python file, and a golden keeps every colour, tint and badge colour equal.

## Rendered baselines per display scale (2026-12-15)

The same window has other pixels at another scale, so a baseline's name carries the DPI it was captured at
(`…@96dpi.png`). A run at a scale with no baseline writes one and fails until it is reviewed.

Amended 2026-12-19: baselines exist at 100 % scale (96 dpi) only. The user dropped every other scale that day, so none
is captured, reviewed or kept for 125 %, 150 % or 200 %; the DPI stays in the name.

## CI on GitHub and GitLab only (2026-12-15)

The plan listed Codeberg CI too; Codeberg's hosted runners stop a job after at most 10 minutes and are meant for
free/libre projects, so Codeberg Actions stay off (the user's standing choice, 2026-11-15). GitHub's Windows job
runs everything; GitLab's Linux runners can't build the window, so they lint and test the crates that need none.

Amended 2026-12-23: the checks run on the PC before every push to `main`, where the caches are warm, and GitHub runs them
only for pull requests, `ci/**` branches and by hand; a release only builds, and tests what it built. GitLab runs nothing: its pipeline repeated the lint, and
its free minutes (400 a month for the whole account) ran out in December 2026.

## Formatting at rustfmt's defaults (2026-12-15)

As Orin: no `rustfmt.toml`, so lines wrap at 100. The 0.x Python code's 120 was ruff's setting (branch `python`).

## Controls arrive with the first tab, not the scaffold (2026-12-15)

The plan's phase 1 lists "`ui/shared` theme and controls from Orin". Phase 1 built the theme only. Orin's
controls are tied to Orin's own crates and theme, and with no screen to use them yet their API would be guessed.
They are ported as the **first step of phase 3**, before the tab builders start: button and press handling,
checkbox, text input (a named risk), menu, scrolling and the keymap, each with dark and light rendered baselines
of a controls page. Until then phase 1 is "built, controls deferred", not done.

## A console in development builds only (2026-12-15)

A release build is a windowless program (`windows_subsystem = "windows"`), so no console ever opens. A development
build keeps its console, as the Python app run from source does: its log shows in the terminal and Ctrl+C, Ctrl+Break
and the console closing reach the shutdown steps (`console.rs`). In a release build, sign-out and shutdown reach the
window instead (`session_end`).

## Dependency direction: ports in the model, adapters in the platform (2026-12-15)

The plan's first wording let `model/` use `platform/` (and `ui/` use `platform/`), as Orin's tree does. Bounty Board
turns it around, as the user's approved Rust + axum and Rust + Dioxus trees already do:

- `app/` → everything: it is the composition root that wires each port to its adapter.
- `ui/` → `model/`, gpui and `ui/shared`; inside `ui/`, a part of the window uses `ui/shared` and never another
  part, and only `ui/workspace` knows the parts.
- `platform/` → `model/`, other `platform/` crates (every reader builds on `platform/http`), the OS and
  third-party crates.
- `model/` → other `model/` crates only: never `platform/`, gpui or `ui/`, and no I/O or framework crate (ureq,
  rusqlite, wry, the Windows crates…).
- `tools/` → `model/`, `platform/`.

Ports (repositories, site sources, notifiers, the clock, the vault…) are traits in the model crates; `platform/`
implements them. The model is tested on fakes, and the Python app's hexagonal layers (`domain`, `application`
with its `ports`, `adapters`) map onto it one to one. `crates/app/bounty-board/tests/component_boundaries.rs`
enforces it, with each rule shown catching a made-up violation.

## Phase 2's crates and waves (2026-12-15)

[`rust-port-map.md`](rust-port-map.md) places every Python file; the Python imports, checked by
`scripts/rust_port_map_check.py`, changed the plan's rows in three ways:

- **Four crates the plan didn't name.** `model/core` holds what every other crate imports (dates, places, the
  tournament types and their diff, prices, store event kinds, the clock, the fan-out, the failure kinds, the
  transaction port); without it A1–A4 could not be built side by side. `model/map` holds the map's pure layout
  (`map_clusters.py`, the sizes of `map_dots.py`) rather than `model/stores`, so the map's builder owns its
  crate. `platform/pictures` downloads and keeps pictures for prizes, products and alerts alike, and
  `platform/releases` reads the GitHub and GitLab feeds and downloads releases: both use HTTP, so neither can
  sit in a model crate.
- **A foundation batch first.** A0 builds `model/core` and `model/settings` (the settings are imported by 25
  modules in every batch) before A1–A3.
- **Alerts after events, products and stores.** `domain/alerts.py` builds the product and store event alerts,
  and the dispatcher needs `domain/players.py`, so A4 (alerts, players, notify) runs in the wave after A1–A3,
  beside B2 and B3, which need nothing of it; B1 (entries) follows A4, and C1 and C2 run side by side.

The application's check use cases (`store_events.py`, `products.py`, the board) raise alerts, so they live in
`model/check` with the scheduler rather than beside their domain rules.

## The HTTP route follows the proxy variables, as the Python app (2026-12-15)

`platform/http` starts with `Route::Environment`: like the Python app's `httpx.Client()` (httpx's `trust_env`), it
goes through the proxy `ALL_PROXY`, `HTTPS_PROXY` or `HTTP_PROXY` names, honours `NO_PROXY`, and connects directly
when none is set. A user who runs Tor or a proxy keeps working after the update. `Route::Direct` (ignore the
variables) and `Route::Proxy` (one address, e.g. `socks5h://127.0.0.1:9050`) stay for callers that need them.
Decided without the user, who asked on 2026-12-15 that the rewrite run on its own: parity is the plan's rule.

## Wrongly typed settings fall back to their default (2026-12-15)

`model/settings` reads a `settings.json` value of the wrong type (`"theme": 5`, `"smtp_port": null`, `NaN` where
no float goes) as that setting's default, keeps every other setting, and logs a warning that names the field
(`settings file: the field /email/smtp_port holds null, a value of the wrong type; using its default`). The Python
app kept the value as it was, and it broke later uses far from the file (the window, for a wrong theme); a Rust
field can't hold it anyway, and a default is safer. A part that should be an object and isn't still makes the
file unreadable, as in the Python app.

## The vault calls the Credential Manager directly (2026-12-15)

The plan named the `keyring` crate. keyring-rs names its entries `<user>.<service>` and can't write python-keyring's
layout (the target `bounty_board` holding the newest entry, the one before it moved to `<name>@bounty_board`) in one
write, so 0.x secrets and TCG+ sessions would not carry over. `platform/vault` calls `CredReadW`, `CredWriteW` and
`CredDeleteW` through `windows-sys` and copies python-keyring's `WinVaultKeyring` exactly (generic credentials,
enterprise persistence, UTF-16LE text). Checked by hand both ways against the Python library on a scratch service:
each reads what the other wrote. Calls are serialized in the process: parallel writes were seen to be lost.

## Licence times past what Python's datetime holds (2026-12-15)

Two cases where the Python licence code fails on a time outside its years 1 to 9999 are kept as they were in
`model/licence` rather than copied:

- A signed `lic_exp` or `exp` outside those years: Python's `from_timestamp` raises in `Licence.status()` (and on an
  expiry refusal), so every status check — the window, the auto-entry gate, the checker's start — would fail on
  every launch until the token changed. The port holds such a time at jiff's first or last moment and reports the
  licence by it. Only a server holding the signing key could send one.
- A saved time without an offset: Python loads it and fails on the first `status()` (comparing it with an aware
  time). The port takes it as UTC and carries on, the same failure on every launch otherwise.

Ported as Python behaves instead: a clock offset that takes the server time outside years 1 to 9999 counts as
none, and a next check past the last moment fails as an unexpected error the checker logs and retries after the
longest backoff. jiff's last moment is 9999-12-30T22:00Z, about a day before Python's: a server time in that day is
held at jiff's last moment, and a last check within it is past the last moment a day sooner than in Python.

## Picture downloads are asked once, as in the Python app (2026-12-15)

The Python app downloaded a prize or product picture with a plain `client.stream`, asked once: a 429, 502, 503 or
504, a timeout or a dropped connection failed it at once, and the next background lookup tried again.
`platform/http` tries every read up to 3 times (the Python app's `http_retry`, which it used for pages), so a
request can opt out with `Request::once()`: sent once even as a read, the one try's answer or error is what comes
back. `platform/pictures`' `fetch_picture` sets it, so a picture download matches the Python app: a 503 fails it as
`HTTP 503 Service Unavailable` after one request, with no "trying again" line. Pinned by
`regression_a_picture_download_is_asked_once` and `platform/http`'s `tests/once.rs`. The geocoder sets it too, for
the same reason (Python's was a plain `httpx` get) and because Nominatim's policy allows one request a second; it
shares the app's client.

## Redirects followed as httpx follows them (2026-12-15)

The Python app asked httpx to follow redirects (`follow_redirects=True`) and failed every final answer outside 2xx
with `raise_for_status`. httpx follows only a 301, 302, 303, 307 or 308 that has a `Location`; any other answer,
a 3xx without a `Location` included, is the final answer, named by its status (`HTTP 302 Found`). ureq follows
every 3xx but a 304 and fails one without a `Location` as a request, which `platform/http` could only give as its
catch-all `Request: the request failed`. So `platform/http` follows redirects itself, one hop at a time, with
httpx's rules (`REDIRECT_STATUSES`; a 302 and a 303 become a GET, a POST answered with a 301 too, a 307 and a 308
keep the method and body; at most `MAX_REDIRECTS`, one more fails the request), and hands back any other answer
with its status. Ticket pages (`ticket page <url> unavailable: HTTP 302 Found`), picture downloads and the official
site's pages word it as the Python app did; `Client::fetch_text` now fails every final answer outside 2xx
(`Response::error_unless_success`), as `raise_for_status`, where it passed a 3xx or a 304 as the page. A redirect
drops the `Authorization` and `Cookie` headers wherever it leads (ureq's rule before; httpx keeps `Authorization`
on the same origin), which no request the app follows redirects for sends. Pinned by
`regression_a_redirect_without_a_location_is_an_error`, `regression_a_redirect_without_a_location_is_no_picture`,
`regression_a_final_answer_outside_2xx_is_no_page` and `platform/http`'s `tests/redirects.rs`.

## Integers past 64 bits are held at an i64's ends (2026-12-15)

Python's integers have no limit: the Python app's `whole_number` kept any integer TCG+ wrote, `whole_number(n) ==
whole_number(str(n)) == n`. `platform/tcg-plus` reads counts and other quantities as an `i64` (the store event and
its details hold them so), and one past it is read as the nearest end, `i64::MIN` or `i64::MAX`, with a warning
(`values::clamped_int`); an identifier past it makes its event or page unreadable, since two would merge. Holding
any integer would take a big-integer type through `model/stores` and every crate that reads a count, for numbers
no TCG+ event has (a capacity or applicant count past 9.2 × 10^18). Every integer that fits is kept exactly, as a
JSON number and as text (`property_whole_number_keeps_any_integer`, over every `i64`); longer ones are pinned by
`property_whole_number_holds_integers_past_an_i64_at_its_ends` and the `goldens/extremes.json` golden.

## Odd answers in Python's words (2026-12-15)

A TCG+ or Nominatim answer that can't be read is refused in the Python app's words, which reach the stored run error
and the logs: a text that is not JSON gives `json.loads`'s own message (`Expecting value: line 1 column 1 (char
0)`, from Python 3.12's scanner walked again over the text: `model/core/src/python/json_scan.rs`), an answer that is JSON
but not an object gives Python's `TypeError` (`list indices must be integers or slices, not str`), and the geocoder
writes `{type}: {str}` (`KeyError: 'lat'`, `AttributeError: 'str' object has no attribute 'get'`). Goldens hold all
of it to Python's output (`goldens/json_errors.json`, `geocode/goldens/nominatim_answers.json`). Five cases stay
apart:

- A lone surrogate escape (`"\ud800"`) Python reads, and a Rust string can't hold it: serde_json refuses the answer
  in its own words. Nesting past serde_json's 128 levels is refused in its words too (Python reads up to about 990
  levels, then stops with a `RecursionError`). No TCG+ or Nominatim answer has either.
- The structured data of a ticket page (JSON-LD) has a reader of its own (`platform/official-site/src/json_reader.rs`),
  which reads a lone surrogate instead of refusing the page: it becomes U+FFFD, where Python keeps the surrogate. Only
  the offer's name shows the difference (`unit_a_lone_surrogate_becomes_the_replacement_character`).
- A Nominatim coordinate that is an integer too large for a float: Python's `float()` raised an `OverflowError` the
  geocoder didn't catch, out of the venue lookup and the run. Here it is `unreadable answer from Nominatim
  (OverflowError: int too large to convert to float)`, a `GeocodeError` like every other unreadable answer, so one
  odd place can't stop the venue lookups.
- An event page field `parse_event_details` can't read because it is too large (an infinite `count_applicants`, say):
  Python's `OverflowError` was not among the errors it caught, so it left the reader as itself. Here it is the
  page's layout error, `TCG+ event page: unreadable event (OverflowError('cannot convert float infinity to
  integer'))`, as every other unreadable field: the detail source reports `SourceError`s only, and the run shows the
  page as unreadable rather than stopping on it. The `goldens/json_numbers.json` pages hold Python's `repr` of it,
  which the Rust text carries.
- Bytes with an encoded surrogate (`ED A0 80`): Python's `surrogatepass` decoding reads them, a Rust string can't
  hold one, so the geocoder refuses them as a `UnicodeDecodeError`. Every other byte that is not UTF-8 is refused in
  Python's words (`'utf-8' codec can't decode byte 0xff in position 1: invalid start byte`).

## A PNG with no pixel data is refused, not raised (2026-12-15)

A PNG whose `IEND` comes before any `IDAT` makes PIL's `verify` fail with an `IndexError`, which the Python app's
`fetch_picture` didn't catch (it catches `OSError`, `ValueError`, `SyntaxError` and the bomb error): the download
failed as an unexpected error, after the other pictures were saved, on every lookup. `platform/pictures` refuses it
as `not a readable picture (IndexError)`, as any other file that isn't a picture, so a host serving one can't turn
each lookup into a reported failure. Every other verdict follows PIL's opening and `verify`, golden by golden
(`crates/platform/pictures/goldens/formats.json`, which records this one as `raises IndexError`).

## A release key pair of its own (2026-12-16, made 2026-12-20)

The Python app pins its release key (`TRUSTED_RELEASE_KEYS = {"r1": ...}` in `adapters/release_signing.py`) and
checks each zip's `.sig` (an Ed25519 signature of the `.b3`'s hash) against it. This app checks a `.minisig` in
minisign's format against `RELEASE_KEYS` (`crates/model/update/src/signature.rs`): a signing key and a backup, made
with `bounty-board-sign keygen` at the user's request. The signing key is kept GPG-encrypted in `~/.release-keys` and in
the user's KeePass, the backup in KeePass alone. The README publishes both public halves, held to the code by a test.
`r1` is not reused for the `.minisig`: it stays the key of the bridge files only (`tools/release`'s `BRIDGE_KEYS`), so
the 0.x copies keep updating while it is retired. Debug builds take a test key from `BOUNTY_BOARD_UPDATE_KEY`.

## An answer is read up to 16 MiB (2026-12-15)

`platform/http` stops reading an answer past 16 MiB (`DEFAULT_LIMIT`) and reports a failed request; Python read whatever
a server sent, into memory. Every page and API answer the app reads is far smaller. A request can set its own limit:
map tiles use a smaller one, and pictures and update files are bounded by their own readers.

## Connection faults of the alert channels named in Rust's words (2026-12-16)

The Python app logged the type of the exception that kept an email or a Telegram message from going (`email
delivery failed: SSLCertVerificationError`, `telegram sendMessage failed: ConnectError`), never its text, which can
quote the addresses or the bot token. `platform/notify` tells the same faults apart, but names those that have no
Python counterpart in its own words. SMTP (`crates/platform/notify/src/email/unreachable.rs`) keeps Python's names
for a refused certificate (`SSLCertVerificationError`), another TLS fault (`SSLError`), a failed name lookup
(`gaierror`, the name now looked up before connecting so the two are told apart), a refused connection
(`ConnectionRefusedError`) and a refusing greeting (`SmtpConnectError 421`); any other fault of the connection is
`OSError` and the system's kind (`OSError ConnectionReset`), as Rust has no `OSError` subclasses. Telegram logs the
HTTP client's one-line reason (`Io: ConnectionRefused`, `Timeout: global`, `HostNotFound: …`), which by
construction holds no address. The words shown to the user are Python's.

## TCG+'s network failures named in the HTTP client's words (2026-12-16)

The Python TCG+ account reported a request that never got an answer as `httpx`'s exception type and text
(`http_errors.one_line`: `ConnectError: …`, `ReadTimeout: …`). `platform/tcg-plus` keeps that form, the kind of
failure then its words, but in the HTTP client's own names (`platform/http`'s `one_line`): a refused connection is
`TCG+: Io: connection refused`, a timeout `TCG+: Timeout: ` and the step that ran out. There is no `httpx` here to take the names from,
and inventing Python's would name a library the app no longer uses; the message stays one line with no address or
header in it, as before (`crates/platform/tcg-plus/src/tests/account/failures.rs` pins the refused connection).

## The Python app's database taken over in place (2026-12-19)

`platform/database` opens the 0.x database file itself and takes over only Alembic revision `0015`, the last one the
Python app has. It first copies the file with `VACUUM INTO` to `<file>.0x-backup.part`, checks the copy
(`integrity_check`, revision `0015`), flushes it to the disk and renames it to `<file>.0x-backup`, so a killed start
leaves nothing that looks like a backup. A backup that is already there is kept when it passes the same check, and
replaced, with a warning in the log, when it doesn't. Then, in one checked transaction, it makes its own `schema_version` table, sets version 1 and drops
`alembic_version`. Any other revision is refused with the file untouched and the message `startup.database_older`;
a `schema_version` newer than the app is refused with `startup.database_newer`. If a later 0.x adds a migration,
`HANDOVER_REVISION`, the schema and the fixture move to it.

A unit of work is one transaction on one pooled connection, and `BEGIN IMMEDIATE` runs at the first write, as in
Python, so reading takes no write lock. The schema is BCNF with no exceptions; the notes on the tables that look like
exceptions are in `crates/platform/database/src/schema.sql`.

## Python's value forms in one module (2026-12-20)

`model/core`'s `python` module holds what several crates each had a copy of: which characters `repr` escapes (one
table, generated by Python 3.12), `repr()`/`str()` of text, floats and any JSON tree, `int()`/`float()` of a text and
of a JSON value, and `json.loads` with its words. `serde_json` became a dependency of `model/core` for it. Two copies
had cut a corner the shared one doesn't: the licence's and TCG+'s `repr` kept the characters Python doesn't count as
printable (U+200B…), now escaped as Python escapes them, and a damaged saved TCG+ account entry holding an object is
shown as Python's `str()` writes it (`{'a': 1}`). The forges' answers, Telegram's, the sign-in windows' messages, the
Credential Manager's errors and the migrations' log lines go through it too, so a forge's odd answer reads as in the
Python app (`JSONDecodeError: Expecting value: line 1 column 1 (char 0)`, `TypeError: string indices must be integers,
not 'str'`); what "Odd answers in Python's words" leaves to `serde_json` is the same for them.

## One local server for the tests of the platform (2026-12-20)

Every test that needs an HTTP service asks `platform/http`'s `testing::Server` on 127.0.0.1 (feature `test-support`).
Kept apart, because they do another job: the mail server of `platform/notify` (SMTP over TLS), the fake SOCKS5 proxy
in `platform/http`, the listeners of `platform/http/tests/route.rs` (an integration test, which can't see the crate's
test code), the fake TCG+ site of `platform/sign-in` (pages for a real WebView2), and `platform/releases`' routes by
path, a few lines on top of the shared server.

## A licence file is read as Python reads it and saved back as it was (2026-12-15)

`model/licence` loads whatever `LicenceState.from_json` loads. What Rust can't hold as Python did is held nearby, and a
field nobody changed is written back as the file had it (`state_json.rs`, `WrittenForms`): a text field with another
kind of value is held as Python's `str()` of it, a time without an offset as UTC (see "Licence times" above), and a
whole number past 64 bits at the nearest 64-bit one, which decides the same. Lists and objects nest at most 500 deep
(Python stops near 1000); a deeper file counts as damaged, and neither app ever wrote one. A server's answer is read by the same
reader, then held as `serde_json` holds it: a lone surrogate as U+FFFD, `NaN` and the infinities as `null`, a whole
number past 64 bits as a float. Only its texts and its `Retry-After` are ever used.

## Where Python raises an unexpected exception, the licence panics (2026-12-15)

A wait the server asks for past Python's longest `timedelta`, a `Retry-After` of more than 4300 digits, and a next
check past the last moment raise an `OverflowError` or a `ValueError` nothing expects in Python. The port panics there,
each case under `# Panics` in its function's doc. The checker catches it, logs it and tries again after the longest
backoff, as Python's does. `Licence::activate` and `Licence::check` called by hand let it out, so **their caller
catches it** (`catch_unwind`) and shows it as a failure that went wrong unexpectedly: the licence screen and Settings,
wired in phases 3 and 4.

## No vault off Windows (2026-12-15)

python-keyring finds the macOS Keychain or the Secret Service elsewhere; `platform/vault` has the Credential Manager
only. Off Windows (where only the Linux CI job builds it) every use fails as python-keyring's does when it finds no
store (`NoKeyringError`), so nothing is taken for saved.

## A start the change to summer time skips (2026-12-15)

TCG+ can give a wall time that doesn't exist on the store's clock (02:30 on the last Sunday of March in Madrid).
Python kept 02:30 on the event it had just read, stored the instant and read it back as 03:30, so the next check
reported the start as changed. The port reads 03:30, an hour later than written, from the first sight on: the same
instant, and no false change (`golden_starts_a_clock_change_skips`).

## Overflows are errors, not exceptions that stop the run (2026-12-15)

Where Python let an `OverflowError` out of a reader (a TCG+ count that is infinite, an identifier or a time too large,
a coordinate too large for a float), the port gives the reader's own error (`Unreadable::Overflow`): the event is
skipped or the page reported as unreadable, and the run goes on. The cases are under "Integers past 64 bits" and "Odd
answers in Python's words".

## The settings file to the byte (2026-12-15)

`settings.json` goes back and forth between a 0.x copy and this one, so it is written as Python's text mode writes
it: CRLF line endings on Windows, no newline at the end, floats in Python's `repr`. A window size remembers its form
(`WindowSize`: `1180` as a default or a file gave it, `1400.0` as the window sets it) and is written back in it, though
both compare equal. A plain `f64` and `\n` would have rewritten every user's file for nothing.

## A panic in a fan-out is kept as a bug (2026-12-15)

Python's fan-out kept any exception with its item. Here an item ends with a value, the work's own error
(`Failure::Error`) or, when the work panicked, `Failure::Bug` with the panic's words: the other items still run, the
caller tells an expected failure from a bug by its type, and `Outcome::into_result` raises a bug again on the caller's
thread, as Python's `Outcome.result()` did. This needs unwinding, so `panic = "abort"` is not set.

## Mail addresses go to the server as written (2026-12-16)

`lettre` refuses to build a message whose sender or recipient it can't parse, before any connection; Python's
`smtplib` sent what the user typed and let the mail server judge it. `platform/notify` writes the envelope and the
headers itself to do the same (`regression_an_address_lettre_would_refuse_reaches_the_server`). Only a line break in an
address is refused before connecting, as a message that can't be built (`notify.email.bad_message`), and, new here, an
SMTP port outside 1 to 65535, as a server that can't be reached.

## Updates: smaller limits and a swap of our own (2026-12-15)

- **Limits.** A download stops past 200 MiB (`MAX_DOWNLOAD`; Python allowed 1 GiB) and past 30 minutes
  (`MAX_DOWNLOAD_TIME`; Python had none, so a server trickling bytes could hold it for ever). The program is far smaller
  than the 0.x zip.
- **One program, no archive.** The download is the signed `bounty-board.exe` itself: nothing is unpacked, so no entry
  can land outside its folder.
- **The swap.** `platform/windows` moves the running program aside, copies the new one in and puts the old one back when
  any step fails, for whatever folder the installer was handed. The plan named the `self-replace` crate, which replaces
  only the running program and can't put the old one back; it is not used and not a dependency.

## Toasts through Windows itself, and one text only Python uses (2026-12-16)

Python showed its toasts through a PowerShell script; `platform/notify` calls WinRT, so there is no PowerShell to be
missing. `notify.toast.no_powershell` is therefore dead in Rust. It stays in the 7 catalogs while the Python app uses
it, since both copies must be the same bytes, and goes with the Python app when `rust` merges as 1.0.0: delete the key
from every locale then. *Done (2026-12-23): deleted from the 7 catalogs.*

## The sign-in window answers on its own pipe (2026-12-16)

Python's window process reported back on a local port any process could reach, so each message carried a secret. The
child process here answers on the stdout pipe only its parent holds: there is no port and no secret.

## Icons are shipped, not drawn (2026-12-15)

Python drew the icon at run time at any size. The Rust app ships those drawings (the `.ico`'s seven sizes, 96 px, and
the tray's 32 px) without the drawing code; a size never drawn has no icon (`None`) rather than a scaled copy. A golden
holds each to the Python drawing, pixel for pixel.

## The Tournaments tab is one crate, and the window 11 (2026-12-20)

The plan's tree lists `ui/tournaments/` and `ui/regionals/`; the Python app has one tab for both (its saved ID is
`regionals`, from before the other tournament types), so there is one crate, `ui/tournaments`. With `ui/events`,
`ui/stores`, `ui/products`, `ui/map`, `ui/players`, `ui/alerts`, `ui/settings`, `ui/licence`, `ui/shared` and
`ui/workspace` that makes 11. The cards that two tabs draw (tournaments, store events with their entries and details) are
in `ui/shared`, since a tab may not use another.

## Each tab says what it needs of the model (2026-12-20)

The Python app handed every view one bundle, `AppServices`. Here the use cases are generic over the database, which a
view must not know, so each tab has a trait of its own with the few functions it calls and a struct of `Arc`s; the tab's
crate implements the trait on the model's types, and the app only builds the struct. A tab is so built and tested
before the composition root exists, on a fake of one small trait ([`rust-port-map.md`](rust-port-map.md), "Phase 3: the
window").

## The UI tests' driver is in the shared crate, behind a feature (2026-12-20)

Phase 1 kept the desktop tests' helpers in the app crate and the cloaking in every build. Every tab crate now tests its
own page in its own cloaked window, so both halves are in `ui/shared`, behind `test-driver` and `test-harness`, which are
on only as dev-dependencies. The build for the user holds no driver and refuses `--test-driver`.

Input is posted to the window as Windows' own messages. Proven on 2026-12-20 on a cloaked window, by the state the page
answers (`crates/ui/shared/tests/driver/`): clicks, typed text with letters beyond ASCII, plain keys and wheel turns
all reach gpui's elements. Only shortcuts go through the driver (`Window::dispatch_keystroke`): gpui reads Ctrl, Shift and
Alt with `GetKeyState`, which a posted message doesn't change.

## Baselines at 100 % scale only (2026-12-20)

Replaces "Rendered baselines per display scale": the harness refuses to run at any other scale, so no run can add a
baseline of another one. Files keep `@96dpi` in their names. A capture may differ by 8 per channel anywhere and by more
in at most 60 pixels (it was 0.1 % of the window, about 970 pixels: a changed word passed).

## The composition root comes with the first batch of phase 3 (2026-12-20)

The plan put the app's wiring in phase 4. The tests that need the whole window (restarts, the tray, one tab opening
another, an update) need the use cases wired too, and every tab's builder wants to see the tab in the real window. So
`application/services.py` moves from P4 to U0: `app/bounty-board/src/composition.rs` wires the use cases on whatever
adapters it is given, and `src/demo.rs` (feature `test-driver`, so in no build for the user) gives it the demo world: the
real database and settings file in a scratch folder, and a made-up stand-in for everything outside the app, which writes
down what it was asked. Phase 4 keeps the real adapters and what goes with them, the hand-over of 0.x data, packaging and
the bridge.

Until phase 4 a run without `--test-driver` was refused before anything was written: it had no real adapters to run on,
and would only have created files in the user's own data folder (since 2026-12-21 it runs on the real ones). A driven run
is refused in the same way without a `BOUNTY_BOARD_HOME`, or with one that is the user's folder, inside it or around it.

## A driven run holds a running mark of its own (2026-12-20)

Setup and the uninstaller ask for the app to be closed while the mutex `BountyBoard.Running` exists. A UI test's run
holds `BountyBoard.Running.test-<process id>` instead: it is not the app Setup would replace, and a test left running
must not block it. The instance lock needs nothing of the kind: it is a file of the data folder, and each run has its
own.

## The window is told what to show through its settings (2026-12-20)

The driver's `show` (tab, theme, appearance, language, width) changes the settings the Settings tab would, so a later
refresh can't put the old look back, and what is on screen is what is saved. Only the appearance is forced, since it is
the system's and no setting. Input is no command of the driver: a test posts it to the window.

The driver refuses to answer a state that holds the PC's user name or profile folder, and says where in the state it is,
never what it read: a test that would put it in a log or a baseline fails instead.

## Text of a few lines ends in "…" by our own element (2026-12-20)

gpui 0.2.2's `line_clamp` leaves the last line unwrapped, so a right-aligned text is cut through a letter at its start,
and its ellipsis counts one line's width only. `ui/shared`'s `Clamped` measures the longest start that fits and cuts at a
word. Used by the header's status line; the hint holds the whole text.

## Pictures without a saved copy are read through a port (2026-12-20)

Flet loaded a picture's address by itself. gpui 0.2.2 asks the application's HTTP client for it, and has none unless it is
given one, so every such picture was a broken one. The window hands gpui a client that knows only
`core::pictures::PictureReader`: `platform/pictures` implements it with the limits, checks and route of a picture that is
kept, and the demo world draws the picture. At most 8 are read at once. A picture that failed once is tried again only as
the saved copy the next check makes, since a failure is kept until the app ends (what was read is not: "The pictures kept
decoded are held to 256 MB").

## Text that can be copied is selected one text at a time (2026-12-20)

gpui 0.2.2 has no selectable text. `ui/shared`'s `SelectableText` stands where Python said `selectable=True`, and like
Flutter's each text has a selection of its own. Flutter's menu with "Copy" under the right button is not there: Ctrl+C
copies, as in the app's fields.

## A player's detail that can't be stored stays in its field (2026-12-20)

When saving a player's field failed, Python said so in a message and put the stored value back, so what was typed was
lost. The field now keeps it, with the reason under it, like a value that was refused, and it can be saved again
unchanged (Enter, or leaving the field). A switch, a picked country and a rule go back to what is stored, as before; a
country says why under its box.

## What goes wrong on a player's card is said on the card (2026-12-20)

Python told a failed sign-in through the TCG+ window and a test alert that didn't arrive in messages. Both can name a
player ("That TCG+ account is already ana's"), and a message of a failure is written in the log. They now stand on the
card: under its header, and beside "Send test". They go with the next try, and the test's also once its addresses or
switches change. What went well is still a message, which is not logged.

## Deleting a player closes the sign-in window open for them (2026-12-20)

Python left the TCG+ window open, and signing in there kept a session of a player who was no more. The window is closed
first, then the player is signed out and deleted. A sign-in TCG+ is still checking then, from the window or a token, is
ended by the sign-out: whatever a call under way brings of a player signed out since (a session, a renewed token, the
entries) is not kept (`StoreEntries`, `Session`). One that began after the sign-out is signed out again. While a player
is being deleted nobody can sign them in.

## What the Players tab reads never undoes what it just stored (2026-12-20)

A read that was asked for before a field, a switch or a rule was stored can hold the older value. Every store is counted,
and a read that was asked for under an older count is made again instead of shown. Players are written one at a time.

## The country picker is a list at the start of its field (2026-12-20)

`ui/shared`'s dropdown, as narrow as a flag and an arrow, is laid over the start of the phone's and the country's boxes,
and the copy button over the end of each field. `TextField` has a place before its text and none after it, and a field
can't be read-only, so the country's name is drawn in a box of the tab's own. The search says "No country matches." when
it finds nothing, which Python's menu left empty.
A field that is wrong is marked over the picker too.

## A written answer to TCG+ is one line (2026-12-20)

Python's field for a written answer of an event's questionnaire grew to a few lines. The app has a one-line field only,
and TCG+'s questions ask for a name, a leader or a number. The answer is sent as it is typed, and Enter neither breaks the
line nor sends the entry: only the button enters a player.

## A neutral badge in an event's details stands out from its panel (2026-12-20)

"Registration closed" and "Finished" had the very colour of the panel they stand on, as in Python, so they read as a
piece of loose text. There a neutral badge takes the card's colour.

## Drawing the entries never waits on a player's session (2026-12-20)

In `StoreEntries` the entries already read and the players' sessions shared one lock, which a sign-in kept while it read
the vault. A card asks who is entered each time it is drawn, so the window would have frozen with it. The entries now have
a lock of their own.

## The lists of events and products stay where they were left (2026-12-20)

In Python the Products tab's list and a product's page shared one scroll, so Back could land anywhere. Each has its own now:
a page opens at its top and Back returns to where the list was left. Another filter, order or search starts the list at its
top; the same list read again stays where it is.

## A product tile shows the badges that fit (2026-12-20)

Python put a tile's badges in one line that scrolled sideways, without a bar, so nobody could tell there were more. A tile
shows as many whole badges as fit in the line, the news first; the product's page shows them all. A tile is 374 px high
instead of 360: the app's lines are a little higher than Flutter's. Event cards side by side are equally tall.

## A filter that can't be saved goes back (2026-12-20)

With a locked settings file Python filtered the events and products all the same, and forgot it at the next start. The order,
the chips and the switches now go back, with the reason, like every other control. What was typed in the search, the product
opened and the picture picked stay: they are what was asked for, saved or not.

## Why the product list could not be read is kept as an error, not as words (2026-12-20)

Python worded it when the read failed, so a change of language left it in the old one. `ProductWatch` keeps the error and
words it whenever it is asked. `Scheduler::trigger_products_check` also marks the products as being read itself, as it
does for the stores, instead of leaving that to the tab.

## A product's pictures say what they are, and show from their copies at once (2026-12-20)

Python's hint on a product's big picture said only "View bigger"; a picture's hint says what it shows, so it has both, on two
lines, like the enlarged one. The pictures of an opened page are drawn from their saved copies as soon as they are saved;
Python went on showing them from the site until the next redraw.

## Settings ends with About, and the credits have a page of their own (2026-12-20)

Python's window says nothing of the app itself. The last section of Settings names it, its version and build, its author,
Breren with its logo, its licence, and the pages of its source, releases, changes and problems. A small link there opens the
Credits in the tab's place (Escape or the arrow goes back): the Material Icons font, the flags, the places, the maps and
every library, each with its licence to read. They come from `crates/ui/settings/assets/credits.json`, written by
`scripts/rust_credits.py` (cargo-about, offline); `golden_every_library_the_app_is_built_with_is_credited` fails when a
dependency changed since.

## What Settings asks of Windows never waits on the window's thread (2026-12-20)

Python opened a folder, read and stored the two secrets, changed start at logon and put a new version in place on the
window's thread. The app does each in the background, with the button or switch that asked for it dimmed meanwhile (a
secret's field stays in use: what is typed while one is being saved is saved after it), and only then quits for an update,
on the window's thread. Opening a folder is a port (`FolderOpener`, `model/settings`), so no test opens Explorer. A vault that
can't be read is said under the field: Python said it in the field, where most of it was cut off.

## A home that is found but can't be saved says so under its field (2026-12-20)

Python let the locked settings file's error through as if the app had failed. The field keeps what was typed and gives the
same reason every other setting does.

## A field's label stands over its buttons too (2026-12-20)

In a narrow window the buttons of the home and of the Telegram chat go to a line of their own. As in Python they left the
label's room over them, which looked like a hole; the label is now over the field and its buttons together.

## The licence screen is kept while it is shown (2026-12-20)

Python built the screen anew for each language, theme or licence change, and copied what was being typed into the new one.
The screen is one entity that words and colours itself as it is drawn, so the key typed, the keyboard's place and a question
on its way are never lost.

## The filters of events and products go to another line where there is no room (2026-12-20)

Python keeps them on one line and narrows the search box instead. In the app the search box is never narrower than 200 px:
what doesn't fit beside it goes to the next line, so its words can still be read. At the least width "Check products"
stands under the search box; the filters of All events fit on one line, in Spanish too.

## The save dialog is gpui's: Windows' own title, and no list of kinds (2026-12-20)

Python opened the dialogs of Save diagnostics and of the calendar export with a title of their own
(`settings.system.diagnostics_dialog`, `calendar.save_title`) and listed only `.zip` or `.ics` files. gpui 0.2.2's
`prompt_for_new_path` takes a folder and a suggested name alone: its dialog has Windows' title ("Save As", in Windows'
language) and lists all files. The name suggested says what is saved, and `ui/shared`'s `pick` adds the file's kind after a
name typed without it; when that names a file already there, which Windows didn't ask about, a free name is taken
(`cup (2).ics`). A dialog of our own would be unsafe COM code in the window's crates for
its looks alone. Both catalog keys went once the catalogs were the app's own (2026-12-23).

## The note of no favourite stores breaks at its spaces alone (2026-12-20)

gpui 0.2.2 breaks a line before any sign it doesn't count as part of a word, a closing "»" or ")" too, so at the least
width the Spanish note ended with a quotation mark alone on a line. Settings draws this one note word by word
(`note_by_words`, `ui/settings/layout.rs`). Other texts still break gpui's way; none of the reviewed pictures of Settings
shows it.

## A prize's picture that isn't there keeps a place (2026-12-20)

Prize thumbnails are 84 px high and the banner of an event 96 px, as wide as their own shape makes them, as in Python. Until
a picture is read Python left no room for it, so the row jumped as each arrived. The app keeps a place for it, four wide
to three high, with a quiet mark in it, and one that can't be read stays there with the mark of a missing picture.

## The app waits for a save still under way when it quits (2026-12-20)

A field whose save goes to the vault or the database (a secret in Settings, a player's detail) answers at once and saves on
a thread of its own (`Outcome::UnderWay`). Quitting a moment later ended the process under that thread, and what was typed
was lost. Such a job is now marked `Job::awaited_at_quit` and counted, from the
moment it is started on the window's thread until its work ends, as `background::SaveUnderWay`. The first shutdown step,
"saves under way", waits for every one of them, as long as the scheduler is let stop (`scheduler::STOP_TIMEOUT`, 10 s), and
logs a warning naming how many are left if the wait runs out. Reads and sign-ins aren't waited for. Every quit path goes
through it, the session's end included, where Windows waits for the answer.

What is waited for is the work, not what the window does with its answer: the window's thread runs the shutdown, so a
second value typed into the same field while the first was still being saved (it waits for that answer to start) isn't
saved when the app quits meanwhile. Its field still said "saving" until then.

## The licence screen tells the window when it activated the app (2026-12-20)

The window hears of the licence from its daily check (`LicenceChecks`), which an activation typed on the licence screen
doesn't go through. As Python's `on_licensed`, the screen's `Licensed` event reaches the window: the app's composition
(`window::shell::Unlocked`) passes it to the same listener as the check's, so the tabs open and the waiting check runs.
The window holds the licence screen as `workspace::lock(entity)`, which in the tests' build also says what the screen shows.

## The demo shows a data folder of its own (2026-12-20)

The demo world's data folder is a scratch folder whose name changes with every run and whose path is this PC's. The
Settings tab of the demo shows and opens `D:\Bounty Board demo` instead (`demo::SHOWN_FOLDER`; the made-up file manager
writes down only which of the app's folders it was asked for), while the database, the logs and the diagnostics stay in the
scratch folder.

## The pictures kept decoded are held to 256 MB (2026-12-23)

gpui keeps every picture it decoded, at its full size, until the app ends: 4 bytes a pixel, so one of 4000 x 3000 took
48 MB for a thumbnail, and scrolling the products only ever added to it. `pictures/kept.rs` stands between: an asset of
its own (`Small`) has gpui's loader read and decode the picture, then keeps it as small as its place lets it, still off
the window's thread.

- **Size.** The largest place it can be drawn in, in the screen's own pixels: the side the view gives, or the window's where
  it depends on the room. Rounded up to a power of two, so it is less than twice as large as needed, stays sharp, and a
  window made larger bit by bit doesn't decode its pictures again at each step. A picture drawn filling its place keeps
  its longer side's excess. Smaller ones stay as they are, so their pixels on screen don't change. A place's shape comes from the
  picture's own size, not the rounded one.
- **Frames.** Only the first is kept: no picture is ever animated.
- **Bound.** After each frame that drew pictures, those drawn longest ago go (`App::remove_asset`, `App::drop_image`)
  until the rest take 256 MB at most; never one that frame drew, so a page of very large pictures may pass the bound
  while it is open. One let go is decoded again when it is next drawn, from its saved copy, with the quiet mark
  meanwhile. gpui doesn't count frames: `Window::defer`, asked for by the first picture of a frame, runs after it.
- A failure takes nothing and is kept, as before.

## The About section's pictures are decoded as they are first drawn (2026-12-20)

The app's icon and Breren's logo were given to gpui's `img` as bytes, which it decodes in the background: a capture could
miss them, and they said nothing of what they show. They are `pictures::BuiltIn` now, decoded on the window's thread the
first time they are drawn (as the flags), each with words for its hint: the app's name, and "Made by Breren".

## How the last update went is read off the window's thread (2026-12-21)

Python's `announce_update` reads, and deletes, the record of a failed update (`UpdateInstall.last_result`) on the page
loop as the window opens. That is a file read and delete, which the window's thread never waits for here:
`UpdateActions::announce_update` reads it in a background job (`bounty-board-update-result`) and says why the update
failed once it has, then starts deleting what earlier updates left, as before after the message. "Updated to <version>"
needs no file and is still said at once; a record left from before such an update is still read and deleted, unsaid.

## The Stores tab's filters wrap on a narrow window (2026-12-21)

Python's Stores tab keeps the search, the registered filter and the type menu on one row, and the switches, the radius,
"Searching TCG+..." and the count on another; neither row wraps. Here both rows wrap: the search box is never narrower
than 300 px, so its hint is whole in every language, and on a narrow window the type menu, the radius or the count move
to a row of their own.

## The Stores tab's controls as the shared ones draw them (2026-12-21)

The registered filter is the shared `player_filter` dropdown, without Python's leading "how to reg" icon; the radius
slider (`controls::Slider`) shows no value bubble while it is dragged, the label beside it saying the radius at each
stop instead; and "Open in TCG+" is the shared outlined button, as on the Map tab's cards, where Python's is a filled
tonal one. The words, hints, states and what each does are Python's.

## Back from a store's page returns the list to where it was (2026-12-21)

Python's store page replaces the rows of the same list, and "Back" puts the list's rows back without keeping where the
list was scrolled. Here the list remembers where it was scrolled when a store's page opened, the page starts at its top,
and "Back" puts the list back where it was left.

## The Tournaments tab's controls as the shared ones draw them (2026-12-21)

The "going" filter is the shared `player_filter` dropdown, without Python's leading ticket icon. When no type chip is
picked, every type is shown, as in Python. The filter row wraps on a narrow window: the search box keeps at least 220 px,
and the going filter and "Export .ics" move to a row of their own.

## A filter or open state that can't be saved is taken back (2026-12-21)

On the Tournaments tab (region, type, going, distance, past and removed switches, a card's history) and the Alerts tab
(an entry opened or closed), Python keeps the change on screen when saving it fails and shows the error. Here the error
is shown and the change is taken back, so what the window shows is always what the next start shows. The search text is
the exception: what was typed stays, and keeps filtering, as in Python.

## Read alerts are drawn on a dimmer card (2026-12-21)

Python's read alert entries differ from unread ones only by a normal-weight title. Here a read entry's card is also
drawn halfway between the card colour and the page background, in both looks, so the unread ones stand out in a long
log.

## The Map tab owns its camera (2026-12-21)

Python's map was a Flutter control that moved itself: the tab asked it to move or zoom and waited for an answer that
could time out, which was logged as a warning. Here the tab keeps the camera (centre and zoom) itself and draws the map
from it on the next frame: a focus, the zoom buttons and "Show every pin" move at once, without Flutter's animation, and
there is no move left to confirm. Dragging the map pans it once the pointer has moved 4 px; the wheel zooms by a sixth of
a level per line around the pointer; a double click zooms in a level there. The camera is remembered at quit, as in
Python.

## Map labels always stay inside the map (2026-12-21)

Python placed a pin's label inside the visible map only once the camera had been moved: before that it didn't know
where Flutter's opening fit put the camera, and a label near an edge could run off the map. Here the camera is always
known, so labels are kept inside the map from the first frame: one that fits on neither side of its pin is left off, as
in Python after a move.

## The Map tab's controls as the shared ones draw them (2026-12-21)

The "Store events" chip is the shared chip, without Python's leading shop icon. The tiles' credits fold in place behind
the ⓘ in the map's corner (Python's attribution button) and are folded again at the next start. Saving the map's state
writes only what changed: a click that changes nothing (closing a panel that is already closed) writes nothing, where
Python wrote the settings again.

## The Stores tab takes back a filter or a history that can't be saved (2026-12-21)

As on the Tournaments and Alerts tabs: when saving fails, Python's Stores tab kept the change on screen and showed the
error. Here "Favourites only", "Show past", a type, the registered pick, the radius (the slider goes back to the radius
saved) and a card's history opened or closed are taken back, and the error is shown once. The search text stays and
keeps filtering, as in Python, and so does a store's page opened or closed: that is where the user goes, not a filter.

## The Stores tab keeps room for "Searching TCG+…" (2026-12-21)

The words and the spinner shown while TCG+ is searched keep their room beside the count when no search is under way, so
the count stays at the right end of the row and the list under it never moves when a search starts or ends. On a narrow
window in Spanish this puts the count on a line of its own, at the right, at all times.

## Correction: read alerts on a dimmer card are not a difference (2026-12-21)

The entry "Read alerts are drawn on a dimmer card" above is wrong: Python already draws a read entry on
`SURFACE_CONTAINER_LOW` and an unread one on `SURFACE_CONTAINER` (`ui/views/alerts.py`), besides its normal-weight
title. The Rust tab draws them the same way, so there is no difference to record there.

## The Map tab's unmoved camera follows the window's size (2026-12-21)

As in Python, the map frames every pin once, when it is first shown with its data, and stays there: a chip, the store
events arriving or venues located later only change the pins (Flutter's map kept its opening fit). When the window is
resized before the camera was moved, Python's map kept that centre and zoom, so pins near an edge could leave the view
of a narrower window. Here an unmoved camera frames the same pins again at the new size, the pins of that first framing
and not what the chips show now, so they stay in sight. Once the user moved the camera (a drag, the wheel, the zoom
buttons, a focus or "Show every pin"), a resize keeps it where it is, as in Python. The framing itself is not saved:
only a camera that was moved is, as Python saved it.

## Withdrawn: the correction about read alerts on a dimmer card (2026-12-21)

The entry "Correction: read alerts on a dimmer card are not a difference" above is wrong, and the entry it corrected,
"Read alerts are drawn on a dimmer card", stands. Python's `ui/views/alerts.py` does pick `SURFACE_CONTAINER_LOW` for a
read entry and `SURFACE_CONTAINER` for an unread one, but its theme (`ui/themes.py`) maps both to the same card colour,
so there a read entry differs only by its normal-weight title. The Rust tab also draws a read entry's card halfway
between the card colour and the page background: a deliberate difference.

## The window's cross quits through the app (2026-12-21)

Python's window closed itself and the app followed. In gpui, a window Windows has already destroyed is dropped later
and logs "Invalid window handle" errors, so when the cross may close the window (no tray, or quitting), the window asks
the app to quit (`cx.quit()`) and keeps itself open until the shutdown steps have run and the app ends. The log says
"Bounty Board is quitting" with "the window was closed" as its reason, then the same steps as a quit from the tray.

## A window started for the tray shows itself only once asked (2026-12-21)

`--minimized` opens the window unseen (gpui's `show: false`), as Python's hidden start did, and it takes the keyboard
only when it is first brought back by a person (the tray's Open, a second launch). When there is no tray icon to bring
it back by, or the licence screen has to be seen, the window opens in sight and the log says why. A licence revoked
while the app runs brings the licence screen into sight without taking the keyboard from whatever the user is in.

## The tray in the tests: commands, not clicks (2026-12-21)

Python's desktop tests posted a left click to the tray icon's window. Windows tells the `tray-icon` crate of a click
only together with the icon's place, which it has none for while the icon sits in the overflow area, so a posted click
is lost there. The tests pick the menu's entries by the commands the menu would send (`harness::TrayEntry`), and the
click on the icon itself is checked with the real mouse, in `desktop_real`, with the icon pinned to the taskbar.

## The demo's clock moves for the update and entry tests (2026-12-21)

Python's desktop world moved its clock by hand in each test. The demo world's `version-later` twist moves its clock an
hour on once the new version comes out, so the automatic check finds it without waiting that long, and
`auto-entry` lets the clock run from the demo's start, so an event opening 40 seconds in is entered at its opening. The
demo's releases are checked by the real verified downloader against the tests' throwaway key.

## A theme change rebuilds nothing (2026-12-21)

Python rebuilt every view when the theme changed. The Rust window draws its colours from the theme at each frame, so a
change of theme or of anything that changes nothing on screen rebuilds no tab; the ported test checks that the tabs are
the same ones afterwards, and that the new look is drawn.

## Pictures land on the same pixels in every run (2026-12-21)

gpui keeps every picture in one atlas, side by side, and samples it with a linear filter: a picture drawn larger than it
is read, at its outermost pixels, a little of its neighbour in the atlas, so its edges changed colour from run to run
with the order the pictures were read in. A picture is now drawn where gpui would draw it, its outermost
`(stretch - 1) / 2` pixels of each side (rounded up) clipped away, and its corners drawn rounder so they go as deep into
the corner as before. A stretched picture is therefore up to a few pixels smaller at its edges than Python's, whose
Flutter renderer has no such atlas. Only the first frame of an animated picture is drawn.

## gpui's quit timeout of a test build is kept out of the errors log (2026-12-21)

`cargo test --workspace` builds gpui with its test support for every crate, the app's executable included, and that
gpui never waits for the quit hooks on a real window: it logs "timed out waiting on app_will_quit" at every quit,
however quick the hooks were (the app's own is done before it returns). In a build with the demo world
(`test-driver`), that one line of gpui's still goes to the main log but not to the log of warnings and errors
(`logging/layer.rs`); a build for the user has no such gpui, and no such exception.

## Withdrawn: gpui's quit timeout of a test build kept out of the errors log (2026-12-21)

The entry "gpui's quit timeout of a test build is kept out of the errors log" above is withdrawn, and so is the filter
it described: it hid an error rather than its cause. The cause is cargo's feature unification: built in one run with the
other crates' tests, which ask for gpui's test support, the app's executable gets it too, and that gpui waits for no
quit hook on a real window. The app and its desktop tests are now tested in a cargo run of their own
(`cargo test -p bounty-board`, after `cargo test --workspace --exclude bounty-board`; docs/development.md and CI), whose
gpui has no test support. A build that has it says so as the window opens, as an error, so a desktop test run on such a
build fails at once and says why.

## The header's status wraps whole (2026-12-21)

Python's header status is a text that wraps and is never cut. The Rust header cut it to two lines (the entry "Text of a
few lines ends in "…" by our own element" above named it as `Clamped`'s user), which in a narrow window beside the notice
of a new version, in Spanish, lost the store events' count. It now takes as many lines as it needs, as Python's; the
header grows to hold them. `Clamped` stays for the texts Python itself cuts. The status is drawn by `ui/shared`'s
`Wrapped`, which breaks lines between words only: gpui 0.2.2's own wrapping also breaks before a sign it doesn't count
as part of a word (";", "(", "…"), so "read; the next check" put the ";" at the start of a line, and it leaves the
space where it broke at the end of a right-aligned line, which then stops a space short of the edge.

## A failed shutdown step is said in Python's words, and the others still run (2026-12-21)

Python releases everything before the window closes in one call, and logs "releasing resources before closing failed"
when it fails: what came after the failure in that call was not released. The Rust shutdown runs its steps one by one
(`shutdown.rs`); a step that fails or panics is logged in Python's words, with the step's name and the error or the
panic's text, and the steps after it still run.

## The shutdown logs in the words of the Python step it ports (2026-12-21)

This corrects the entry above. Python's shutdown has two levels, and so does the Rust one now. `__main__.shutdown`
stops the tray, the services, the instance lock and the running mark, and a step of it that fails is logged as
"stopping the tray failed" (`Shutdown` in `shutdown.rs`). The services' step is `Container.close`, ported as
`composition::close`: each of its steps that fails or panics is logged as "closing the page window failed" with the
error or the panic's text, the others still run, and one line ends it, "resources released" (INFO) or "resources
released, 1 step(s) failed" (ERROR). Like Python's, it may run more than once. Python's window also logs "releasing
resources before closing failed" when the release it calls raises as a whole; no Rust step can: every failure is
caught in the step it happened in, so that line has no Rust counterpart.

## A licence revoked before the window was ever shown brings it to the front (2026-12-21)

This corrects the last sentence of "A window started for the tray shows itself only once asked" above. A licence
revoked while the app runs shows the licence screen without taking the keyboard, as that entry says, once the window
has been in sight. A window opened unseen (`--minimized`) and never opened since has not been put in its place yet:
gpui 0.2.2 applies the place it was opened with only as it activates the window, which also takes the foreground. So
in that one case the window comes to the front with the keyboard, rather than in a place nobody chose
(`Workspace::uncover`).

## The tabs wait behind the licence screen (2026-12-21)

When the licence stops holding while the app runs, Python saves the tabs' filters, drops its shell and makes a new one
from the settings once a key is activated again. The Rust window saves the same first, then keeps its tabs out of sight
behind the licence screen (nothing of them is drawn, and they take no keys), and shows them again as they were: the
tabs are made once per window (`Workspace::open_tabs`). What the user sees on screen is the same.

## A person's start, in the Python app's order (2026-12-21)

`start.rs` runs the steps of `__main__.py` in its order, each a method of a `World`, so `test_main.py`'s recorder ports
as is. Where the Rust start differs:

- **What an update hands over** (`BOUNTY_BOARD_WAIT_PID`, `BOUNTY_BOARD_UPDATED_FROM`, and `BOUNTY_BOARD_MINIMIZED` of a
  0.x logon entry) is read and removed first thing in `main`, before any thread exists, rather than where each is used:
  removing a variable once threads run is unsound in Rust, and no child may inherit them. The new version waits for the
  old one (up to a minute, then starts anyway, saying so) before it asks for the lock, which the old one holds until
  it is gone.
- **The installer's mark** is held right after the lock, as in Python, but let go last of the shutdown steps; a start that
  fails before the steps exist lets go of the lock and the mark itself. The order of what a start holds
  (`start::hold_in_order`: the tray, what works behind the window, the lock, the mark) and of what it starts
  (`composition::start`: the logon entry's sync, the scheduler, automatic entries, the licence checks) are each one
  function the recording `World` of the tests runs too. A UI test's mark has a name of its own; no test takes the
  installer's.
- **A quit asked before the window exists** (Ctrl+C, the console closed) is not lost: once the use cases are built the
  start looks for one and ends there, as Python's KeyboardInterrupt did.
- **Crash hooks** are one panic hook (`crash_hooks.rs`), installed once the log is open, which logs every panic with its
  thread, place and backtrace on `bounty_board::crash` and hands it on. Python's other hooks (finalisers, asyncio) have
  nothing to catch in Rust.
- **The start-up box** keeps the phase 1 rule for when it shows (nothing reads the error output) instead of Python's
  "packaged only"; its words are Python's (`startup.failed` with the log folder, `startup.database_newer`/`_older`),
  in the system's language only before the use cases were built (Python's `configured`): a window that can't open is
  told in the language the settings chose. A bug (a panic) before the window opens is told the same way, as Python's
  `except Exception` while `app is None` was, then raised: the lock and the mark are let go and the shutdown steps run
  for "a fatal error". A failure once the window existed goes to the log only.
  A failure before the log exists (a data folder that can't be used, or a log that can't be opened there) is new
  beside Python, which only wrote an English console line that a start from a shortcut never shows: it is said in the
  same box, in the system's language, as `startup.no_data_folder` with the reason (`start::Real::unusable`), and the
  English reason goes to the error output.
- **Second launches** are heard by a listener that the shutdown stops, waiting for it at most 3 s (Python's
  `join(timeout=3)`): a wake-up that never reaches it is logged and the app quits anyway (`instance.rs`).
- **A person's wrong option** is refused before anything is written, as Python's command line did; a driven run's is
  logged in its own folder.
- **The AppUserModelID** is named for the process and registered for the user
  (`HKCU\Software\Classes\AppUserModelId\com.breren.BountyBoard`, its `DisplayName`) at each person's start, since the
  portable program has no shortcut to carry it and Windows drops the toasts of an id it doesn't know. A driven run
  doesn't: its toasts are made up. The uninstaller deletes the key with the app (`installer/bounty-board.iss`,
  `DeleteAppUserModelId`; a build that names its own `AppId`, as the installer's tests do, gets the id
  `com.breren.BountyBoard.test`, so their uninstall never deletes the real key); a portable copy, which nothing uninstalls, leaves it behind as it
  leaves its start-at-logon entry, and the user guide says how to remove both.
- **The 0.x update helper** is the bridge zip's own program (`pythonw.exe`, `src/bridge_helper.rs`), not an option of
  `bounty-board.exe`: a 0.x copy starts only that.

## The real adapters, as `bootstrap/container.py` wires them (2026-12-21)

`composition::Adapters::real` builds a person's adapters (`composition/real*`): one HTTP client for every service
(Nominatim and the release feeds included), the pictures and the licence in the data folder, the Credential Manager, the
registry and Windows itself, and the system's language, which the setting "System" follows. Where it differs:

- **What it reaches is a value, `Reach`**: the route out, the registry, the credential store, the environment, how the
  copy was built and Clavren's address. `Reach::system()` is a person's; the tests build the same adapters on a proxy
  that answers nothing (or a local server), a registry and a credential store of none, so nothing of the user's is read
  or changed and nothing goes online. Python's container read `os.environ` and the real stores directly.
- **The read retries' stop is the client's**, not the process's (`platform/http`'s `Stopper`): a new build has a new
  client whose retries are allowed, which is what Python's `resume_retries` at each build did by hand. The shutdown
  closes the page window, then stops the retries, both just before the scheduler, as Python's `close`.
- **No step closes the client or the database**: both close when the last of their holders is dropped, after every
  shutdown step; a build that fails drops them at once, so nothing is left open (Python had to close both by hand).
- **The TCG+ window takes the palette the window was last drawn in** (`ui/shared`'s `theme::shown`, which any thread
  reads), as Python's `themes.active()`, so the look is read when a window opens, off the window's thread.
- **The map's tiles are kept in `map_tiles`** in the data folder: Flet fetched the tiles itself and kept none.
- **The computer's name** is `COMPUTERNAME`, else `computer`; Python also tried the host name between the two, which
  Windows always sets as `COMPUTERNAME`. The processor is read as `platform.machine()` reads it on Windows
  (`PROCESSOR_ARCHITEW6432`, then `PROCESSOR_ARCHITECTURE`).
- **A folder is shown with the shell's "open"** (`platform/windows`' `ExplorerFolders`, `ShellExecuteW` as
  `os.startfile` calls it), its refusal Windows' own error, logged and worded by `os_failure_text`.
- **The licence's panics** where Python raised an exception nobody expects are already caught where the licence is
  called by hand: the licence screen runs `activate` and `check` as background jobs, which catch a panic and say
  `failure.bug` (`ui/licence`'s `test_a_bug_while_activating_is_said_as_one`,
  `regression_a_wait_the_licence_cannot_hold_is_said_as_a_bug`); Settings calls neither.

## The header's problems are kept as failures, worded when shown (2026-12-21)

Python worded what went wrong (a check that failed, a store search or a product list that couldn't be read) as it
happened, and the header kept those words: after a change of language it went on showing the old one. The scheduler now
keeps each problem as the failure it was (`model/check`'s `Problem`: the error, its source, the sentence it goes in) and
`Scheduler::last_error` words them when asked, which the header does at every frame. Whether the header's text changed
is told by comparing its words before and after. What is stored in the run log (`outcome.error`) stays words, as Python
stored it: the site warning compares it with the last run's.


## The release build is a Rust tool, the installer stays in `installer/` (2026-12-21)

The build-matrix rule names `packaging/windows/build-installer` and `test-installer` scripts. Here the release build is
`bounty-board-package` in `tools/release` (beside `bounty-board-sign` and `bounty-board-asset-name`), so its steps are
tested on fakes inside the coverage gate as `scripts/build_windows.py`'s were, and the installer test is a cargo test
(`tools/release/tests/installer.rs`) that installs, updates, upgrades a 0.19 install and uninstalls under test-only
names, as `tests/test_installer.py` did. The Inno Setup script stays at `installer/bounty-board.iss`, where the 0.x
build had it, with the same `AppId` (the 1.0 installer upgrades a 0.x install in place and keeps its entry), mutex,
`app` subfolder and Run value; its start-at-logon key can be renamed by a define, so the tests never touch the real
Run key.

## Signing is a step of its own, on the maintainer's machine (2026-12-21)

The 0.x build refused to start without the release key and signed as it built. The 1.0 build runs in CI, which never
holds a key (the build-matrix rule), so `bounty-board-package build` signs nothing and `bounty-board-package sign`
signs a downloaded draft's three files: the portable executable and the installer with the minisign release key
(`BOUNTY_BOARD_MINISIGN_KEY`, the hex `bounty-board-sign keygen` wrote), the bridge zip with the 0.x key
(`BOUNTY_BOARD_SIGNING_KEY`, the variable the 0.x build read it from). Both keys are checked against the ones built
into the app before anything is written, every signature is checked afterwards, and no step is given a key in its
environment. `bounty-board-sign` (`sign`, `sign-bridge`, `verify`) stays for signing by hand with a piped key.

## The bridge zip's `pythonw.exe` is a Rust program of the app crate (2026-12-21)

A 0.x copy updates by starting `pythonw.exe -m bounty_board --finish-update …` from the unpacked bridge zip. That
program is the app crate's second binary (`src/bin/pythonw.rs`, `src/bridge_helper.rs`): it needs the app's data
folder and log, which only `app/` may use. It also answers the 0.x start-at-logon entry (`pythonw.exe -c
"…BOUNTY_BOARD_MINIMIZED…"`) by starting the app beside it with `--minimized`, so the first logon after the bridge update
starts the app even before its first start rewrote the entry; anything else it refuses and logs. The 1.0 installer
rewrites such an entry itself when it upgrades a 0.x install, whose `pythonw.exe` it deletes.
Like the Python app's `--finish-update`, it opens the log and then sets the crash hooks before any work, so a panic on
any thread during the swap is logged with its place and backtrace (a release build has no console to show it).

## GitLab's upcoming release is not offered (2026-12-21)

GitLab has no draft releases, so the tag's `release` job dates its release 2099 until the maintainer publishes it.
GitLab's `/releases/permalink/latest` picks by `released_at`, so during that time it answers with the unpublished
release, whose signed files are attached before it is published. The app's GitLab feed refuses an answer GitLab marks
`upcoming_release` (an error of that forge: GitHub's answer alone decides, as when GitLab is down), so no copy installs a
release before it is published.

## A release build finds the Windows SDK's shader compiler itself (2026-12-21)

gpui 0.2.2 compiles its shaders with `fxc.exe` in a release build and looks only at `GPUI_FXC_PATH`, the `PATH` and one
SDK version (10.0.26100.0); a PC with another SDK fails the build half-way. `bounty-board-package build` finds the
newest SDK's `fxc.exe` before cargo runs and passes it as `GPUI_FXC_PATH`, or stops at once saying how to get one.

## The installer asks for Windows 10 1809 (2026-12-21)

The 0.x installer allowed any Windows 10. The 1.0 one asks for 10.0.17763 (1809), the oldest Windows the build-matrix
rule ships for.

## The parity checklist lives in `parity.md`, and a test holds it (2026-12-21)

The plan's checklist was a file of its own (`docs/parity-checklist.md`), generated from the user guide. The sign-off needs
more than the guide (alerts on every channel, refusals in every language, settings, threads, measurements), so all of it
is one document, [`parity.md`](parity.md): `scripts/rust_port.py checklist` now rewrites only its generated part, keeping
ticks as before. `crates/app/bounty-board/tests/parity.rs` fails when a test it names is gone, a guide line is unticked,
or an alert kind, a TCG+ refusal code or a setting has no row, so the evidence can't go stale silently.

## 0.19 measured from its source, not its package (2026-12-21)

The start-up time and memory were measured against 0.19.0 run from this checkout with Flet's desktop client, not the
packaged `bounty-board-0.19.0-windows.zip`: Flet's packaged app unpacks itself into, and logs to,
`%APPDATA%\Ran#\Bounty Board` and `%LOCALAPPDATA%\Ran#\Bounty Board`, which the user's installed 0.19 uses, and a measuring
run must not touch the installed app's files. The source run starts the same code on the same Python and Flet; if
anything it is slower than the package, which does not change the verdict (the Rust app takes about a third of the time).

## The header names the Windows version, read with `RtlGetVersion` (2026-12-21)

Python's run header (and so `about.txt` in the diagnostics) named the Windows it ran on (`windows 10.0.19045`, from
`platform.version()`); the Rust header said only `windows x86_64`. `platform/windows`' `windows_version` reads it with
`RtlGetVersion`, which no compatibility shim alters, where `GetVersionExW` would report Windows 8 to a program whose
manifest names no later Windows.

## The Map's screenshot has a run of its own with real tiles (2026-12-23)

`docs/screenshots` is retaken from the demo world (`docs_screenshots_of_the_demo`), but the demo's map tiles are made up
(a test never reaches Esri), so a Map picture of the demo would show a checkerboard. `map.svg` is taken by
`docs_screenshot_of_the_map_with_real_tiles`: the demo with the `real-tiles` twist (`demo/real_tiles.rs`), whose tiles
come from Esri only through the proxy a proxy variable names (Tor), and which refuses to start without one, so the
picture never fetches from the real address. Everything else in that run stays the demo's own: only the tiles reach out.


## A scratch PC keeps a person's run under test off the user's own places (2026-12-22)

A test that starts the app as a person used to reach the user's real Credential Manager service `bounty_board`, the real
HKCU registry (the start-at-logon entry and the AppUserModelID) and real toasts under the app's id: one run read the
user's real Telegram token and showed real toasts. The switch `BOUNTY_BOARD_SCRATCH_PC=<run>` (`SCRATCH_PC_ENV` in
`bounty-board-core`) now takes such a run off those places. A run's `Launch::person(executable, run)` always sets it, the
run name coming from the test's `ScratchPc` (`bounty-board-windows`), which the test owns, so its drop comes after the
child has ended. When the switch is set, the app's `Reach` names a registry under `HKCU\Software\BountyBoardTests\<run>`,
the credential service `bounty_board-test-<run>` and the AppUserModelID `com.breren.BountyBoard.test`, and every start
step that writes the registry (the logon entry, the app id) goes through that registry. The run name is sanitised into
letters, digits, `-` and `_` (a set but odd value still isolates; it is never read as "not set"), so it can't climb out of
the scratch root or name another service.

The switch only narrows what a run reaches; it can never widen it. So honouring it in a release build is safe: a user who
sets it by accident gets an isolated copy of the app and nothing of their own is touched. The `ScratchPc` drop deletes its
registry tree and its credentials, and fails the test if that can't be done.

Known places the switch does not reach, all test-only and cleaned by their tests:

- Inno Setup writes the test install's own uninstall entry (the test GUID) into the real HKCU, and the script has no define
  that moves it; the installer's update test reads it there.
- The real-toast test registers the test id `com.breren.BountyBoard.test` in the real HKCU for the length of the test,
  because Windows resolves an AppUserModelID only there.
- The 0.19 Python app (run by the installer tests) does not honour the switch: it gets `PYTHON_KEYRING_BACKEND` set to
  python-keyring's null backend, so it reads no secret; its other writes (the logon entry, if its settings were toggled) were
  not checked.

## Product pictures nothing shows are deleted (2026-12-22)

The site gives every product picture a query string that changes from time to time
(`img_item1.webp?_=79aada…`), and a saved copy is named by the BLAKE3 hash of the whole address, as the Python app named
it (so its copies are found again). Each check therefore saved one more copy of nearly every picture and none was ever
deleted: a trial on a copy of the user's data found about 19,000 files (1.3 GB) in `product_pictures\`. The Python app
grows the same way. The Rust app now clears the folder out after a check: once `ProductPictures::fill_missing` has
saved the missing pictures, `SavedPictures::clear_out` deletes every copy whose name is none of those `file_name` gives
the pictures still shown (every product's list picture in the database, and the pictures of the product pages read this
session). It runs on the background lookup's thread, one file at a time, and stops when the lookup is told to.

It deletes nothing when the latest read of the product list in this run failed, listed nothing, or hasn't happened
(lookups also run at start), nor once the lookup was stopped, nor when the list of pictures still shown is empty. Only
files named as `file_name` names copies, and their temp files (`<copy>.<random>.part`), are touched: a temp file older than
ten minutes before the listing is one a killed or crashed run never finished and goes, a younger one is being written and
stays, and anything else stays too. A copy saved after the pictures still shown were listed stays as well, so a page
opened meanwhile keeps its pictures. Each copy
that can't be deleted is logged and counted, and the count of those deleted is logged.

Pictures of product pages read in an earlier session are deleted with the rest: pages are read again when opened, and
their pictures saved again then. Prize pictures are not cleared out: their addresses (`news/…/batch_OP15-092.webp`) carry
no query string in any of the site's pages the tests keep (none of the 106 prize pictures they parse), so they don't
grow from check to check, and a prize picture of a past event stays viewable.

## The window opens where 0.x left it (2026-12-22)

The 0.x app's window (Flutter, through Flet) saved its place as the whole window, its frame included: Windows'
`GetWindowRect` divided by the scale of its screen, each screen measured in its own scale. gpui takes and gives the
window's inside instead, and splits the frame evenly between top and bottom (8 px left and right, 19 px over and 20 px
under at 100 %), so the Rust app opened a window 0.x left at (1273, 0) with its inside there: 8 px left and 19 px up of
where it was, the title bar off the top of the screen, and 16 × 39 px bigger. gpui also keeps a new window on the main
screen unless told the screen: a place on another screen was swapped for gpui's default (1536 × 864 in the middle of the
main screen), and that place was saved over the one 0.x left.

`settings.json` keeps 0.x's meaning (`WindowPlacement`), so a file goes back and forth between 0.x and 1.0 unchanged. The
window opens with the inside gpui needs for that whole window (`placing::opening`), the frame's size asked of Windows
(`AdjustWindowRectExForDpi` for gpui's window style at the screen's DPI), on the screen that holds the window's middle
(`WindowOptions::display_id`); what it remembers is gpui's inside with that frame around it again. Until the window is
moved or resized, or maximized or restored, nothing is remembered: what was saved stays as it was.

The least size is 0.x's too: 760 × 520 for the whole window, so its inside may go down to 744 × 481 at 100 % (it was 760
× 520 inside). A placement no window ever gave (no position: the defaults, or a 0.x window never moved) opens with an
inside of 1180 × 820, as the Rust app always did, where 0.x's first window was 1180 × 820 whole.

A first window is 859 px high whole, more than a 1366 × 768 screen or a 1920 × 1080 one at 150 % has: in the middle of it,
the title bar lay over the top edge, out of reach (1.0.0). One that doesn't lie whole on what the taskbar leaves free is
made to fit there (`placing::fitted`), and a remembered place whose title bar is over the top edge comes down to it.

Not handled: gpui works out a new window's place in the main screen's scale, whatever screen it goes to, so a place on a
screen whose scale differs from the main screen's opens in the middle of the main screen (logged), and the saved place is
kept for the next time it can be used. Where screens of different scales overlap in their own pixels, as 0.x measured
them, the one at the main screen's scale is taken. Windows places a window by its work area's coordinates
(`SetWindowPlacement`), 0.x saved it by the screen's: with the taskbar on the top or the left of the screen the window
opens that much lower or further right (every taskbar of the PC this was checked on is at the bottom). The exact numbers
of the trial that found this, (1273, 0) coming back as (1180, 81), were not reproduced: on this PC the old code put the
window at (1265, −19), and only a place off the main screen moved it (to gpui's default).

## The web windows follow the proxy variables (2026-12-22)

The app's HTTP client follows `ALL_PROXY`, `HTTPS_PROXY` and `HTTP_PROXY` (and `NO_PROXY`) by default
(`Route::Environment`, as the Python app's httpx did), but WebView2, behind the TCG+ sign-in window and the hidden page
reader, took Windows' own proxy settings whatever they said (the Python app's pywebview windows did the same). Both
windows now go the client's way: their process reads the variables (`BrowserRoute::from_variables` in
`bounty-board-http`, in ureq's order, the first one that is a proxy address) and starts WebView2 with
`--proxy-server=<scheme>://<host>:<port>` and `--proxy-bypass-list` from `NO_PROXY` (`.x` and `*x` as suffixes, `x.` and
`x*` as prefixes), so Chromium decides for every request, as the client does, also on the hosts a sign-in redirects
through. `NO_PROXY=*` is `--no-proxy-server`. With no variable set nothing changes: Windows' proxy settings.

With a proxy, `--force-webrtc-ip-handling-policy=disable_non_proxied_udp` keeps WebRTC's UDP off the direct route. For
`socks5h://` (Chromium's `socks5://` resolves names on the proxy already), `--host-resolver-rules="MAP * ~NOTFOUND ,
EXCLUDE <proxy host> , EXCLUDE localhost , EXCLUDE <each bypassed host>"` stops the window's own DNS lookups (prefetches
included). Chromium takes no user name or password in `--proxy-server`: they are left out and a warning logged (without
them), so a proxy that asks for them refuses the windows. Chromium never sends loopback addresses to a proxy where ureq
does unless `NO_PROXY` names them: the windows keep Chromium's rule, which the person runs of the tests rely on (every
proxy variable points at 127.0.0.1:9 and the fake TCG+ site is on 127.0.0.1). `wry` passes the switches it would add
itself (`--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection`) along, since given switches replace its own; a
local-only window (the tests) still goes through 127.0.0.1:9 whatever the variables say.

## About's licence opens in the browser, the third-party licences as a text file (2026-12-23)

The user, of the licence unfolding inside About: "opening it there looks amateurish". Of a page of its own, the browser
and the text file, they chose the browser. The licence's name is now the link, to `LICENSE` on `main`, and the **Read
the licence** fold is gone. The third-party licences must come with the app, so they aren't left to the web: the last of
About's small links writes them to `third-party-licences.txt` in the data folder, in the language in use, and has Windows
open it in the user's own text editor. It is written anew at each click, so it is always this version's. This replaces the
fold described below; About's order and size stay.

## Breren's logo is converted and drawn at its own size (2026-12-23)

gpui 0.2.2's `Image::to_image_data` converts every format but SVG to what it draws, blue first and not multiplied by the
opacity, and hands over an SVG as its renderer drew it: the logo's brown huts were blue and its rings bluish, in 1.0.0 and
1.1.0. Drawn from 512 pixels down to 48, its rings were also broken. `pictures::BuiltIn` converts an SVG itself and
shrinks it to the pixels it takes on the screen, again when the window moves to one of another scale. The test
`regression_an_svg_keeps_its_colours_at_the_size_it_is_drawn` fails when a newer gpui converts it too.

## The third-party licences fold into About's licence, and About fits its window (2026-12-22)

The standard every app follows changed on 2026-12-20: no Credits page and no link to one. About's licence line is now the
licence's name, and a **Read the licence** fold under it opens the app's own licence (the repository's `LICENSE`, built
into the program) and, at its bottom under a small **Third-party licences** heading, what the Credits page held: the
Material Icons font, the flags, the places, the maps and every library, each licence opening in place. Closed, the fold
is one line. Open, its rows are one list drawn only where it is in sight, in a box 420 px high inside the Settings page:
the texts run to over half a megabyte, and the app's licence is a row per paragraph. About fits its window with the fold
closed: the name, the version under it and what the app does; the author, Breren and the licence; the fold; the links in
one small row; the note that it isn't Bandai's in one small muted line at the end. `credits.json` and
`scripts/rust_credits.py` keep their names; Escape no longer has a page to leave.

## The new-version notice sits beside Check now (2026-12-22)

Python's header puts the notice of a new version left of the spinner and the status line, as this one did. Their width
changes: the status line is empty until the check log is read, a moment after the window opens, and its words change with
every check. Each change moved the notice, once by 317 px in the frame after it was first drawn, so a click aimed at it
landed on the status line (the UI tests' clicks right after start-up were lost so on GitHub's runners). The notice now
sits between the status line and **Check now**, whose width never changes, and the spinner and the status line move
instead.

The UI tests' clicks aim the same way a person does: `App::click`, `right_click` and `hover` rest the pointer on the
element, wait for the frame that move makes, and move again while the element is elsewhere in it, since gpui finds what
a press is on in the last frame drawn. `App::look` returns once a frame drawn in the new look is on its way, not on any
frame after the one before, which could be of the old look.

A map pin keeps what lies under it (home's pin, a pin drawn before it) from being under the pointer, scrolling aside
(`block_mouse_except_scroll`): with both under the pointer, each started its tooltip's wait, and whichever came first
showed, so Porto's dot over home's pin now and then said "Home".

## Data a newer version wrote is answered with the update, in a box (2026-12-22)

The in-app updater standard asks that data written by a newer version start a check at once, whatever the automatic
switch and a skipped version say, through a process-wide flag the window's updater polls, with the offer in the banner
above every screen. The Rust app meets such data in one place only, the database's `schema_version` (`OpenError::TooNew`),
and there before any window: the use cases can't be built on it, so there is no window, no banner and no updater
polling. The start answers it itself (`crates/app/bounty-board/src/start/real/newer.rs`): an updater built on nothing
but the updates folder and the real adapters (`composition::Updater`, on default settings: neither the database nor
the settings file, which may be one this version can't read, is opened)
asks the feeds at once and takes the release they name when it is newer and has a signed build, the skipped version
counting for nothing (`update_to_offer` with no skip; `check` never reads the switch). A Yes/No box under the
newer-data message offers it; Yes runs what Install and Restart to update run in the window (`UpdateInstall::install`
on the download's own thread, then `restart`), so the program is swapped as there, and the start quits on its own quit
path for the new version to open. No ends the start with nothing more to read; a failed install is told in the start's box in
the updater's words (`settings.updates.install_failed`). The feeds down, nothing newer, no build for this system or a
build from source leave the newer-data box as it was.

While it downloads, the start thread looks every 100 ms (`newer::POLL`) at the download, the progress and the quit path.
The progress is Windows' own progress dialog (the shell's `IProgressDialog`, `platform/windows/src/progress.rs`): a bar,
the line Settings shows ("Downloading 1.2.0… 40%", `UpdateWords::primary`) and Cancel. It needs no Common Controls 6
manifest, which the app doesn't carry (a Task Dialog would), and no gpui window, which can't run before the app's own;
the shell draws it on a thread of its own and a thread of the app's (`bounty-board-progress`) drives it in a COM
apartment of its own, so the start thread never touches COM. A dialog that can't be shown is logged and the download runs
on without it. Cancel cancels the download (what it saved is deleted) and ends the start as No does. A quit asked
meanwhile (Ctrl+C or Ctrl+Break in a console, which only put a quit on the quit path that nobody read then) stops the
download and leaves the quit on the path, so the start ends quietly on it; a download that was already ready is kept and
offered as Restart to update at the next start. The console closing, a sign-out or a shutdown also runs the shutdown
steps before Windows ends the process, and one of them stops the download. A second launch meanwhile finds the instance
lock taken and asks this run to show its window; the request waits unread on the show path and ends with the run, as
the new version opens by itself. With no network the box comes only once the release feeds have been tried with the HTTP client's
retries, about 9 s, as Check now's answer does. A run whose error output is read (a terminal, a script,
a test) asks nothing, as it shows no box. No process-wide flag exists until something past the start can meet newer
data (a newer settings file is not detected today).

## The updater follows the standard where 0.x did not (2026-12-22)

Four of the in-app updater standard's rules the Python app never had, now in `model/update` and `platform/windows`:

- **A failed check is retried sooner.** `UpdateChecker::due` waits `UPDATE_CHECK_EVERY` after a check that worked and
  `UPDATE_RETRY_AFTER` after one that failed; the two never add up. Python waited a day after any check. (The times:
  "New versions are looked for at every start", below.)
- **A prepared program is proven again before it is used.** The download keeps the release's `.b3` line and
  `.minisig` beside `updates/<version>/bounty-board.exe` (`download::CHECKSUM_KEPT`, `SIGNATURE_KEPT`).
  `UpdateInstall::new` offers a version an earlier run prepared, and `restart` swaps it in, only after
  `UpdateDownloader::recheck` finds the signature a release key's, its trusted comment naming that version's build
  and the kept checksum, the file's BLAKE3 that checksum and the signature covering its bytes; anything else is
  deleted and logged. The port's default refuses, so a downloader that keeps no proof never has a prepared program
  run. Python trusted any newer `bounty-board.exe` it found there.
- **Cancel.** `UpdateInstall::cancel` stops the download under way through a stop signal made for that download, so
  the next Install runs unstopped; the partial file is deleted as on any failure, a program kept just as Cancel was
  pressed is deleted too, and the install goes back to nothing prepared (no failure shown). A stop at shutdown is
  still the quiet `cancelled` failure.
- **The installed-app record follows the running version.** The swap writes the record only once the new version
  has started (a start that fails puts the old program back and leaves the record naming it), and every start
  (`UpdateInstaller::settle`, run first by `clean_up`) rewrites it when it names any other version than the one
  running from the installer's folder: the program in that folder is the running one, so a record ahead of it
  (written for a version that never started) is as wrong as one behind. It writes `VersionMajor`/`MajorVersion` and
  `VersionMinor`/`MinorVersion` as Inno Setup does, `DisplayVersion` last so a write that fails part-way is tried
  again at the next start. `DisplayName` is the installer's constant `Bounty Board` and is left alone.

The swap replaces the running program under its own name (`Packaged::host_executable`), so the portable file kept
under its download name updates too, and its `.previous` is what the next start deletes. `<app folder>.previous` is
deleted only when it holds a 0.x copy (`bounty-board.exe` with `data\flutter_assets` or the bridge's `pythonw.exe`):
beside a portable copy that folder may be anyone's.

This swap is the portable copy's alone.

## Installed copies update through their own setup (2026-12-23)

An update must leave an installed copy as a fresh install of the new version would: program, shortcuts, uninstaller
and Installed apps entry (the in-app updater standard, 2026-12-21). A copy is installed when the record's
`InstallLocation` plus `\app` is the running program's folder, compared as `same_folder` does
(`installed::found`, read once at start by `Reach::install`). Such a copy is offered the
release's setup instead of the portable program (`names::Build::Setup`: the feeds pick its `.b3` and `.minisig`). It
is proven as any download is, kept as `updates\<version>\bounty-board-setup.exe`, and proven again before it runs. A
kept file is proven against the signed name of its own build, so a portable program can't pass for a setup or the
other way round.

**Restart to update** writes `updates\setup-note.json` (the version and the one it replaces) and starts the setup
detached (`update/setup.rs`) with `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR=<location> /LOG=<updates>\setup.log
/NOTE=<note> /WAITFORAPP=120 /WAITPID=<its process> /CURRENTUSER /REOPEN=1`. The folder goes without the `\` the record ends it
with, because Inno Setup parses its command line by its own rules. The app then quits the usual way. The waiting is the setup's own
(`InitializeSetup` in `bounty-board.iss`): a silent setup that finds `AppMutex` held stops at once, and Inno Setup
checks `AppMutex` only after `InitializeSetup`. Both were tried on Inno Setup 6 on 2026-12-23; its help says neither.
The running mark goes a moment before the process ends, so the setup also waits for the process (`OpenProcess` and
`WaitForSingleObject`, imported from kernel32). A copy still running after 120 s (the shutdown steps' own limits add
up to about 90 s) makes the setup stop before changing
anything: the copy keeps running, and the note stays. Before installing, an update run moves the old
`bounty-board.exe` to `<location>\bounty-board.exe.previous` (`PrepareToInstall`; when it can't, the setup stops with
nothing changed). Windows lets a running program be renamed, so a page or sign-in window of the copy that closed, still
ending, can't stop the install. It is kept outside `app` because `[InstallDelete]` empties that folder and Inno Setup's
rollback never brings back what it took: at first it was kept inside, and an install that failed after that (a full
disk, an antivirus) left no program at all. `DeinitializeSetup` now puts it back unless the install reached `ssDone`,
which deletes it; one still in use then goes at the new version's start (`leftovers`), or with the uninstaller. The
shortcuts and the entry under Installed apps are copied out and put back the same way, since a rollback deletes those it
had replaced (without the entry the copy would count as portable). Only a setup that is
killed, or a power cut, in the seconds between leaves no program: running the setup by hand mends it. The installer test runs a real process from the install's
`bounty-board.exe` for each case. The note is deleted at `ssDone`, so one left at the next start means the setup stopped part-way (one naming a version no newer than the running copy is dropped: the user ran the setup by hand since).
`UpdateInstall::last_result` then reports `UpdateProblem::Setup`, whose words name the log by its path, and the start
says that instead of **Updated to**; on data a newer version wrote, where no window opens, the box that offers the update
says it. The log's last line goes to the app's own log, not into the message. `DeinitializeSetup` opens the app again whether the install finished or not, unless the
copy never closed. The setup inherits `BOUNTY_BOARD_UPDATED_FROM`, so a finished update says **Updated to** once.

The app comes back as a window. Both callers ask a person who is looking at it: **Restart to update** in the window,
and the box that offers an update when the data is a newer version's.

## A copy an older updater swapped runs its own setup once (2026-12-23)

1.0.0's updater replaces only the program, even in an installed copy, so the first version with the setup route reaches
installed copies by that swap. Such a copy runs its own version's setup once, so it ends as a fresh install leaves it.

How it is told: the entry under Installed apps can't say, because 1.0.0's swap writes `DisplayVersion` itself and every
start corrects it (`refresh_record`). So the setup writes a value of its own there, `BountyBoardSetup`, with the version it
installed (`WriteSetupVersion` in `bounty-board.iss`, `installed::SETUP_VERSION`); no updater ever writes it. An
installed copy whose value is missing or names another version was swapped (`installed::swapped`). `DisplayVersion` is
still brought up to date at every start, since a catch-up may not be able to run.

It takes two starts, so nothing the user is doing is cut off (the user guide promises that nothing restarts by itself):

1. Behind the window, the app asks the release feeds and, when the latest release is this very version, downloads and
   proves its setup into `updates\<version>\` (`UpdateInstall::keep_own_setup`, thread `bounty-board-update-setup`). Not when
   **Check for new versions** is off: it is the same question to the same sites. The clean-up leaves that folder alone
   until the setup was tried.
2. The next start runs it before the use cases start or a window opens (`start/real/catch_up.rs`), and ends. The setup
   opens the app again as that start was to open it: in its window, or in the tray (`/REOPEN=tray`) for a start at logon.
   It hands over no "updated from", so the app doesn't say **Updated to** a second time.

`updates\caught-up.txt` names the version tried, written before the setup runs: one that fails puts the old program back
as for any update and isn't run again. A version that can't be written down isn't tried. A newer version already
prepared goes first, since its own setup does the same. Portable copies, builds from source and copies in protected
folders never do any of it, and a test-driven run never does.

The setup also renames its shortcuts when their name differs only in case (`RenewSpelling`): Windows keeps the old
spelling when a file is written over.

## Updates in protected folders go through one prompt (2026-12-23)

A copy in a folder this user can't write (`C:\Program Files\Bounty Board`) used to be refused at **Install**. The probe
(`update::access`, a file created and deleted beside the program) now tells three answers apart: only Windows' error 5,
"access denied", means an administrator could (`FolderAccess::NeedsAdmin`); any other failure is told as
`not_writable` and never raises a prompt. It is asked again at **Restart to update**, since a version prepared by an
earlier run never went through **Install**.

The app then runs its own program with the verb `runas` (`ShellExecuteExW`, `update/rights.rs`) and `--replace-installed
<download>`, and waits for its exit code: 0 done, 1 refused or failed (never 2, a command line's usual code for wrong
arguments). Error 1223, or any other refusal, is `no_permission`. The helper (`update/elevated.rs`) is handled first in
`start::program`, before any window, log file or lock, since it may run as another account. It trusts nothing it is
given, because any program of the user's can start it:

- The program it replaces is its own file. The download must be a plain file called `bounty-board.exe`, opened without
  following links, directly in a folder that isn't a link and whose name is a version newer than the running one.
- It is copied beside the program first (`bounty-board.exe.new`), where only an administrator can write, and that copy
  is what is proven (`download::prove_copy`): the kept `.minisig` must be a built-in key's, its trusted comment must name
  that version's portable build and hash, and hash and signature must match the copy's bytes. Checking the user's own
  file would leave a moment to change it. A failure deletes the copy.
- The reason of a failure goes in `bounty-board.exe.reason` beside the program (the problem's name and a detail), made
  only as a new file. Until 1.1.1 it went beside the download, where any program of the user's could turn the folder
  into a link after the check and so choose where an administrator's file is written. The app reads at most 4 KB of it
  and words it; it can't delete it there, so the helper's next run or the next setup does, and it is read only when the
  helper ended with 1.
- It never starts the new version, which would run as an administrator from then on. The app does, once the helper has
  ended. If that start fails, the old program can't be put back without a second prompt, so the user is told to open the
  app again (`reopen`).
- The old program is still running, so Windows is asked to delete it at its next restart
  (`MOVEFILE_DELAY_UNTIL_REBOOT`). The app's own clean-up tries at every start and logs "access denied" at info.

A copy installed for one user in such a folder takes the same swap, not its setup (`Reach::install` counts it as none):
run as an administrator, a setup for one user would write its shortcuts and its entry under the administrator's account,
which may be another person's. The entry under Installed apps is this user's own, so the app updates it itself
(`record_version`). A copy installed for all users takes its setup (next section).

## The installer installs for all users (2026-12-24)

Until 1.1.1 the setup installed for the current user only. The user decided that every app's installer is for all users
by default: `PrivilegesRequired=admin`, into `C:\Program Files\Bounty Board`. "Only for me" stays in the dialog, and an
existing copy keeps its mode, so nobody ends with two: Setup looks for the earlier install in both places
(`UsePreviousPrivileges`, which it ignores unless `PrivilegesRequiredOverridesAllowed` has `dialog`). The app also
passes `/CURRENTUSER` when it updates such a copy, so the mode never rests on that search alone. A 1.1.x copy doesn't,
and is kept by the search, unless the PC also has a copy for all users: with both, a silent Setup takes the
script's default (`HandlePrivilegesRequiredOverrides` in Inno Setup 6.7.1). It would then move the install for all users
into that person's folder, so the script stops before changing anything when it runs for all users and was given a
`/NOTE`, which only the update of a copy for one user has, and opens the old copy again. That copy says the update
failed; the setup run by hand asks for whom, and **only for me** updates it. If the prompt gets a no there, Setup ends
before the script runs, and the old copy stays closed until the user opens it.

The app tells the two apart by where the entry under Installed apps is (`installed::found`: `HKCU` or `HKLM`). A copy
for all users only its setup changes: the app never writes that entry, never swaps the program, and never catches up
with its own setup. Its update (`update/all_users.rs`):

- **The prompt comes before the app closes.** The app runs its own program as an administrator, `--replace-installed
  <setup> <its process>`. A "no" leaves the app open as it was, so nothing has to open it again.
- **The setup that runs is a copy the user can't change.** The helper copies the download into the install folder,
  proves that copy and starts it, under the same rules as the swap above. Running the file in the user's folder would let
  any program of theirs put another in its place between the check and the start. Windows deletes the copy at its next
  restart; the next update writes over it and uninstalling deletes it. In a folder of the user's choosing that others can
  write, this protects nothing, but there the program that asks for the rights could be replaced as easily.
- **The helper checks the entry too**: it runs a setup only for a copy installed for all users, and never swaps such a
  copy's program, whatever it is asked.
- **It touches nothing in the user's folders**, where a link could send an administrator's write or deletion anywhere.
  Why the helper failed is told beside the program, the log is `setup.log` in the install folder, and there is no
  `/NOTE`: the note stays, names that log, and the next start reads it. When it names the running version the update
  finished (`UpdateInstall::updated_by_setup`, **Updated to**); otherwise the setup stopped part-way, as for any
  installed copy.
- **The user's own process opens the app again**, not the setup, which runs as whoever answered the prompt: possibly
  another account, whose Explorer or data folder would be the wrong one. Before it closes, the app starts a copy of its
  own program from the updates folder (`--reopen-after-setup`), which waits for the setup's log to end ("Log closed.",
  ten minutes at most, or half a minute without a log) and opens the program, whichever version is there by then. A copy,
  because a process of the installed program would hold the file the setup replaces. The version replaced reaches the
  opened app in the note.

Start at logon and the app's AppUserModelID stay each user's own (`HKCU`): uninstalling removes those of the person who
uninstalls. Another user's start-at-logon value is left naming a program that is gone, which Windows passes over.

## The map's tile cache is held to 200 MB (2026-12-22)

Flet kept no tiles; the Rust map keeps every tile it fetched (`platform/map-tiles`), up to four services at every zoom
to 16, so without a bound the folder only grew. `tidy` runs on the tile thread at the first tile kept in a run and
every `TIDY_EVERY` (2000) after, so an app left in the tray for weeks is tidied too: it deletes `.part` files older
than `PART_GRACE` (10 minutes: a write a killed run never finished), tiles not written for `KEEP_FOR` (90 days, three
times `MAX_AGE`: a tile shown past its age is written again, so one this old has not been shown for two months), and
then the oldest tiles while the rest take more than `CACHE_LIMIT` (200 MB, a few thousand tiles: whole regions at
street zoom in both themes). Anything else in the folder stays. Picture folders get the same sweep of their own
`<copy>.<random>.part` files: before the first picture a run saves, and in the product pictures' clear-out, where a
temp file older than ten minutes before the listing goes; one being written is always younger.

## The licence screen keeps the updater and Settings within reach (2026-12-22)

Python's licence screen replaced the whole window: no notice of a new version, no Settings, and no link to a key. The
standards ask that a copy that isn't licensed can still update itself and reach Settings, so the window draws, while
locked, a bar above the licence screen with the header's notice of a new version (**Install**, **Restart to update**,
or one that only tells and opens Settings at Updates) and a **Settings** button; Settings opened from there has **Back
to the licence** in its place. What the window is handed for it is optional (`workspace::lock_with` and its
`LockDoors`: the notice and a Settings tab of its own); `workspace::lock` alone draws the licence screen as before. The
tabs are still made only once the app is licensed, so the Settings of the licence screen is its own entity
(`SettingsTab::for_licence_screen`: Licence, Appearance, System, Updates and About; where the app is and what it
follows wait with the tabs), the window does only what may be done locked of what it asks (its updates, following the
licence), and the page it shows is not remembered: every lock starts at the licence screen. The screen also has **How to get a key**,
which opens `https://clavren.breren.com/apply?product=<code>` (`ui/licence::apply_page`, the product code the licence
holds) in the Windows default browser until the screen is given the one picked in Settings (`set_link_opener`).

## The licence is followed wherever it was checked (2026-12-22)

Settings › Licence has **Check now**, which Python's had not, while there is an activation to confirm: a copy never
activated, or one whose activation was revoked (the revocation drops it), gets none, since `Licence::check` would answer
there without asking (`Stood::checkable`, as the licence screen offers it only when needed). It runs `Licence::check` as a background job, which tells
no listener, so the tab then asks the window to follow the licence (`Request::FollowLicence`), which looks at it on the
window's loop as after the daily check: the licence screen comes back when it no longer holds. The section reads the
licence as it is drawn instead of when the tab was opened, and the window redraws after every look at the licence,
so the daily check's answer shows while Settings is open. The licence screen, made as the window opens and kept,
compares the licence with what it last saw each time it is drawn and says the new standing when it changed; what an
answer said (a key refused without asking) stays while the licence itself is as it was.

Since the window reads `Licence::status` on every frame, a check or an activation never holds the licence's state lock
while it writes the licence file: `Licence::write` works the new state out under the lock, saves it with the lock let
go, then puts it in place, the times `status` saw meanwhile seen again by it (so a clock set back during a save still
counts); a second mutex lets one change run at a time, and a save that fails changes nothing.

## A build from source offers nothing about new versions (2026-12-22)

Python's Updates section was the same in every build, and its header told of a new version in a run from source too.
The updater standard says a build from source never updates itself: in one (the install port has no app folder,
`UpdateInstall::supported`), the Updates section shows the version and "This copy was built from source. Update it with
git pull and a new build." (`settings.updates.from_source`) and nothing else, `UpdateActions::header` offers nothing,
and the section's Check now asks nobody. No `UpdateWatch` is made there (`composition::build`),
so nothing asks the forges.

## A 0.x database at 0013 or 0014 is taken over too (2026-12-22)

The hand-over first took only a database at the Python app's last Alembic revision (0015, 0.19's) and asked for any
other to be opened by 0.19 first. But 0.14 to 0.18 leave revision 0013, and a 0.x copy's updater (there since 0.17.0)
sees only the newest release: 0.17 and 0.18 update themselves straight to 1.0, which then refused their data, with no
0.x left to update to from inside them. The two later revisions only create tables and indexes (automatic entries,
0014; their rules and skips, 0015), already in `schema.sql`, so the hand-over of a database at 0013 or 0014
creates them in its transaction, after the backup and before `schema_version` records version 1, from
`revision_0014.sql` and `revision_0015.sql`, which a test keeps equal to the end of `schema.sql` statement for statement;
the result is the database a 0015 one becomes. The backup kept from an earlier start must be at the same revision as the
database, or it is replaced. Anything older than 0013, or unknown, is still refused untouched with the box asking to
install and open 0.19, which takes any older database on: `startup.database_older` was rewritten in all seven
languages to name Bounty Board 0.19.0 and the address of its release page
(`https://github.com/Ran-n/bounty_board/releases/tag/v0.19.0`), so the box says which version to install and where.

## The Python app leaves main (2026-12-23)

With 1.0.0 released, `main` holds only the Rust app; the 0.x Python app (`src/`, `tests/`, `pyproject.toml`,
`uv.lock`, `alembic.ini`, `scripts/build_windows.py`) is kept on branch `python`, never deleted. The rewrite's Python
tools that went with it (the goldens' generators, the ported-test report and the port map's checker) were never on that
branch: tag `v1.0.0` is the last commit holding them and the Python app together. Its CI went with it: `.github/workflows/ci.yml`, GitLab's
`check` job, and the `python`, `python-lint` and `goldens` jobs of `scripts/ci.sh`, whose no-argument run is now `rust`
on Windows and `rust-lint` elsewhere.

- **The goldens stay, as fixed reference data.** `crates/*/*/goldens/*.json` are what the 0.x app computed; the crates'
  tests still compare with them, in the jobs they already ran in. Nothing on `main` recomputes them: to regenerate one,
  run `scripts/rust_goldens.py` at tag `v1.0.0` and copy the file over; a rule changed on purpose has its golden
  edited by hand. The tests that compared with the Python tree only while it was there (the locale bytes, the Alembic
  heads, the saved pages of the official site, the settings golden file) went: the goldens already hold the same data.
- **What the Rust app still reads of 0.x stays:** the 0.19 installer script (`installer/bounty-board-0.x.iss`, which the
  installer test upgrades), the hand-over fixtures (`python_0015.db`, the 0.x data folder) and `driver_0x.py`, run by a
  real 0.19 copy's own Python.
- **Three maintenance scripts stay in Python**, since nothing in the Rust build replaces them and each writes a
  committed file: `rust_credits.py` (standard library only), `rust_icon_font.py` (fontTools) and
  `tcg_plus_messages.py` (httpx, now writing `crates/platform/tcg-plus/messages`). Each names its own dependencies
  in an inline `# /// script` block, so `uv run scripts/<name>.py` needs no project environment.
- **The "Ported from `tests/…py`" lines** in the crates' module docs stay as they are: history of where each test came
  from, the paths on branch `python`.

## A proxy variable that can't be used stops the start (2026-12-23)

ureq skips a proxy variable it can't parse, so a mistyped `ALL_PROXY` (`sock5h://…`) sent every request straight out,
showing the user's own address to each site without a word. `platform/http`'s `environment_proxy` makes it an error, as
httpx's was: the app says it couldn't start and the log names the variable, never its value, which can hold a password.
With no variable set the app goes straight out, as it always has.

## New versions are looked for at every start, on a thread of their own (2026-12-27)

The check for a new version ran after the scheduler's check of the site, which can take minutes, and then once a day, so
a release could stay unannounced while the app was open. `UpdateWatch` (`model/update`, `watch.rs`) now makes it on its
own thread, `bounty-board-update`: 2 s after the start, so the window is drawn first, then every hour, and 15 minutes
after a check that failed or found a release whose files are still going up. No saved time puts the check at the start
off. It looks at the clock every minute, so a PC that slept checks as soon as it is back. A quit doesn't
wait for it, because it only reads. It also tells the window of a check somebody else made (an installed copy that
fetches its own setup at a start makes one), so what that one found is on screen within a tick.

## The language is changed with one control, a flag (2026-12-27)

`ui/shared`'s `languages::language_picker` is the only way to change the language: the flag of the one in use, which
opens a list where each is its flag and its own name. Settings → Appearance shows it with the name; the licence screen
shows the flag alone, in the corner, for someone who can't read that screen yet.

- **"System" is no longer in the list**: it isn't a language and has no flag. Until one is picked the app follows
  Windows (`Settings.language` empty) and shows that language's flag; whoever picks one keeps it.
- **Settings stays reachable from the licence screen**, although the language-picker standard leaves the language as the
  only setting before a sign-in: the licensing standard asks for it, so a copy that can't activate can still be repaired
  and updated.
- **The flags are the app's own drawings** (`ui/shared/assets/languages`, one size, 3:2, thin border), not the countries'
  pictures (`assets/flags`), whose shapes differ and which have no Galicia. gpui 0.2.2 gives a drawing's pixels red first
  and draws them blue first, so `languages.rs` swaps them; a test on the colours fails if gpui starts doing it.
- gpui has no accessibility tree, so the control's name ("Language: Galego") is its tooltip.

## The README's screenshots are SVGs holding both themes (2026-12-23)

GitLab and Codeberg drop `<picture>` and always showed one theme. Each `docs/screenshots/<name>.svg` embeds the light
and the dark PNG and shows the one of the reader's mode with `prefers-color-scheme`; `tests/desktop/screenshots.rs`
writes both in one go, so they never drift apart. The fixed badges are files too (`assets/badges`, shields.io's own
output), because GitHub's image proxy times out on shields.io now and then; only the version's stays live.
