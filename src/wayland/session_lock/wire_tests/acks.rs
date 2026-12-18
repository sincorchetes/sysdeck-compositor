// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Acknowledging configures, refused locks, and the lock surfaces the compositor keeps

use super::*;

#[test]
fn acknowledging_a_serial_that_was_never_sent_is_a_protocol_error() {
    let mut locking = Locking::new();
    let lock = locking.lock();
    let (_, lock_surface) = locking.cover(lock);
    let serial = locking.serial(lock_surface);

    locking.client.send(lock_surface, ACK_CONFIGURE, &[serial + 1000]);

    assert_eq!(
        locking.client.protocol_error(),
        Some((lock_surface, INVALID_SERIAL))
    );
}

#[test]
fn acknowledging_a_configure_discards_the_ones_before_it() {
    let mut locking = Locking::new();
    let (lock_surface, first, second) = configured_twice(&mut locking);
    assert_ne!(first, second);

    locking.client.send(lock_surface, ACK_CONFIGURE, &[second]);
    locking.client.messages();
    assert_eq!(locking.client.protocol_error(), None);

    locking.client.send(lock_surface, ACK_CONFIGURE, &[first]);
    assert_eq!(
        locking.client.protocol_error(),
        Some((lock_surface, INVALID_SERIAL))
    );
}

#[test]
fn acknowledging_the_configures_in_order_is_fine() {
    let mut locking = Locking::new();
    let (lock_surface, first, second) = configured_twice(&mut locking);

    locking.client.send(lock_surface, ACK_CONFIGURE, &[first]);
    locking.client.send(lock_surface, ACK_CONFIGURE, &[second]);
    locking.client.messages();

    assert_eq!(locking.client.protocol_error(), None);
}

#[test]
fn a_configure_that_changes_nothing_is_not_sent_again() {
    let mut locking = Locking::new();
    let lock = locking.lock();
    let (_, lock_surface) = locking.cover(lock);
    locking.client.messages();
    let handle = locking.client.lock_surfaces().remove(0);

    handle.send_configure();
    handle.with_pending_state(|state| state.size = Some(LOCK_SURFACE_SIZE.into()));
    handle.send_configure();

    assert_eq!(locking.events(lock_surface), vec![]);
}

#[test]
fn a_lock_that_the_compositor_refused_gets_no_lock_surface_configured() {
    let mut locking = Locking::new();
    locking.client.refuse_locks();
    let lock = locking.lock();
    locking.client.messages();

    let (_, lock_surface) = locking.cover(lock);

    assert_eq!(locking.client.lock_calls(), vec![LockCall::Lock]);
    assert_eq!(locking.events(lock_surface), vec![]);
    assert!(locking.client.lock_surfaces().is_empty());
}

#[test]
fn a_destroyed_lock_surface_frees_its_output() {
    let mut locking = Locking::new();
    let lock = locking.lock();
    let (_, lock_surface) = locking.cover(lock);
    locking.client.send(lock_surface, SURFACE_DESTROY, &[]);
    locking.client.messages();

    locking.cover(lock);
    locking.client.messages();

    assert_eq!(locking.client.protocol_error(), None);
}

#[test]
fn lock_surfaces_are_equal_when_they_are_the_same_surface_and_alive_while_it_is() {
    let mut locking = Locking::new();
    let first_lock = locking.lock();
    let (first, _) = locking.cover(first_lock);
    let handle = locking.client.lock_surfaces().remove(0);
    assert!(handle.alive());
    assert!(handle == handle.clone());

    let second_lock = locking.lock();
    let output = locking.client.objects_of("wl_output")[0];
    let other = locking.client.new_surface();
    locking
        .client
        .make(second_lock, GET_LOCK_SURFACE, &[], &[other, output]);
    locking.client.messages();
    let others = locking.client.lock_surfaces();
    assert_eq!(others.len(), 2);
    assert!(others.iter().any(|surface| *surface != handle));

    locking.client.send(first, 0, &[]);
    locking.client.messages();
    assert!(!handle.alive());
}

#[test]
fn a_lock_that_never_held_the_session_can_be_destroyed() {
    let mut locking = Locking::new();
    locking.client.refuse_locks();
    let lock = locking.lock();
    locking.client.messages();

    locking.client.send(lock, LOCK_DESTROY, &[]);
    locking.client.messages();

    assert_eq!(locking.client.protocol_error(), None);
}

#[test]
fn destroying_a_lock_while_it_holds_the_session_is_a_protocol_error() {
    let mut locking = Locking::new();
    let lock = locking.lock();
    locking.client.messages();

    locking.client.send(lock, LOCK_DESTROY, &[]);

    assert_eq!(locking.client.protocol_error(), Some((lock, INVALID_DESTROY)));
}
