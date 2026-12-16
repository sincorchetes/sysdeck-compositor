// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use super::list::AppendList;

struct Counted(Arc<AtomicUsize>);

impl Drop for Counted {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn values_come_back_in_the_order_they_were_appended() {
    let list = AppendList::new();
    assert_eq!(list.iter().count(), 0);
    for value in [1, 2, 3] {
        list.append(value);
    }
    assert_eq!(list.iter().copied().collect::<Vec<_>>(), [1, 2, 3]);
}

#[test]
fn a_list_appended_to_another_goes_after_its_values() {
    let first = AppendList::new();
    first.append(1);
    let second = AppendList::new();
    second.append(2);
    second.append(3);
    first.append_list(second);
    assert_eq!((&first).into_iter().copied().collect::<Vec<_>>(), [1, 2, 3]);
}

#[test]
fn the_values_can_be_changed_through_the_mutable_iterator() {
    let mut list = AppendList::default();
    for value in [1, 2, 3] {
        list.append(value);
    }
    for value in list.iter_mut() {
        *value *= 10;
    }
    for value in &mut list {
        *value += 1;
    }
    assert_eq!(list.iter().copied().collect::<Vec<_>>(), [11, 21, 31]);
}

#[test]
fn dropping_the_list_drops_every_value_once() {
    let drops = Arc::new(AtomicUsize::new(0));
    let list = AppendList::new();
    for _ in 0..5 {
        list.append(Counted(drops.clone()));
    }
    assert_eq!(drops.load(Ordering::SeqCst), 0);
    drop(list);
    assert_eq!(drops.load(Ordering::SeqCst), 5);
}
