"""One Piece TCG event watcher.

Checks the official site (en.onepiece-cardgame.com/events/) for:
  * new event pages (Treasure Cups, Regionals, Fests, Extra Battles, ...) - all regions
  * new Regional dates/venues inside the regional pages - filtered by region
  * upcoming Regionals in your regions (reminder N days before)
and notifies via Windows toast and/or email. State is kept in state.json.

Usage:  python optcg_watch.py            normal run (what the scheduled task does)
        python optcg_watch.py --list     print everything currently found, no notify
        python optcg_watch.py --test     send a test notification
"""
import datetime as dt
import html
import json
import re
import smtplib
import subprocess
import sys
import urllib.request
from email.message import EmailMessage
from pathlib import Path

HERE = Path(__file__).parent
CONFIG = HERE / "config.json"
STATE = HERE / "state.json"
LOG = HERE / "watch.log"
BASE = "https://en.onepiece-cardgame.com"
EVENTS_URL = BASE + "/events/"


def log(msg):
    line = f"{dt.datetime.now():%Y-%m-%d %H:%M} {msg}"
    print(line)
    with LOG.open("a", encoding="utf-8") as f:
        f.write(line + "\n")


def fetch(url):
    req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0 (optcg-watch)"})
    with urllib.request.urlopen(req, timeout=30) as r:
        return r.read().decode("utf-8", errors="replace")


def text(fragment):
    t = re.sub(r"<br\s*/?>", "\n", fragment)
    t = re.sub(r"<[^>]+>", " ", t)
    t = html.unescape(t).replace("​", "")
    return "\n".join(re.sub(r"[ \t\xa0]+", " ", l).strip() for l in t.splitlines() if l.strip())


# ---------------------------------------------------------------- scraping

def scrape_event_cards(page):
    """Cards on /events/: {url: {title, type, period}}."""
    cards = {}
    for m in re.finditer(r'<a href="([^"]+)" class="linkCard".*?</a>', page, re.S):
        block = m.group(0)
        url = m.group(1) if m.group(1).startswith("http") else BASE + m.group(1)
        title = re.search(r"<h4>(.*?)</h4>", block, re.S)
        period = re.search(r'class="linkCardDate">(.*?)</p>', block, re.S)
        types = re.findall(r'<span class="type">(.*?)</span>', block)
        cards[url] = {
            "title": text(title.group(1)) if title else url,
            "type": ", ".join(text(t) for t in types),
            "period": text(period.group(1)).replace("Event Period:", "").strip() if period else "",
        }
    return cards


def scrape_regionals(url):
    """Regional page -> list of {region, organizer, date, venue, link}.

    Layout: <h5>Region</h5> headers, then one <h5>Organizer</h5> Date: .. Venue: .. per event.
    """
    page = fetch(url)
    out, region = [], "?"
    parts = re.split(r"<h5>", page)[1:]
    for part in parts:
        name, _, rest = part.partition("</h5>")
        name = text(name)
        body = rest.split("<h5>")[0]
        body_txt = text(body.split("</div>")[0])
        date = re.search(r"Date:\s*(.+)", body_txt)
        if not date:
            region = name
            continue
        venue = re.search(r"Venue:\s*(.+)", body_txt)
        link = re.search(r'href="([^"]+)"[^>]*>\s*Registration', body)
        out.append({
            "region": region,
            "organizer": name,
            "date": date.group(1).strip(),
            "venue": venue.group(1).split("Link:")[0].strip() if venue else "",
            "link": html.unescape(link.group(1)) if link else url,
            "page": url,
        })
    return out


MONTHS = {m: i for i, m in enumerate(
    "january february march april may june july august september october november december".split(), 1)}


def parse_start(date_str):
    """'November 28-29, 2026' / 'August 15-16 2026' -> date of first day (or None)."""
    m = re.search(r"([A-Za-z]+)\s+(\d{1,2})\D.*?(\d{4})|([A-Za-z]+)\s+(\d{1,2}),?\s+(\d{4})", date_str)
    if not m:
        return None
    mon, day, year = (m.group(1), m.group(2), m.group(3)) if m.group(1) else (m.group(4), m.group(5), m.group(6))
    try:
        return dt.date(int(year), MONTHS[mon.lower()], int(day))
    except (KeyError, ValueError):
        return None


# ---------------------------------------------------------------- notify

def toast(title, body):
    def esc(s):
        return html.escape(s).replace("'", "''")
    ps = f"""
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null
[Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] > $null
$x = New-Object Windows.Data.Xml.Dom.XmlDocument
$x.LoadXml('<toast activationType="protocol" launch="{EVENTS_URL}"><visual><binding template="ToastGeneric"><text>{esc(title)}</text><text>{esc(body[:250])}</text></binding></visual></toast>')
$app = '{{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}}\\WindowsPowerShell\\v1.0\\powershell.exe'
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($app).Show([Windows.UI.Notifications.ToastNotification]::new($x))
"""
    subprocess.run(["powershell", "-NoProfile", "-NonInteractive", "-Command", ps],
                   check=False, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))


def email(cfg, subject, body):
    e = cfg.get("email", {})
    if not (e.get("enabled") and e.get("app_password")):
        return
    msg = EmailMessage()
    msg["Subject"], msg["From"], msg["To"] = subject, e["from"], e["to"]
    msg.set_content(body)
    with smtplib.SMTP_SSL(e.get("smtp_host", "smtp.gmail.com"), e.get("smtp_port", 465)) as s:
        s.login(e["from"], e["app_password"])
        s.send_message(msg)


def notify(cfg, items):
    """items: list of (short_line, detail_block)."""
    if not items:
        return
    n = len(items)
    title = f"One Piece TCG: {n} event update{'s' if n > 1 else ''}"
    if cfg.get("toast", True):
        toast(title, "\n".join(i[0] for i in items[:4]) + (f"\n+{n - 4} more" if n > 4 else ""))
    email(cfg, title, "\n\n".join(i[1] for i in items) + f"\n\nAll events: {EVENTS_URL}\n")
    log(f"notified {n}: " + " | ".join(i[0] for i in items))


# ---------------------------------------------------------------- main

def region_match(cfg, region):
    want = [r.lower() for r in cfg.get("regions", ["Europe"])]
    return "*" in want or region.lower() in want


def main():
    sys.stdout.reconfigure(errors="replace")
    cfg = json.loads(CONFIG.read_text(encoding="utf-8"))
    if "--test" in sys.argv:
        notify(cfg, [("Test notification - it works!", "Test notification from optcg_watch.py")])
        return

    state = json.loads(STATE.read_text(encoding="utf-8")) if STATE.exists() else {}
    first_run = not state
    seen_cards = set(state.get("cards", []))
    seen_regs = set(state.get("regionals", []))
    reminded = set(state.get("reminded", []))
    items = []

    page = fetch(EVENTS_URL)
    cards = scrape_event_cards(page)
    kw = [k.lower() for k in cfg.get("event_keywords", [])]
    for url, c in cards.items():
        if url in seen_cards:
            continue
        seen_cards.add(url)
        if kw and not any(k in (c["title"] + " " + c["type"]).lower() for k in kw):
            continue
        items.append((f"NEW: {c['title']} ({c['period']})",
                      f"NEW EVENT: {c['title']}\n  Type: {c['type']}\n  Period: {c['period']}\n  {url}"))

    # every regional-style page linked from /events/ (main regionals + side events)
    reg_pages = sorted({u for u in cards if re.search(r"regional", u, re.I)})
    regionals = []
    for u in reg_pages:
        try:
            regionals += scrape_regionals(u)
        except Exception as ex:  # one bad page shouldn't kill the run
            log(f"failed {u}: {ex}")

    today = dt.date.today()
    remind_days = cfg.get("remind_days_before", 14)
    for r in regionals:
        if not region_match(cfg, r["region"]):
            continue
        key = f"{r['page']}|{r['organizer']}|{r['date']}|{r['venue']}"
        line = f"{r['date']} - {r['venue']}"
        detail = (f"[{r['region']}] {r['organizer']}\n  Date: {r['date']}\n  Venue: {r['venue']}\n"
                  f"  Registration: {r['link']}\n  Info: {r['page']}")
        if key not in seen_regs:
            seen_regs.add(key)
            items.append((f"NEW REGIONAL: {line}", "NEW REGIONAL " + detail))
        start = parse_start(r["date"])
        if start and 0 <= (start - today).days <= remind_days and key not in reminded:
            reminded.add(key)
            items.append((f"SOON ({(start - today).days}d): {line}", "UPCOMING REGIONAL " + detail))

    if "--list" in sys.argv:
        for url, c in cards.items():
            print(f"[card] {c['title']} | {c['period']} | {url}")
        for r in regionals:
            print(f"[{r['region']}] {r['date']} | {r['organizer']} | {r['venue']}")
        return

    STATE.write_text(json.dumps({"cards": sorted(seen_cards), "regionals": sorted(seen_regs),
                                 "reminded": sorted(reminded)}, indent=1), encoding="utf-8")
    if first_run:
        # don't spam everything on the first run - just send a digest of what's coming in your regions
        upcoming = sorted((r for r in regionals if region_match(cfg, r["region"])
                           and (parse_start(r["date"]) or today) >= today),
                          key=lambda r: parse_start(r["date"]) or today)
        body = "Watcher set up. Upcoming regionals in your regions:\n\n" + "\n".join(
            f"  {r['date']:<22} {r['venue']}  ({r['organizer']})" for r in upcoming)
        body += "\n\nCurrent event pages:\n" + "\n".join(f"  {c['title']} - {c['period']}" for c in cards.values())
        notify(cfg, [(f"Watching {len(cards)} events, {len(upcoming)} upcoming regionals", body)])
    else:
        notify(cfg, items)
        log(f"checked: {len(cards)} cards, {len(regionals)} regionals, {len(items)} updates")


if __name__ == "__main__":
    try:
        main()
    except Exception as ex:
        log(f"ERROR {ex!r}")
        raise
