// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::swapchain::SLOT_CAP;
use super::*;
use crate::utils::{Buffer as BufferCoords, Size};

struct FakeBuffer {
    size: Size<i32, BufferCoords>,
    fourcc: Fourcc,
}

impl Buffer for FakeBuffer {
    fn size(&self) -> Size<i32, BufferCoords> {
        self.size
    }

    fn format(&self) -> Format {
        Format {
            code: self.fourcc,
            modifier: Modifier::Linear,
        }
    }
}

#[derive(Default)]
struct FakeAllocator {
    created: usize,
    failing: bool,
}

impl Allocator for FakeAllocator {
    type Buffer = FakeBuffer;
    type Error = std::io::Error;

    fn create_buffer(
        &mut self,
        width: u32,
        height: u32,
        fourcc: Fourcc,
        _modifiers: &[Modifier],
    ) -> Result<FakeBuffer, std::io::Error> {
        if self.failing {
            return Err(std::io::Error::other("no memory"));
        }
        self.created += 1;
        Ok(FakeBuffer {
            size: (width as i32, height as i32).into(),
            fourcc,
        })
    }
}

fn a_swapchain() -> Swapchain<FakeAllocator> {
    Swapchain::new(
        FakeAllocator::default(),
        8,
        6,
        Fourcc::Argb8888,
        vec![Modifier::Linear],
    )
}

#[test]
fn a_buffer_says_its_width_and_height_from_its_size() {
    let buffer = FakeBuffer {
        size: (3, 5).into(),
        fourcc: Fourcc::Argb8888,
    };

    assert_eq!((buffer.width(), buffer.height()), (3, 5));
}

#[test]
fn the_swapchain_says_what_it_was_made_with() {
    let swapchain = a_swapchain();

    assert_eq!(swapchain.format(), Fourcc::Argb8888);
    assert_eq!(swapchain.modifiers(), [Modifier::Linear]);
    let debug = format!("{swapchain:?}");
    assert!(
        debug.contains("Swapchain") && debug.contains("width: 8"),
        "{debug}"
    );
}

#[test]
fn it_gives_buffers_of_its_size_until_the_four_slots_are_taken() {
    let mut swapchain = a_swapchain();

    let slots: Vec<_> = (0..SLOT_CAP)
        .map(|_| swapchain.acquire().unwrap().expect("a free slot"))
        .collect();

    assert!(slots.iter().all(|slot| (slot.width(), slot.height()) == (8, 6)));
    assert!(slots.iter().all(|slot| slot.format().code == Fourcc::Argb8888));
    assert!(swapchain.acquire().unwrap().is_none());
    assert_eq!(swapchain.allocator.created, SLOT_CAP);
}

#[test]
fn a_slot_that_is_dropped_is_given_again_without_a_new_buffer() {
    let mut swapchain = a_swapchain();
    let _held: Vec<_> = (0..SLOT_CAP - 1).map(|_| swapchain.acquire().unwrap()).collect();
    let last = swapchain.acquire().unwrap().unwrap();
    last.userdata().insert_if_missing(|| 7u32);
    assert!(swapchain.acquire().unwrap().is_none());

    drop(last);
    let again = swapchain.acquire().unwrap().expect("the dropped slot is free");

    assert_eq!(again.userdata().get::<u32>(), Some(&7));
    assert_eq!(swapchain.allocator.created, SLOT_CAP);
}

#[test]
fn a_failed_allocation_is_an_error_and_leaves_the_slot_free() {
    let mut swapchain = a_swapchain();
    swapchain.allocator.failing = true;

    assert!(swapchain.acquire().is_err());
    swapchain.allocator.failing = false;

    for _ in 0..SLOT_CAP {
        assert!(swapchain.acquire().unwrap().is_some());
    }
}

#[test]
fn a_submitted_buffer_is_age_one_and_the_others_get_older() {
    let mut swapchain = a_swapchain();
    let first = swapchain.acquire().unwrap().unwrap();
    let second = swapchain.acquire().unwrap().unwrap();
    assert_eq!((first.age(), second.age()), (0, 0));

    swapchain.submitted(&first);
    assert_eq!((first.age(), second.age()), (1, 0));

    swapchain.submitted(&second);
    assert_eq!((first.age(), second.age()), (2, 1));

    swapchain.submitted(&second);
    assert_eq!((first.age(), second.age()), (3, 1));
}

#[test]
fn a_buffer_that_was_not_used_for_a_long_time_is_cleared() {
    let mut swapchain = a_swapchain();
    let old = swapchain.acquire().unwrap().unwrap();
    let busy = swapchain.acquire().unwrap().unwrap();
    swapchain.submitted(&old);

    for _ in 0..253 {
        swapchain.submitted(&busy);
    }
    assert_eq!(old.age(), 254);
    swapchain.submitted(&busy);
    assert_eq!(old.age(), 255);
    swapchain.submitted(&busy);

    drop(old);
    let created = swapchain.allocator.created;
    let _fresh = swapchain.acquire().unwrap().unwrap();
    assert_eq!(
        swapchain.allocator.created,
        created + 1,
        "the cleared slot has a new buffer"
    );
}

#[test]
fn a_buffer_of_another_swapchain_is_not_submitted() {
    let mut swapchain = a_swapchain();
    let mut other = a_swapchain();
    let mine = swapchain.acquire().unwrap().unwrap();
    let stranger = other.acquire().unwrap().unwrap();
    swapchain.submitted(&mine);

    swapchain.submitted(&stranger);

    assert_eq!((mine.age(), stranger.age()), (1, 0));
}

#[test]
fn a_resize_to_the_same_size_keeps_the_buffers() {
    let mut swapchain = a_swapchain();
    drop(swapchain.acquire().unwrap());

    swapchain.resize(8, 6);
    let slot = swapchain.acquire().unwrap().unwrap();

    assert_eq!(swapchain.allocator.created, 1);
    assert_eq!((slot.width(), slot.height()), (8, 6));
}

#[test]
fn a_resize_to_another_size_makes_new_buffers_of_it() {
    for (width, height) in [(9, 6), (8, 7), (2, 3)] {
        let mut swapchain = a_swapchain();
        drop(swapchain.acquire().unwrap());

        swapchain.resize(width, height);
        let slot = swapchain.acquire().unwrap().unwrap();

        assert_eq!(swapchain.allocator.created, 2, "{width}x{height}");
        assert_eq!((slot.width(), slot.height()), (width, height));
    }
}

#[test]
fn a_buffer_from_before_a_resize_is_not_submitted_to_the_new_ones() {
    let mut swapchain = a_swapchain();
    let old = swapchain.acquire().unwrap().unwrap();
    swapchain.resize(2, 2);
    let new = swapchain.acquire().unwrap().unwrap();
    swapchain.submitted(&new);

    swapchain.submitted(&old);

    assert_eq!((old.age(), new.age()), (0, 1));
}

#[test]
fn resetting_the_buffers_makes_the_next_ones_new() {
    let mut swapchain = a_swapchain();
    drop(swapchain.acquire().unwrap());

    swapchain.reset_buffers();
    drop(swapchain.acquire().unwrap());

    assert_eq!(swapchain.allocator.created, 2);
}

#[test]
fn resetting_the_ages_keeps_the_free_buffers_and_drops_the_held_ones() {
    let mut swapchain = a_swapchain();
    let held = swapchain.acquire().unwrap().unwrap();
    let free = swapchain.acquire().unwrap().unwrap();
    swapchain.submitted(&held);
    swapchain.submitted(&free);
    free.userdata().insert_if_missing(|| 1u8);
    drop(free);

    swapchain.reset_buffer_ages();

    assert_eq!(held.age(), 2, "a held slot is not touched");
    let created = swapchain.allocator.created;
    let slots: Vec<_> = (0..SLOT_CAP - 1)
        .map(|_| swapchain.acquire().unwrap().unwrap())
        .collect();
    assert_eq!(
        swapchain.allocator.created,
        created + 2,
        "the held slot and an empty one are new"
    );
    assert!(slots.iter().all(|slot| slot.age() == 0));
    assert!(slots.iter().any(|slot| slot.userdata().get::<u8>() == Some(&1)));
}
