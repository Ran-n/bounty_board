[//]: # ( ---------------------------------------------------------------------- )
[//]: # (+ Authors: 	Ran# <ran.hash@proton.me> )
[//]: # (+ Created: 	2026/10/04 16:55:58.170707 )
[//]: # (+ Revised: 	2026/10/27 23:05:08.494852 )
[//]: # ( ---------------------------------------------------------------------- )

<div align="center">

<img src="docs/logo.png" alt="Bounty Board logo" width="180">

# Bounty Board

### Never miss a card game Regional again.

![Python 3.14+](https://img.shields.io/badge/python-3.14%2B-3a1e10?style=for-the-badge&logo=python&logoColor=f6e6be)
![Windows](https://img.shields.io/badge/windows-tray%20app-b81e28?style=for-the-badge&logo=windows&logoColor=f6e6be)
![License: PBL v2.0](https://img.shields.io/badge/license-PBL_v2.0-d6b67a?style=for-the-badge&labelColor=3a1e10)

</div>

---

Bounty Board sits in your system tray and keeps an eye on the official events page. When a new tournament is announced near you, a date or venue changes, or registration is about to open, you get a notification on your desktop, by email or on Telegram.

![Tournaments in Gruvbox Dark](docs/screenshots/regionals-dark.png)

## What it does

- **Spots new events:** Regionals, Treasure Cups, festivals, Extra Grand Battles and more, in the regions you follow.
- **Finds store events near you:** store tournaments and Store Championships from Bandai TCG+, within the distance you pick, with time, address, entry fee and places. **Details** unfolds what the TCG+ app shows, in two steps: first how many players are in (big, with a bar filling towards the places), registration and format; then the store's conditions and notes, phone, description and change history. Register (and cancel) each player with their own TCG+ account in one click. Star your favourite stores so their events alert you at any distance, and pick which event types alert at all.
- **Shows new products:** boosters, decks and other goods from the official product list, with picture, release date and price; coming soon first. You get an alert when a new one is announced, when a release date or price changes, the day before it comes out and on release day.
- **Tracks changes:** moved dates, new venues, cancellations, and events that come back.
- **Reminds you:** a few days before each Regional, and just before registration opens, for everything you follow or only the events you're going to or entered in.
- **Tells your players too:** each saved player can get the alerts about their own events by email or Telegram, through your account and bot.
- **Shows it all in one place:** a list grouped by month, a map, the distance from home, the prizes with pictures and the entry price.
- **Speeds up registering:** saved players' details, one click to copy each into the form.
- **Keeps track of who's going:** mark which players got a ticket and filter the list down to those tournaments.
- **Exports to your calendar** with one click.

<p>
  <img src="docs/screenshots/map.png" width="49%" alt="Map of upcoming tournaments">
  <img src="docs/screenshots/regionals-light.png" width="49%" alt="Tournaments in Gruvbox Light">
</p>
<p>
  <img src="docs/screenshots/players.png" width="49%" alt="Saved players with copy buttons">
  <img src="docs/screenshots/settings-themes.png" width="49%" alt="Theme picker in Settings">
</p>

## Get started

You need Windows 10 or 11 and [uv](https://docs.astral.sh/uv/).

```powershell
uv sync
uv run bounty-board
```

The first check runs straight away and sends you one summary of what's coming up. After that, Bounty Board checks again every 24 hours while it runs (change it in Settings). It remembers your tab, filters, window and every setting (language and theme included) between runs.

Then open **Settings** to:
- pick your regions;
- turn on email or Telegram;
- set your home town for distances, or click it on the map;
- choose a language (English, Spanish, Galician, French, German, Italian or Japanese; it follows Windows by default) and a theme (Gruvbox by default);
- open links in the browser of your choice;
- keep it running in the tray when you close the window, or make it start with Windows (the ↘ button at the top right hides it to the tray any time);
- save a diagnostics zip to attach when you report a problem.

## Learn more

- [User guide](docs/user-guide.md): every setting, Telegram setup, where your data lives, reporting a problem, known limitations
- [Development](docs/development.md): tests, linting, migrations
- [Architecture](docs/architecture.md): how the code is organized and why
- [Changelog](CHANGELOG.md)

## License

[PayBack License (PBL) v2.0](LICENSE)
