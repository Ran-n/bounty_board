#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.440266
Revised: 2026/10/05 11:14:48.500886

HTML to text conversion shared by the page readers.
"""

from bounty_board.adapters.html_text import text_of, visible_text


def test_text_of_breaks_and_entities():
    assert text_of("A<br>B&nbsp;&nbsp;C​</dd>D") == "A\nB C\nD"


def test_visible_text_drops_scripts_styles_and_templates():
    page = (
        "<style>.p{}</style><p>Price €38</p><script>var p='€99';</script>"
        "<noscript>Enable JS</noscript><template><p>€1</p></template><div>Sold out</div>"
    )
    assert visible_text(page) == "Price €38\nSold out"


def test_visible_text_drops_comments():
    assert visible_text("<p>Price</p><!-- €99 old price -->\n<p>€38</p>") == "Price\n€38"
