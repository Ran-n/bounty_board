[//]: # ( ---------------------------------------------------------------------- )
[//]: # (+ Authors: 	Ran# <ran.hash@proton.me> )
[//]: # (+ Created: 	2026/10/04 16:55:58.170707 )
[//]: # (+ Revised: 	2026/10/05 11:19:50.719087 )
[//]: # ( ---------------------------------------------------------------------- )

# Bounty Board

**Never miss a card game Regional again.**

Bounty Board sits in your system tray and keeps an eye on the official events page. When a new tournament is announced near you, a date or venue changes, or registration is about to open, you get a notification on your desktop, by email or on Telegram.

![Regionals in Gruvbox Dark](docs/screenshots/regionals-dark.png)

## What it does

- **Spots new events:** Regionals, Treasure Cups, festivals, Extra Grand Battles and more, in the regions you follow.
- **Tracks changes:** moved dates, new venues, cancellations, and events that come back.
- **Reminds you:** a few days before each Regional, and just before registration opens.
- **Shows it all in one place:** a list grouped by month, a map, the distance from home, the prizes with pictures and the entry price.
- **Speeds up registering:** saved players' details, one click to copy each into the form.
- **Exports to your calendar** with one click.

<p>
  <img src="docs/screenshots/map.png" width="32%" alt="Map of upcoming Regionals">
  <img src="docs/screenshots/regionals-light.png" width="32%" alt="Regionals in Gruvbox Light">
  <img src="docs/screenshots/settings-themes.png" width="32%" alt="Theme picker in Settings">
</p>

## Get started

You need Windows 10 or 11 and [uv](https://docs.astral.sh/uv/).

```powershell
uv sync
uv run bounty-board
```

The first check runs straight away and sends you one summary of what's coming up. After that, Bounty Board checks every few hours while it runs. It remembers your tab, filters and window between runs.

Then open **Settings** to:
- pick your regions;
- turn on email or Telegram;
- set your home town for distances;
- choose a theme (Gruvbox by default);
- keep it running in the tray when you close the window, or make it start with Windows.

## Learn more

- [User guide](docs/user-guide.md): every setting, Telegram setup, where your data lives, known limitations
- [Development](docs/development.md): tests, linting, migrations
- [Architecture](docs/architecture.md): how the code is organized and why
- [Changelog](CHANGELOG.md)

## License

[PayBack License (PBL)](LICENSE)
