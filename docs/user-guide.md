<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/10/05 09:28:45.774894
+ Revised: 	2026/12/27 12:16:17.117939
-->

# User guide

[README](../README.md) · **User guide** · [Development](development.md) · [Architecture](architecture.md) · [Design decisions](design-decisions.md)

## Running it

Run `bounty-board-X.Y.Z-windows-x86_64-setup.exe` from the [latest release](https://github.com/Ran-n/bounty_board/releases/latest) (if Windows says **Windows protected your PC**, click **More info**, then **Run anyway**: the app isn't code-signed for Windows), then start **Bounty Board** from the Start menu.

- **The installer** speaks the app's languages, asks first whether to install for all users (the recommended choice: `C:\Program Files\Bounty Board`, and Windows asks for an administrator's permission) or only for you (`%LOCALAPPDATA%\Programs\Bounty Board`, no permission needed), lets you pick another folder, adds a Start menu entry and, if you tick it, a desktop shortcut. If Bounty Board is running it asks you to quit it first (tray icon → **Quit**).
- **A newer installer** run over an installed app replaces it, a 0.x one included, keeping its place under Installed apps and its start at logon; so does [updating from inside the app](#updating), which is the usual way.
- **To uninstall**, use **Settings → Apps → Installed apps** in Windows. It removes the app, its shortcuts, its start at logon and the name Windows shows its notifications under. Everything you saved stays, since it lives in the data folder (see [Your data](#your-data)); delete that folder too if you want nothing left.
- **Without the installer:** put `bounty-board-X.Y.Z-windows-x86_64-portable.exe` anywhere you can write to and run it. It's the same app in one file, and it updates itself too (see [Updating](#updating)). (`bounty-board-X.Y.Z-windows.zip` is only for Bounty Board 0.x, which updates itself from it.) To remove it, turn **Start at logon** off in Settings, quit the app and delete the file; nothing uninstalls it, so the name Windows shows its notifications under stays in the registry (`HKEY_CURRENT_USER\Software\Classes\AppUserModelId\com.breren.BountyBoard`), which you can delete in Registry Editor if you want nothing left.

From the source (see [Setup](development.md#setup) for what it needs):

```powershell
cargo run --release -p bounty-board                  # open the window
cargo run --release -p bounty-board -- --minimized   # start hidden in the tray
```

- **Closing the window** quits Bounty Board. To keep it running in the tray instead (so alerts keep coming), turn on **Settings → System → Keep running in the tray when I close the window**. Or press the ↘ button at the top right to hide the window to the tray right away, whatever this setting says. Right-click the tray icon for **Open**, **Check now** and **Quit**.
- **It remembers where you left off:** the open tab, every tab's filters and search, the panels you left open (histories, prizes, players, store event details, the Alerts tab's entries, the picture shown big on a product's page), the Map's regions, where you left the map and its open panel, and the window's size and position.
- **Starting it again** while it's already running just brings the window back.

## Licence

Bounty Board needs a licence key, which looks like `BRN-XXXX-XXXX-XXXX-XXXX`. The first time it starts on a computer it opens on the licence screen instead of the tabs (even when it starts hidden in the tray); type or paste the key (case, spaces and dashes don't matter) and press **Activate** or Enter. Until then it checks nothing and sends no alerts.

- **One key, one computer.** The key works on the first computer it's activated on. On a new computer (or after reinstalling Windows) ask for it to be freed, then enter the same key there.
- **Offline for up to 30 days.** It confirms the licence online once a day, in the background, and keeps working on the saved licence without internet for up to 30 days. **Settings → Licence** shows until when, and turns red five days before. After that, or when the computer's clock was set back by more than an hour, it asks you to connect and press **Check now**.
- **When it stops.** If the licence is cancelled, ends, or this computer is freed from it, the licence screen comes back (shown even from the tray, since alerts stop) and says why; enter a new key there: the key field is ready to type in, as it is when you come back from **Settings**. An ended licence that's extended unlocks by itself at the next daily check.
- **Settings before a key.** The licence screen has the flag of the language in use in its top right corner (click it to pick another), a **Settings** button beside it, and a new version's notice beside it (with **Install** and **Restart to update**), so a copy without a licence can still update itself, change its theme and confirm its licence; **Back to the licence** at the top right returns to the licence screen.
- **No key yet?** **How to get a key**, under the key field, opens the licence server's page for Bounty Board.
- **Help:** write to ran.hash@proton.me.

## Tabs

| Tab | What you'll find |
|---|---|
| **Tournaments** | Upcoming Regionals, Treasure Cups and Extra Grand Battles grouped by month. Filter by type, region, search, past or removed events, or distance from home. Filter by who's going too: **Someone's going** or one player. Each card shows its type and, once someone has a ticket, a **Going:** line with their usernames. It has **Register** (also shows your saved players to copy into the form), **Who's going** (the same players, each with a **Going** chip to click when they got a ticket, again to undo), **Map** (opens the Map tab on that event), **Prizes** (with pictures), **Add to calendar** and **Event page**. Cards that changed also have **History**. **Export .ics** saves the whole filtered list. |
| **Stores** | Store events near your home from Bandai TCG+ (store tournaments, Store Championships, Extra Grand Battles for stores…), grouped by day. Each card shows the store, the event series, start time, address, distance, entry fee, how many players are already in out of the places (*12 / 16 players*, read from the event's TCG+ page when the card is shown, at most 15 minutes old; in the full colour once full; the places alone until it's read, or if it can't be, with the reason in its tooltip) and when registration opens. Under each event, **Register on TCG+:** lists your signed-in players; click one to register them (it turns green, *registered*), click again to cancel (see [Registering for store events](#registering-for-store-events)). **Open in TCG+** opens the event page; **Details** unfolds, inside the card, what the TCG+ app shows for the event (see [Store event details](#store-event-details)); **Map** opens the Map tab on that store; **Website** opens the store's website or social page. Click a store's name to open its page: address, distance, the kinds of events it runs, whether its events alert you, **Map**, **Website**, and all its events (upcoming and past); the arrow takes you back. On that page, **Add to favourite stores** makes it a favourite: its events alert you whatever the distance (as long as their type alerts, see Settings), and its name gets a ★ on the cards. Filter by search, entries, the **Type** menu next to the search box, **Favourites only**, **Show past** or the radius slider. The slider (**Within 25 km**, from 5 to 500 km) narrows or widens the list as you drag it; let go past the area already searched and TCG+ is searched again on the spot (*Searching TCG+…* in the header), so farther events appear within seconds. Alerts still come from the whole radius in Settings while you've narrowed the tab. The ↺ button next to it goes back to the radius in Settings, and a new radius typed in Settings resets the slider too. Filter by entries: **Anyone registered** or one player shows only the events they're registered for on TCG+ (greyed out until a player signs in to TCG+). **Type** opens a checklist of the event types listed near you, each with how many events the other filters leave; tick or untick as many as you like before closing it, and the button says what is shown (**All**, one type, or "2 of 5"). Types are read from the event's title: Store Tournament, Store Championship, Pre-release, Release Event, Pirates Party, Heroines Battle, Extra Grand Battle and Treasure Cup by name, and any other kind of event under its own title without dates and tags (a "Girls Cup 2026 Vol.1" is listed as Girls Cup); Other is for a title with nothing left. The filters (the radius included), the open store and which events have their details open are remembered. Needs your home location. |
| **All events** | Every event page on the official site. Click a card to open it. The order button switches between **Soon to happen** (grouped into **Coming up**, soonest first; **On now**, ending soonest first, open-ended ones last; **Over**; and **No date** for periods the app can't read) and **Recently published** (newest first seen first, then the site's own order). Periods without days ("January 2027", "Sep – Oct, 2026") count from the first of the month; "onwards" and "Starting …" have no end. The level chips narrow the list: **Local store** (store tournaments and championships, Extra Grand Battle for Stores, Pirates Party), **Official Shop**, **Regional** (Regionals, Treasure Cups, Extra Grand Battles), **Major** (Finals, qualifiers, Fests), **Convention** and **Other**; the site has no level field, so it comes from each page's title and tags. Search by title, tag or period; **Show removed** adds pages gone from the site in a **Removed** group at the end. The order, levels, search and **Show removed** are remembered. |
| **Products** | The official product list: boosters, decks and other goods (sleeves, playmats, premium collections…), as tiles of one size with a big picture, the category, where it's sold when only some shops have it (PREMIUM BANDAI, Official Shops Exclusive…), release date and price. The order button switches between **Coming soon first** (what isn't out yet, soonest first with undated products last, then what's out, newest first) and **Recently announced** (newly announced products first, newest first, then the rest as the site lists them; an old product that only turns up on a later read isn't counted as announced); click it for the other one. Filter by search (title, category, price or shop), the category chips or **Upcoming only**. Click a tile to open the product: every picture on its official page (click a thumbnail, the ‹ › on the big picture or the Left/Right arrow keys to go round them, with *2 / 5* under it; click the big one to enlarge it in place, where the same arrows and keys go on, and click it or **Close** to make it small again), the description, the details the page gives (contents, rarities…), its fine print, the change history and **Product page** to open it on the site; the arrow takes you back. The page is read when you first open the product, so it can take a moment. The order, filters and the open product are remembered. Every check reads the list; **Check products** reads just the list right away, and the line under the filters says when it was last read (or why reading it failed). |
| **Map** | Upcoming tournaments, with type and region chips, plus your home. Switch on the **Store events** chip to add a shop pin for each store near home; click it for that store's upcoming events, **Add to favourite stores**, the players' registration chips, **Open in TCG+** and **Details**. Changing chips keeps the map where it is. Each venue is a dot on the map (a cup for tournaments, a shop for stores; orange when it is soon) with its city or store and first day beside it, and "+2" when it stands for two more events; hover it for the type, date and entry price ("EGB" is an Extra Grand Battle). Where the map is crowded, some labels are left off, but every venue keeps its dot: zoom in and they come back. Venues so close that their dots would overlap share one; click it to zoom in on them. Where zooming can't pull them apart (a store and a tournament in one building, two stores in one mall), the click lists them in the side panel instead: click one for its details; the list is remembered like the other panels. Without a connection the map can't load its background and says *Map tiles unavailable* above it. Click a pin for details, who's going (and **Who's going** to mark them), prizes, directions and Register. The buttons in the corner zoom and show every pin again; ⓘ shows the map credits. With the keyboard, Tab reaches the map as one stop: the arrow keys go from pin to pin (and move the map when there is none further that way), Enter or Space opens the pin with the ring, and Escape leaves it. |
| **Players** | You and anyone you register for. Each card shows the player's initials, name, username and ID at the top, then the fields in two rows: name, username and player ID; then email, phone (click the flag inside the field to pick its country — type to search by name or code; the dialling code is added for you), country (picked from the flag menu inside the field) and date of birth (type it as YYYY-MM-DD, the hint shows the format). Every field saves when you press Enter or leave it, and has a copy button at its end. A last row says where the player gets the alerts about their own events: **Email alerts** and **Telegram alerts**, each showing its field while on. **Alert email** starts as the player's Email and follows it until you type another address; **Telegram chat ID** is kept while Telegram is off. While either is on, **Send test** sends a test to that player only, and a red line names a channel that's on with nowhere to send. At the top right of each card is the player's TCG+ sign-in (to be registered for store events), then a ⋮ menu: delete a player from it. Saved on this PC only. |
| **Alerts** | Everything Bounty Board has told you, with whether each channel delivered it. **Send test notification** checks your setup. |
| **Settings** | Everything below. Changes save as you go: press Enter or click away from a field. |

**Badges:**

| Badge | Meaning |
|---|---|
| NEW | first seen in the last 7 days (for a product: announced in the last 7 days) |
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
| Home location | A town or city, for distances, the map and the store event search. Or click **Pick on map** to open the Map tab and click the exact point (**Cancel** next to the status line stops without saving). |
| Following | Regions to follow (or all), and keywords that new event pages must contain to alert you (empty means every new event). |
| Store events | Turn store events on or off; **Search within** (1–500 km of home, 25 by default; the Stores tab's slider can list another radius for a while); **Alert within** (10 km by default; 0 means only favourite stores alert); how many days before a store event to remind you (1 by default); your favourite stores (remove one with its ✕). Which store event types alert you, new store event alerts, changes, cancellations, reminders and registration openings are all under Alerts. |
| Alerts | Which tournament types alert you (Regionals only by default; Treasure Cups and Extra Grand Battles still show in the app when off); right below, which store event types alert you (one chip per type, all on by default; Other also covers any type listed under its own title, such as a Girls Cup: turn off, say, Store Tournament to stop hearing about every weekly local tournament; types left off still show on the Stores tab and the map, at favourite stores too); which alerts you get (new products, product releases and new store events near you included; **Events that ended**, off by default, alerts when an event or tournament leaves the site because its dates are over; changed release dates and prices follow the changes switch); how many days before a tournament to remind you; how many days before a product comes out to remind you (1 by default; 0 sends only the release day alert); how many minutes before registration opens; how often to check the site. |
| Notifications | Windows notifications, email and Telegram. All enabled channels receive every alert: one message per check on the desktop and by email, one message per alert on Telegram. |
| Appearance | **Language**: English, Español, Galego, Français, Deutsch, Italiano or 日本語, each with its flag (Galego with Galicia's). Until you pick one, it follows the Windows display language. The window switches at once; alerts are written in the language in use when they're sent, so older ones keep theirs. Colour theme: Gruvbox (default) and other themes with both palettes follow Windows light/dark mode. |
| Licence | Whether the licence is active (or a test licence), whether it's permanent or until when, and until when it works without internet. While this computer has an activation, **Check now** asks the licence server right away (dimmed while it asks; it says why when the server can't be reached). |
| System | Keep running in the tray when the window closes; start with Windows; which browser opens links (the Windows default unless you pick one; notification clicks always use the default); open the data folder; **Detailed log (for troubleshooting)** adds more detail to the log at once and stays on until you turn it off (greyed out when the `LOG_LEVEL` environment variable sets the level); **Open logs folder**; **Save diagnostics…** (see [Reporting a problem](#reporting-a-problem)). |
| Updates | The version you run; **Check for new versions** (on by default: seconds after every start and every hour while it's open, on GitHub and GitLab); **Check now** (works with the switch off); what the last check found (up to date, a new version out, or why it couldn't check); **Release notes** of a newer version; **Skip this version** hides it until a newer one comes out (**Don't skip** brings it back). In the installed app and the portable one, **Install** and **Restart to update** (see [Updating](#updating)). |
| About | What Bounty Board is, its version and build, who makes it and its licence, then links to the **Source code**, **Releases**, **Changes** and **Report a problem**. The licence's name opens its text on GitHub. **Third-party licences** opens a text file with the work of others the app is built with (icons, flags, places, maps and libraries), each with its licence; it is kept in the data folder, so it needs no connection. |

### Email (Gmail)

1. Turn on 2-step verification for your Google account.
2. Create an [app password](https://myaccount.google.com/apppasswords).
3. In Settings → Notifications, fill in **From** (your Gmail address), **To** and **App password**, then switch **Email** on.

### Telegram

1. Create a bot with [@BotFather](https://t.me/BotFather) and copy its token.
2. Paste the token into **Bot token** in Settings.
3. Send your bot any message.
4. Press **Detect from last message**, then switch **Telegram** on.

On Telegram each alert is its own message. Product alerts come as the product's picture, and tournament and event alerts as the page's top prize picture (the highest placing's prize that has one), with the alert as its caption (an alert too long for a caption follows the picture as its own message); if the picture can't be had, the text comes alone. Many alerts at once may arrive a few seconds apart: the app waits when Telegram asks it to slow down.

Passwords and tokens (including your TCG+ session) are stored in Windows Credential Manager, never in a file. The App password and Bot token fields show what's saved, hidden until you click the eye at the end of the field.

### Alerts for each player

Each player can get the alerts about their own events (reminders, changes, cancellations, registration openings) for the tournaments they're marked as going to and the store events they're entered in on TCG+. They come from the same email account and Telegram bot as yours; your own channels still get everything.

- **Email:** switch on **Email alerts** on the player's card. They go to the address in **Alert email**, which is the player's Email unless you type another one. The From address and App password above must be filled in; the **Email** switch in Settings doesn't need to be on.
- **Telegram:** switch on **Telegram alerts** on the player's card, have the player send your bot any message, then press the search button inside their **Telegram chat ID** (or type the ID in). Switch it off to stop; the chat ID is kept.

Players sharing an address (say, one family chat) get the alerts about any of their events once (one message, or one per alert on Telegram), and an address that is also yours, while your channel is on, gets nothing extra: your own batch already has everything. Each delivery shows on the alert in the Alerts tab as, say, `email → ana #3` (or `telegram → ana #3, bo #4` for a shared chat).

## Updating

When a new version is out, the top of the window shows **Install X.Y.Z**, also above the licence screen of a copy that isn't licensed. A copy built from the source code offers no new version: **Settings → Updates** says to update it with `git pull` and a new build. Bounty Board looks seconds after every start and every hour while it's open; when it couldn't look (offline, GitHub and GitLab both down), it tries again 15 minutes later. A version published without its signed build is never offered: **Settings → Updates** says **Version X.Y.Z is out, but has no build for this system yet**, with its release notes, and the top of the window shows nothing.

1. **Install** first checks that Bounty Board can write to its own folder. A copy installed only for you always can. If only an administrator can write there (a copy installed for all users, or a portable program put under `C:\Program Files`), Windows asks for permission at **Restart to update**. If it can't be written at all (a read-only disk), it says so and downloads nothing: move the program somewhere you can write to, such as your Documents, or update by hand.
2. It checks the release against Bounty Board's signature before it downloads anything. A release that isn't signed by Bounty Board, or whose signature can't be read, is refused with **This update isn't signed by Bounty Board, so it wasn't installed.** and nothing is downloaded. Otherwise it downloads the new version into the data folder (`updates\`), showing how far it got, and checks it against its BLAKE3 checksum. A damaged download is deleted and you're asked to try again. **Cancel** beside the progress (the ✕ at the top of the window, the button in **Settings → Updates**) stops the download and deletes what it saved; **Install** is offered again. Closing the app stops the download too. If anything else stops it, it says so (the details are in the log) and **Install** can be pressed again. A download kept from an earlier run is checked against its signature and checksum again before it is offered and before it is put in place; one that changed is deleted, nothing is started, and **Install** is offered again.
3. The button becomes **Restart to update**. Nothing restarts by itself, so a registration in progress is never cut off; if you close the app instead, the next start offers **Restart to update** straight away, without downloading again.
4. **Restart to update** closes Bounty Board the usual way and puts the new version in place, then the new version starts and says **Updated to X.Y.Z** once.
   - **Installed with the setup:** Bounty Board downloads the new version's setup rather than the program and runs it without a window as it closes. The setup waits for Bounty Board to close, installs over it exactly as installing the new version by hand would (shortcuts, the uninstaller and the entry under **Installed apps** included), then opens Bounty Board again. If the setup stops before it has finished, the old version is put back and opened, says so and names the setup's log (`updates\setup.log` in the data folder); download the setup from the release page and run it. If Bounty Board doesn't close within two minutes, the setup changes nothing and Bounty Board keeps running.
     A copy installed for all users asks for an administrator's permission first, once per update. **No** changes nothing: Bounty Board stays open and **Install** is offered again. Its setup's log is `setup.log` in the install folder. An update keeps the choice made at the install: a copy installed only for you stays so and asks for nothing. To change it, uninstall Bounty Board (your data stays) and run the setup again.
     An installed copy that version 1.0.0 updated had only its program replaced. Bounty Board downloads its own setup in the background and runs it once at the start after that, so that start takes a few seconds longer.
   - **Portable copy:** the new program replaces the old one in its folder. The old one is kept aside until the new one starts, and deleted afterwards. If the swap fails (most often an antivirus holding the new program, or a folder that can no longer be written), the old version is put back and started, and says why; **Restart to update** is offered again.
   - **A portable copy in a folder only an administrator can write:** Windows asks once whether Bounty Board may make changes. **Yes** replaces the program, after checking the new one's signature once more, and Bounty Board opens again without those rights; the old program is deleted at Windows' next restart. **No** changes nothing: the old version stays and **Install** is offered again.

**Start at logon** keeps working either way: it starts the same `bounty-board.exe`.

## Prizes and entry prices

- **Prizes** come from the official tournament page. They are the same for every event on that page, from the participation pack up to the champion's playmat, and each prize shows its pictures from the official page (click one to enlarge it in place, with the ‹ › and *2 / 5* when the prize has several, and **Open in browser** for the original; click it again to make it small). Pictures are saved on your PC after each check, so they still show offline or after the site removes them. When the prize list changes, the old and new lists appear in the card's **History**.
- **Entry prices** are read from each tournament's ticket page after every check, including the price data Humanitix and Eventbrite publish, and Eventbrite pages an organizer's page links to. Many ticket shops (Weezevent, Weeztix, SangSang, most Humanitix pages) only show prices in the browser, or not until sales open, so some Regionals have no price. Tixr blocks apps from its pages, so the app reads those in a hidden browser window (Microsoft Edge WebView2) instead; they still have no price while Tixr lists no tickets. Those show no price badge; prices can't be set by hand.

## Registering

Press **Register** on a tournament: the registration page opens in your browser and the card (or map panel) shows each saved player's details as chips. Click a chip to copy that value, then paste it into the form. Add players in the **Players** tab.

Not everyone who tries gets a ticket. Once you know who did, click **Who's going** on the card (or in the map panel) and click their **Going** chip (it stays picked, and the card's **Going:** line lists them) and use the **Someone's going** filter, or one player's, to list just the tournaments you're going to.

## How alerts work

- The first check sends a single summary instead of one alert per event.
- After that, everything a check finds goes out as one message per channel; on Telegram, one message per alert.
- A reminder is sent once per date. If the date changes, you get a new reminder for the new date.
- With **Remind only for events I'm going to or entered in** (Settings → Alerts, off by default), tournament reminders only come for tournaments a saved player is marked as going to, and store event reminders only for events a player signed in to TCG+ is entered in. Mark someone as going, or enter them, before the reminder window and the reminder still comes.
- Registration alerts are sent once. If the PC was off at the time, you still get the alert up to 12 hours late.
- If the official site stops listing any events (usually a redesign), you get a warning instead of silence.
- When an event or tournament leaves the site, the alert says why. **ENDED** means its dates are over, so it came off the list as usual and there's nothing to do; these only come with **Events that ended** turned on under Settings → Alerts (off by default). **REMOVED** means it left before its dates were over (or the site gave no end date), so it may have been cancelled or replaced; the alert says where to check. A store event is only reported removed if it disappears from TCG+ before it starts.
- New products alert you once announced, with their category, release date, price and where they're sold. The first check after installing stores the whole product list quietly. After that, a product counts as new only if the site put it up since the previous check (or, when the list doesn't say, if it isn't out yet): the list's pages shift between reads, so an older product that one check skipped can turn up later without being news.
- Product releases: a reminder a set number of days before a product comes out (the day before, by default) and an alert on release day, for every product with a release date. Each is sent once per release date; if the date moves, you get them again for the new date. Turn both off with **Product releases** under Settings → Alerts.
- Store events alert you when their type is switched on under Settings → Alerts and they are at a favourite store or within the alert distance. A store event only counts as new if the store posted it after the previous check, so the first search, a bigger radius or a new home location fill the Stores tab without a burst of alerts.

## Registering for store events

Every player signs in to their own TCG+ account, at the top right of their card in the **Players** tab. **Sign in to TCG+** opens the TCG+ website in a window of the app's own, over the app. Sign in there as usual, Bandai Namco ID included; once you're in, the window closes by itself and the card shows the account. **Cancel** on the card, or the window's ✕, stops without signing in. Only one sign-in window is open at a time.

The window is the real TCG+ website, so the app never sees your password: it only reads the session token TCG+ keeps (its `userToken`). TCG+'s cookie banner is turned down for you (only the cookies the site needs) and never shown. The first time, TCG+ asks for your language, region and game; the window remembers that answer and the site's files, so later windows open faster. It remembers no sign-in: once the token is read, the window deletes the session and every cookie, Bandai Namco ID's included, so the next player starts signed out.

**Use a token** is the fallback, for when the window can't open: sign in on the [TCG+ website](https://www.bandai-tcg-plus.com/) in your browser, then paste the `userToken` value the site keeps in your browser's local storage (developer tools → Application → Local Storage).

The app keeps only the token, per player, in Windows Credential Manager, and renews it when TCG+ asks; if TCG+ ends it, that player is signed out and has to sign in again. Each Bandai Namco ID needs a TCG+ profile (create one on the TCG+ website first). **Sign out**, or deleting the player, forgets their session.

Each player needs their own Bandai Namco ID. Sign a player in with an account another saved player already uses and the app refuses it, by the Bandai Namco ID named in the token, instead of keeping the same account twice.

On a store event (Stores tab or a store's map panel), the **Register on TCG+:** row has a chip for every signed-in player. Click one to register that player. The app first checks with TCG+ that it can, and tells you why when it can't:

- the store takes entries itself, not through TCG+;
- registration hasn't opened yet, or is closed or full for that player's account;
- the event needs a step only the TCG+ website can do (a questionnaire with a kind of question the app can't show, a team, an ID check, new terms to accept) or the player's address in their TCG+ profile: the event opens on TCG+ to finish there.

Some events ask a short questionnaire before entering (for example "Have you played One Piece Card Game before?"). Clicking the player's chip then shows the questions one at a time in place of the chip row, under TCG+'s own introduction, with *Question 1 of 3* above: free text and numbers as fields, one choice as round buttons, several as tick boxes. Choosing an answer to a one-choice question moves on to the next one by itself (so does Enter in a number field), and **Previous** / **Next** go back and forth to check or change any answer. The questions marked **\*** must be answered, and a number question takes only a number (*Enter a number* shows under it otherwise); **Register** stays dimmed until they are, then sends the answers with the entry, whichever question is showing. **Back** returns to the chips. If TCG+ turns the answers down, the message says why and the answers stay on screen to fix. Answers aren't saved: they belong to that one entry, so **Back**, entering, or closing the app drops them.

A full event puts the player on the waiting list, and the message says so. TCG+ takes one entry per time slot: if the player is already entered in another event starting within 2 hours of this one, the message says so and names that event (store and time) when it's one the Stores tab lists; cancel that entry first. Cancelling an entry TCG+ no longer has (cancelled on the website already) says so and turns the chip grey. Whenever TCG+ turns an entry or a cancellation down, the message says why in words (the event is full, the account is suspended, it's too late to cancel…), in your language; where the app has no words of its own, it shows TCG+'s own text (in English when TCG+ has none in your language, which includes Spanish, as TCG+'s Spanish texts are half English). A reason the app has never seen reads "a reason the app doesn't know yet" with TCG+'s code. A registered player's chip turns green and reads "*name* registered"; clicking it asks once more in place (**Cancel entry** / **Keep entry**) before withdrawing. **Cancel entry** withdraws the player straight away. If TCG+ won't take the cancellation from the app, the event's TCG+ page opens in a window of the app's own, already signed in as that player: cancel there with TCG+'s own button, then close the window. The chip waits meanwhile; once the window closes, the app asks TCG+ whether the entry is gone and says so (*cancelled*, or *still entered* if the window closed without cancelling). Nothing of that player's session stays in the window afterwards. If that window can't open (no WebView2), the event opens in your browser instead. Which events each player is entered in is read from TCG+ after they sign in and after every check, so entries made on the website or the phone app show too. Clicking a chip before that (right after the app starts) reads them first, so a player already in is never entered again: the chip turns green instead. Nothing is ever entered unless you click a player's chip, now or armed ahead of time. With nobody signed in, a **Register** button says where to sign in.

**Entering at the opening second.** Popular events fill within seconds of registration opening. Before an event's registration opens, each player's chip shows an alarm (⏰ *name*): click it to arm that player, and the chip fills in with the opening time (⏰ *name · Sat 10:00*). The app then enters them by itself the moment registration opens, by TCG+'s own clock (a PC clock a few seconds off doesn't matter), whether the window is open, minimised or tucked away in the tray. Click the armed chip again to disarm it, at once. When several players are armed for the same event, they are entered one after another, in the order you armed them. If TCG+ answers "not open yet" for a moment, the app tries again a second later, at most five times per player. Afterwards one **AUTO-ENTRY** alert says how it went for each player (*entered*, *on the waiting list*, or why not), on your alert channels and on each armed player's own. Arming checks the event first: one that asks questions before entering, takes entries at the store or needs the TCG+ website can't be armed, and the message says so (register by hand when it opens). If the event changes before the opening (cancelled, a questionnaire added, the player signed out), the arm is dropped and the alert says why. If the app wasn't running or the PC was asleep at the opening, it enters the armed players as soon as it's back, if that's within a day and the event hasn't started, and the alert says it was late. Arms are kept when you close the app; nothing is entered while the licence is locked.

**Entering automatically, every week.** Each player's card on the Players tab has an **Enter automatically** section with rules that arm events by themselves. **Add rule** adds a line: pick where (a store, **Favourite stores**, or **Within 10 km**, your alert radius), untick the days you don't want and tick the event types. For example, *Dragon Cards · Mon, Fri · Store Tournament* is a weekly habit, and *Favourite stores · every day · Store Championship* catches every championship, including seasons not listed yet (a rule keeps the type, not the season's title). Days are the store's own, wherever your PC is. A line with no day or no type ticked arms nothing and says so; ✕ deletes it. Every change is saved at once. The quickest way to set up a habit is from a store event itself: open its **Details** and click **Enter *name* here every *Monday***, which adds (or ticks the day on) that player's rule for that store. After every check and every change of a rule, each event a signed-in player's rules match, whose registration hasn't opened yet, is armed for them, exactly as if you had clicked its ⏰ chip; events that can't be armed (a questionnaire, entries at the store) are skipped. Disarming an event by hand wins: no rule arms it again, and the next week's event is still armed. TCG+ takes one entry per 2-hour slot, so of two matching events that close, the one from the more specific rule (a store, then favourites, then the radius) is armed, then the earlier one. **Other** also arms kinds of events the app doesn't know yet. Deleting a rule leaves the arms it made; disarm them on their chips. Rules stay when a player signs out and start again when they sign back in.

## Store event details

**Details** on a store event (Stores tab or the Map tab's store panel) unfolds the event's page as the TCG+ app shows it, read from TCG+ when you open it, in two steps.

**Details** shows what decides whether to go:

- **players in**, in big numbers, out of the places (e.g. **12 / 16**), over a bar that fills up as players register (it turns red when the event is full; just the count when the store hides the places);
- where it stands: **Registration open**, **Registration closed**, **Lottery drawn**, **Under way** or **Finished**, **FULL**, or how many places are left;
- **Entry**: first come, first served, a lottery among those who apply, or entry at the store only;
- **Registration**: when it opens and closes, in your time;
- **Format** (e.g. Constructed : Standard Regulation).

**More details**, under that, adds the rest:

- the event's banner (click it to enlarge it in place);
- **Teams** when it's a team event, **Identity check** when players must prove who they are, and the **Store phone**;
- the store's **Conditions** (e.g. which leaders a themed battle allows), its **Store notes**, and **About the event**;
- **Changes logged by TCG+**: what the store changed and when, as TCG+ recorded it.

**Fewer details** goes back to the first step; **Hide details** closes both. Under the buttons it says when it was read; **Refresh** reads it again. Opening it again within 5 minutes, or seeing it on the other tab, shows what was read without asking TCG+ again. If TCG+ can't be reached, the panel says why and **Try again** retries; what was read before stays. Details you leave open, and how far, are remembered and read again the next time the app starts. Nothing in the details is stored or alerts you.

## Your data

Everything lives in `%LOCALAPPDATA%\bounty_board\`. Set the `BOUNTY_BOARD_HOME` environment variable to use another folder.

| File | Contents |
|---|---|
| `bounty_board.db` | events, store events and their stores, products, change history (including prize changes), prizes and their pictures' addresses, entry prices, saved players and who's going where, alerts, check history, map locations |
| `prize_pictures\` | saved copies of the prize pictures |
| `product_pictures\` | saved copies of the product pictures: every product's picture, plus the pictures of the product pages you open; a copy no product shows any more is deleted after the next check |
| `tcg_plus_window\` | the TCG+ window's browser profile (sign-in and cancelling on TCG+): the TCG+ site's files and your language/region/game answer, never a session |
| `page_window\` | the hidden page window's browser profile: cached files and the cookies ticket shops' bot walls hand out |
| `licence.dat` | the licence on this computer (activation, the server's last answer, the device key), encrypted for your Windows account: a copy is useless on another account or computer |
| `settings.json` | your settings, plus the open tab, filters and window placement. If it becomes unreadable, it's moved to `settings.json.bad` (a dated name when one is already there) and the app tells you. If another program keeps it locked while the app starts, the app runs on the defaults, says so in Settings and saves nothing over it until you restart. |
| `logs\` | `bounty_board.log` (everything) and `bounty_board-errors.log` (problems only); `sign-in-window.log` and `page-window.log` hold the TCG+ window's and the hidden page window's own messages (each moved to `.log.1` once it passes 1 MB). Each run starts with a header naming the version, the build and the Windows it ran on; crashes anywhere in the app are written there with their details. **Detailed log** in Settings → System adds more detail; `LOG_LEVEL` overrides it. |

## Reporting a problem

Settings → System → **Save diagnostics…** saves one zip (`bounty_board-diagnostics-<date>_<time>.zip`) wherever you pick; attach it to your report. It holds:

- `logs/`: every log file, as it is;
- `about.txt`: the version, the build and Windows, the theme, language and Detailed log setting, and how many tournaments, store events, products, players and unread alerts the app holds (counts only);
- `settings.json`: your settings, with your email addresses, Telegram chat, home location, favourite stores, and the stores and events you left open shown only as `<set>` or `<empty>`.

It leaves out the database (it holds your players' names, emails, phones and dates of birth) and your passwords and tokens (they are in Windows Credential Manager, never in a file). Turning on **Detailed log** first and repeating what went wrong makes the logs more useful.

If the app can't start at all, a message box says so and names the log folder; the reason is in `bounty_board-errors.log` there. Data saved by a newer version can't be opened by an older one (the newer version upgrades the database): the message then offers the newest version in a Yes/No box (or, when none can be offered, says to install it, and nothing is changed until you do). Yes downloads it with a progress window whose **Cancel** stops it; once it's checked, the new version opens by itself.

Messages about something that went wrong say what kind of problem it was and what to do, in your language: for a site, no connection, the site changed, the page is gone or the sign-in expired; for email, a wrong address or password, a mail server out of reach or refusing the message; for Telegram, a wrong bot token, a chat it can't find, a bot that's blocked, or too many messages; for a file or folder, no permission, not there any more, or a full disk; or Windows Credential Manager failing, or a problem inside the app. The technical details (addresses, error codes, the program's own errors) are only in the log, which is what the diagnostics zip is for.

## Where the data comes from

- **Events, prizes and prize pictures:** the official English site. There is no API, so pages are read the way a browser would. Every page tagged "Tournament" is read; those that list venues (Regionals, Treasure Cups, Extra Grand Battles) become tournaments. A tournament page without a list of organizers (a convention with a Treasure Cup, a BANDAI CARD GAMES Fest, an Official Shop qualifier) becomes one tournament per venue it names, named after the page, in the region of its country (Europe, North America, Oceania, Latin America, Middle East, or Other when the address doesn't say). A new event page is also read once so its alert says where it takes place, or says plainly that it couldn't tell. If a page names venues in a layout the app doesn't know yet, you get one **Couldn't read N venues** alert linking to it, and the status bar shows **some pages failed** until the app is updated.
- **Products:** the official site's product list, all its pages (about 18), once per check; a product's own page when you open it (once per session). Pictures are saved after each check (and a product page's when you open it), then shown from the saved copy, so they work offline.
- **Entry prices:** each Regional's ticket page, read once per check while the event is upcoming.
- **Store events:** the public event search of [Bandai TCG+](https://www.bandai-tcg-plus.com/), the same one its website uses, around your home and for the next 60 days, once per check. No account is needed for that, nor for an event's **Details** (read when you open them) or its players-in count (each upcoming event's TCG+ page, read when its card is shown, at most once every 15 minutes and four at a time); registering uses your own TCG+ account, through the same calls the TCG+ website makes.
- **New versions:** the release pages of Bounty Board on GitHub and GitLab, at every start and every hour while the app is open, if **Check for new versions** is on.
- **Licence:** Clavren (`clavren.breren.com`), the licence server: the key when activating, then once a day a signed check from this computer (its name and the app version included).
- **Locations:** [OpenStreetMap Nominatim](https://nominatim.org/), one request per second, each venue looked up only once.
- **Map tiles:** Esri Light/Dark Gray Canvas (© Esri, HERE, Garmin, © OpenStreetMap contributors and the GIS user community).

## Known limitations

- Alerts only arrive while your PC is on and Bounty Board is running. Missed reminders catch up at the next start.
- One user, one PC: a licence key works on one computer at a time.
- It needs the internet to activate a key, and at least once every 30 days after that.
- Store events come from TCG+'s website search, which isn't a published API: Bandai can change or block it at any time. When that happens the check notes a problem and the Stores tab keeps what it last saw.
- Registering for store events uses the TCG+ website's own calls, which aren't a published API either: if Bandai changes them, Register reports the problem and **Open in TCG+** still works. Questionnaires are answered in the app; events whose questionnaire has a kind of question the app doesn't know, a team or an ID check have to be finished on the TCG+ website.
- Store events are searched up to 500 km from home and 60 days ahead. Online events are left out.
- The official product list shifts while it's being read, so any one check can miss a few products. They turn up on a later check, which is also why a product is never reported as removed.
- A venue that still can't be placed on the map opens in Google Maps from the card's **Map** button instead. **Directions**, in the Map tab's panel, always opens Google Maps: the app's own map shows places, not routes.
- Entry prices are a best guess from the ticket page. Check the page before buying.
- The TCG+ window needs Microsoft Edge WebView2, which comes with Windows 10 and 11. Without it, use **Use a token** to sign in, and cancellations open in your browser.
- Screen readers can't read the app: the toolkit its window is drawn with doesn't tell Windows what its controls are. Everything works with the keyboard alone.
- The TCG+ website downloads about 8 MB the first time the sign-in window opens, which can take 15 seconds.

## Troubleshooting

| What you see | What to do |
|---|---|
| **Windows protected your PC** when you run the download | The app isn't code-signed for Windows. Click **More info**, then **Run anyway**. |
| A box says Bounty Board couldn't start | It names the log folder; the reason is in `bounty_board-errors.log` there. |
| The same box, and the log says `ALL_PROXY`, `HTTPS_PROXY` or `HTTP_PROXY` holds no proxy address | That Windows environment variable is set to something that isn't a proxy address. Correct it or delete it: the app never goes around a proxy you asked for. (Email is the exception: it always goes straight to your mail server.) |
| A box says your data was last opened by a newer version | Say **Yes** to install the newest version, or download it from the release page. |
| **The update to X.Y.Z failed: the installer stopped before it finished** | The old version was put back. Download the setup from the release page and run it; the log it names says what stopped it. |
| Bounty Board's shortcut opens nothing after the PC went off during an update | Download the setup from the release page and run it. Everything you saved is still there. |
| **Windows gave no administrator rights for the app folder** | Press **Install** again and answer **Yes** when Windows asks, or move the program to a folder you can write to. |
| **Can't update the app folder** | Move the portable program to a folder you can write to, such as your Documents. |
| No alerts arrive | They only come while Bounty Board runs. Press **Send test notification** in **Alerts**; it says which channel failed and why. |
| **Couldn't read N venues** or **some pages failed** | A page couldn't be read: the connection failed or the site changed. The app keeps what it last saw; if it goes on, look for a new version. |
| The TCG+ sign-in window doesn't open | It needs Microsoft Edge WebView2, which comes with Windows 10 and 11. Without it, use **Use a token**. |

## Help

Save a diagnostics zip ([Reporting a problem](#reporting-a-problem)) and open an issue on [GitHub](https://github.com/Ran-n/bounty_board/issues) or [GitLab](https://gitlab.com/Ran-n/bounty_board/-/issues), or write to ran.hash@proton.me for anything about your licence key.
