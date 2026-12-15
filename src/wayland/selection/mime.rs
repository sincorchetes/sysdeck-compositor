// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The mime types a client offers for a selection
//!
//! Every change of a selection sends all of them to the client that has the focus, and `receive`
//! looks one up in the list, so one client must not make the list as long as it likes.

/// How many different mime types a source keeps; later ones are ignored.
pub(crate) const MAX_MIME_TYPES: usize = 1024;

/// Adds an offered mime type, unless it is already there or the list is full.
pub(crate) fn offer_mime_type(list: &mut Vec<String>, mime_type: String) {
    if list.len() < MAX_MIME_TYPES && !list.contains(&mime_type) {
        list.push(mime_type);
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_MIME_TYPES, offer_mime_type};

    #[test]
    fn a_type_offered_twice_is_kept_once_and_in_order() {
        let mut list = Vec::new();
        for mime in ["text/plain", "image/png", "text/plain"] {
            offer_mime_type(&mut list, mime.to_owned());
        }
        assert_eq!(list, ["text/plain", "image/png"]);
    }

    #[test]
    fn the_list_stops_at_the_cap() {
        let mut list = Vec::new();
        for n in 0..MAX_MIME_TYPES + 50 {
            offer_mime_type(&mut list, format!("application/x-{n}"));
        }
        assert_eq!(list.len(), MAX_MIME_TYPES);
        assert_eq!(list.last().map(String::as_str), Some("application/x-1023"));
    }
}
