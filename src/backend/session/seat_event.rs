// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What happens to a libseat event once it left the C callback

use std::sync::atomic::{AtomicBool, Ordering};

use libseat::SeatEvent;

use crate::backend::session::Event as SessionEvent;

/// Tells the compositor about an event of the seat and, for a disable, acknowledges it to libseat
/// only after the compositor handled it.
///
/// libseat takes the acknowledgement (`libseat_disable_seat`) as the word that the seat devices
/// are not used any more, and revokes them. The pause callback is where the compositor drops
/// the DRM master and suspends the input devices, so it has to run first. The same order is
/// the one wlroots follows.
///
/// Errors of `disable` are returned; the callback has run by then.
pub(super) fn handle_seat_event<E>(
    event: SeatEvent,
    active: &AtomicBool,
    mut callback: impl FnMut(SessionEvent),
    disable: impl FnOnce() -> Result<(), E>,
) -> Result<(), E> {
    match event {
        SeatEvent::Enable => {
            active.store(true, Ordering::SeqCst);
            callback(SessionEvent::ActivateSession);
            Ok(())
        }
        SeatEvent::Disable => {
            active.store(false, Ordering::SeqCst);
            callback(SessionEvent::PauseSession);
            disable()
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    #[test]
    fn a_disable_is_acknowledged_after_the_pause_callback() {
        let steps = RefCell::new(Vec::new());
        let active = AtomicBool::new(true);

        let result = handle_seat_event(
            SeatEvent::Disable,
            &active,
            |event| steps.borrow_mut().push(format!("{event:?}")),
            || {
                steps.borrow_mut().push("disable".to_owned());
                Ok::<(), ()>(())
            },
        );

        assert!(result.is_ok());
        assert_eq!(*steps.borrow(), ["PauseSession", "disable"]);
        assert!(!active.load(Ordering::SeqCst));
    }

    #[test]
    fn a_failed_acknowledgement_is_returned_after_the_callback_ran() {
        let mut paused = false;
        let active = AtomicBool::new(true);

        let result = handle_seat_event(
            SeatEvent::Disable,
            &active,
            |_| paused = true,
            || Err("gone"),
        );

        assert_eq!(result, Err("gone"));
        assert!(paused);
    }

    #[test]
    fn an_enable_marks_the_session_active_and_acknowledges_nothing() {
        let mut told = Vec::new();
        let active = AtomicBool::new(false);

        let result = handle_seat_event(
            SeatEvent::Enable,
            &active,
            |event| told.push(format!("{event:?}")),
            || -> Result<(), ()> { panic!("an enable has nothing to acknowledge") },
        );

        assert!(result.is_ok());
        assert_eq!(told, ["ActivateSession"]);
        assert!(active.load(Ordering::SeqCst));
    }
}
