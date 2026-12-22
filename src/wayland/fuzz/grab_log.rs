// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The log that the grabs of the tests write what they see to

use std::sync::{Arc, Mutex};

/// What the grabs of a test saw, in order, one line each.
pub(crate) type Log = Arc<Mutex<Vec<String>>>;

pub(crate) fn log() -> Log {
    Arc::new(Mutex::new(Vec::new()))
}

pub(crate) fn entries(log: &Log) -> Vec<String> {
    log.lock().unwrap().clone()
}

/// Writes `what` to the log, saying which grab saw it.
pub(crate) fn note(log: &Log, grab: &str, what: impl Into<String>) {
    log.lock().unwrap().push(format!("{grab}: {}", what.into()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_says_which_grab_saw_it_and_the_entries_keep_the_order() {
        let log = log();
        note(&log, "first", "button");
        note(&log, "second", String::from("unset"));
        assert_eq!(entries(&log), ["first: button", "second: unset"]);
    }

    #[test]
    fn the_entries_are_a_copy_that_does_not_drain_the_log() {
        let log = log();
        note(&log, "grab", "button");
        assert_eq!(entries(&log).len(), 1);
        assert_eq!(entries(&log).len(), 1);
    }
}
