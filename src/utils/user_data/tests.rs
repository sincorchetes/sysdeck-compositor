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

mod drop_and_threads {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    use super::super::UserData;

    struct DropFlag(Arc<AtomicBool>);

    impl Drop for DropFlag {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    #[test]
    fn a_value_is_dropped_with_the_user_data_on_the_thread_that_set_it() {
        let dropped = Arc::new(AtomicBool::new(false));
        let data = UserData::new();
        data.set({
            let dropped = dropped.clone();
            || DropFlag(dropped)
        });
        assert!(!dropped.load(Ordering::SeqCst));
        drop(data);
        assert!(dropped.load(Ordering::SeqCst));
    }

    #[test]
    fn a_threadsafe_value_is_dropped_on_any_thread() {
        let dropped = Arc::new(AtomicBool::new(false));
        let data = UserData::new();
        data.set_threadsafe({
            let flag = DropFlag(dropped.clone());
            || flag
        });
        std::thread::spawn(move || drop(data)).join().unwrap();
        assert!(dropped.load(Ordering::SeqCst));
    }

    #[test]
    fn a_value_that_is_not_threadsafe_is_leaked_when_dropped_on_another_thread() {
        let dropped = Arc::new(AtomicBool::new(false));
        let data = UserData::new();
        data.set({
            let dropped = dropped.clone();
            || DropFlag(dropped)
        });
        std::thread::spawn(move || drop(data)).join().unwrap();
        assert!(!dropped.load(Ordering::SeqCst));
    }

    #[test]
    fn a_value_that_is_not_threadsafe_is_only_seen_from_its_own_thread() {
        let data = Arc::new(UserData::new());
        data.set(|| 5u32);
        assert_eq!(data.get::<u32>(), Some(&5));
        let other = data.clone();
        let seen = std::thread::spawn(move || other.get::<u32>().copied())
            .join()
            .unwrap();
        assert_eq!(seen, None);
    }

    #[test]
    fn a_threadsafe_value_is_seen_from_every_thread() {
        let data = Arc::new(UserData::new());
        data.set_threadsafe(|| 5u32);
        let other = data.clone();
        let seen = std::thread::spawn(move || other.get::<u32>().copied())
            .join()
            .unwrap();
        assert_eq!(seen, Some(5));
    }

    #[test]
    fn asking_for_another_type_or_an_empty_slot_gives_nothing() {
        let data = UserData::new();
        assert_eq!(data.get::<u32>(), None);
        data.set(|| 5u32);
        assert_eq!(data.get::<u64>(), None);
    }

    #[test]
    fn the_first_value_set_stays() {
        let data = UserData::new();
        data.set(|| 1u32);
        data.set(|| 2u32);
        data.set_threadsafe(|| 3u32);
        assert_eq!(data.get::<u32>(), Some(&1));
    }
}
