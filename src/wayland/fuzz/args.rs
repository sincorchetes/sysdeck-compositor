// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The arguments of a request made up from its signature
//!
//! Each argument is drawn from the values that break code the most (zero, one, the extremes of the type,
//! sizes that do not fit, objects that are gone, strings that are not text) mixed with ordinary ones, so
//! that a request is often valid enough to get past the first checks and into the code under test.

use std::os::fd::OwnedFd;

use wayland_server::backend::protocol::{AllowNull, ArgumentType, MessageDesc};

use super::rng::Rng;

/// An object the client has
pub(super) struct Target {
    pub(super) id: u32,
    pub(super) interface: &'static str,
}

/// The words and file descriptors of one request
#[derive(Default)]
pub(super) struct Arguments {
    pub(super) words: Vec<u32>,
    pub(super) fds: Vec<OwnedFd>,
    /// Whether the request carries an id for a new object
    pub(super) new_id: bool,
}

pub(super) fn number(rng: &mut Rng) -> u32 {
    match rng.below(10) {
        0 => 0,
        1 => 1,
        2 => u32::MAX,
        3 => i32::MAX as u32,
        4 => i32::MIN as u32,
        5 => rng.below(4096) as u32,
        6 => (rng.below(64) as u32) << 8,
        7 => rng.next() as u32,
        8 => (-(rng.below(100) as i32)) as u32,
        _ => rng.below(8) as u32,
    }
}

fn text(rng: &mut Rng) -> Vec<u8> {
    match rng.below(7) {
        0 => Vec::new(),
        1 => b"a".to_vec(),
        2 => vec![b'x'; 1 + rng.below(8192)],
        3 => b"text/plain;charset=utf-8".to_vec(),
        4 => vec![0xff, 0xfe, 0x80],
        5 => b"a\0b".to_vec(),
        _ => (0..rng.below(24)).map(|_| 32 + rng.below(90) as u8).collect(),
    }
}

fn push_bytes(words: &mut Vec<u32>, bytes: &[u8]) {
    for chunk in bytes.chunks(4) {
        let mut word = [0u8; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        words.push(u32::from_ne_bytes(word));
    }
}

fn file(rng: &mut Rng) -> Option<OwnedFd> {
    let file = tempfile::tempfile().ok()?;
    let size = match rng.below(5) {
        0 => 0,
        1 => 1,
        2 => 4096,
        3 => 1 << 20,
        _ => rng.below(65536) as u64,
    };
    file.set_len(size).ok()?;
    Some(OwnedFd::from(file))
}

/// An object of the interface the request asks for, most of the time one that is not another argument of
/// the same request (a surface that is its own parent is the first thing a request checks, and it ends there)
fn object(rng: &mut Rng, expected: Option<&str>, objects: &[Target], used: &[u32]) -> u32 {
    let fits = |target: &&Target| expected.is_none_or(|name| target.interface == name);
    let mut candidates: Vec<_> = objects.iter().filter(fits).collect();
    let others: Vec<_> = candidates
        .iter()
        .copied()
        .filter(|target| !used.contains(&target.id))
        .collect();
    if !others.is_empty() && !rng.chance(10) {
        candidates = others;
    }
    match rng.below(10) {
        0 => 0,
        1 => number(rng),
        2 => rng.pick(objects).id,
        _ if !candidates.is_empty() => rng.pick(&candidates).id,
        _ => 0,
    }
}

/// The arguments for `message`, given the objects the client has and the id its next object takes
pub(super) fn build(rng: &mut Rng, message: &MessageDesc, objects: &[Target], next_id: u32) -> Arguments {
    let mut built = Arguments::default();
    let mut interfaces = message.arg_interfaces.iter();
    let mut objects_used = Vec::new();
    for argument in message.signature {
        match argument {
            ArgumentType::Int | ArgumentType::Uint | ArgumentType::Fixed => built.words.push(number(rng)),
            ArgumentType::Str(allow_null) => {
                if *allow_null == AllowNull::Yes && rng.chance(3) {
                    built.words.push(0);
                } else {
                    let mut bytes = text(rng);
                    bytes.push(0);
                    built.words.push(bytes.len() as u32);
                    push_bytes(&mut built.words, &bytes);
                }
            }
            ArgumentType::Array => {
                let bytes: Vec<u8> = (0..rng.below(40)).map(|_| rng.next() as u8).collect();
                built.words.push(bytes.len() as u32);
                push_bytes(&mut built.words, &bytes);
            }
            ArgumentType::Fd => built.fds.extend(file(rng)),
            ArgumentType::Object(_) => {
                let expected = interfaces.next().map(|interface| interface.name);
                let id = object(rng, expected, objects, &objects_used);
                objects_used.push(id);
                built.words.push(id);
            }
            ArgumentType::NewId => {
                built.new_id = true;
                built
                    .words
                    .push(if rng.chance(20) { number(rng) } else { next_id });
            }
        }
    }
    built
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(signature: &'static [ArgumentType]) -> MessageDesc {
        MessageDesc {
            name: "test",
            signature,
            since: 1,
            is_destructor: false,
            child_interface: None,
            arg_interfaces: &[],
        }
    }

    #[test]
    fn a_request_gets_one_word_for_each_plain_argument() {
        let mut rng = Rng::new(1);
        let signature = &[ArgumentType::Int, ArgumentType::Uint, ArgumentType::Fixed];

        let built = build(&mut rng, &message(signature), &[], 3);

        assert_eq!(built.words.len(), 3);
        assert!(!built.new_id);
    }

    #[test]
    fn a_string_is_written_with_its_length_and_padded_to_whole_words() {
        let mut rng = Rng::new(2);
        let signature = &[ArgumentType::Str(AllowNull::No)];

        for _ in 0..200 {
            let built = build(&mut rng, &message(signature), &[], 3);

            let length = built.words[0] as usize;
            assert_eq!(built.words.len(), 1 + length.div_ceil(4));
        }
    }

    #[test]
    fn a_request_with_a_new_object_says_so() {
        let mut rng = Rng::new(3);

        let built = build(&mut rng, &message(&[ArgumentType::NewId]), &[], 9);

        assert!(built.new_id);
        assert_eq!(built.words.len(), 1);
    }

    #[test]
    fn a_file_descriptor_travels_apart_from_the_words() {
        let mut rng = Rng::new(4);

        let built = build(&mut rng, &message(&[ArgumentType::Fd]), &[], 3);

        assert!(built.words.is_empty());
        assert_eq!(built.fds.len(), 1);
    }

    #[test]
    fn an_object_argument_is_one_of_the_objects_the_client_has_or_not_an_object_at_all() {
        let mut rng = Rng::new(5);
        let objects = [Target {
            id: 7,
            interface: "wl_surface",
        }];

        let picked: Vec<u32> = (0..200)
            .map(|_| {
                build(
                    &mut rng,
                    &message(&[ArgumentType::Object(AllowNull::No)]),
                    &objects,
                    3,
                )
                .words[0]
            })
            .collect();

        assert!(picked.contains(&7));
        assert!(picked.iter().any(|id| *id != 7), "the other ids are tried too");
    }
}
