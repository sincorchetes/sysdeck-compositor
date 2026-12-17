// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The counts a driver reports, which are not to be believed with a `Vec`
//!
//! EGL tells how many elements a query has, the compositor reserves that many and the driver fills them,
//! and then tells how many it wrote. All three numbers come from the driver. A negative one, or a huge
//! one, turned into a length of a vector reads memory that nothing wrote.

/// The most elements the compositor reserves for the answer of one query
///
/// The lists of a GPU (formats, modifiers, configurations, devices) have tens or hundreds of entries.
const MOST_ELEMENTS: usize = 1 << 16;

/// How many elements to reserve for a query that says it has `count`
pub(super) fn reserve(count: i32) -> usize {
    usize::try_from(count).unwrap_or(0).min(MOST_ELEMENTS)
}

/// How many of the `reserved` elements the driver wrote, when it says `written`
pub(super) fn written(written: i32, reserved: usize) -> usize {
    usize::try_from(written).unwrap_or(0).min(reserved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_that_makes_sense_is_reserved_as_it_is() {
        assert_eq!(reserve(0), 0);
        assert_eq!(reserve(7), 7);
        assert_eq!(reserve(MOST_ELEMENTS as i32), MOST_ELEMENTS);
    }

    #[test]
    fn a_negative_count_reserves_nothing() {
        assert_eq!(reserve(-1), 0);
        assert_eq!(reserve(i32::MIN), 0);
    }

    #[test]
    fn a_count_that_is_too_big_is_cut() {
        assert_eq!(reserve(MOST_ELEMENTS as i32 + 1), MOST_ELEMENTS);
        assert_eq!(reserve(i32::MAX), MOST_ELEMENTS);
    }

    #[test]
    fn what_the_driver_wrote_is_believed_up_to_what_was_reserved() {
        assert_eq!(written(0, 5), 0);
        assert_eq!(written(3, 5), 3);
        assert_eq!(written(5, 5), 5);
    }

    #[test]
    fn more_than_was_reserved_is_not_believed() {
        assert_eq!(written(6, 5), 5);
        assert_eq!(written(i32::MAX, 5), 5);
    }

    #[test]
    fn a_negative_written_count_is_nothing() {
        assert_eq!(written(-1, 5), 0);
        assert_eq!(written(i32::MIN, 5), 0);
    }
}
