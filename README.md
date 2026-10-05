[//]: # ( ---------------------------------------------------------------------- )
[//]: # (+ Authors: 	Ran# <ran.hash@proton.me> )
[//]: # (+ Created: 	2026/10/04 16:55:58.170707 )
[//]: # (+ Revised: 	2026/10/04 16:55:58.170707 )
[//]: # ( ---------------------------------------------------------------------- )

# Bounty Board

A Windows desktop app that watches the official **One Piece Card Game** events site and tells you when something new appears, changes or is about to happen: Regionals, Treasure Cups, Bandai Card Games Fests, Extra Battles, Store Championships and more. It is built mainly for **Europe**, but every region can be followed.

It runs in the system tray, checks the site every few hours, and alerts you by Windows notification, email and/or Telegram.

---

## Features

- **New events:** alerts when a new event page appears on [en.onepiece-cardgame.com/events](https://en.onepiece-cardgame.com/events/), optionally filtered by keywords.
- **New Regionals** in the regions you follow, with organizer, date, venue and registration link.
- **Change tracking:** alerts when a Regional's date, venue, registration link or note changes, when an event disappears, and when it comes back. Every change is kept in a per-event history.
- **Reminders** N days before each Regional (14 by default). A date change re-arms the reminder.
- **Registration-opening alerts** from notes like "Registration begins 2nd August 9AM (CEST)", sent a configurable number of minutes beforehand.
- **Event browser:**
  - **Regionals:** grouped by month, with region chips, search, show past/removed, and distance from home. Each event has NEW / CHANGED / ON NOW / countdown badges and Register, Map, Add to calendar and Event page actions.
  - **All events:** every event page as cards.
  - **Map:** upcoming Regionals in your regions on OpenStreetMap, plus your home.
  - **Alerts:** the log of everything sent, with per-channel delivery results.
- **Calendar export:** one event or the whole filtered list as `.ics`.
- **Themes:** Gruvbox by default (follows Windows light/dark), plus Gruvbox Dark/Light, Catppuccin, Solarized, Everforest, Nord, Dracula, One Dark and OPTCG Red.
- **Tray app:**
  - Closing the window keeps it running; **Quit** in the tray menu exits cleanly.
  - Optional start at logon.
  - Launching it again brings the existing window forward.

The first check sends one summary instead of an alert per event.

## Requirements

- Windows 10 or 11
- [uv](https://docs.astral.sh/uv/) (installs Python 3.14 and dependencies)

## Run

```powershell
uv sync
uv run bounty-board              # open the window
uv run bounty-board --minimized  # start hidden in the tray
```

## Configuration

Everything is set in the **Settings** tab and saved as you edit.

| Setting | What it does |
|---|---|
| Appearance | Colour theme |
| Following | Regions (Europe, North America, Oceania, Latin America, or all) and event keywords |
| Alerts | Which kinds of alerts to send; reminder days; registration heads-up minutes; check interval |
| Notifications | Windows notifications; email (SMTP, e.g. Gmail with an app password); Telegram bot |
| Home location | For distance badges, the distance filter and the map |
| System | Start at logon; open the data folder |

**Telegram setup:**
1. Create a bot with [@BotFather](https://t.me/BotFather).
2. Paste the token in Settings.
3. Send your bot any message.
4. Press **Detect from last message**.

**Secrets** (SMTP password, bot token) are stored in Windows Credential Manager, never in a file.

### Data folder

`%LOCALAPPDATA%\bounty_board\` (override with the `BOUNTY_BOARD_HOME` environment variable):

| File | Contents |
|---|---|
| `bounty_board.db` | SQLite database: events, change history, alerts, check runs, geocoding cache |
| `settings.json` | Settings (an unreadable file is moved to `settings.json.bad` and reported in the app) |
| `logs/bounty_board.log`, `logs/bounty_board-errors.log` | Rotating logs; `LOG_LEVEL` sets the level |

## Data sources

- **Events:** parsed from the official English site's HTML (there is no API). An empty events page triggers a "site layout may have changed" alert.
- **Geocoding:** [OpenStreetMap Nominatim](https://nominatim.org/), at most one request per second. Each venue is looked up once and cached.
- **Map tiles:** OpenStreetMap.

## Known limitations

- Alerts only fire while the PC is on and the app is running; missed checks and reminders catch up at the next start.
- Single user, single PC.
- Store events listed only in the Bandai TCG+ app are not visible on the website.
- Venues written without commas (e.g. "Oklahoma City Convention Center Exhibit Hall D") often can't be located on the map.
- Windows notifications are sent with PowerShell's app identity, so they appear under "Windows PowerShell".

## Development

```powershell
uv run pytest                 # all tests (unit, property, UI widget trees, architecture)
uv run pytest --cov           # with coverage
uv run ruff format src tests
uv run ruff check src tests
uv run alembic -x db=path\to\bounty_board.db revision --autogenerate -m "describe change"
```

The code follows a hexagonal (ports and adapters) layout; see [docs/architecture.md](docs/architecture.md). `old/` holds the original script prototype and its notes.

## License

[PayBack License (PBL)](LICENSE)
