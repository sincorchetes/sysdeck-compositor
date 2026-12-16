// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use super::UserDataMap;

#[test]
fn insert_twice() {
    let map = UserDataMap::new();

    assert_eq!(map.get::<usize>(), None);
    assert!(map.insert_if_missing(|| 42usize));
    assert!(!map.insert_if_missing(|| 43usize));
    assert_eq!(map.get::<usize>(), Some(&42));
}

#[test]
fn get_or_insert_finds_its_own_type_after_other_types_were_inserted() {
    let map = UserDataMap::new();

    assert_eq!(map.get_or_insert(|| 1u8), &1);
    assert_eq!(map.get_or_insert(|| "text"), &"text");
    assert_eq!(map.get_or_insert_threadsafe(|| 7usize), &7);
    // the first value of each type wins
    assert_eq!(map.get_or_insert(|| 2u8), &1);
    assert_eq!(map.get_or_insert_threadsafe(|| 8usize), &7);
}
