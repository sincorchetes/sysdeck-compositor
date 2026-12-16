// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use std::{collections::HashSet, sync::Arc};

use crate::utils::{HookId, hook::Hook, ids::id_gen};

id_gen!(test_ids);

type Callback = dyn Fn() -> u32 + Send + Sync;

fn hook(value: u32) -> Hook<Callback> {
    Hook::new(Arc::new(move || value))
}

#[test]
fn every_id_is_new_and_a_removed_id_is_removed_once() {
    let ids: Vec<usize> = (0..100).map(|_| test_ids::next()).collect();
    assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len());

    assert!(test_ids::remove(ids[10]));
    assert!(!test_ids::remove(ids[10]));
    assert!(!test_ids::remove(usize::MAX));
    // an id that was removed is not given again right away
    assert!(!ids.contains(&test_ids::next()));
}

#[test]
fn the_hooks_have_ids_of_their_own() {
    let hooks: Vec<_> = (0..10).map(hook).collect();
    for (index, first) in hooks.iter().enumerate() {
        for second in &hooks[index + 1..] {
            assert_ne!(first.id, second.id);
        }
    }
}

#[test]
fn a_clone_of_a_hook_is_the_same_hook() {
    let original = hook(7);
    let clone = original.clone();

    assert_eq!(original.id, clone.id);
    assert!(Arc::ptr_eq(&original.cb, &clone.cb));
    assert_eq!((clone.cb)(), 7);
}

#[test]
fn the_debug_output_shows_the_id_and_not_the_callback() {
    let hook = hook(1);
    let id: &HookId = &hook.id;
    let text = format!("{hook:?}");

    assert!(text.starts_with("Hook"), "{text}");
    assert!(text.contains("id"), "{text}");
    assert!(text.contains(&format!("{id:?}")), "{text}");
}
