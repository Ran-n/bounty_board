[//]: # ( ---------------------------------------------------------------------- )
[//]: # (+ Authors: 	Ran# <ran.hash@proton.me> )
[//]: # (+ Created: 	2026/10/04 15:29:19.674005 )
[//]: # (+ Revised: 	2026/10/05 09:30:20.464627 )
[//]: # ( ---------------------------------------------------------------------- )

# Changelog

All notable changes to this project are documented here.

---

## [Unreleased]

## [0.1.1] - 2026-10-05

### Added

- Added `docs/user-guide.md` covering every tab, badge and setting, Gmail and Telegram setup, alert behaviour and data location
- Added `docs/development.md` covering tests, linting and migrations
- Added app screenshots in `docs/screenshots/`

### Changed

- Rewrote the README as a short project page with screenshots, moving reference detail into the new guides

### Fixed

- Fixed the map centring on home at a fixed zoom; it now frames every pin and the home marker
- Fixed `settings.json` saved with a UTF-8 BOM (Notepad, PowerShell 5.1) being treated as unreadable and reset

## [0.1.0] - 2026-10-05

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
