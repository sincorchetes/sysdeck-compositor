// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wl_display.get_registry` and `wl_registry.bind` for the fake client
//!
//! The managers the fake client starts with are made from the server side. With these two requests a test
//! binds a global the way a real client does, so the `bind` of the global and what it sends are under test.

use super::raw_client::{Message, RawClient};

const DISPLAY: u32 = 1;
const GET_REGISTRY: u16 = 1;
const REGISTRY_BIND: u16 = 0;
const REGISTRY_GLOBAL: u16 = 0;

/// One global the compositor offers, as `wl_registry.global` announces it
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Global {
    pub(crate) name: u32,
    pub(crate) interface: String,
    pub(crate) version: u32,
}

/// A string as it goes on the wire: its length with the NUL, then the bytes padded to 32 bits
fn string_words(text: &str) -> Vec<u32> {
    let mut bytes = text.as_bytes().to_vec();
    bytes.push(0);
    let mut words = vec![bytes.len() as u32];
    for chunk in bytes.chunks(4) {
        let mut word = [0u8; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        words.push(u32::from_ne_bytes(word));
    }
    words
}

fn word_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_ne_bytes(bytes[at..at + 4].try_into().unwrap())
}

/// The words of `wl_registry.bind`: the name of the global, the interface and version, and the new id
pub(crate) fn bind_words(name: u32, interface: &str, version: u32, id: u32) -> Vec<u32> {
    let mut words = vec![name];
    words.extend(string_words(interface));
    words.extend([version, id]);
    words
}

/// What `wl_registry.global` says, from the arguments of the event
pub(crate) fn parse_global(args: &[u8]) -> Global {
    let length = word_at(args, 4) as usize;
    let text = &args[8..8 + length - 1];
    Global {
        name: word_at(args, 0),
        interface: String::from_utf8(text.to_vec()).unwrap(),
        version: word_at(args, 8 + length.div_ceil(4) * 4),
    }
}

impl RawClient {
    /// Asks for the registry as object `registry` and returns the globals the compositor announces to it
    pub(crate) fn globals(&mut self, registry: u32) -> Vec<Global> {
        self.send(DISPLAY, GET_REGISTRY, &[registry]);
        self.messages()
            .into_iter()
            .filter_map(|message| match message {
                Message::Event { object, opcode, args }
                    if object == registry && opcode == REGISTRY_GLOBAL =>
                {
                    Some(parse_global(&args))
                }
                _ => None,
            })
            .collect()
    }

    /// Binds the first global of `interface` as object `id`, taking the registry as object 2
    ///
    /// The ids a client picks must come one after the other, so the registry is 2 and the first object 3.
    pub(crate) fn bind_interface(&mut self, interface: &str, version: u32, id: u32) {
        let global = self
            .globals(2)
            .into_iter()
            .find(|global| global.interface == interface)
            .unwrap_or_else(|| panic!("{interface} is not offered"));
        self.bind(2, &global, version, id);
    }

    /// `wl_registry.bind`: makes the object `id` from the global `name`, at `version`
    pub(crate) fn bind(&mut self, registry: u32, global: &Global, version: u32, id: u32) {
        let words = bind_words(global.name, &global.interface, version, id);
        self.send(registry, REGISTRY_BIND, &words);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_string_is_sent_with_its_nul_and_padded_to_whole_words() {
        assert_eq!(string_words("abc"), vec![4, u32::from_ne_bytes(*b"abc\0")]);
        assert_eq!(
            string_words("abcd"),
            vec![5, u32::from_ne_bytes(*b"abcd"), 0],
            "the NUL of a string that fills the word goes in the next one"
        );
    }

    #[test]
    fn the_registry_lists_the_globals_with_their_versions() {
        let mut client = RawClient::new();

        let globals = client.globals(2);

        let names: Vec<_> = globals.iter().map(|global| global.interface.as_str()).collect();
        for interface in [
            "wl_compositor",
            "wp_viewporter",
            "wp_single_pixel_buffer_manager_v1",
            "wp_fractional_scale_manager_v1",
            "zwp_linux_dmabuf_v1",
        ] {
            assert!(
                names.contains(&interface),
                "{interface} is not offered: {names:?}"
            );
        }
        assert!(globals.iter().all(|global| global.version >= 1));
    }
}
