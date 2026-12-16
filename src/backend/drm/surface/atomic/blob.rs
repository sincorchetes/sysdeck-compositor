// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The id of a property blob

use super::*;

#[inline]
/// The kernel id of a mode property blob
pub(super) fn blob_id(blob: property::Value<'_>) -> u64 {
    blob.into()
}

#[cfg(test)]
mod blob_tests {
    use super::{blob_id, property};

    #[test]
    pub(super) fn blobs_are_told_apart_by_their_kernel_id() {
        assert_eq!(
            blob_id(property::Value::Blob(7)),
            blob_id(property::Value::Blob(7))
        );
        assert_ne!(
            blob_id(property::Value::Blob(7)),
            blob_id(property::Value::Blob(8))
        );
    }
}
