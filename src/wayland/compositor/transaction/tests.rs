// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use super::*;
use crate::wayland::test_support::TestServer;

/// A transaction of one surface with the commit id given, blocked until the barrier is signaled
fn blocked(surface: &WlSurface, id: u32, barrier: &Barrier) -> Transaction {
    Transaction {
        surfaces: vec![(surface.downgrade(), Serial::from(id))],
        blockers: vec![Box::new(barrier.clone())],
    }
}

fn first_id(queue: &TransactionQueue) -> Serial {
    queue.transactions[0].surfaces[0].1
}

#[test]
fn a_queue_whose_blocker_never_clears_does_not_grow_without_end() {
    let server = TestServer::new();
    let surface = server.surface();
    let barrier = Barrier::new(false);
    let mut queue = TransactionQueue::default();

    for id in 0..(MAX_QUEUED_TRANSACTIONS as u32 * 4) {
        queue.append(blocked(&surface, id, &barrier));
    }

    assert_eq!(queue.transactions.len(), MAX_QUEUED_TRANSACTIONS);
}

#[test]
fn the_oldest_transactions_are_the_ones_that_are_cancelled() {
    let server = TestServer::new();
    let surface = server.surface();
    let barrier = Barrier::new(false);
    let mut queue = TransactionQueue::default();
    let total = MAX_QUEUED_TRANSACTIONS as u32 + 10;

    for id in 0..total {
        queue.append(blocked(&surface, id, &barrier));
    }

    assert_eq!(first_id(&queue), Serial::from(10));
    assert_eq!(
        queue.transactions.last().unwrap().surfaces[0].1,
        Serial::from(total - 1)
    );
}

#[test]
fn what_is_left_is_applied_once_the_blocker_clears() {
    let server = TestServer::new();
    let surface = server.surface();
    let barrier = Barrier::new(false);
    let mut queue = TransactionQueue::default();
    for id in 0..(MAX_QUEUED_TRANSACTIONS as u32 + 5) {
        queue.append(blocked(&surface, id, &barrier));
    }
    assert!(queue.take_ready().is_empty());

    barrier.signal();

    // all of them are on the same surface, so they come out in order
    assert!(!queue.take_ready().is_empty());
}
