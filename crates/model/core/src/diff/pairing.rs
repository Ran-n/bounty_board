/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 13:04:05.983056
+ Revised: 	2026/12/15 13:04:05.983056
*/

//! Pairing what is stored with what was read: one-to-one by a key (and a compatibility check), and one item per
//! key when a list repeats one.

use std::collections::HashMap;

/// One item per key: the last one given, in the place its key first came.
pub(super) fn by_key<T>(items: &[T], key: impl Fn(&T) -> &str) -> Vec<&T> {
    let mut out: Vec<&T> = Vec::new();
    let mut places: HashMap<&str, usize> = HashMap::new();
    for item in items {
        if let Some(&at) = places.get(key(item)) {
            out[at] = item;
        } else {
            places.insert(key(item), out.len());
            out.push(item);
        }
    }
    out
}

/// The items not paired yet on each side.
pub(super) struct Pools<'p, 'a, A, B> {
    pub left: &'p mut Vec<&'a A>,
    pub right: &'p mut Vec<&'a B>,
}

impl<'a, A, B> Pools<'_, 'a, A, B> {
    /// Pairs items one-to-one by key (and `compatible`), removing paired items from both pools.
    pub fn pair(
        self,
        left_key: impl Fn(&A) -> Vec<String>,
        right_key: impl Fn(&B) -> Vec<String>,
        compatible: fn(&A, &B) -> bool,
    ) -> Vec<(&'a A, &'a B)> {
        let mut buckets: HashMap<Vec<String>, Vec<usize>> = HashMap::new();
        for (at, item) in self.left.iter().enumerate() {
            buckets.entry(left_key(item)).or_default().push(at);
        }
        let (mut pairs, mut paired_left, mut unpaired_right) = (Vec::new(), Vec::new(), Vec::new());
        for item in self.right.drain(..) {
            let candidates = buckets.entry(right_key(item)).or_default();
            let left = &*self.left;
            match candidates.iter().position(|&c| compatible(left[c], item)) {
                Some(found) => {
                    let at = candidates.remove(found);
                    paired_left.push(at);
                    pairs.push((left[at], item));
                }
                None => unpaired_right.push(item),
            }
        }
        *self.right = unpaired_right;
        let mut at = 0;
        self.left.retain(|_| {
            at += 1;
            !paired_left.contains(&(at - 1))
        });
        pairs
    }
}
