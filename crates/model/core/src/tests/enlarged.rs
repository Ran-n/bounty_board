/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:55:03.110933
+ Revised: 	2026/12/20 01:55:03.110933
*/

//! Which picture is enlarged: the state cases of `tests/ui/test_picture_stage.py`.

use crate::enlarged::{EnlargedPicture, Moved, Turn};

fn urls(count: usize) -> Vec<String> {
    let names = ["a", "b", "c"].into_iter().take(count);
    names
        .map(|name| format!("https://x.test/{name}.png"))
        .collect()
}

#[test]
fn test_an_owner_keeps_the_set_enlarged_and_redraws_when_it_changes() {
    let mut zoom = EnlargedPicture::default();
    assert_eq!(zoom.showing(&"prize"), None);
    zoom.open("prize", urls(3), 1);
    assert_eq!(zoom.showing(&"prize"), Some((urls(3).as_slice(), 1)));
    assert_eq!(zoom.showing(&"other"), None);
    assert_eq!(zoom.step(Turn::Next), Moved::Yes);
    assert_eq!(zoom.showing(&"prize"), Some((urls(3).as_slice(), 2)));
    assert_eq!(zoom.step(Turn::Next), Moved::Yes);
    assert_eq!(
        zoom.showing(&"prize"),
        Some((urls(3).as_slice(), 0)),
        "round the set"
    );
    assert_eq!(zoom.step(Turn::Previous), Moved::Yes);
    assert_eq!(zoom.showing(&"prize"), Some((urls(3).as_slice(), 2)));
    zoom.close();
    assert_eq!(zoom.showing(&"prize"), None);
}

#[test]
fn test_stepping_does_nothing_with_one_picture_or_when_none_is_enlarged() {
    let mut zoom = EnlargedPicture::default();
    assert_eq!(zoom.step(Turn::Next), Moved::No, "nothing enlarged");
    zoom.open("prize", urls(1), 0);
    assert_eq!(zoom.step(Turn::Next), Moved::No);
    assert_eq!(zoom.showing(&"prize"), Some((urls(1).as_slice(), 0)));
}

#[test]
fn unit_a_set_without_the_picture_asked_for_shows_its_last_and_an_empty_one_nothing() {
    let mut zoom = EnlargedPicture::default();
    zoom.open("prize", urls(2), 9);
    assert_eq!(zoom.showing(&"prize").map(|(_, index)| index), Some(1));
    zoom.open("prize", Vec::new(), 0);
    assert_eq!(zoom.showing(&"prize"), None);
}
