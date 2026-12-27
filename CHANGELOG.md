<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/10/04 15:29:19.674005
+ Revised: 	2026/12/27 12:28:08.981922
-->

# Changelog

All notable changes to this project are documented here.

---

## [Unreleased]

## [1.3.0] — 2026-12-27

### Added
- The flag of the language in use in the corner of the licence screen: a click opens the list of languages, so nobody has to read that screen to change it

### Changed
- **New versions are announced seconds after every start**, no longer after the check of the site, and looked for every hour while the app is open instead of once a day; a check that failed, or found a release still going up, is made again after 15 minutes instead of an hour
- Every language is listed with its flag and its own name, all the flags drawn sharp and at one size

### Removed
- **System** from the list of languages: the app follows Windows' language until one is picked

## [1.2.0] — 2026-12-24

### Added
- A check for known vulnerabilities in the dependencies (`cargo audit`) in `scripts/ci.sh lint`

### Changed
- **The installer installs for all users by default**, into `C:\Program Files\Bounty Board` with an administrator's permission; "only for me" is the second choice. A copy already installed for one user stays that way when it updates
- A copy installed for all users updates through the new version's setup after one Windows prompt, shown before the app closes; the setup is proven from a copy in the install folder, and a process with the user's own rights opens the app again
- The checks run on the PC before each push; GitHub runs them only for pull requests, `ci/**` branches and by hand
- The rewrite plan marks the live tests as passed: the two of Tixr's page, refused through Tor, passed over a direct connection

### Removed
- Codeberg from the README, the user guide and the developer docs: the project is published on GitHub and GitLab only
- GitLab's pipeline: it repeated the lint, and its upcoming release is now made by hand when the release is published

### Fixed
- The administrator step of an update wrote its failure note in the user's own folder, which another program could have pointed elsewhere: it writes it beside the program
- The rendered test of Settings' System section, which on a busy PC could turn the wheel once too often: turning the wheel waits until every notch is drawn
- Tests of a server that is unreachable or down for a moment, which failed now and then when another program or test was given its port: they hold the port
- The test of a background check that finds a new version while Settings is open, which failed now and then: it waits for the header too

## [1.1.1] — 2026-12-23

### Changed

- Changed the licence in **Settings → About**: its name opens the text on GitHub instead of unfolding it there, and **Third-party licences** opens them as a text file
- Changed the Rust rewrite's checklist to what 1.1.0 settled: the release first look is done

### Fixed

- Fixed Breren's logo in **Settings → About**, drawn with red and blue swapped and its rings broken

## [1.1.0] — 2026-12-23

### Added

- Added updates for copies in folders only an administrator can write (such as `C:\Program Files`), through one Windows prompt; the helper it allows refuses any path Windows would cut short
- Added the keyboard to the map's pins (one stop of Tab, then the arrow keys, Enter and Escape) and to the texts that can be copied
- Added a **Troubleshooting** table and a **Help** section to the user guide, and a line of links between the documents in `docs/`
- Added to the user guide's known limitations that screen readers can't read the app
- Added tests of what the update helper refuses and of Windows' progress dialog, made without being shown

### Changed

- Changed installed copies to update through their own installer, run without a window once the app has closed, so shortcuts and the Installed apps entry stay as a fresh install leaves them; a setup that stops part-way puts the old version back and opens it, and it says so, naming the setup's log (1.0.0 itself still swaps only the program)
- Changed a start with a proxy variable (`ALL_PROXY`, `HTTPS_PROXY`, `HTTP_PROXY`) that holds no usable address: the app doesn't start and its log names the variable, instead of reaching every site straight from your own address
- Changed the README: every screenshot follows the reader's light or dark mode on every forge, the fixed badges are files of the repository, and it links the contributors, the design decisions and what is planned; its Map picture is the Rust app's, with real map tiles
- Changed the Galician texts that mixed in other wordings (**Correo** for email, **Agochar** and **Amosar** throughout, **Recordatorio** for a reminder) and made the French ones spell **événement** one way
- Changed "GitHub" to "GitHub / GitLab" in the message of a check for a new version that failed, since both are asked

### Removed

- Removed the Python app (0.x) and its CI from `main`; its code stays on the `python` branch, and the golden data it computed stays as the tests' fixed reference
- Removed two texts no screen showed (the titles of the 0.x save dialogs)

### Fixed

- Fixed installed copies that an older updater swapped, by running their own version's setup once, at the start after it was downloaded; a shortcut whose name differs only in capitals is renamed
- Fixed the first window opening with its title bar above the top of a low screen (1366 × 768, or 1920 × 1080 at 150 %), where it couldn't be dragged or closed: it is made to fit
- Fixed cancelling a store event in the TCG+ window: signed in there as someone else, that account no longer becomes the player's
- Fixed the logs and the diagnostics zip naming the Windows user when the name has a letter such as `İ`: the home folder is written as `~` for every name
- Fixed lost log lines while another program holds an old log file: they are written and the rotation is tried again
- Fixed the memory pictures took, which only grew while scrolling: each is kept at most twice as wide and high as it is drawn, and those seen longest ago go once all take 256 MB
- Fixed a quit waiting up to two minutes when Telegram had asked for a pause between messages
- Fixed an update failing part-way on a computer with an environment variable that isn't valid text
- Fixed **Start at logon** showing as off when Windows holds the same command in other capitals
- Fixed **Save diagnostics…** leaving a broken zip when it couldn't be written whole
- Fixed the first automatic entry after a start reading TCG+'s site version in the second registration opens: it is read when the entry is prepared, so the entry itself is one call
- Fixed an automatic entry turned off by hand being turned on again by a rule that ran at that very moment
- Fixed the **Registered** filter being lost, or hiding every event, while Windows' credential store couldn't be read
- Fixed automatic entry rules entering players while the app isn't licensed
- Fixed a new version not being looked for while the app's database fails
- Fixed the cross of a TCG+ window doing nothing while the site can't be reached, a session staying in the window's profile when it was closed on another site, and a rare hang on closing it
- Fixed tournaments told as removed when some venues of their page couldn't be read, and a listed tournament told as back because an old removed one looked the same
- Fixed alerts not being sent when their pictures couldn't be looked up: they go without them
- Fixed what followed the PC's clock being put back: checks, automatic looks for a new version and a rule's retries stopped until the old time came round again, due alerts could go out at every look, and new store events could be stored without an alert
- Fixed the Tournaments tab staying empty on a fresh install when it was opened before the first check ended
- Fixed a save dialog's file name: an extension of your own is kept, and an existing file is never written over unasked
- Fixed a quit losing changes that were still being saved: alerts and rules, players, who's going, alerts marked read and sign-outs
- Fixed a home looked up slowly replacing one set meanwhile
- Fixed the scroll bar taking clicks meant for a menu above it, and a slider, scroll bar or map that kept following the pointer after the button was let go outside the window
- Fixed the keyboard's place being lost when the pressed control switches itself off while it works
- Fixed map tiles that failed once staying blank until the theme changed: they are asked for again after a minute, and the note shows only for tiles in view and goes once the map is drawn
- Fixed the Stores tab starting a thread for every event listed; the reads wait in line
- Fixed the filter by type hiding every store event when **All** was clicked before any was listed
- Fixed German calling the prizes a price list, and two Japanese email errors naming fields by other names than Settings
- Fixed "Read from TCG+ at" before a date in six languages
- Fixed the expiry date missing from the licence screen from the second day after a licence ended
- Fixed the logs naming settings' values, a ticket page's full address and, to mail servers, the PC's name; the diagnostics zip also hides the favourite stores, the stores and events left open and the store search, and its logs name neither a store nor an alert's text
- Fixed a picture left empty for good by a power cut while it was saved, and an icon file made to keep the app decoding for hours
- Fixed the `desktop-real` workflow's window drag, which now and then never began: the first move is made again until Windows is moving the window
- Fixed the screenshot tests failing now and then on a busy computer that still showed the frame before: a capture that differs is taken again for up to 3 seconds
- Fixed the `desktop-real` workflow's Japanese IME check, which timed out on Windows Server 2022: it runs in a job of its own on windows-2025, where the IME's switch back from Japanese doesn't wait ten minutes for a user service the runner image turns off

## [1.0.0] — 2026-12-23

### Added

- Added **Cancel** beside a new version's download progress (an ✕ at the top of the window, a button in Settings › Updates): it stops the download, deletes what it saved and offers **Install** again
- Added a GitHub workflow (`desktop-real`, started by hand) that runs the tests needing the real mouse, keyboard, tray, a TCG+ window in sight and a real notification on a runner nobody uses, so they no longer wait for the maintainer to leave the PC
- Added the notice of a new version (with **Install** and **Restart to update**) and a **Settings** button above the licence screen, and **Back to the licence** in the Settings opened from it, so a copy that isn't licensed can still update itself, change its language and theme and confirm its licence; the key field is ready to type in when the licence screen comes back
- Added a **How to get a key** link to the licence screen, which opens the licence server's page for Bounty Board (`https://clavren.breren.com/apply?product=bounty-board`)
- Added **Check now** to Settings › Licence of a copy with an activation to confirm: it asks the licence server in the background, is dimmed while it asks, says why when the server can't be reached, and the window follows its answer (the licence screen comes back, saying why, when the licence no longer holds)

### Changed

- Changed the app to a Rust rewrite that does everything 0.x does and keeps your data, settings and TCG+ sign-ins
- Changed how your data moves to 1.0.0: the app saves a backup beside it, then takes it over, whether 0.19 or 0.14 to 0.18 left it (0.17 and 0.18 update themselves straight to 1.0; 0.14 to 0.18 leave revision 0013); data from a version older than 0.14 is left untouched with a message asking to install and open Bounty Board 0.19.0 first, with the address of its release page
- Changed a start on data a newer version wrote: the app checks for a new version at once, even with that version skipped or the automatic check off, and offers it in a Yes/No box under the newer-data message; Yes downloads it with Windows' progress dialog (whose **Cancel** stops it), checks it and opens it, and the message alone, as before, only comes when nothing can be offered; a build from source never asks the forges and shows the message alone
- Changed the window to one the app draws itself: the same ten themes and seven languages, with every control reachable by keyboard and the one in use outlined
- Changed the release signature to one anyone can check with minisign, made with a new release key whose public half is in the README; 0.x copies still update with the old one
- Changed the Windows downloads to a single portable program (`bounty-board-<version>-windows-x86_64-portable.exe`) and a per-user installer (`…-windows-x86_64-setup.exe`) that upgrades a 0.x install in place, keeping its entry under Installed apps and its start at logon; 0.x copies still update from `bounty-board-<version>-windows.zip`
- Changed the installer to need Windows 10 version 1809 or later, and to put the app's Start menu entry under its own name, which Windows shows its notifications with
- Changed the installer to name Breren as the publisher, with `https://breren.com` as its link, so Installed apps says the same as the program's own properties (it said Ran#)
- Changed uninstalling to also remove the name and icon the app registered for its notifications (`HKCU\Software\Classes\AppUserModelId\com.breren.BountyBoard`)
- Changed Back on a store page to bring the Stores list back to where it was scrolled, instead of to its top
- Changed a theme change to repaint the window in place, keeping what is typed, opened and scrolled
- Changed the TCG+ sign-in window and the hidden page reader to go through the proxy that `HTTPS_PROXY`, `HTTP_PROXY` or `ALL_PROXY` names (minding `NO_PROXY`), as the rest of the app does, instead of always taking Windows' own proxy settings
- Changed the Rust checks on GitHub to run side by side in cached jobs on Windows Server 2022, on a desktop of 1920 x 1080 at 100 %, so a run takes 12 to 13 minutes with a warm cache instead of over an hour
- Changed About in Settings to fit its window, with the version under the app's name, and to hold the licence in a **Read the licence** fold that opens in place, with the third-party licences (icons, flags, places, maps and libraries) at its bottom under **Third-party licences**
- Changed the checks CI runs into one script, `scripts/ci.sh` (jobs `python`, `python-lint`, `lint`, `domain`, `ui-1` to `ui-4`, `app`, `goldens`, `rust`, `rust-lint`), which the workflows call: `bash scripts/ci.sh` before a push runs the same checks as CI on this PC
- Changed GitLab to run its pipeline only for main, tags, merge requests and by hand, not for every push, to save its scarce free CI minutes; GitHub still checks every push
- Changed the Rust checks to run on pushes to `main` too, on GitHub and GitLab (and on GitLab merge requests), so a change to the 1.0 app on `main` is checked before the next tag
- Changed the README's **Run from source** to build and run the Rust app with `cargo run --release -p bounty-board` (and `-- --minimized`), its **Built with** to the Rust stack, and its SmartScreen note to the portable program instead of the 0.x-only zip
- Changed the developer docs (`docs/architecture.md`, `docs/development.md`) to describe the Rust app's crates, ports, adapters, use cases and database, the two release feeds a test run must replace (`BOUNTY_BOARD_RELEASES_URL` and `BOUNTY_BOARD_GITLAB_RELEASES_URL`) and every variable the tests and the app read
- Changed the automatic update check to try again an hour after a check that failed (offline, both forges refusing), instead of waiting a whole day; a check that worked still waits 24 hours
- Changed a version downloaded in an earlier run to be checked again against its release's signature and checksum, kept beside it, before it is offered and again just before **Restart to update** puts it in place; one that changed, or has no signature beside it, is deleted and never run
- Changed the map's saved tiles to stay within 200 MB: at the first tile saved in a run and every 2000 after, tiles not saved again for 90 days, and then the oldest past 200 MB, are deleted
- Changed the Spanish, French and Galician wording of a version with no download for this system ("… pero aún no hay descarga para este sistema", "… mais n'a pas encore de téléchargement pour ce système", "… pero aínda non hai descarga para este sistema"), which used "version" twice for two things
- Changed the Updates note in Settings, in every language, to say the app looks for new versions on GitHub and GitLab, as it does
- Changed Settings › Licence to show where the licence stands as soon as a check ends, the daily one included, instead of only when the tab is opened again
- Changed Settings › Updates in a build from source to show only the version and "This copy was built from source. Update it with git pull and a new build.", with no switch, **Check now**, **Release notes** or **Skip this version**, the header to offer no new version in such a build, and the app to look for none there

### Fixed

- Fixed an update whose new version Windows wouldn't start leaving Installed apps showing the new version while the old one ran on: the version is recorded only once the new one runs, every start brings a record that names another version up to date, and the major and minor numbers are written with it
- Fixed half-written picture and map tile files left by a run that was killed or crashed while saving staying for good: they are deleted, once ten minutes old, at the next run that saves a picture or map tile
- Fixed the Spanish, French and Galician email messages pointing to a Settings section called "Email" that doesn't exist: they name it as Settings shows it ("Correo", "E-mail")
- Fixed a password, token or player detail typed just before quitting being lost: the app now finishes saving it before it closes, also when Windows signs out or shuts down
- Fixed the README's version badge, which still showed 0.18.0 after 0.19.0 shipped
- Fixed a start on a data folder that can't be used (or whose log can't be opened) ending without a word when started from a shortcut: a box now says so, in your system's language, with the reason
- Fixed an update from 0.x through the bridge ending without a word when its data folder or log can't be used: a box now says so, in your system's language, with the reason; the update itself never waits for it
- Fixed the log's first lines (and `about.txt` in Save diagnostics…) not naming the Windows version the app runs on, as 0.x did
- Fixed a click on the header's new-version notice right after the window opened landing on the status line beside it: the notice now sits beside **Check now**, so it no longer moves as the status line's words change
- Fixed the map now and then showing home's tooltip instead of a venue's when the venue's dot lies over the home pin
- Fixed the saved product pictures growing by one copy of every picture at each check (thousands of files over time): a copy no product shows any more is now deleted after the check, so `product_pictures\` shrinks to what the Products tab shows
- Fixed Settings, About writing a warning to the error log on a light theme, from Breren's logo, each time the app was started

### Removed

- Removed the Codeberg CI workflow (`.forgejo/workflows/ci.yml`), which never ran: Codeberg Actions stay off, as decided

## [0.19.0] — 2026-11-30

### Added

- Added arming a player's chip on a store event that hasn't opened yet: the app enters them the second registration opens, by TCG+'s own clock, and an AUTO-ENTRY alert says how it went
- Added automatic entry rules per player on the Players tab: a store and weekdays (a weekly habit, also set from a store event's details) or event types, armed as soon as matching events are listed
- Added a check of Bounty Board's signature on every update before anything is downloaded: each release file now has a `.sig` (Ed25519 over its BLAKE3 checksum), and an update not signed with the release key is refused

### Changed

- Changed Heroines Battle to a store event type of its own (it counted as "Other"); its alerts stay on if "Other" was ticked
- Changed prize pictures and event banners to enlarge in place when clicked (with ‹ › and *2 / 5* when a prize has several) instead of opening a zoomable viewer
- Changed the date of birth field to typing only, with a hint showing the format, instead of a calendar

### Fixed

- Stopped offering a new version that has no signed build, which could never install
- Fixed going back to an older version after a newer one upgraded the database ending without a word: from this version on, the older copy says to install the newest version
- Fixed any failure before the window opens leaving the packaged app silent: a message box says it couldn't start and names the log folder

### Security

- Removed leaked personal data and a licence key from the repository history on every forge

## [0.18.0] — 2026-11-13

### Added

- Added a Windows installer to every release (`bounty-board-X.Y.Z-windows-setup.exe`, with its `.b3`): it installs for the current user with no administrator rights, in the app's seven languages, adds a Start menu entry and an optional desktop shortcut, asks for a running Bounty Board to be quit first, and uninstalls from Windows' Installed apps (the app, its shortcuts and its start at logon go; the saved data stays)
- Added keeping the installed app's uninstaller and the version Windows lists for it right through updates from inside the app, which still come from the zip
- Added `--installer-only` to `scripts/build_windows.py`, which now also compiles the installer with Inno Setup 6 (`installer/bounty-board.iss`)

### Changed

- Changed the README and user guide to install with the installer; the zip stays as the no-installer download

### Fixed

- Fixed an update install that hit an unexpected error staying on "Downloading…" until the app was restarted: it now fails with the reason, and **Install** can be pressed again
- Fixed a release zip that Python can't unpack (a broken entry, an unsupported compression) stopping the install instead of being reported as a damaged download
- Fixed a licence check crashing, instead of being refused or waiting, on a malformed token header or an unusual `Retry-After` header from the licence server

## [0.17.0] — 2026-11-13

### Added

- Added a new-version notice: at every start and once a day the app asks GitHub for the latest release and, when it's newer, shows it at the top of the window and under Settings → Updates, with **Check now**, **Release notes** and **Skip this version** / **Don't skip** (the check can be switched off)
- Added installing an update from inside the app from the zip: **Install** checks the app folder can be written, downloads the new version with its progress, checks its BLAKE3 checksum, then **Restart to update** closes the app cleanly, swaps the new version into its folder and starts it, which says "Updated to X.Y.Z" once
- Added putting the old version back and starting it, with the reason shown, when the update swap fails (for example an Explorer window open inside the app folder)

### Changed

- Changed the README and user guide to install from the release zip (with a Download for Windows button, the files to pick and the SmartScreen warning) instead of running from source

## [0.16.1] — 2026-11-11

### Fixed

- Fixed the Windows zip crashing at start (0.15.0's never started; 0.16.0 shipped without one): the app now runs on the Python 3.12 that the packaged build bundles, not only on 3.14
- Fixed the packaged app's window connection clean-up failing on Python 3.12, which kept it from exiting after the window closed
- Fixed the packaged app reporting its version as unknown, in its log and to the licence server, and its log saying it ran from source
- Fixed the TCG+ sign-in window and the hidden page window for ticket shops not opening in the packaged app: the Windows zip now ships the interpreter they start
- Fixed start at logon not starting the packaged app: it passed `--minimized`, which the executable reads as a server address

### Added

- Added `scripts/build_windows.py`, which builds the versioned Windows zip and its `.b3` checksum in one step

## [0.16.0] — 2026-11-11

### Added

- Added a licence key from Clavren (clavren.breren.com): the app opens on a licence screen until a key is activated on the computer, checks it online once a day, keeps working up to 30 days offline, shows it under Settings → Licence, and locks again with the reason if the licence is cancelled, ends or this computer is freed from it

## [0.15.0] — 2026-11-09

### Added

- Added ‹ › arrows and the Left/Right arrow keys to go round a product's pictures, with "2 / 5" under the big picture, on its page and zoomed in

### Changed

- Changed every upcoming store event card to show how many players are in out of the places ("12 / 16 players", in the full colour once full), read from TCG+ when the card is shown, without opening Details
- Changed the store entry questionnaire to show one question at a time, moving on by itself after a one-choice answer, with Previous and Next to go back and change any answer

### Security

- Updated oauthlib to 4.0.1 (CVE-2026-49272)

## [0.14.0] — 2026-11-02

### Changed

- Changed the map pins to one look at every zoom: a dot on the venue with a one-line label beside it (city or store and first day, "+N" for more events there), the type, price and every venue in its tooltip; no more three-line pills, flags or merged "N places" pins
- Changed crowded map labels to move left of their dot, or be left off, instead of merging venues: every venue keeps its own dot unless the dots would overlap; labels also turn inwards at the map's edges and keep clear of the home pin's icon
- Changed selecting a pin or switching a chip on the Map to lay the pins out again from what was already read, and panning to stay smooth with hundreds of pins (pins and labels are placed through a grid instead of checking every pair)
- Changed picking home on the map to search only the store events, and only when they are on, instead of running a whole check
- Changed page reads (official site, ticket pages, TCG+) to make up to three tries after a dropped connection, a timeout or a 502, 503, 504 or 429 answer; only reads are retried, never a registration or a cancellation
- Changed the run header in the log and the diagnostics zip to write the data folder from `~`, so a shared log no longer carries the Windows user name
- Changed the sign-in and page windows' log files to be moved aside once they reach 1 MB instead of growing without end

### Added

- Added a list of the venues on a map pin that zooming can't split (a store and a tournament in one building, two stores in one mall): a tap opens it in the side panel, each row opens that venue's panel, and it is remembered between runs
- Added a muted *Map tiles unavailable* note when the basemap can't load (offline), instead of a blank map with no reason
- Added quitting cleanly (scheduler, tray, database, instance lock) on Ctrl+Break, on closing the console the app was started from, and on SIGTERM, also while the app is still starting

### Fixed

- Fixed email alerts sending the mail server login over TLS without checking the server's certificate or name
- Fixed the home location appearing in log files, the diagnostics zip and error messages when searching store events or geocoding
- Fixed player names being written to the log and stored with each delivery; the Alerts tab and test results still show the names, looked up when shown
- Fixed links that aren't web addresses (a scraped `file:` or `-flag` link) being handed to the browser, a toast or Windows
- Fixed a crash in the middle of a check leaving it unfinished and starting it again every minute; it now backs off 15 minutes and still sends the alerts it had found
- Fixed one broken tournament page cancelling the whole check; only that page is reported
- Fixed the *site layout changed* warning being sent again at every retry; it goes out once per outage
- Fixed store and product search problems leaving the header after a minute while they lasted, never showing at all when the rest of the check went fine, and failed checks never showing there
- Fixed two background lookups sometimes running at once, breaking the geocoder's one request a second
- Fixed one channel's or one player's failed alert hiding what the other channels had delivered
- Fixed one player's unreadable TCG+ session stopping the other players' entries from refreshing
- Fixed widening the Stores radius after a search cut short by too many results acting as if the area were already searched
- Fixed the release-day product alert being missed when the app wasn't running that day; it is sent up to 3 days late
- Fixed a store event's registration opening showing in the store's time in its history and in local time in the alert
- Fixed venue regions for addresses ending in "Czech Republic", "Holland", "Türkiye", "Great Britain" or a country code ("Madrid, ES")
- Fixed birth dates like "20000101" and BANDAI IDs with characters like "²" being accepted
- Fixed an event period with an impossible year ("Sep 0000") stopping the check
- Fixed an event on its last day being called *ended* in removal alerts
- Fixed calendar files breaking on line breaks in event details or links
- Fixed next year's edition of a tournament at the same venue being reported as the old one *back* with a new date
- Fixed one malformed event in a TCG+ answer dropping the whole list, and an infinite entry fee dropping the page
- Fixed a TCG+ firewall or maintenance page being reported as *the site's layout changed* instead of unreachable
- Fixed cancelling a TCG+ entry trying the event's number before the entry's own
- Fixed store event times of stores with a fixed UTC offset being stored as UTC
- Fixed relative registration links on tournament pages, and a prize caption merging into the next prize's name
- Fixed every TCG+ event page asking for the format names again while that read was failing; it now waits 5 minutes
- Fixed deeply nested data on a ticket page stopping the price lookup
- Fixed disabled text buttons (*Mark all read*, *Send test*, *Detect*, *Add to calendar*, *Clear home*…) looking enabled
- Fixed the app becoming impossible to quit or hide when saving the window state failed
- Fixed settings that couldn't be written looking saved; the error is shown and the control goes back
- Fixed a language change putting the map back where it was last saved
- Fixed the window opening off-screen after the monitor it was on was unplugged (each monitor is measured in its own display scale, so a position on a monitor scaled differently from the main one is kept)
- Fixed store events staying stale after setting home in Settings
- Fixed *Save diagnostics* freezing the window while the zip was built
- Fixed Map labels near a pin focused from a card's **Map** button being left off until the map was moved
- Fixed open prizes and players of tournaments hidden by the Map's chips being forgotten
- Fixed picture errors on the Alerts tab showing addresses and English technical text
- Fixed the Credential Manager's own errors escaping unexplained instead of being reported
- Fixed a failed *show the window* request from a second start stopping later starts from showing it, and the port file staying behind
- Fixed toasts failing on control characters in scraped titles or on PowerShell's non-UTF-8 output, and PowerShell being taken from the PATH
- Fixed the Telegram chat search reading the oldest messages instead of the newest
- Fixed a settings file locked by another program (an antivirus scan) being set aside and reset to defaults: a lock that outlasts a few tries now starts the app on defaults, says so in Settings and saves nothing over the file until a restart; a second bad file overwriting the first backup, and one failing listener making a saved setting look unsaved
- Fixed two downloads of one picture writing the same temporary file, and a stalled download never giving up (2 minutes)
- Fixed an answer from the sign-in or page window sent just before it closed being lost, and big non-Latin pages passing the size limit
- Fixed map labels in Japanese being cut off
- Fixed a failed settings write on the Map tab, or when adding a favourite store or picking home, raising an unexplained error; it shows a message, and a failed home pick no longer leaves the map waiting for a click
- Fixed switching between two dark themes (or two light ones) leaving the map in the old theme's colours
- Fixed cancelling a TCG+ entry giving up when the entry list couldn't be read, instead of withdrawing by the event's number
- Fixed a slow TCG+ format-name read holding up every other store event's details
- Fixed quitting waiting out the pauses between a page read's tries
- Fixed a scraped link httpx can't parse (a control character in it) stopping a page, ticket price or picture read with an unexplained error
- Fixed log lines carrying full links and addresses with their user name and password; they keep the site only

## [0.13.0] — 2026-11-01

### Added

- Added remembering the panels left open between runs: tournament histories, prizes and players, store event histories, the Alerts tab's opened entries, the picture shown big on a product's page, and where the map was left with its open panel
- Added migration 0013, an index on the notification log's event page

### Changed

- Changed the check to read the store events, the product list and the event list at once, and the tournament pages and new pages' locations 6 at a time (one after another took about 13 s for 21 pages)
- Changed the background lookups to run side by side: TCG+ entries, venue geocoding, ticket prices (4 pages at a time) and prize and product pictures (8 at a time; 209 pictures took 5 min one by one), each refreshing the window as soon as it is done
- Changed alerts to go out on every channel at once (a slow mail server no longer holds back Telegram), and to several players' own addresses at a time; each channel's messages keep their order
- Changed start-up to load far less: a database already up to date is checked without loading Alembic, Windows Credential Manager is opened directly instead of keyring searching every installed package for a store, and the Flet command line and Flet's web server (about 30 packages; httpx loaded click, rich and pygments from them on every start) moved to a `build` dependency group; a cold start loads about 200 fewer modules, and reading the TCG+ sessions for the first tab dropped from 0.3 s to 0.02 s
- Changed Send test, Detect, Locate and a pasted TCG+ token to run in the background, the button greyed out meanwhile, instead of freezing the window until the server answered; a pasted token is sent once per Enter (it was sent twice), and again unchanged only when the last try failed for lack of connection
- Changed tournament reminders the day before to say *TOMORROW*, as store event and product reminders do, instead of *in 1d*
- Changed long messages to be cut at a word with "…" instead of mid-word
- Changed the delivery chips and test results to name the channel in the language in use (*Desktop*, *Email*, *Telegram*) instead of `toast`, `email`, `telegram`
- Changed the TCG+ sign-in window's log to name only each call's method, path and answer status, never what was sent or received (questionnaire answers)
- Changed the email delivery log to name the kind of refusal only, never the addresses refused
- Updated hypothesis to 6.170.14

### Fixed

- Fixed upgrades deleting data: migrations ran with SQLite's foreign keys on, so re-creating a table to alter it emptied the tables pointing at it; upgrading from 0.5.0 or older emptied the alert delivery log, and upgrading to 0.12.0 emptied the list of who's going to which tournament (data already lost can't be recovered)
- Fixed a bug in reading one source (store events, products or the event list) dropping the alerts the others had already stored and leaving the check unfinished, so it ran again every minute; it is now reported as that source's problem
- Fixed a notifier's unexpected error losing the record of what the other channels had sent
- Fixed event pages whose period names only months ("Sep – Oct, 2026") being alerted as *removed* (behind the removals switch) instead of *ended* once over
- Fixed the year of a registration opening given without one when the tournament's dates can't be read: "1 December" read in November is this December, not last
- Fixed prize pictures whose caption has no letters or digits (a note alone, a caption in another script) never being shown
- Fixed two TCG+ calls for one player refused at the same moment (a lookup and a chip click) signing the player out: the session is renewed once and both use the new token
- Fixed the "too many results" store search problem showing in English in every language
- Fixed the **Cancel entry** button looking the same while busy as when it can be clicked
- Fixed *Check now* and *Check products* staying busy for good when the check ended before the button had switched to busy
- Fixed the Tournaments tab's distance filter being saved as "any" while no home location was set, losing the distance chosen
- Fixed a field's error staying on screen after typing the saved value back
- Fixed a Credential Manager read failure on the Stores and Map tabs showing only *sign in first*, and the Players tab repeating its message on every refresh
- Fixed a store event's details footer reading "Read at" with no time
- Fixed an email alert whose title holds a line break failing with an unexplained error
- Fixed a picture download that returned a web page (a bot check) or a cut-off file being saved and never fetched again, and an oversized picture stopping a Telegram photo with an unexplained error
- Fixed a geocoder answer of an unexpected shape stopping the lookup with an unexplained error
- Fixed the Telegram chat search taking the newest chat of any kind: it now takes the newest private chat, and a group only when no private chat wrote to the bot
- Fixed start-up failing when an unreadable `settings.json` couldn't be moved aside; the app now starts on defaults and says the next save replaces the file
- Fixed closing the app leaving the database and connections open when closing a window failed
- Fixed a test sent to a player deleted meanwhile leaving an undelivered test in the alert log

### Security

- Fixed a toast title or line with a typographic quote (’) breaking out of the PowerShell script that shows it: the toast failed, and text from the sites could run as PowerShell; the toast's XML now goes in an environment variable

## [0.12.0] — 2026-10-28

### Added

- Added answering TCG+ entry questionnaires in the app: clicking a player's chip shows the questions in place (text, number, one choice, several choices; required ones marked \*), **Register** stays dimmed until they're answered and sends the answers with the entry, and answers TCG+ turns down stay on screen to fix
- Added *Enter a number* under a questionnaire's number question while it holds something else
- Added alerts for each player: **Email alerts** (to their Email or another **Alert email**) and **Telegram alerts** (a chat ID, found with the search button) on their card, sending the alerts about the tournaments they're going to and the store events they're entered in, with **Send test**
- Added **Remind only for events I'm going to or entered in** to Settings → Alerts
- Added pictures to Telegram alerts: one message per alert, a product's picture or a tournament page's top prize as a photo with the alert as its caption
- Added waiting and retrying when Telegram's rate limit is hit
- Added a *time clash* message naming the other event when TCG+ refuses an entry because the player is already in one starting within 2 hours
- Added a *not entered* message when cancelling an entry TCG+ no longer has
- Added TCG+'s refusal codes in words, in every language: the app's own text for the ones players meet, TCG+'s own catalog (English, French, Japanese) for the rest
- Added `scripts/tcg_plus_messages.py` to refresh TCG+'s message catalogs from its website
- Added migrations 0011 and 0012 for the players' alert contacts and Telegram switch

### Changed

- Changed error messages to say what kind of problem it was and what to do, in the language in use, instead of the raw error: no connection, site changed, page gone, sign-in expired, a wrong email address or password, a wrong bot token, an unknown or blocked chat, a file Windows refused
- Changed the App password and Bot token fields to show the saved secret, hidden until the eye button reveals it
- Changed the Telegram chat ID search to fill the field and save through it, so a wrong ID is caught like a typed one
- Changed the background lookups to read the players' TCG+ entries first, so a restart doesn't hide them behind slow page reads
- Changed tab switching to leave hidden tabs out of page updates, so clicks and typing stay quick with many tabs opened

### Security

- Updated certifi to 2026.10.23 (PYSEC-2026-4320) and opentelemetry-api to 1.45.1 (CVE-2026-114603)

## [0.11.0] — 2026-10-27

### Added

- Added a log line naming each TCG+ event whose entry asks a questionnaire, with its number of questions
- Added a fallback for a TCG+ cancellation the app can't send: the event's TCG+ page opens in the app's own window, signed in as that player, and once it closes the app checks with TCG+ whether the entry is gone (*cancelled* or *still entered*); the window logs the site's own API calls to `sign-in-window.log`

### Fixed

- Fixed cancelling a TCG+ entry from the app: every TCG+ call now asks for API version `v1` as the TCG+ website does, the only version that has had a cancel route since October 2026, and the empty answer to a cancel counts as done
- Fixed a chip click right after the app starts registering a player who is already entered: their entries are read from TCG+ first, and the chip turns green with *already registered*

## [0.10.0] — 2026-10-27

### Added

- Added reading of ticket pages behind a bot wall (Tixr's DataDome, Cloudflare) in a hidden Edge WebView2 window, so Tixr Regionals get an entry price once Tixr lists tickets; the window keeps its own profile in `page_window\` and logs to `page-window.log`

## [0.9.0] — 2026-10-27

### Added

- Added an order button to the All events tab: **Soon to happen** (grouped into Coming up, On now, Over and No date) or **Recently published** (newest first seen first), remembered between runs
- Added level chips to the All events tab (**Local store**, **Official Shop**, **Regional**, **Major**, **Convention**, **Other**), read from each event page's title and tags and remembered between runs
- Added a radius slider to the Stores tab (5–500 km): the list follows it as it moves, letting go past the area already searched searches TCG+ again at once (*Searching TCG+…* in the header), ↺ goes back to the radius in Settings, and the pick is remembered between runs
- Added **Details** to every store event on the Stores tab and the Map tab's store panel: how many players are in (with a bar towards the places), where the event stands, how places are given, the registration window and the format; **More details** adds the banner, team size, identity checks, the store's phone, conditions, notes, description and the changes TCG+ logged; read when opened, kept 5 minutes, and which are open is remembered between runs
- Added a CI check (format, lint and the tests with the coverage gate) on GitHub, GitLab and Codeberg, with `scripts/ci.sh` to run the same checks locally

### Changed

- Changed **Show removed** on the All events tab to list removed event pages in their own **Removed** group at the end
- Changed **Search within** in Settings → Store events to take up to 500 km (was 50); TCG+ is now asked for the exact radius instead of the nearest of 5, 10, 25 or 50 km, and a new radius there resets the Stores tab's slider
- Changed the SMTP failure message to leave out the recipient's address, as it is written to the log

### Fixed

- Fixed cancelling a TCG+ entry from the app failing since TCG+ dropped its cancel route: the entry's own ID is tried too, and when neither works the event opens on TCG+ to cancel there
- Fixed product alerts showing the plain bell in the Alerts tab instead of their own icon and colour
- Fixed an unexpected error during TCG+ sign-in leaving **Sign in** greyed out, and one on a product page leaving it reading forever; both are logged and shown now
- Fixed the email recipient's address being written to the log, which **Save diagnostics…** includes
- Fixed a connection to the app's local port that never sent anything stopping a second launch from bringing the window forward
- Fixed ended tournaments the site moved to an Archive block coming in with no venue and "【Ended】" in their region
- Fixed `alembic.ini` pointing at a migrations folder that no longer exists, so `alembic revision --autogenerate` failed

### Security

- Updated Pillow to 13.0 for CVE-2026-96636, CVE-2026-114501, CVE-2026-112398 and GHSA-78g4-xqwv-q3g8

## [0.8.0] — 2026-10-12

### Added

- Added **Events that ended** to Settings → Alerts (off by default): alerts when an event or tournament leaves the site because its dates are over, headed **ENDED**
- Added a "Why:" line to every removal alert saying why the event, tournament or store event left the list and what to do

### Changed

- Changed events and tournaments that leave the site after their dates are over to no longer alert as **REMOVED**; **Cancelled or removed events** now covers only ones gone early or without an end date

## [0.7.0] — 2026-10-11

### Added

- Added a **Register on TCG+** filter to the Stores tab (**All events**, **Anyone registered** or one player), remembered between runs and falling back to all events when that player signs out
- Added a ↘ **Hide to tray** button to the window header that hides the window whatever the close setting says
- Added **Pick on map** to Settings → Home location: it opens the Map tab in picking mode, with **Cancel** next to the status line
- Added **Detailed log (for troubleshooting)** to Settings → System, applied at once and remembered; `LOG_LEVEL` still wins and greys it out
- Added **Open logs folder** and **Save diagnostics…** to Settings → System: one zip with the logs, the versions, row counts and your settings with emails, Telegram chat and home masked; the database is left out
- Added a header to every run's log naming the version, Python, Flet, Windows, data folder and log level, and the uptime on the last line
- Added the thread name and milliseconds to every log line

### Changed

- Changed player cards to open with the player's initials, name, username and ID, with the fields in two rows of four and each copy button inside its field
- Changed each player's TCG+ sign-in to sit at the top right of their card, as a pill once signed in and **Sign in to TCG+** / **Use a token** otherwise
- Changed a player's **Delete** to an entry in a ⋮ menu on their card
- Changed store event cards to label their chips **Register on TCG+:** and show registered players in green ("*name* registered")
- Changed the Map tab's corner buttons to zoom in, zoom out and show every pin; picking home moved to Settings

### Fixed

- Fixed errors in window handlers, background threads and async tasks being lost instead of written to the log file
- Fixed Python and third-party warnings going to a stderr nobody sees instead of the log
- Fixed saving settings failing (and the window showing an error) when another program had `settings.json` open at that instant; the save is retried briefly

## [0.6.1] — 2026-10-10

### Added

- Added the `desktop_real` test marker for what only real input shows (title-bar drag, mouse wheel, Ctrl+A)

### Changed

- Changed the app icon to a bold skull and crossbones on a pinned parchment tile that stays readable down to 16 px
- Changed the tray icon to a simplified skull-only design drawn at 32 px
- Changed the default check interval from 6 to 24 hours
- Changed desktop tests to drive the window with posted messages and `PrintWindow`, leaving your mouse and keyboard alone, and to cover every tab, alerts, players, settings, the tray menu, close to tray and restarts

### Fixed

- Fixed the tray menu keeping the old language after the language changed
- Fixed **Show every pin** on the map not moving the camera; pins are now framed for the map's real size
- Fixed failed map camera moves (overtaken by another move or a drag) raising instead of being logged

## [0.6.0] — 2026-10-10

### Added

- Added a **Products** tab with the official product list (boosters, decks, other goods): picture, category, shop tags, release date and price, sorted **Coming soon first** or **Recently announced**, with search, category chips and **Upcoming only**
- Added a page per product: every picture on its official page, description, details, fine print, change history and **Product page**
- Added new product alerts, release date and price change alerts, a reminder before release (`release_remind_days_before`, 1 day by default) and a release day alert
- Added **Check products** to read the product list on its own; product pictures are saved to `product_pictures\` and shown offline
- Added TCG+ sign-in per player on the Players tab, in an app window (pywebview, Edge WebView2) or with a pasted `userToken`; tokens are kept in Windows Credential Manager and an account another player already uses is refused
- Added store event registration: a chip per signed-in player on store event cards and map panels registers that player, a highlighted chip cancels the entry after a confirm, with the reason shown when TCG+ won't take it
- Added which store event types alert you, under Settings → Alerts (all on by default)
- Added a **Type** checklist menu on the Stores tab with a count per type; titles that aren't a known type are listed under their own name (a "Girls Cup")
- Added a browser picker under Settings → System for opening links (the Windows default unless one is picked)
- Added a **Who's going** button on tournament cards and map panels, and a **Going:** line listing who has a ticket
- Added Alembic migrations `0009` (products) and `0010` (product release alerts)
- Added desktop tests that drive the real window with the mouse (`uv run pytest -m desktop`, deselected by default)
- Added `TODO.md` as the project backlog

### Changed

- Changed zoomed-out map pins to small location markers (a cup for tournaments, a shop for stores), with venues on the same spot stacked into one numbered pin; zoomed in, overlapping pins merge into one with their flags and count; click a merged pin to zoom in on it
- Changed tabs to stay built once opened and cards to be reused until they change, so switching tabs and filtering are faster
- Changed saved pictures to be shown from their file path instead of their bytes, so a tab of many pictures renders
- Changed the Settings sections order to Home location, Following, Store events, Alerts, Notifications, Appearance, System

### Fixed

- Fixed the app sometimes never exiting after the window closed, when the Flet client reset its socket on Windows

## [0.5.0] — 2026-10-07

### Added

- Added who's going: each tournament card (and map panel) has a chip per saved player, by username (or name when they have none), to mark who got a ticket; click it again to unmark
- Added a who's going filter on the Tournaments tab (**All tournaments**, **Someone's going**, or one player), remembered between runs
- Added the venue's country to the map pins, as a flag before the city; it comes from the geocoder (venues located before this are looked up again once in the background), else from the end of the address
- Added a flag next to each language in the **Language** picker (Galicia's for Galego)
- Added Alembic migration `0008` for who's going (`attendance`) and the venue's country

### Changed

- Changed map pins to show their details at every zoom (no more dots when zoomed out), smaller and on three lines: flag and city, tournament type, then date and entry price
- Changed store pins on the map to show their details at every zoom too, and made them smaller
- Changed how themes colour the window: status badges are soft tints with readable coloured text, the tournament type is an outlined label so it no longer looks like NEW or CHANGED, selected chips and the selected tab are tinted with the theme's accent instead of grey, card actions use the text colour with an accent icon instead of all-accent links, and text on map pins picks whichever of the theme's light or dark colour reads better

### Fixed

- Fixed failed official site and prize picture downloads logging httpx's two-line error text; they now log one line with the HTTP status

## [0.4.0] — 2026-10-07

### Added

- Added a warning when a tournament page names venues the app couldn't read (a page layout it doesn't know yet): logged and shown as **some pages failed** on every check, and sent once per page as an alert linking to it
- Added Championship Finals pages (organizer names in bold under region headings) and Official Shop qualifier pages (one venue per listed shop, dated from the **Period** block) as tournaments
- Added every venue to new event alerts for pages with several (a mall tour), and an explicit **Location** line when the page gives none or couldn't be read
- Added a live contract test (`uv run pytest -m live`) checking that every venue on every real page becomes a tournament; deselected by default
- Added English, Spanish, Galician, French, German, Italian and Japanese: the window, the tray menu, alerts (toast, email, Telegram), dates, month and weekday names, plurals and decimal separators
- Added a **Language** picker under Settings → Appearance; **System** (the default) follows the Windows display language, and the choice is saved in `settings.json` (`language`) and applied at once, without a restart
- Added store event type chips on the Stores tab (Store Tournament, Store Championship, Pre-release, Release Event, Pirates Party, Extra Grand Battle, Treasure Cup, Other), read from each event's title and remembered between runs
- Added a page per store on the Stores tab (click its name): address, distance, event types, whether its events alert you, and all its upcoming and past events; the open store is remembered
- Added the `bounty_board.i18n` package (JSON catalogs in `i18n/locales/`, English as source and fallback) and tests that keep every catalog's keys and placeholders in step with English

### Changed

- Changed the favourite ☆ on store cards and map pins to a labelled **Add to favourite stores** / **Favourite store** button on the store's page and map panel
- Changed the store link button from **Store** to **Website**
- Changed store event change records to a language-neutral form, so switching language never shows up as a change; the history shows them in the language in use
- Changed the summary, map and count texts to proper singular/plural forms ("1 upcoming tournament")
- Changed the "Remind before" switch label and the Following note to say "tournament" instead of "Regional", since they cover every tournament type
- Changed the coordinates of a home picked on the map to `lat; lon`, so decimal commas stay readable

### Fixed

- Fixed the Season 1 and Season 2 Finals (Dallas, Utrecht, Santiago, Orlando, London, Puebla, Melbourne) missing from the Tournaments and Map tabs
- Fixed tournament pages without venue blocks being skipped silently instead of reported

## [0.3.0] — 2026-10-07

### Added

- Added local copies of prize pictures, saved after each check under `prize_pictures\` in the data folder and shown offline or after the site drops them
- Added prize table changes to the change history; a tournament whose page's prizes (or title, type, period) changed is marked changed and shows the old and new lists under **History**
- Added the `blake3` dependency for naming saved pictures
- Added Alembic migration `0006`, dropping `ticket_price.manual` and the prices typed by hand (the next lookup reads those ticket pages again)
- Added a country picker to the player's **Country** field (the same searchable flag menu as the phone field); only listed countries are saved
- Added a calendar button to the player's **Date of birth** field, opening on the year grid; the date can still be typed
- Added the location to new event alerts (headline city and a **Location** line), read from the new page itself
- Added tournament pages for a single venue (conventions with a tournament, BANDAI CARD GAMES Fest): each becomes one tournament on the Tournaments and Map tabs, its region inferred from the address's country
- Added **Middle East** to the followable regions
- Added store events from Bandai TCG+ (store tournaments, Store Championships…) within a chosen radius of home, on a new **Stores** tab grouped by day
- Added favourite stores, whose events always alert, and alerts for new, changed, cancelled and removed store events within the alert radius
- Added store event reminders and registration-opening alerts
- Added a **Store events** chip on the Map tab with a shop pin per store, its upcoming events and a favourite toggle
- Added picking the home location by clicking the map
- Added a **Username** field and a searchable flag picker for the phone's country to the Players tab; the dialling code is derived from it
- Added Alembic migrations `0004`, `0005` and `0007` for the player's username and phone country, and for stores and store events
- Added the `tzdata` dependency for store event time zones
- Added `flet build` packaging settings and its `src/main.py` entry point
- Added the README logo and a Players screenshot

### Changed

- Changed the app icon to a pinned wanted poster with a skull and crossbones
- Changed lists and map pins to reuse unchanged cards between renders, so typing in filters and background refreshes no longer lag
- Changed chip toggles on the Map tab to keep the camera where it is

### Fixed

- Fixed the warning for an unreachable ticket page (e.g. Tixr's `403 Forbidden`) spanning two log lines; it now gives only the HTTP status, or the network error's name
- Fixed a ticket page behind a bot wall (Tixr's DataDome, Cloudflare challenges) logging a WARNING on every check; it is expected and now logged at INFO

### Removed

- Removed setting an entry price by hand (the card's **Price** button and editor); the price badge shows only a price read from the ticket page

## [0.2.0] — 2026-10-05

### Added

- Added Treasure Cups and Extra Grand Battles as tournaments alongside Regionals, with type chips on the Tournaments and Map tabs
- Added a per-type alert setting; only Regionals alert by default
- Added the prize table for each tournament page, with pictures shown in an in-app zoomable viewer
- Added entry prices read from organizers' ticket pages (schema.org offers, Eventbrite links), with a hand-set price that lookups never overwrite
- Added a Players tab storing registration details, with copy chips shown after pressing Register
- Added a setting to keep running in the tray when the window closes
- Added persistence of the open tab, every tab's filters and the window placement between runs
- Added map clustering by zoom, pins labelled with city, type, date and price, zoom and fit-all buttons, and a credits button
- Added Alembic migrations `0002` and `0003` for prizes, prize pictures, ticket prices and players

### Changed

- Changed closing the window to quit the app unless "keep running in the tray" is on
- Changed the map tiles to Esri Light/Dark Gray Canvas
- Changed the card's **Map** button to open the Map tab on that event, falling back to Google Maps for venues not on the map
- Renamed the Regionals tab to Tournaments
- Renamed the "OPTCG Red" theme to "Crimson"; saved `optcg` settings map to it
- Removed the game's brand name from the README tagline, package description, CLI help, calendar exports and the player ID field label

### Fixed

- Fixed venues with a room in their name (e.g. "Exhibit Hall D", "- Ballroom ABCD") failing to geocode

## [0.1.1] — 2026-10-05

### Added

- Added `docs/user-guide.md` covering every tab, badge and setting, Gmail and Telegram setup, alert behaviour and data location
- Added `docs/development.md` covering tests, linting and migrations
- Added app screenshots in `docs/screenshots/`

### Changed

- Rewrote the README as a short project page with screenshots, moving reference detail into the new guides

### Fixed

- Fixed the map centring on home at a fixed zoom; it now frames every pin and the home marker
- Fixed `settings.json` saved with a UTF-8 BOM (Notepad, PowerShell 5.1) being treated as unreadable and reset

## [0.1.0] — 2026-10-05

### Added

- Added the Bounty Board desktop app (Flet) replacing the `old/optcg_watch.py` script
- Added scraping of the official events list and every Regionals page, with saved-page parser tests
- Added change tracking for Regionals (date, venue, registration link and note) and event pages, with per-event history and removed/restored states
- Added reminders N days before followed Regionals, re-armed when the date changes
- Added registration-opening alerts parsed from "Registration begins …" notes, with a configurable heads-up
- Added Windows toast, SMTP email and Telegram notification channels, batched into one message per check
- Added a notification log with per-channel delivery results and a test-notification button
- Added Regionals, All events, Map, Alerts and Settings tabs with inline-edited settings
- Added OpenStreetMap venue geocoding (cached), home location, distance badges and a distance filter
- Added `.ics` export for one Regional or the filtered list
- Added selectable colour themes with Gruvbox (follows system light/dark) as the default
- Added tray icon with Open / Check now / Quit, close-to-tray, start at logon and single-instance handling
- Added SQLite storage with Alembic migrations and a BCNF schema documented in `docs/architecture.md`
- Added secret storage for the SMTP password and Telegram token in Windows Credential Manager
