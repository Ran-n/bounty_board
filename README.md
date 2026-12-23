<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/10/04 16:55:58.170707
+ Revised: 	2026/12/23 15:00:11.942165
-->

<div align="center">

<img src="docs/logo.png" alt="Bounty Board logo" width="180">

# Bounty Board

### Never miss a card game Regional again.

A Windows tray app for players and the people who register them: it watches the official events, the store events on Bandai TCG+ and the new products, and tells you the moment something matters.

[![Download for Windows](assets/badges/download.svg)](https://github.com/Ran-n/bounty_board/releases/latest)

[![GitHub releases](assets/badges/github.svg)](https://github.com/Ran-n/bounty_board/releases)
[![GitLab releases](assets/badges/gitlab.svg)](https://gitlab.com/Ran-n/bounty_board/-/releases)
[![Codeberg releases](assets/badges/codeberg.svg)](https://codeberg.org/ran-n/bounty_board/releases)

[![Version](https://img.shields.io/github/v/release/Ran-n/bounty_board?style=for-the-badge&label=version&color=3a1e10&labelColor=d6b67a)](CHANGELOG.md)
[![Windows 10 and 11](assets/badges/windows.svg)](#download-and-install)
[![7 languages](assets/badges/languages.svg)](#get-started)
[![License: PBL v2.0](assets/badges/license.svg)](LICENSE)

<img src="docs/screenshots/regionals.svg" alt="The Tournaments tab: upcoming Regionals by month, with their distance, price and prizes" width="900">

[Why Bounty Board?](#why-bounty-board) · [A closer look](#a-closer-look) · [Download](#download-and-install) · [Get started](#get-started) · [Your data](#your-data-stays-on-your-pc) · [Questions](#questions) · [Run from source](#run-from-source) · [Contributing](#contributing) · [Technical details](#technical-details)

</div>

---

## Why Bounty Board?

### Watches for you

- **New events:** Regionals, Treasure Cups, festivals, Extra Grand Battles and more, in the regions you follow.
- **Store events near you:** store tournaments and Store Championships from Bandai TCG+, within the distance you pick. Star your favourite stores so their events alert you at any distance, and pick which event types alert at all.
- **New products:** boosters, decks and other goods, with an alert when one is announced, when its release date or price changes, the day before it comes out and on release day.
- **Changes:** moved dates, new venues, cancellations, events that come back, and why an event left the site.
- **Reminders:** a few days before each Regional and just before registration opens, for everything you follow or only the events your players are going to.

### Tells everyone who needs to know

- **Desktop, email and Telegram,** all at once; Telegram alerts carry the product or top prize picture.
- **Your players too:** each saved player can get the alerts about their own events, at their own email or Telegram chat.
- **An Alerts tab** with everything sent and whether each channel delivered it.

### Gets you registered

- **Store events in one click:** register or cancel each player with their own TCG+ account, answering the entry questionnaire in the app when there is one.
- **Regionals faster:** each saved player's details are a click away from the clipboard, ready for the ticket form.
- **Who's going:** mark which players got a ticket and filter the lists down to their events.

### Shows it all in one place

- **Tournaments** by month, with distance from home, entry price and prizes with pictures.
- **Stores** by day, with time, address, entry fee, places and a **Details** panel showing what the TCG+ app shows: players in, format, conditions, store notes and change history.
- **All events** from the official site, by date or by when they were published.
- **Products** as picture tiles, coming soon first, each opening its full official page.
- **A map** of tournaments and stores: every venue a dot labelled with its city and day, details on hover.
- **Calendar export** of one event or the whole filtered list.

---

## A closer look

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/map.svg" alt="Map of upcoming tournaments"><br><b>Map</b><br>Every venue near you, with its city and day.</td>
    <td width="50%"><img src="docs/screenshots/regionals.svg" alt="Tournaments grouped by month"><br><b>Tournaments</b><br>Grouped by month, with distance, price and prizes.</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/players.svg" alt="Saved players with copy buttons"><br><b>Players</b><br>Everyone you register for, one click to copy each field.</td>
    <td width="50%"><img src="docs/screenshots/settings-themes.svg" alt="Theme picker in Settings"><br><b>Themes</b><br>Gruvbox by default, light or dark, and more to pick from.</td>
  </tr>
</table>

---

## Download and install

Bounty Board runs on Windows 10 and 11. Download the installer from the [latest release](https://github.com/Ran-n/bounty_board/releases/latest) (also on [GitLab](https://gitlab.com/Ran-n/bounty_board/-/releases) and [Codeberg](https://codeberg.org/ran-n/bounty_board/releases)) and run it: it installs for your Windows account only, asks for no administrator password, and adds Bounty Board to the Start menu. To remove it, use **Settings → Apps → Installed apps** in Windows.

| File | What it is |
|---|---|
| `bounty-board-X.Y.Z-windows-x86_64-setup.exe` | **The installer.** Pick this one. Run over a 0.x install, it upgrades it in place |
| `bounty-board-X.Y.Z-windows-x86_64-portable.exe` | The same app with no installer: one program, put it anywhere you can write to, for example in your Documents, and run it |
| `bounty-board-X.Y.Z-windows.zip` | For Bounty Board 0.x only, which updates itself from it: you don't need it |
| `….b3` | Each file's checksum, to check the download with [b3sum](https://github.com/BLAKE3-team/BLAKE3) (`b3sum -c`) |
| `….minisig` | The signature of the installer and of the portable program, made with Bounty Board's release key, which anyone can check with [minisign](https://jedisct1.github.io/minisign/). The app checks it before it installs an update, so an update not made by Bounty Board is refused (the zip's `.sig` is the one 0.x copies check) |

> [!NOTE]
> The app isn't code-signed for Windows, so the first time you run the installer (or the portable program) Windows may say **Windows protected your PC**. Click **More info**, then **Run anyway**. Bounty Board tells you when a new version is out (at the top of the window and in **Settings → Updates**): **Install** downloads and checks it, and **Restart to update** puts it in place and starts it (an installed copy runs the new setup without a window), so you only need to run the installer by hand once. If you use the portable program, keep it in a folder you can write to (your Documents, not Program Files) so it can update itself. Your events, players and settings live elsewhere and stay, also when you uninstall.

<details>
<summary>Check a download yourself</summary>

From 1.0.0 on, the installer and the portable program also have a `.minisig`, a signature [minisign](https://jedisct1.github.io/minisign/) can check with Bounty Board's public key:

```
minisign -Vm <file> -P RWS1enIP2184n0rLkEJOBSY74S5tvHCcPZ09xYEZdjdKLojkAoG1XXhp
```

If a release ever says it was signed with the backup key, use this one instead: `RWTTfmYt5UkfvdRvJjOa6+JJGXPRdaFBcl1l0w/BtfDdXlv3BLaWSxLg`.

</details>

---

## Get started

1. Start it and enter your licence key (it looks like `BRN-XXXX-XXXX-XXXX-XXXX`); the first check runs straight away and sends you one summary of what's coming up.
2. In **Settings**, pick your regions and the event types that alert you.
3. Set your home town for distances, or pick it on the map.
4. Turn on email or Telegram ([setup](docs/user-guide.md#email-gmail)), and add your players on **Players**.
5. Choose a language (English, Spanish, Galician, French, German, Italian or Japanese; it follows Windows by default) and a theme, and whether it stays in the tray when you close the window or starts with Windows.

After that, Bounty Board checks again every 24 hours while it runs (change it in Settings), and remembers your tab, filters, open panels, window and every setting between runs. The ↘ button at the top right hides the window to the tray at any time; right-click the tray icon for **Open**, **Check now** and **Quit**.

Every tab and setting is explained in the [user guide](docs/user-guide.md).

---

## Your data stays on your PC

- Everything (events, players, alerts, settings) lives in `%LOCALAPPDATA%\bounty_board\`.
- Passwords and tokens are kept in Windows Credential Manager, never in a file.
- Your players' details leave your PC only in the alerts you turn on and the TCG+ registrations you click.
- Once a day the licence check tells the licence server (`clavren.breren.com`) your key, your computer's name and the app version, and proves it's the same computer with a key that never leaves it.

See [Your data](docs/user-guide.md#your-data).

---

## Questions

<details>
<summary><b>Is it free?</b></summary>

Yes, for people. It's under the PayBack License: use it, change it and share it freely; if you make money with it or anything built from it, a share of that revenue goes back to the people who built it.
</details>

<details>
<summary><b>Do I need a licence key?</b></summary>

Yes. A key works on one computer: enter it at the first start. Bounty Board confirms it online once a day and keeps working for up to 30 days without internet. New computer? Ask for the key to be freed and enter it again there. To get a key, or help with yours, write to ran.hash@proton.me. See [Licence](docs/user-guide.md#licence).
</details>

<details>
<summary><b>Which computers does it run on?</b></summary>

Windows 10 and 11. It lives in the system tray, so alerts only arrive while your PC is on and Bounty Board is running; missed reminders catch up at the next start.
</details>

<details>
<summary><b>Where does it get the events from?</b></summary>

The official events page and product list, and Bandai TCG+ for store events. None of them has a published API, so pages are read the way a browser would; a change on their side can break a source until the app is updated. The app says which one and keeps what it last saw. See [Where the data comes from](docs/user-guide.md#where-the-data-comes-from).
</details>

<details>
<summary><b>Can my players get the alerts themselves?</b></summary>

Yes. Turn on **Email alerts** or **Telegram alerts** on a player's card and they get the alerts about their own events, through your email account and bot. See [Alerts for each player](docs/user-guide.md#alerts-for-each-player).
</details>

<details>
<summary><b>How do I update it?</b></summary>

When a new version is out, the top of the window says so. Click **Install**: it downloads the new version and checks it, then **Restart to update** closes the app, puts the new version in place and starts it. An installed copy runs the new version's setup without a window, so its shortcuts and its entry under Installed apps stay right. If anything goes wrong, the app says why. See [Updating](docs/user-guide.md#updating).
</details>

<details>
<summary><b>Is it made by Bandai?</b></summary>

No. Bounty Board is an independent project, not made or endorsed by Bandai.
</details>

<details>
<summary><b>Something's wrong. How do I report it?</b></summary>

**Settings → System → Save diagnostics…** saves a zip to attach to your report, without your players' details or any password. See [Reporting a problem](docs/user-guide.md#reporting-a-problem) and [Contributing](CONTRIBUTING.md).
</details>

---

## Run from source

You need Windows 10 or 11, [Git](https://git-scm.com/), [rustup](https://rustup.rs/) with the Visual Studio C++ build tools it asks for (the first `cargo` command fetches the Rust version `rust-toolchain.toml` pins), and the Windows SDK, `winget install Microsoft.WindowsSDK.10.0.26100`, whose shader compiler a release build uses.

```powershell
git clone https://github.com/Ran-n/bounty_board.git
cd bounty_board
```

**Run it:**

```powershell
cargo run --release -p bounty-board                  # open the window
cargo run --release -p bounty-board -- --minimized   # start hidden in the tray
```

It uses your real data folder: set `BOUNTY_BOARD_HOME` to another folder to try it on fresh data ([Development](docs/development.md#setup)).

**Build it** into the files a release ships (also needs [Inno Setup 6](https://jrsoftware.org/isinfo.php), `winget install JRSoftware.InnoSetup`):

```powershell
cargo run --locked -p bounty-board-release --bin bounty-board-package -- build   # → dist\bounty-board-X.Y.Z-windows-x86_64-portable.exe, …-setup.exe, …-windows.zip and their .b3
```

The release key signs them afterwards, on the maintainer's machine only.

See [Packaging](docs/development.md#packaging) for what to check in the built app.

---

## Contributing

Contributions are welcome: [CONTRIBUTING.md](CONTRIBUTING.md) explains how to report a problem, suggest a feature or send a change. Contributors are recorded in [CONTRIBUTORS](CONTRIBUTORS), which is also the license's revenue-share record.

---

## Technical details

| Document | What's in it |
|---|---|
| [User guide](docs/user-guide.md) | Every tab and setting, email and Telegram setup, how alerts work, where the data comes from, known limitations |
| [Development](docs/development.md) | Setup, tests, linting, CI, translations, packaging, migrations |
| [Architecture](docs/architecture.md) | How the code is organized and why |
| [Design decisions](docs/design-decisions.md) | Why each non-obvious choice was made |
| [Contributing](CONTRIBUTING.md) | How to report problems and send changes |
| [Changelog](CHANGELOG.md) | What changed in each version |
| [Contributors](CONTRIBUTORS) | Who owns the project, and the revenue-share record |
| [To do](TODO.md) | What is planned next |

**Built with** [Rust](https://www.rust-lang.org/) and [gpui](https://www.gpui.rs/) for the window, [rusqlite](https://github.com/rusqlite/rusqlite) on SQLite, [ureq](https://github.com/algesten/ureq) with rustls for HTTP, [scraper](https://github.com/rust-scraper/scraper) for the official site, [lettre](https://lettre.rs/) for email, and [wry](https://github.com/tauri-apps/wry) on WebView2 for the TCG+ sign-in. Bounty Board 0.x was a Python app; its code is kept on the `python` branch.

**Credits:** badges from [shields.io](https://shields.io) with logos from [Simple Icons](https://simpleicons.org) (CC0). Those of the app itself (icons, flags, places, maps and libraries) are in **Settings → About → Third-party licences**.

---

## License

[PayBack License (PBL) v2.0](LICENSE): free for people, not free for profit. If you use it, or anything built from it, to make money, a share of that revenue goes to the people who built it.

---

<div align="center">

<a href="https://breren.com"><img src="assets/breren-logo.svg" width="56" alt="Breren's logo"></a>

Made by **[Breren](https://breren.com)**

</div>
