<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.829004
+ Revised: 	2026/12/20 14:21:01.458098
-->

# Design decisions

Where the Rust rewrite departs from the usual project layout or from the plan's first wording
([`rust-rewrite.md`](rust-rewrite.md)), and why. One entry per decision, newest last.

## Crates in group folders (2026-12-15)

The approved Rust + gpui skeleton puts crates in `crates/{app,model,ui,platform,tools}/<crate>`. Bounty Board
keeps it, with a workspace `members = ["crates/*/*"]`, so a crate's group is its folder: the dependency direction
(see "Dependency direction" below) can be read from
the paths.

## The Python app stays on the branch until 1.0 (2026-12-15)

`src/`, `tests/` and `pyproject.toml` stay on `rust` until the parity sign-off. The differential goldens
(`scripts/rust_goldens.py`), the ported-test report (`scripts/rust_port.py`), the byte-for-byte locale check and
the bridge test all read the Python app; they are removed with it when `rust` merges as 1.0.0.

## Locale files copied, checked byte for byte (2026-12-15)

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

## Formatting at rustfmt's defaults (2026-12-15)

As Orin: no `rustfmt.toml`, so lines wrap at 100. The Python code's 120 is ruff's setting and stays there.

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

## No release key built in until the user makes one (2026-12-16)

The Python app pins its release key (`TRUSTED_RELEASE_KEYS = {"r1": ...}` in `adapters/release_signing.py`) and
checks each zip's `.sig` (an Ed25519 signature of the `.b3`'s hash) against it. This app checks a `.minisig` in
minisign's format against `RELEASE_KEYS` (`crates/model/update/src/signature.rs`), which is empty: the plan's
"Keys" gives this app a new primary and backup key pair, made by `bounty-board-sign keygen` and kept GPG-encrypted
in `~/.release-keys` and in the user's KeePass. A secret key is the user's to make and keep, so no agent makes one;
until the user runs `keygen` and the two public halves go into `RELEASE_KEYS`, a release build trusts no key and
refuses every download as not signed by a trusted key (`bounty-board-sign keys` says no key is built in). `r1` is not reused for the
`.minisig`: it stays the key of the bridge files only (`tools/release`'s `BRIDGE_KEYS`), so the 0.x copies keep
updating while it is retired. Must be done before the first release of this app; debug builds take a test key from
`BOUNTY_BOARD_UPDATE_KEY`, so every update test runs meanwhile.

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
from every locale then.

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

Until then a run without `--test-driver` is refused before anything is written: it has no real adapters to run on, and
would only create files in the user's own data folder. A driven run is refused in the same way without a
`BOUNTY_BOARD_HOME`, or with one that is the user's folder, inside it or around it.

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
kept, and the demo world draws the picture. At most 8 are read at once. What gpui read, or failed to, it keeps until the
app ends, so a picture that failed once is tried again only as the saved copy the next check makes.

## Text that can be copied is selected one text at a time (2026-12-20)

gpui 0.2.2 has no selectable text. `ui/shared`'s `SelectableText` stands where Python said `selectable=True`, and like
Flutter's each text has a selection of its own. Flutter's menu with "Copy" under the right button is not there: Ctrl+C
copies, as in the app's fields.
