// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;

#[test]
fn a_hook_frees_its_id_when_the_last_copy_of_it_goes() {
    let hook = Hook::<dyn Fn()>::new(Arc::new(|| {}));
    let copy = hook.id.clone();
    let id = hook.id.0.0;

    drop(hook);
    drop(copy);

    assert!(
        !hooks_id::remove(id),
        "the id was not freed when the last copy was dropped"
    );
}

#[test]
fn two_hooks_have_two_ids() {
    let one = Hook::<dyn Fn()>::new(Arc::new(|| {}));
    let two = Hook::<dyn Fn()>::new(Arc::new(|| {}));

    assert_ne!(one.id, two.id);
    assert_eq!(one.id, one.id.clone());
}
