// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What the destruction of a `wl_data_offer` after the drop means for its source

/// Version of `wl_data_offer` from which the client says it is done with `finish`
const FINISH_SINCE: u32 = 3;

/// What happens to the source when its offer is destroyed after the drop and no `finish` came
#[derive(Debug, PartialEq, Eq)]
pub(super) enum AfterDrop {
    /// The transfer did not complete
    Cancel,
    /// The transfer is over: the client has no way to say so
    Finish,
}

/// A client of an offer older than version 3 has no `finish` request, so destroying the offer
/// is how it says the transfer is done; for a newer one it means it gave up.
pub(super) fn after_drop(offer_version: u32, accepted: bool) -> AfterDrop {
    if offer_version < FINISH_SINCE && accepted {
        AfterDrop::Finish
    } else {
        AfterDrop::Cancel
    }
}

#[cfg(test)]
mod tests {
    use super::{AfterDrop, after_drop};

    #[test]
    fn an_old_offer_that_was_accepted_finishes_the_transfer() {
        assert_eq!(after_drop(1, true), AfterDrop::Finish);
        assert_eq!(after_drop(2, true), AfterDrop::Finish);
    }

    #[test]
    fn an_old_offer_that_was_not_accepted_cancels() {
        assert_eq!(after_drop(2, false), AfterDrop::Cancel);
    }

    #[test]
    fn a_new_offer_destroyed_without_finish_cancels() {
        assert_eq!(after_drop(3, true), AfterDrop::Cancel);
        assert_eq!(after_drop(3, false), AfterDrop::Cancel);
    }
}
