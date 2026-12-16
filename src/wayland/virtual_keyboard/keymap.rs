// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Compilation of client-supplied keymaps.

use super::*;

/// Compile a client-supplied `xkb_v1` keymap, returning it if valid.
pub(super) fn compile_keymap(fd: OwnedFd, size: usize) -> Option<xkb::Keymap> {
    use std::os::unix::fs::FileExt;

    if size == 0 || size > MAX_KEYMAP_SIZE {
        warn!("Virtual keyboard keymap of {size} bytes refused");
        return None;
    }

    // The text is read, not mapped: the client chooses both `size` and the length of the file (and can
    // shorten the file after it was measured), and the parser reading a page of a mapping that the file
    // does not have any more is a SIGBUS for the whole compositor.
    let mut text = vec![0u8; size];
    if let Err(err) = std::fs::File::from(fd).read_exact_at(&mut text, 0) {
        warn!("Failed to read virtual keyboard keymap: {err:?}");
        return None;
    }
    // clients end the text with a NUL
    while text.last() == Some(&0) {
        text.pop();
    }
    let Ok(text) = String::from_utf8(text) else {
        warn!("Virtual keyboard keymap is not text");
        return None;
    };

    let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    let keymap = xkb::Keymap::new_from_string(
        &context,
        text,
        xkb::KEYMAP_FORMAT_TEXT_V1,
        xkb::KEYMAP_COMPILE_NO_FLAGS,
    );
    if keymap.is_none() {
        warn!("Failed to compile virtual keyboard keymap");
    }
    keymap
}
