[//]: # ( ---------------------------------------------------------------------- )
[//]: # (+ Authors: 	Ran# <ran.hash@proton.me> )
[//]: # (+ Created: 	2026/10/05 09:28:45.774894 )
[//]: # (+ Revised: 	2026/10/05 09:28:45.774894 )
[//]: # ( ---------------------------------------------------------------------- )

# User guide

## Running it

```powershell
uv run bounty-board              # open the window
uv run bounty-board --minimized  # start hidden in the tray
```

- **Closing the window** keeps Bounty Board running in the tray. Right-click the tray icon for **Open**, **Check now** and **Quit**.
- **Starting it again** while it's already running just brings the window back.

## Tabs

| Tab | What you'll find |
|---|---|
| **Regionals** | Upcoming Regionals grouped by month. Filter by region, search, show past or removed events, or limit by distance from home. Each card has **Register**, **Map**, **Add to calendar** and **Event page**. Cards that changed also have **History**. **Export .ics** saves the whole filtered list. |
| **All events** | Every event page on the official site. Click a card to open it. |
| **Map** | Upcoming Regionals in your regions, plus your home. Click a pin for details. |
| **Alerts** | Everything Bounty Board has told you, with whether each channel delivered it. **Send test notification** checks your setup. |
| **Settings** | Everything below. Changes save as you go: press Enter or click away from a field. |

**Badges:**

| Badge | Meaning |
|---|---|
| NEW | first seen in the last 7 days |
| CHANGED | something changed in the last 7 days |
| ON NOW | happening today |
| in 12d | days until it starts |
| Registration opens … | when registration opens, from the event's note |
| 422 km | distance from your home |
| REMOVED | gone from the official site |

## Settings

| Section | Options |
|---|---|
| Appearance | Colour theme. Gruvbox (default) and other themes with both palettes follow Windows light/dark mode. |
| Following | Regions to follow (or all), and keywords that new event pages must contain to alert you (empty means every new event). |
| Alerts | Which alerts you get; how many days before a Regional to remind you; how many minutes before registration opens; how often to check the site. |
| Notifications | Windows notifications, email and Telegram. All enabled channels receive each batch of alerts. |
| Home location | A town or city, for distances and the map. |
| System | Start with Windows; open the data folder. |

### Email (Gmail)

1. Turn on 2-step verification for your Google account.
2. Create an [app password](https://myaccount.google.com/apppasswords).
3. In Settings → Notifications, fill in **From** (your Gmail address), **To** and **App password**, then switch **Email** on.

### Telegram

1. Create a bot with [@BotFather](https://t.me/BotFather) and copy its token.
2. Paste the token into **Bot token** in Settings.
3. Send your bot any message.
4. Press **Detect from last message**, then switch **Telegram** on.

Passwords and tokens are stored in Windows Credential Manager, never in a file.

## How alerts work

- The first check sends a single summary instead of one alert per event.
- After that, everything a check finds goes out as one message per channel.
- A reminder is sent once per date. If the date changes, you get a new reminder for the new date.
- Registration alerts are sent once. If the PC was off at the time, you still get the alert up to 12 hours late.
- If the official site stops listing any events (usually a redesign), you get a warning instead of silence.

## Your data

Everything lives in `%LOCALAPPDATA%\bounty_board\`. Set the `BOUNTY_BOARD_HOME` environment variable to use another folder.

| File | Contents |
|---|---|
| `bounty_board.db` | events, change history, alerts, check history, map locations |
| `settings.json` | your settings. If it becomes unreadable, it's moved to `settings.json.bad` and the app tells you. |
| `logs\` | `bounty_board.log` (everything) and `bounty_board-errors.log` (problems only). The `LOG_LEVEL` environment variable sets the detail. |

## Where the data comes from

- **Events:** the official English site. There is no API, so pages are read the way a browser would.
- **Locations:** [OpenStreetMap Nominatim](https://nominatim.org/), one request per second, each venue looked up only once.
- **Map tiles:** © OpenStreetMap contributors.

## Known limitations

- Alerts only arrive while your PC is on and Bounty Board is running. Missed reminders catch up at the next start.
- One user, one PC.
- Store events listed only in the Bandai TCG+ app don't appear on the website, so Bounty Board can't see them.
- Venues written without commas (e.g. "Oklahoma City Convention Center Exhibit Hall D") often can't be placed on the map.
- Windows notifications appear under "Windows PowerShell", which is the identity used to send them.
