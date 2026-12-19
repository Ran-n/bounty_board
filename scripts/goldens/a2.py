#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/12/15 14:34:08.803676
Revised: 2026/12/15 19:25:18.615233

The differential goldens of batch A2 (``model/events``, ``model/products``, ``platform/official-site``,
``platform/pictures``), read by ``scripts/rust_goldens.py``.

Each golden runs a hand-ported parser or rule of the Python app over its fixtures (the 13 saved pages of the
official site, the checked-in calendar) or over a corpus (the texts of its tests, the site's own wordings and a
fixed set of generated variants), and writes what it computes, so the Rust port must compute the same. The saved
pages travel inside the golden, as A0's settings files do, so the crates stay whole once ``tests/`` is gone.
"""

import base64
import datetime as dt
import io
import random
import struct
import warnings
import zlib
from pathlib import Path
from typing import Any
from urllib.parse import urljoin

import httpx
from PIL import Image

from bounty_board.adapters import html_text, picture_files, ticket_pages
from bounty_board.adapters.official_site import parser, products
from bounty_board.domain import phone_countries, prizes, registration, world_regions
from bounty_board.domain.calendar import fold, uri
from bounty_board.domain.prizes import PrizePicture, PrizeTier

ROOT = Path(__file__).resolve().parent.parent.parent
FIXTURES = ROOT / "tests" / "fixtures"
CALENDAR = ROOT / "tests" / "domain" / "golden" / "calendar.ics"
SEED = 20261216
"""The generated variants are the same on every run: the goldens only change when the Python rules do."""
PAGE_URL = "https://p.test/events/page.html"
"""The address every fixture is parsed as (the tests' own)."""


def _variants(pieces: list[str], count: int, length: int, seed: int, sep: str = " ") -> list[str]:
    rng = random.Random(seed)
    return [sep.join(rng.choice(pieces) for _ in range(rng.randint(1, length))) for _ in range(count)]


# ------------------------------------------------------------------ the official site's pages


def _regional(r: Any) -> dict[str, str]:
    return {
        "page_url": r.page_url,
        "region": r.region,
        "organizer": r.organizer,
        "date_text": r.date_text,
        "venue": r.venue,
        "link": r.link,
        "registration_note": r.registration_note,
    }


def _product(p: Any) -> dict[str, Any]:
    return {
        "link": p.link,
        "title": p.title,
        "category": p.category,
        "release_date": p.release_date.isoformat() if p.release_date else None,
        "price": p.price,
        "image": p.image,
        "tags": list(p.tags),
        "listed_on": p.listed_on.isoformat() if p.listed_on else None,
    }


def _parsed(page: str) -> dict[str, Any]:
    """Every parser of the site over one page."""
    events = parser.parse_event_pages(page)
    details = products.parse_product_page(page, PAGE_URL)
    return {
        "event_pages": [
            {
                "url": p.url,
                "title": p.title,
                "kind": p.kind,
                "period": p.period,
                "tournament": parser.is_tournament_page(p),
            }
            for p in events
        ],
        "regionals": [_regional(r) for r in parser.parse_regionals(page, PAGE_URL)],
        "venue_count": parser.venue_count(page),
        "locations": parser.parse_page_locations(page),
        "page_date": parser.parse_page_date(page),
        "prizes": [{"label": t.label, "items": list(t.items)} for t in parser.parse_prizes(page)],
        "prize_pictures": [{"caption": p.caption, "urls": list(p.urls)} for p in parser.parse_prize_pictures(page)],
        "products": [_product(p) for p in products.parse_products(page)],
        "page_count": products.page_count(page),
        "product_page": {
            "lead": list(details.lead),
            "facts": [list(f) for f in details.facts],
            "notes": list(details.notes),
            "pictures": list(details.pictures),
        },
    }


SNIPPETS = [
    "<h5>Europe</h5><div><h5>Org</h5> Date: May 1, 2026<br> Venue: Hall, Vigo, Spain</div>",
    "<h2>Show</h2><h4>Date</h4><p>May 1, 2026</p>"
    "<h4>Location</h4><p>Venue: <br> Hall A<br> Booth: F69<br>Messeplatz 1, Essen, Germany</p><h4>Admission</h4>x",
    "<h4>Date</h4><p>May 1, 2026</p><h4>Location</h4><p>Search for a local store on TCG+!</p>",
    "<table><tr><td>Venue: Hall A, Essen, Germany</td></tr></table>",
    "<h4>Location</h4><p>Elsewhere, Spain</p><h4>Date</h4><p>May 2, 2026</p>"
    "<h5>Europe</h5><div><h5>Org</h5> Date: May 1, 2026<br> Venue: Hall, Vigo, Spain</div>",
    "<h4>Location</h4><p>Hall, Essen, Germany</p>",
    "<h4>Date</h4><p>May 1, 2026</p>",
    '<a href="/events/x.html" class="linkCard"><h4>X&amp;Y</h4></a>',
    "<h3>Prize</h3><h4>Champion</h4><ul><li>Playmat</li><li> </li></ul><h4>Playmat image</h4><img src=x>"
    "<h3>Side Event</h3><h4>Participation</h4><ul><li>Pack</li></ul>",
    '<h3>Prize</h3><img src="/stray.webp"><h4>Playmat</h4><a href="/m.webp"><img src="/m.webp"></a>'
    '<img src="/m.webp"><h4>No image</h4><h3>Next</h3><img src="/x.webp">',
    "<h3>Prize</h3><h4>Playmat image</h4><img src=x><h4>Champion</h4><ul><li>Playmat</li></ul>"
    "<h4>Top 4</h4><section><ul><li>Pack</li></ul></section>",
    "<h3>Prizes </h3><h4>A</h4><h4>B</h4><h4>Winner</h4><ul><li>Pack</li></ul>\n",
    "<h3>Prize</h3><h4>A</h4></h4><ul><li>x</li></ul><h4>B<h4>C</h4><ul><li>y</li></ul>",
    "<H3 class=x>prize</H3><h4>T</h4><ul><li>z</li></ul><h3 >Next</h3>",
    "<h4>Period</h4><p>Store Qualifier<br>August 8, 2026<br>Finals<br>October 1, 2026</p><h4>Venue</h4>"
    "<ul><li>Shop A - Plano TX</li><li>Shop B NEW!</li></ul><h5>x</h5>",
    "<h4>Venues</h4><ul><li>Only one, Lyon, France</li></ul>",
    "<h4>Dates</h4><p>Some time</p><h4>Locations</h4><p>Booth 4<br>Hall 1 - Paris - France</p>\n",
    "Date: June 3, 2026\nVenue: Hall Z\nAddress: 1 Main St, Leeds, UK",
    "<p>Location: Mall 1, Austin, TX</p><p>Location: Mall 2, Reno, NV</p><p>Date: June 1</p>",
    '<div class="text-area"><h5>North America 【Ended】</h5></div><div><h5>Org</h5><dl><dd>Date: May 1, 2026</dd>'
    "<dd>1 Main St, Dallas, TX</dd></dl></div><h5>Next</h5><div><h5>B</h5> Date: May 2<br>*note</div>",
    "<h4>Europe</h4><h5>  <strong>Season 1</strong> </h5><div><h5>X</h5><b>Bold Org</b> Date: May 1, 2026<br>"
    'Venue: Hall. Link: here.<a href="?a=1&amp;b=2"> Registration </a></div>',
    "<h4>North America</h4><h5><b>Lead</b></h5> Date: July 1, 2026<br>Venue: Somewhere"
    "<br>*Registration opens 1 June 9AM PDT</div><div>after</div>",
    "<h2>Fest &amp; Co</h2><h4>Date</h4><p>July 4, 2026</p><h4>Location</h4><p>Hall, Rome, Italy</p>"
    '<a href="/t">Tournament Tickets</a> <a href="/r"> Registration </a>',
    '<li class="linkListColBox" data-cat=" Decks "><a href="decks/x.php"><img data-src="/products/2026/02/30/a.png">'
    '<h4 class="linkListColTitle">A&nbsp;B</h4><time datetime="2026-02-01">x</time>'
    '<p class="linkListColPrice"><span class="data">$1</span></p></a></li>'
    '<li class="linkListColBox"><a href="y.php"><h4 class="linkListColTitle">C</h4>'
    '<span class="linkListColTag"> </span><span class="linkListColTag">T</span></a></li>'
    '<span class="pageMax"> 7 </span>',
    '<main><div class="mvColLead"><p>Lead one</p><p>Lead two</p></div><div class="text-area">More</div>'
    '<p class="mtM">Old style</p><section class="detailColStatus"><dl><dt>A</dt><dd>・x<br>・y</dd></dl></section>'
    '<ul><li>*Fine</li><li>*Fine</li><li>Other</li></ul><img src="/a/pic.jpg"><img data-src="/a/logo.png">'
    '<img src="/x/bg_a.png"><img data-src="b.webp" src="c.webp"><section class="relatedCol"><img src="/r.png">'
    "</section></main>",
    '<div class="prodStatusBox"><h4 class="prodStatusTit">Name</h4><p>Deck</p></div><div class="prodStatusBox">'
    '<h4 class="prodStatusTit">Price</h4><p>・$5</p><div class="commonNoticeBox">x</div>',
    '<div class="articleColHead"><h2>T</h2><p>Body</p></div><template><p>hidden</p></template>'
    "<script>var x='<img src=\"/s.png\">';</script>",
    '<a href="/events/x.html" class="linkCard"><h4>First</h4></a><a href="/events/y.html" class="linkCard">'
    '<h4>Y</h4></a><a href="/events/x.html" class="linkCard"><h4>Second</h4></a>',
    '<main><div class="prodStatusBox"><h4 class="prodStatusTit">Name</h4><p>Deck</p></main>',
    '<main><div class="prodStatusBox"><h4 class="prodStatusTit">Name<p>Deck</p></main>',
    '<li class="linkListColBox"><a href="z.php"><h4 class="linkListColTitle">D</h4>'
    '<time datetime="\uff12026-02-01">x</time></a></li>',
]


def site_golden() -> dict[str, Any]:
    """Every parser of the official site over every saved page (with the page itself) and over the snippets."""
    return {
        "page_url": PAGE_URL,
        "fixtures": {
            path.name: {"html": path.read_text(encoding="utf-8"), "parsed": _parsed(path.read_text(encoding="utf-8"))}
            for path in sorted(FIXTURES.glob("*.html"))
        },
        "snippets": [{"html": html, "parsed": _parsed(html)} for html in SNIPPETS],
    }


# ------------------------------------------------------------------ text, addresses and offers

TEXTS = [
    "A<br>B&nbsp;&nbsp;C\u200b</dd>D",
    "<style>.p{}</style><p>Price €38</p><script>var p='€99';</script><noscript>Enable JS</noscript>"
    "<template><p>€1</p></template><div>Sold out</div>",
    "<p>Price</p><!-- €99 old price -->\n<p>€38</p>",
    "a\rb\x0bc\x0cd\x1ce\x85f\u2028g\u2029h\r\ni",
    "<SCRIPT type=x>a</script >b<Style>c</STYLE>d<!---->e",
    "&amp;&lt;&gt;&quot;&#39;&#x41;&#65;&copy&notit;&nbsp&eacute;&#128;&#0;&#xD800;&#x110000;&bogus;",
    "<br/><BR /><br  >x</P>y</LI>z</Dt>w",
    "\t lead \xa0 and\u3000wide \t",
    "<script>never closed",
    "\ufeffBOM\u200czw\u200dj",
]
TEXT_PIECES = [
    "<p>",
    "</p>",
    "<br>",
    "&amp;",
    "&nbsp;",
    " ",
    "\n",
    "x",
    "Price €5",
    "<!--",
    "-->",
    "<script>",
    "</script>",
    "\u200b",
    "\t",
    "&#9;",
]

BASES = [
    "https://en.onepiece-cardgame.com/events/",
    "https://en.onepiece-cardgame.com/events/regional-x.html",
    "https://en.onepiece-cardgame.com/products/",
    "https://en.onepiece-cardgame.com/products/op18.html?x=1#f",
    "https://en.onepiece-cardgame.com",
    "https://en.onepiece-cardgame.com/a/b/c;p?q",
    "",
    "http:/a/b",
    "http:",
]
LINKS = [
    "/events/reg/store-one",
    "store-one.html",
    "../shop?a=1&b=2",
    "https://tickets.example/e/1",
    "",
    "?page=2",
    "#top",
    "//cdn.test/x.png",
    "../../../../up",
    "./a/./b/../c/.",
    "a/..",
    "http://other.test/x",
    "mailto:x@y.test",
    " \t/spaced\npath ",
    "\x01/ctl",
    ";params",
    "x;y/z;w?q#f",
    "HTTPS://EN.onepiece-cardgame.com/Up",
    "https:relative",
    "C:/windows",
    "1http://x",
    "/a//b",
    "a//b/",
    ".",
    "..",
]
LINK_PIECES = ["/", "..", ".", "a", "b", "?", "#", ";", "x=1", "https:", "//", "h.test", " ", "%20", "&amp;"]


def text_golden() -> dict[str, Any]:
    """HTML to text, Python's line splitting, and ``urljoin`` as the parsers call it."""
    texts = TEXTS + _variants(TEXT_PIECES, 300, 10, SEED, sep="")
    links = LINKS + _variants(LINK_PIECES, 300, 6, SEED + 1, sep="")
    return {
        "text_of": {t: html_text.text_of(t) for t in texts},
        "visible_text": {t: html_text.visible_text(t) for t in texts},
        "splitlines": {t: t.splitlines() for t in texts},
        "urljoin": [{"base": b, "link": link, "joined": urljoin(b, link)} for b in BASES for link in links],
    }


OFFER_BLOCKS = [
    '{"@type":"Event","name":"Championship","offers":[{"@type":"Offer","name":"Entry","price":65,'
    '"priceCurrency":"AUD"},{"@type":"Offer","name":"Spectator","price":0,"priceCurrency":"AUD"}]}',
    '[{"@type":"Event","name":"Knoxville","offers":[{"@type":"AggregateOffer","lowPrice":"37.0",'
    '"highPrice":"37.0","priceCurrency":"USD"}]}]',
    "{not json",
    '{"@type":"Offer","name":"Free?"}',
    '{"@type":["Thing","Offer"],"name":"Entry","price":"12","priceCurrency":"GBP"}',
    '{"@type":7,"name":"Regional","offers":{"@type":"Offer","price":5,"priceCurrency":"EUR"}}',
    '{"@type":"Offer","price":37.0,"priceCurrency":"USD","name":""}',
    '{"@type":"Offer","price":1e16,"priceCurrency":"USD"}',
    '{"@type":"Offer","price":1.5e-7,"priceCurrency":"USD"}',
    '{"@type":"Offer","price":0.1,"priceCurrency":"USD","name":5}',
    '{"@type":"Offer","price":true,"priceCurrency":"USD","name":[1]}',
    '{"@type":"Offer","price":null,"lowPrice":3,"priceCurrency":"USD"}',
    '{"@type":"Offer","lowPrice":3,"priceCurrency":"USD"}',
    '{"@type":"Offer","price":"","priceCurrency":"USD"}',
    '{"@type":"Offer","price":4,"priceCurrency":""}',
    '{"@type":"Offer","price":[1,"a",null,false,{"k":2.5}],"priceCurrency":{"c":"EUR"},"name":{"x":1}}',
    '{"name":"Outer","b":{"@type":"Offer","price":1,"priceCurrency":"EUR"},"a":{"name":7,'
    '"c":{"@type":"Offer","price":2,"priceCurrency":"EUR"}}}',
    '{"name":"dup","name":"second","x":{"@type":"Offer","price":1,"priceCurrency":"EUR"}}',
    '{"@type":"Offer","price":12345678901234567890,"priceCurrency":"JPY"}',
    '{"@type":"Offer","price":-0.0,"priceCurrency":"EUR","name":"neg"}',
    '{"@type":"Offer","price":"5 \\u20ac","priceCurrency":"EUR","name":"esc\\"q"}',
    "  [ ]  ",
    "",
    '{"@type":"Event","name":"Ev","offers":['
    + ",".join(
        f'{{"@type":"Offer","name":{name},"price":1,"priceCurrency":"EUR"}}'
        for name in ["0", "0.0", "{}", "[]", "false", "null", "2", "1.5", '{"a":1}', "[0]", "true"]
    )
    + ',{"@type":"Offer","name":["a\\\\b","c\\rd\\te","it\'s","\\u0001\\u0085","say \\"hi\\" it\'s",{"k":null}],'
    '"price":1,"priceCurrency":"EUR"},'
    + ",".join(f'{{"@type":"Offer","price":{price},"priceCurrency":"EUR"}}' for price in ["0.0", "{}", "[]", "-5"])
    + ","
    + ",".join(
        f'{{"@type":"Offer","price":1,"priceCurrency":{currency}}}'
        for currency in ["0", "1", "[]", '["X"]', "{}", "0.0", "false"]
    )
    + "]}",
    '[1,"x",null]',
    *(
        f'{{"@type":"Offer","name":"{name}","price":{price},"priceCurrency":"EUR"}}'
        for name, price in [
            ("nan", "NaN"),
            ("inf", "Infinity"),
            ("-inf", "-Infinity"),
            ("overflow", "1e400"),
            ("-overflow", "-1E+400"),
            ("big", "123456789012345678901234567890123456789012345678901234567890"),
            ("most digits", "9" * 4300),
            ("too many digits", "9" * 4301),
            ("negative zero", "-0"),
            ("exponent", "1E+2"),
            ("leading zero", "01"),
            ("plus", "+1"),
            ("bare point", "1."),
            ("bare exponent", "1e"),
            ("lower nan", "nan"),
            ("negative nan", "-NaN"),
        ]
    ),
    '[{"@type":"Offer","name":"kept","price":1,"priceCurrency":"EUR"},{"@type":"Offer","price":NaN,"priceCurrency":"X"}]',
    '{"@type":"Offer","name":"trailing","price":1,"priceCurrency":"EUR",}',
    '[{"@type":"Offer","name":"trailing","price":1,"priceCurrency":"EUR"},]',
    '{"@type":"Offer","name":"raw\ttab","price":1,"priceCurrency":"EUR"}',
    '\f{"@type":"Offer","name":"form feed","price":1,"priceCurrency":"EUR"}',
    '{"@type":"Offer","name":"pair \\ud83d\\ude00 \\/","price":1,"priceCurrency":"EUR"}',
    '{"@type":"Offer","name":["\\u00ad","\\u200b","\\u0378","\\u00e9","\\ud83d\\ude00","\\udb40\\udc01","\\u007f"],'
    '"price":[1e300,1e-300,0.30000000000000004],"priceCurrency":"EUR"}',
    "[" * 200 + '{"@type":"Offer","name":"deep","price":1,"priceCurrency":"EUR"}' + "]" * 200,
    '{"a":' * 500 + '{"@type":"Offer","name":"deeper","price":1,"priceCurrency":"EUR"}' + "}" * 500,
    '{"@type":"Offer","name":"deep inside","price":' + "[" * 1500 + "]" * 1500 + ',"priceCurrency":"EUR"}',
]
OFFER_PIECES = ['{"@type":"Offer",', '"price":5,', '"priceCurrency":"EUR"', "}", "[", "]", ",", '"name":"N"', "{"]


def offers_golden() -> dict[str, list[str]]:
    """The schema.org offers a ticket page's structured data names, one line each."""
    blocks = OFFER_BLOCKS + _variants(OFFER_PIECES, 200, 8, SEED + 2, sep="")
    pages = {block: f'<script type="application/ld+json">{block}</script>' for block in blocks}
    pages["two blocks"] = pages[OFFER_BLOCKS[3]] + pages[OFFER_BLOCKS[4]]
    pages["linked"] = '<a href="https://www.eventbrite.co.uk/e/x-1">t</a> https://eventbrite.com/e/y_2'
    return {key: ticket_pages.offer_lines(page) for key, page in pages.items()}


PICTURE_URLS = [
    "https://img.test/prizes/Playmat.WEBP?v=2",
    "https://img.test/picture",
    "https://img.test/picture.toolongext",
    "https://img.test/a.b/c",
    "https://img.test/dir/",
    "https://img.test/x.png/",
    "https://img.test/.hidden",
    "https://img.test/end.",
    "https://img.test/a/./b.JPG#frag",
    "https://img.test/a\u212a.\u212ag",
    "https://img.test/x.p-g",
    "https://img.test/x.jpeg",
    "https://img.test/x.webp1",
    "",
    "relative/path.gif",
    "https://img.test/caf\u00e9.png",
]


def picture_names_golden() -> dict[str, str]:
    """The file name each picture is saved under: copies saved by the Python app are found again."""
    files = picture_files.HttpPictureFiles(Path("pictures"), None)  # type: ignore[arg-type]
    return {url: files.path_for(url).name for url in PICTURE_URLS}


PICTURE_FORMATS = {
    "png": ("PNG", {}),
    "jpeg": ("JPEG", {}),
    "gif": ("GIF", {}),
    "webp": ("WEBP", {}),
    "ico": ("ICO", {}),
    "bmp": ("BMP", {}),
    "tiff": ("TIFF", {}),
    "tiff-lzw": ("TIFF", {"compression": "tiff_lzw"}),
    "tiff-deflate": ("TIFF", {"compression": "tiff_adobe_deflate"}),
    "tiff-packbits": ("TIFF", {"compression": "packbits"}),
    "ppm": ("PPM", {}),
    "qoi": ("QOI", {}),
}
"""The formats a prize or product picture may come in that both PIL and the Rust port open."""


def _picture_verdict(content: bytes) -> str:
    """``fetch_picture``'s verdict on ``content`` served with a 200: ``"ok"``, its error, or the exception it let
    through (``"raises IndexError"``)."""
    client = httpx.Client(transport=httpx.MockTransport(lambda _: httpx.Response(200, content=content)))
    try:
        picture_files.fetch_picture(client, "https://img.test/p")
    except picture_files.PictureError as ex:
        return str(ex)
    except IndexError as ex:  # PIL's verify on a PNG with no pixels: the Python app let it through
        return f"raises {type(ex).__name__}"
    finally:
        client.close()
    return "ok"


def _judged(content: bytes) -> dict[str, str]:
    """``content`` as base64 with PIL's verdict on it, and what PIL warned while opening and verifying it (a cut-short
    TIFF's "Corrupt EXIF data"), when it warned: a warning changes nothing in the verdict, so the port only has to
    reach the same verdict, but it is kept here, not printed over the gate's own lines."""
    with warnings.catch_warnings(record=True) as warned:
        warnings.simplefilter("always")  # every warning, not only the first from each place in PIL
        verdict = _picture_verdict(content)
    found = {"content": base64.b64encode(content).decode("ascii"), "verdict": verdict}
    if warned:
        found["warnings"] = "\n".join(f"{w.category.__name__}: {' '.join(str(w.message).split())}" for w in warned)
    return found


def picture_formats_golden() -> dict[str, dict[str, str]]:
    """A small picture in each format PIL writes and the port reads, and broken ones, each judged by ``_judged``."""
    picture = Image.new("RGB", (5, 4), (200, 30, 60))
    found = {}
    for name, (kind, options) in PICTURE_FORMATS.items():
        out = io.BytesIO()
        picture.save(out, kind, **options)
        found[name] = _judged(out.getvalue())
    broken = {**_broken_icons(), **_cut_pictures(), **_large_cut_pictures(), **_broken_pngs(), **_garbled_webps()}
    for name, content in broken.items():
        found[name] = _judged(content)
    return found


CUTS = {"cut-67": 2 / 3, "cut-10": 1 / 10}
"""How much of a picture a cut-short copy keeps: PIL only reads a PNG's chunks (and a WebP) whole."""


def _patterned() -> Image.Image:
    """A 32x32 picture with no two neighbouring pixels alike, so its compressed forms fill several blocks."""
    picture = Image.new("RGB", (32, 32))
    picture.putdata([((x * 7) % 256, (y * 13) % 256, (x * y) % 256) for y in range(32) for x in range(32)])
    return picture


def _cut_pictures() -> dict[str, bytes]:
    """Each format's picture cut short, as a download the server ended early leaves it."""
    found = {}
    for name, (kind, options) in PICTURE_FORMATS.items():
        out = io.BytesIO()
        _patterned().save(out, kind, **options)
        content = out.getvalue()
        for cut, share in CUTS.items():
            found[f"{name}-{cut}"] = content[: int(len(content) * share)]
    return found


def _large_cut_pictures() -> dict[str, bytes]:
    """A 64x64 JPEG and GIF cut to two thirds: cut past their headers, inside their pixels."""
    found = {}
    for name in ("jpeg", "gif"):
        out = io.BytesIO()
        _patterned().resize((64, 64)).save(out, PICTURE_FORMATS[name][0])
        content = out.getvalue()
        found[f"{name}-64-cut-67"] = content[: len(content) * 2 // 3]
    return found


def _garbled_webps() -> dict[str, bytes]:
    """Lossy and lossless WebPs whose picture data is garbled past its first 16 bytes, the container intact."""
    found = {}
    for name, options in {"webp-garbled": {}, "webp-lossless-garbled": {"lossless": True}}.items():
        out = io.BytesIO()
        _patterned().save(out, "WEBP", **options)
        content = out.getvalue()
        start = 20 + 16  # RIFF header, the chunk header, the frame header
        found[name] = content[:start] + bytes(b ^ 0x5A for b in content[start:])
    return found


def _broken_pngs() -> dict[str, bytes]:
    """PNGs PIL's ``verify`` judges by their chunks: pixel data garbled under a correct checksum, and a wrong
    checksum."""
    out = io.BytesIO()
    _patterned().save(out, "PNG")
    content = out.getvalue()
    start = content.index(b"IDAT") + 4
    size = struct.unpack(">I", content[start - 8 : start - 4])[0]
    garbled = bytes(b ^ 0x5A for b in content[start + 2 : start + size])  # the zlib header kept
    data = content[start : start + 2] + garbled
    crc = struct.pack(">I", zlib.crc32(b"IDAT" + data))
    after = start + size + 4  # the chunk after IDAT
    return {
        "png-garbled": content[:start] + data + crc + content[after:],
        "png-bad-crc": content[: start + size] + bytes(4) + content[after:],
        "png-no-idat": content[: start - 8] + content[after:],
        "png-no-iend": content[:after],
        "png-misnamed-after-idat": content[:after] + b"\x00\x00\x00\x00I!ND" + content[after + 8 :],
    }


def _broken_icons() -> dict[str, bytes]:
    """ICO files PIL writes, with a BMP inside, and broken: an entry pointing past the end, a PNG inside that is
    garbage or has its pixels zeroed."""
    picture = Image.new("RGB", (5, 4), (200, 30, 60))
    out = io.BytesIO()
    picture.save(out, "ICO")
    icon = out.getvalue()
    bmp = io.BytesIO()
    picture.convert("RGBA").save(bmp, "ICO", bitmap_format="bmp")
    return {
        "ico-bmp": bmp.getvalue(),
        "ico-outside": icon[:18] + struct.pack("<I", 5000) + icon[22:],
        "ico-garbage": icon[:22] + b"x" * (len(icon) - 22),
        "ico-zeroed": icon[:40] + bytes(len(icon) - 40),
    }


# ------------------------------------------------------------------ the events' rules

NOTES = [
    "Registration begins 2nd August 9AM(CEST)",
    "Registration begins August 2, 9:30 PM BST",
    "Registration opens 12 July 2026 18:00 (UTC)",
    "Registration will open on 1st of August at 12AM EDT",
    "Registration starts 3 August",
    "Registration begins 20th August 10AM AEST",
    "Registration opens at 9AM CEST on 2 August 2026",
    "Registration opens at 18:30 (BST), August 2",
    "Registration opens 9AM on 2 August (CEST)",
    "Registration opens 2 August 9AM, not 8PM JST as said before",
    "Registration begins 1st December",
    "Registration begins 2nd June",
    "",
    "Players will receive a Tournament Pass",
    "Registration begins soon",
    "Registration begins 31 June",
    "Registration begins 29 February",
    "Registration begins 5 players, 10 August",
    "Registration begins 2 August for 16 players at 9AM",
    "Registration begins 2 August 25:61 or 10:30",
    "REGISTRATION WILL BEGIN Sept. 3rd 12pm ACST",
    "registration   opens 3 jan 0001 1AM CEST",
    "Registration opens 31 Dec 9999 11PM PST",
    "Registration opens Dec 31, 9999 11:59pm EST",
    "Registration opens 1 Jan 1 1AM",
    "Registration starts 3 Smarch then 4 May",
    "Registration opens May 4 or 3 June",
    "Registration opens 12:00 NZDT 7 March",
    "Registration opens 7 March 12:00 XYZ then ACST",
    "Registration will start ２ August ９AM",
]
NOTE_PIECES = [
    "Registration",
    "begins",
    "opens",
    "2nd",
    "August",
    "Feb",
    "29",
    "9AM",
    "12:30",
    "pm",
    "(CEST)",
    "of",
    ",",
    "2027",
    "UTC",
    "on",
    "at",
]
EVENT_DATES = [None, "2026-09-05", "2027-01-15", "2028-03-01", "0001-01-05"]
TODAYS = ["2026-07-01", "2026-11-02", "2026-12-20", "2027-11-02", "0001-06-01", "9999-12-30"]


def registration_golden() -> dict[str, Any]:
    """When each registration note says registration opens, for several event dates and days of reading."""
    notes = NOTES + ["Registration begins " + v for v in _variants(NOTE_PIECES, 100, 7, SEED + 3)]
    opened = []
    for note in notes:
        for event in EVENT_DATES:
            for today in TODAYS:
                start = dt.date.fromisoformat(event) if event else None
                found = registration.parse_registration_opening(note, start, dt.date.fromisoformat(today))
                opened.append({
                    "note": note,
                    "event": event,
                    "today": today,
                    "opens": found.isoformat() if found else None,
                })
    lines = [["Date: x", "*Registration begins 2nd August", "※・ Registration opens later "], ["Venue: Utrecht"], []]
    return {"opens": opened, "notes": [{"lines": ls, "note": registration.find_registration_note(ls)} for ls in lines]}


ADDRESSES = [
    "The Concourse Convention Center, Dubai Outlet Mall, Dubai, United Arab Emirates",
    "Messe Essen, Messeplatz 1, 45131 Essen, Germany",
    "Jaarbeurs Utrecht, Utrecht, netherlands.",
    "Orange County Convention Center, 9800 International Dr, Orlando, FL 32819",
    "ExCel London Hall 1-11, Royal Victoria Dock, 1 Western Gateway, London E16 1XL",
    "Hall, Madrid, ES",
    "Hall, Austin, U.S.A.",
    "Hall, Abidjan, Côte d'Ivoire",
    "Hall, Istanbul, Türkiye",
    "Shop Plano TX",
    "Hall, Dover, DE 19901-1234",
    "",
    "  ,  ",
    ".",
    " . , .",
    "Tokyo Big Sight, Japan",
    "Hall, Seoul, Korea",
    "Hall, Reunion",
    "Hall, RÉUNION.",
    "Hall, ﬁji",
    "Hall, GA",
    "Hall, in",
    "Hall, ZZ",
    "Hall, SW1A 1AA",
]
COUNTRY_PIECES = ["Spain", "UK", "usa", "Côte", "d'Ivoire", ",", ".", "TX", "12345", "Hall", "ES", "  ", "E16 1XL"]
QUERIES = ["", "  ", "REUNI", "fra", "gb", "+34", "44", "35", "+", "1", "atlantis", "é", "ñ", "+1268"]


def regions_golden() -> dict[str, Any]:
    """The phone countries, and what each address reader makes of a corpus of addresses and names."""
    addresses = ADDRESSES + _variants(COUNTRY_PIECES, 300, 5, SEED + 4)

    def code(country: Any) -> str | None:
        return country.code if country else None

    return {
        "countries": [[c.code, c.name, c.dial] for c in phone_countries.PHONE_COUNTRIES],
        "aliases": dict(phone_countries.COUNTRY_ALIASES),
        "addresses": [
            {
                "address": a,
                "region": world_regions.region_of(a),
                "in_address": code(phone_countries.country_in_address(a)),
                "called": code(phone_countries.country_called(a)),
                "named": code(phone_countries.country_named(a)),
                "phone": code(phone_countries.phone_country(a)),
            }
            for a in addresses
        ],
        "search": {q: [c.code for c in phone_countries.search_phone_countries(q)] for q in QUERIES},
    }


ITEMS = [
    "Promotion Playmat -Regional 26-27 Champion- x1",
    "Event Pack Vol. 9 x1",
    "CS26-27 Top 16 OP15-109 Nico Robinx1",
    "OPCG Booster Pack x6 *Which booster pack may vary",
    "Playmat X 2",
    "Card *note\nsecond line",
    "Card *note\n",
    "優勝 x1",
    "",
    "Straße x1",
]
CAPTIONS = [
    "Promotion Playmat -Regional 26-27 Champion",
    "Event Pack Vol.9",
    "CS26-27 Top 16 OP15-109 Nico Robin",
    "*see note",
    "優勝",
    "Card",
    "STRASSE",
    "Playmat",
]


def prizes_golden() -> dict[str, Any]:
    """Which pictures each prize item gets, which pictures no item claims, and a table's summaries."""
    gallery = tuple(PrizePicture(c, (f"{i}.webp",)) for i, c in enumerate(CAPTIONS))
    table = (PrizeTier("Top 8", tuple(ITEMS[:5])), PrizeTier("Champion", tuple(ITEMS[5:])))
    return {
        "items": ITEMS,
        "captions": CAPTIONS,
        "pictures_for": {item: list(prizes.pictures_for(item, gallery)) for item in ITEMS},
        "unmatched": [p.caption for p in prizes.unmatched(table, gallery)],
        "cover": prizes.cover(table, gallery),
        "describe": prizes.describe(table),
        "headline": prizes.headline(table),
    }


def calendar_golden() -> dict[str, Any]:
    """The checked-in calendar export, and how long lines and addresses are folded and written."""
    lines = ["SUMMARY:" + "Alfândega " * 20, "X:" + "€" * 40, "Y:" + "a" * 74, "Z:" + "a" * 73 + "é", "😀" * 30]
    return {
        "ics": CALENDAR.read_bytes().decode("utf-8"),
        "fold": {line: fold(line) for line in lines},
        "uri": {u: uri(u) for u in ["https://x.test/p?q=1&r=é", "a b\tc\x7f", "\x00\r\n\u0085 é"]},
    }


GOLDENS = {
    Path("crates/platform/official-site/goldens/site.json"): site_golden,
    Path("crates/platform/official-site/goldens/text.json"): text_golden,
    Path("crates/platform/official-site/goldens/offers.json"): offers_golden,
    Path("crates/platform/pictures/goldens/names.json"): picture_names_golden,
    Path("crates/platform/pictures/goldens/formats.json"): picture_formats_golden,
    Path("crates/model/events/goldens/registration.json"): registration_golden,
    Path("crates/model/events/goldens/regions.json"): regions_golden,
    Path("crates/model/events/goldens/prizes.json"): prizes_golden,
    Path("crates/model/events/goldens/calendar.json"): calendar_golden,
}
