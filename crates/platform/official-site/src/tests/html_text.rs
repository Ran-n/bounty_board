/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:18.822971
+ Revised: 	2026/12/15 15:20:18.822971
*/

//! `tests/adapters/test_html_text.py`.

use crate::html_text::{text_of, visible_text};

#[test]
fn test_text_of_breaks_and_entities() {
    assert_eq!(text_of("A<br>B&nbsp;&nbsp;C\u{200b}</dd>D"), "A\nB C\nD");
}

#[test]
fn test_visible_text_drops_scripts_styles_and_templates() {
    let page = concat!(
        "<style>.p{}</style><p>Price €38</p><script>var p='€99';</script>",
        "<noscript>Enable JS</noscript><template><p>€1</p></template><div>Sold out</div>"
    );
    assert_eq!(visible_text(page), "Price €38\nSold out");
}

#[test]
fn test_visible_text_drops_comments() {
    assert_eq!(
        visible_text("<p>Price</p><!-- €99 old price -->\n<p>€38</p>"),
        "Price\n€38"
    );
}
