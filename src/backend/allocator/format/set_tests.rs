// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;
use crate::backend::allocator::{Fourcc, Modifier};

fn format(code: Fourcc) -> Format {
    Format {
        code,
        modifier: Modifier::Linear,
    }
}

fn a_set() -> FormatSet {
    [Fourcc::Argb8888, Fourcc::Xrgb8888, Fourcc::Abgr8888]
        .into_iter()
        .map(format)
        .collect()
}

#[test]
fn a_set_made_from_an_iterator_keeps_the_formats_in_order() {
    let set = a_set();

    assert_eq!(set.indexset().len(), 3);
    assert_eq!(
        set.iter().map(|format| format.code).collect::<Vec<_>>(),
        [Fourcc::Argb8888, Fourcc::Xrgb8888, Fourcc::Abgr8888]
    );
}

#[test]
fn a_set_made_from_an_index_set_has_what_it_was_given() {
    let formats: IndexSet<Format> = [format(Fourcc::Nv12)].into_iter().collect();

    let set = FormatSet::from_formats(formats.clone());

    assert_eq!(set.indexset(), &formats);
    assert!(set.contains(&format(Fourcc::Nv12)));
}

#[test]
fn contains_tells_the_formats_of_the_set_from_the_others() {
    let set = a_set();

    assert!(set.contains(&format(Fourcc::Xrgb8888)));
    assert!(!set.contains(&format(Fourcc::Nv12)));
    assert!(!set.contains(&Format {
        code: Fourcc::Xrgb8888,
        modifier: Modifier::Invalid
    }));
    assert!(!FormatSet::default().contains(&format(Fourcc::Xrgb8888)));
}

#[test]
fn the_iterators_say_how_many_items_they_have_left() {
    let set = a_set();

    let mut iter = set.iter();
    assert_eq!(iter.size_hint(), (3, Some(3)));
    iter.next();
    assert_eq!(iter.size_hint(), (2, Some(2)));

    let mut owned = set.clone().into_iter();
    assert_eq!(owned.size_hint(), (3, Some(3)));
    assert_eq!(owned.next(), Some(format(Fourcc::Argb8888)));
    assert_eq!(owned.size_hint(), (2, Some(2)));
    assert_eq!(owned.count(), 2);
}

#[test]
fn the_intersection_has_the_formats_of_both_sets() {
    let set = a_set();
    let other: FormatSet = [Fourcc::Xrgb8888, Fourcc::Nv12, Fourcc::Argb8888]
        .into_iter()
        .map(format)
        .collect();

    let mut intersection = set.intersection(&other);
    let (lower, upper) = intersection.size_hint();
    assert!(lower <= 2 && upper.is_some_and(|upper| upper >= 2));
    let common: Vec<_> = intersection.by_ref().map(|format| format.code).collect();

    assert_eq!(common, [Fourcc::Argb8888, Fourcc::Xrgb8888]);
    assert_eq!(intersection.size_hint().1, Some(0));
    assert_eq!(set.intersection(&FormatSet::default()).count(), 0);
}
