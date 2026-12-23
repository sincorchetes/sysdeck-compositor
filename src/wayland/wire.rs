// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The bytes of the Wayland wire protocol, for the fake clients of the tests
//!
//! A request is its object, a word with its size and opcode, and its arguments in 32-bit words; file
//! descriptors travel apart, as ancillary data of the socket.

use std::{
    io::{IoSlice, Read, Write},
    mem::MaybeUninit,
    os::{fd::BorrowedFd, unix::net::UnixStream},
};

use rustix::net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags, sendmsg};

/// What the server wrote to the client: an event, or the error that ends the connection
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Message {
    /// `wl_display.error`
    ProtocolError {
        object: u32,
        code: u32,
    },
    Event {
        object: u32,
        opcode: u16,
        args: Vec<u8>,
    },
}

/// The bytes of one request: the object, its opcode and the 32-bit words of its arguments
pub(crate) fn encode(object: u32, opcode: u16, words: &[u32]) -> Vec<u8> {
    let size = 8 + 4 * words.len();
    let mut bytes = Vec::with_capacity(size);
    bytes.extend_from_slice(&object.to_ne_bytes());
    bytes.extend_from_slice(&((size as u32) << 16 | u32::from(opcode)).to_ne_bytes());
    for word in words {
        bytes.extend_from_slice(&word.to_ne_bytes());
    }
    bytes
}

/// Writes the bytes of a request, with the file descriptors it carries
///
/// A client the compositor already ended with an error cannot be written to, and that is not a failure
/// of the test.
pub(crate) fn write(peer: &UnixStream, bytes: &[u8], fds: &[BorrowedFd<'_>]) {
    if fds.is_empty() {
        let _ = (&*peer).write_all(bytes);
        return;
    }
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(8))];
    let mut ancillary = SendAncillaryBuffer::new(&mut space);
    assert!(ancillary.push(SendAncillaryMessage::ScmRights(fds)));
    let _ = sendmsg(peer, &[IoSlice::new(bytes)], &mut ancillary, SendFlags::empty());
}

/// Everything the peer end has received, as messages
pub(crate) fn read_messages(peer: &UnixStream) -> Vec<Message> {
    let mut raw = Vec::new();
    let _ = (&*peer).read_to_end(&mut raw);
    parse(&raw)
}

fn parse(mut rest: &[u8]) -> Vec<Message> {
    let mut messages = Vec::new();
    while rest.len() >= 8 {
        let object = u32::from_ne_bytes(rest[0..4].try_into().unwrap());
        let word = u32::from_ne_bytes(rest[4..8].try_into().unwrap());
        let (size, opcode) = ((word >> 16) as usize, (word & 0xffff) as u16);
        if size < 8 || size > rest.len() {
            break;
        }
        let args = rest[8..size].to_vec();
        messages.push(if object == 1 && opcode == 0 && args.len() >= 8 {
            Message::ProtocolError {
                object: u32::from_ne_bytes(args[0..4].try_into().unwrap()),
                code: u32::from_ne_bytes(args[4..8].try_into().unwrap()),
            }
        } else {
            Message::Event { object, opcode, args }
        });
        rest = &rest[size..];
    }
    messages
}

/// The 32-bit words of the arguments of an event
#[cfg(test)]
pub(crate) fn words(bytes: &[u8]) -> Vec<u32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_ne_bytes(*word))
        .collect()
}

/// The events of one object among some messages, as (opcode, the words of its arguments)
#[cfg(test)]
pub(crate) fn events_in(messages: &[Message], object: u32) -> Vec<(u16, Vec<u32>)> {
    messages
        .iter()
        .filter_map(|message| match message {
            Message::Event {
                object: id,
                opcode,
                args,
            } if *id == object => Some((*opcode, words(args))),
            _ => None,
        })
        .collect()
}

/// The words of a string argument: its length with the NUL, then its bytes padded to a word
#[cfg(test)]
pub(crate) fn string_words(text: &str) -> Vec<u32> {
    let mut bytes = text.as_bytes().to_vec();
    bytes.push(0);
    let length = bytes.len() as u32;
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    let mut words = vec![length];
    words.extend(self::words(&bytes));
    words
}

/// The text of the string argument that starts at the first word of `words`
#[cfg(test)]
pub(crate) fn string_of(words: &[u32]) -> String {
    let bytes: Vec<u8> = words[1..].iter().flat_map(|word| word.to_ne_bytes()).collect();
    String::from_utf8_lossy(&bytes[..words[0] as usize - 1]).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_is_its_object_then_its_size_and_opcode_then_its_arguments() {
        let bytes = encode(7, 3, &[1, 2]);

        assert_eq!(&bytes[0..4], &7u32.to_ne_bytes());
        assert_eq!(&bytes[4..8], &((16u32 << 16) | 3).to_ne_bytes());
        assert_eq!(&bytes[8..], [1u32.to_ne_bytes(), 2u32.to_ne_bytes()].concat());
    }

    #[test]
    fn the_error_of_the_display_is_told_apart_from_the_events() {
        let mut raw = encode(1, 0, &[9, 4]);
        raw.extend(encode(5, 2, &[1]));

        assert_eq!(
            parse(&raw),
            vec![
                Message::ProtocolError { object: 9, code: 4 },
                Message::Event {
                    object: 5,
                    opcode: 2,
                    args: 1u32.to_ne_bytes().to_vec()
                },
            ]
        );
    }

    #[test]
    fn a_message_cut_short_is_left_out() {
        let mut raw = encode(5, 2, &[1, 2]);
        raw.truncate(raw.len() - 2);

        assert_eq!(parse(&raw), vec![]);
    }
}
