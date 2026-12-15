// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The check of the offsets a text input sends with its surrounding text

/// The surrounding text with its offsets as unsigned numbers, or `None` if one of them is
/// negative or lies past the end of the text
///
/// The numbers come from the client and are forwarded to the input method, so they must be
/// inside the text they point at.
pub(super) fn checked_surrounding_text(text: String, cursor: i32, anchor: i32) -> Option<(String, u32, u32)> {
    let inside = |offset: i32| {
        usize::try_from(offset)
            .ok()
            .filter(|offset| *offset <= text.len())
    };
    let (cursor, anchor) = (inside(cursor)?, inside(anchor)?);
    // `text.len()` fits in a `u32` wherever an offset of an `i32` does.
    let (cursor, anchor) = (u32::try_from(cursor).ok()?, u32::try_from(anchor).ok()?);
    Some((text, cursor, anchor))
}

#[cfg(test)]
mod tests {
    use super::checked_surrounding_text;

    #[test]
    fn offsets_inside_the_text_are_kept() {
        assert_eq!(
            checked_surrounding_text("hello".into(), 2, 5),
            Some(("hello".into(), 2, 5))
        );
        assert_eq!(
            checked_surrounding_text(String::new(), 0, 0),
            Some((String::new(), 0, 0))
        );
    }

    #[test]
    fn a_negative_offset_is_refused() {
        assert_eq!(checked_surrounding_text("hello".into(), -1, 2), None);
        assert_eq!(checked_surrounding_text("hello".into(), 2, i32::MIN), None);
    }

    #[test]
    fn an_offset_past_the_end_is_refused() {
        assert_eq!(checked_surrounding_text("hello".into(), 6, 0), None);
        assert_eq!(checked_surrounding_text("hello".into(), 0, i32::MAX), None);
    }
}
