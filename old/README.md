[//]: # ( ---------------------------------------------------------------------- )
[//]: # (+ Authors: 	Ran# <ran.hash@proton.me> )
[//]: # (+ Created: 	2026/10/04 15:29:19.592314 )
[//]: # (+ Revised: 	2026/11/14 16:44:11.337741 )
[//]: # ( ---------------------------------------------------------------------- )

# OPTCG Event Watch

Keeps track of official **One Piece Card Game** events (Regionals, Treasure Cups, Bandai Card Games Fests, Extra Battles, Store Championships, conventions…). It tells you when new ones are announced and reminds you before the ones in your region, so you don't miss them. It's built mainly for **Europe**, but every region can be followed.

This folder holds the original script prototype, kept for reference. It has been superseded by the Bounty Board app (see the [top-level README](../README.md)); this file was its spec.

---

## What it does

1. **Finds new events (all regions).** It scans the official events page and alerts you when a new event page appears, such as "Treasure Cup December 2026" or "BANDAI CARD GAMES Fest 26-27 in LONDON".
2. **Finds new Regional dates (filtered by region).** It opens every Regionals page and pulls out each tournament: region, organizer, date, venue and registration link. You're alerted when a new date or venue appears in a region you follow.
3. **Sends reminders.** You get an alert N days (14 by default) before each Regional in your regions.
4. **Notifies you.** Alerts come as a Windows toast and/or an email (Gmail SMTP). The first run doesn't fire one alert per event; it sends a single summary instead.
5. **Event browser (template only, not wired up yet).** `app_template.html` is a self-contained page with these features:
   - a **Regionals** tab grouped by month, with region filter chips, search, a "show past" toggle, `NEW` / `in Nd` badges, and Register / Map / **Add to calendar (.ics)** buttons
   - an **All events** tab listing every official event card
   - The script is meant to replace `/*DATA*/` with the JSON described below. **That step isn't implemented yet.**

## Data source

Everything comes from the official English site. There's no API, so it parses the HTML (static, server-rendered, no JavaScript needed).

| What | URL | Structure |
|---|---|---|
| Event list | `https://en.onepiece-cardgame.com/events/` | Each event is an `<a href=… class="linkCard">` containing `<h4>` (title), `<span class="type">` (Tournament / Demo / Official Shop Only), `<p class="linkCardDate">` ("Event Period: …"), and `linkCardRegulation` |
| Regionals | Any event URL containing `regional`, e.g. `/events/regional-season2-26-27.html`, `/events/regional-season2-side.html` | A sequence of `<h5>` blocks. An `<h5>` **without** a following `Date:` is a **region header** (North America, Europe, Oceania, Latin America). An `<h5>` **with** `Date: … <br> Venue: … <br> Link: <a>Registration</a>` is one **event**, and the `<h5>` text is the organizer |
| Past events | `/events/list_end.php` | Not used yet |

Things to watch for when parsing:
- Titles contain zero-width spaces (`​`), so strip them.
- Date formats vary: `November 28-29, 2026`, `August 15-16 2026` (no comma), `September 12, 2026`. Periods can be free text: "December 2026 onwards", "Sep – Oct, 2026".
- Venues sometimes have the `Link: Registration` text on the same line.
- Treasure Cups are now **offline**, often run as side events at Regionals. Their pages give periods, not specific venues.
- Small store events are only listed in the official **Bandai TCG+** app, not on the website.

## Data model (as used by the prototype)

```jsonc
// event card
{ "url": "...", "title": "Treasure Cup December 2026", "type": "Tournament",
  "period": "December 2026 onwards", "first_seen": "2026-10-04" }

// regional
{ "region": "Europe", "organizer": "Victory Road", "date": "November 28-29, 2026",
  "start": "2026-11-28", "days": 2,
  "venue": "Institución Ferial Alicantina (IFA), N-340, Elx, Spain",
  "link": "<registration url>", "page": "<source regionals page>", "first_seen": "2026-10-04" }
```

An event is "new" when it hasn't been seen before. The key for a card is its URL. The key for a regional is `page|organizer|date|venue`.

## Files

| File | Purpose |
|---|---|
| `optcg_watch.py` | Scraper, change detection, notifications (Python 3, standard library only) |
| `config.json` | User settings (see below) |
| `state.json` | Event cards and regionals already seen, and reminders already sent |
| `watch.log` | Run log and errors |
| `app_template.html` | Event browser page (see item 5 above) |

### config.json
```json
{
  "regions": ["Europe"],          // or ["*"] for all; also "North America", "Oceania", "Latin America"
  "event_keywords": [],           // empty = all new events; e.g. ["treasure", "regional", "fest"]
  "remind_days_before": 14,
  "toast": true,
  "email": { "enabled": true, "from": "...", "to": "...", "app_password": "<gmail app password>",
             "smtp_host": "smtp.gmail.com", "smtp_port": 465 }
}
```

### CLI
```
python optcg_watch.py          # normal run: scrape, diff, notify
python optcg_watch.py --list   # print everything found, no notifications
python optcg_watch.py --test   # send a test notification
```

It runs from the Windows Task Scheduler task **"OnePieceTCG Event Watch"**: daily at 10:00 and at logon, catching up if the PC was off.

---

## Ideas for the full app

- **Hosted backend + scheduled scraper** so alerts work while the PC is off and on your phone (push notifications, email, Telegram/Discord bot).
- **Event browser**: web or mobile app built on the template above. Filter by region, country or city, type (Regional / Treasure Cup / Fest / Store CS / convention) and date range. Include a map view and a "near me" / max-distance filter.
- **Calendar feed**: a subscribable `.ics` URL (Google / Apple Calendar) that updates automatically.
- **Per-user follows**: regions, countries, event types, specific organizers; choose reminder timing (when announced, when registration opens, N days before).
- **Registration opening alerts**: parse notes like "*Registration begins 2nd August 9AM (CEST)".
- **More sources**: other language sites (JP/Asia), community calendars (e.g. Victory Road, Limitless), and Bandai TCG+ store events if they become reachable.
- **Change tracking**: alert when a date or venue changes or an event is cancelled, not only when one is added.
- **Robustness**: alert the maintainer when parsing finds 0 events (site redesign), plus tests built from saved HTML fixtures.

---

## License

[PayBack License (PBL)](../LICENSE)
