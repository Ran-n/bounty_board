[//]: # ( ---------------------------------------------------------------------- )
[//]: # (+ Authors: 	Ran# <ran.hash@proton.me> )
[//]: # (+ Created: 	2026/10/05 09:28:45.774894 )
[//]: # (+ Revised: 	2026/10/07 18:42:48.595244 )
[//]: # ( ---------------------------------------------------------------------- )

# User guide

## Running it

```powershell
uv run bounty-board              # open the window
uv run bounty-board --minimized  # start hidden in the tray
```

- **Closing the window** quits Bounty Board. To keep it running in the tray instead (so alerts keep coming), turn on **Settings → System → Keep running in the tray when I close the window**. Right-click the tray icon for **Open**, **Check now** and **Quit**.
- **It remembers where you left off:** the open tab, every tab's filters and search, the Map's regions, and the window's size and position.
- **Starting it again** while it's already running just brings the window back.

## Tabs

| Tab | What you'll find |
|---|---|
| **Tournaments** | Upcoming Regionals, Treasure Cups and Extra Grand Battles grouped by month. Filter by type, region, search, past or removed events, or distance from home. Filter by who's going too: **Someone's going** or one player. Each card shows its type, a **Going** chip per saved player (by username; click it when that player got a ticket, again to undo), and has **Register** (also shows your saved players to copy into the form), **Map** (opens the Map tab on that event), **Prizes** (with pictures), **Add to calendar** and **Event page**. Cards that changed also have **History**. **Export .ics** saves the whole filtered list. |
| **Stores** | Store events near your home from Bandai TCG+ (store tournaments, Store Championships, Extra Grand Battles for stores…), grouped by day. Each card shows the store, the event series, start time, address, distance, entry fee, places and when registration opens. **Open in TCG+** opens the event page where you register; **Map** opens the Map tab on that store; **Website** opens the store's website or social page. Click a store's name to open its page: address, distance, the kinds of events it runs, whether its events alert you, **Map**, **Website**, and all its events (upcoming and past); the arrow takes you back. On that page, **Add to favourite stores** makes it a favourite: its events always alert you, whatever the distance, and its name gets a ★ on the cards. Filter by search, event type chips (Store Tournament, Store Championship, Pre-release, Release Event, Pirates Party, Extra Grand Battle, Treasure Cup, Other; read from the event's title), **Favourites only** or **Show past**. The filters and the open store are remembered. Needs your home location. |
| **All events** | Every event page on the official site. Click a card to open it. |
| **Map** | Upcoming tournaments, with type and region chips, plus your home. Switch on the **Store events** chip to add a shop pin for each store near home; click it for that store's upcoming events, **Add to favourite stores** and **Open in TCG+**. Changing chips keeps the map where it is. Every pin shows, at any zoom, the country's flag and the city, then the type, then the date and entry price ("EGB" is an Extra Grand Battle). Click a pin for details, who's going, prizes, directions and Register. The buttons in the corner zoom and show every pin again; the house button lets you click anywhere on the map to make that point your home (the base for distances and store events); ⓘ shows the map credits. |
| **Players** | You and anyone you register for: name, player ID, username, email, phone (click the flag inside the field to pick its country — type to search by name or code; the dialling code is added for you), country (picked from the flag menu inside the field), date of birth (type it as YYYY-MM-DD or click the calendar at the end of the field). Every field saves as you type and has a copy button. Saved on this PC only. |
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
| €38 entry | entry price read from the ticket page; shown only when one was found |
| 422 km | distance from your home |
| REMOVED | gone from the official site (or from TCG+, for a store event) |
| CANCELLED | the store cancelled the event on TCG+ |
| Free · €7 entry | store event entry fee |
| 16 places | how many players the store takes |
| LOTTERY | places are drawn among those who apply, instead of first come, first served |

## Settings

| Section | Options |
|---|---|
| Appearance | **Language**: English, Español, Galego, Français, Deutsch, Italiano or 日本語, each with its flag (Galego with Galicia's); **System** (default) follows the Windows display language. The window switches at once; alerts are written in the language in use when they're sent, so older ones keep theirs. Colour theme: Gruvbox (default) and other themes with both palettes follow Windows light/dark mode. |
| Following | Regions to follow (or all), and keywords that new event pages must contain to alert you (empty means every new event). |
| Alerts | Which tournament types alert you (Regionals only by default; Treasure Cups and Extra Grand Battles still show in the app when off); which alerts you get; how many days before a tournament to remind you; how many minutes before registration opens; how often to check the site. |
| Notifications | Windows notifications, email and Telegram. All enabled channels receive each batch of alerts. |
| Home location | A town or city, for distances, the map and the store event search. Or pick the exact point on the Map tab with the house button. |
| Store events | Turn store events on or off; **Search within** (1–50 km of home, 25 by default); **Alert within** (10 km by default; 0 means only favourite stores alert); how many days before a store event to remind you (1 by default); alerts about new store events on or off; your favourite stores (remove one with its ✕). Changes, cancellations, reminders and registration openings follow the switches under Alerts. |
| System | Keep running in the tray when the window closes; start with Windows; open the data folder. |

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

## Prizes and entry prices

- **Prizes** come from the official tournament page. They are the same for every event on that page, from the participation pack up to the champion's playmat, and each prize shows its pictures from the official page (click one to view it big inside the app: scroll or pinch to zoom, drag to pan, **Open in browser** for the original). Pictures are saved on your PC after each check, so they still show offline or after the site removes them. When the prize list changes, the old and new lists appear in the card's **History**.
- **Entry prices** are read from each tournament's ticket page after every check, including the price data Humanitix and Eventbrite publish, and Eventbrite pages an organizer's page links to. Many ticket shops (Weezevent, Weeztix, SangSang, most Humanitix pages) only show prices in the browser, or not until sales open, so some Regionals have no price. Tixr blocks apps from its pages altogether, so its Regionals never have one. Those show no price badge; prices can't be set by hand.

## Registering

Press **Register** on a tournament: the registration page opens in your browser and the card (or map panel) shows each saved player's details as chips. Click a chip to copy that value, then paste it into the form. Add players in the **Players** tab.

Not everyone who tries gets a ticket. Once you know who did, click their chip in the card's **Going** row (it stays picked) and use the **Someone's going** filter, or one player's, to list just the tournaments you're going to.

## How alerts work

- The first check sends a single summary instead of one alert per event.
- After that, everything a check finds goes out as one message per channel.
- A reminder is sent once per date. If the date changes, you get a new reminder for the new date.
- Registration alerts are sent once. If the PC was off at the time, you still get the alert up to 12 hours late.
- If the official site stops listing any events (usually a redesign), you get a warning instead of silence.
- Store events alert you when they are at a favourite store or within the alert distance. A store event only counts as new if the store posted it after the previous check, so the first search, a bigger radius or a new home location fill the Stores tab without a burst of alerts.

## Your data

Everything lives in `%LOCALAPPDATA%\bounty_board\`. Set the `BOUNTY_BOARD_HOME` environment variable to use another folder.

| File | Contents |
|---|---|
| `bounty_board.db` | events, store events and their stores, change history (including prize changes), prizes and their pictures' addresses, entry prices, saved players and who's going where, alerts, check history, map locations |
| `prize_pictures\` | saved copies of the prize pictures |
| `settings.json` | your settings, plus the open tab, filters and window placement. If it becomes unreadable, it's moved to `settings.json.bad` and the app tells you. |
| `logs\` | `bounty_board.log` (everything) and `bounty_board-errors.log` (problems only). The `LOG_LEVEL` environment variable sets the detail. |

## Where the data comes from

- **Events, prizes and prize pictures:** the official English site. There is no API, so pages are read the way a browser would. Every page tagged "Tournament" is read; those that list venues (Regionals, Treasure Cups, Extra Grand Battles) become tournaments. A tournament page without a list of organizers (a convention with a Treasure Cup, a BANDAI CARD GAMES Fest, an Official Shop qualifier) becomes one tournament per venue it names, named after the page, in the region of its country (Europe, North America, Oceania, Latin America, Middle East, or Other when the address doesn't say). A new event page is also read once so its alert says where it takes place, or says plainly that it couldn't tell. If a page names venues in a layout the app doesn't know yet, you get one **Couldn't read N venues** alert linking to it, and the status bar shows **some pages failed** until the app is updated.
- **Entry prices:** each Regional's ticket page, read once per check while the event is upcoming.
- **Store events:** the public event search of [Bandai TCG+](https://www.bandai-tcg-plus.com/), the same one its website uses, around your home and for the next 60 days, once per check. No account is needed.
- **Locations:** [OpenStreetMap Nominatim](https://nominatim.org/), one request per second, each venue looked up only once.
- **Map tiles:** Esri Light/Dark Gray Canvas (© Esri, HERE, Garmin, © OpenStreetMap contributors and the GIS user community).

## Known limitations

- Alerts only arrive while your PC is on and Bounty Board is running. Missed reminders catch up at the next start.
- One user, one PC.
- Store events come from TCG+'s website search, which isn't a published API: Bandai can change or block it at any time. When that happens the check notes a problem and the Stores tab keeps what it last saw.
- Store events are searched up to 50 km from home and 60 days ahead. Online events are left out.
- A venue that still can't be placed on the map opens in Google Maps from the card's **Map** button instead.
- Entry prices are a best guess from the ticket page. Check the page before buying.
- Windows notifications appear under "Windows PowerShell", which is the identity used to send them.
