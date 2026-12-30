// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use std::{cell::Cell, rc::Rc};

use super::{Alive, FIRST_PRUNE, Watchers};

/// A watcher that counts how many times its liveness is checked
struct Probe {
    alive: bool,
    checks: Rc<Cell<usize>>,
}

impl Alive for Probe {
    fn is_alive(&self) -> bool {
        self.checks.set(self.checks.get() + 1);
        self.alive
    }
}

fn fill(watchers: &mut Watchers<Probe>, count: usize, alive: bool, checks: &Rc<Cell<usize>>) {
    for _ in 0..count {
        watchers.push(Probe {
            alive,
            checks: checks.clone(),
        });
    }
}

#[test]
fn adding_live_watchers_costs_a_linear_number_of_checks() {
    let checks = Rc::new(Cell::new(0));
    let mut watchers = Watchers::default();
    let count = 4096;
    fill(&mut watchers, count, true, &checks);
    assert_eq!(watchers.len(), count);
    // pruning on every push would check about count² / 2 times
    assert!(
        checks.get() <= 2 * count,
        "{} checks for {count} watchers",
        checks.get()
    );
}

#[test]
fn a_short_list_is_not_pruned() {
    let checks = Rc::new(Cell::new(0));
    let mut watchers = Watchers::default();
    fill(&mut watchers, FIRST_PRUNE, false, &checks);
    assert_eq!(checks.get(), 0);
    assert_eq!(watchers.len(), FIRST_PRUNE);
}

#[test]
fn dead_watchers_do_not_pile_up() {
    let checks = Rc::new(Cell::new(0));
    let mut watchers = Watchers::default();
    fill(&mut watchers, 10 * FIRST_PRUNE, false, &checks);
    assert!(watchers.len() <= FIRST_PRUNE, "{} kept", watchers.len());
}

#[test]
fn the_list_stays_within_twice_the_live_watchers() {
    let checks = Rc::new(Cell::new(0));
    let mut watchers = Watchers::default();
    let live = 100;
    fill(&mut watchers, live, true, &checks);
    fill(&mut watchers, 1000, false, &checks);
    assert!(watchers.len() <= 2 * live, "{} kept", watchers.len());
}

#[test]
fn a_prune_keeps_only_the_live_watchers() {
    let checks = Rc::new(Cell::new(0));
    let mut watchers = Watchers::default();
    fill(&mut watchers, 3, true, &checks);
    fill(&mut watchers, 5, false, &checks);
    watchers.prune();
    assert_eq!(watchers.len(), 3);
    assert!(watchers.iter().all(|watcher| watcher.alive));
}
