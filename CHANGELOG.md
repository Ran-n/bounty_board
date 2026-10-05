[//]: # ( ---------------------------------------------------------------------- )
[//]: # (+ Authors: 	Ran# <ran.hash@proton.me> )
[//]: # (+ Created: 	2026/10/04 15:29:19.674005 )
[//]: # (+ Revised: 	2026/10/05 11:22:08.475417 )
[//]: # ( ---------------------------------------------------------------------- )

# Changelog

All notable changes to this project are documented here.

---

## [Unreleased]

## [0.2.0] - 2026-10-05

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
