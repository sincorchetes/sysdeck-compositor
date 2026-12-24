// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The requests of `wl_surface`: what each one leaves in the pending state, and what a commit does

use super::*;
use crate::wayland::wire::events_in;
use crate::{
    utils::{Logical, Rectangle},
    wayland::compositor::{BufferAssignment, Damage},
};

const INVALID_SCALE: u32 = 0;
const INVALID_OFFSET: u32 = 3;

fn rect(x: i32, y: i32, width: i32, height: i32) -> Rectangle<i32, Logical> {
    Rectangle::new((x, y).into(), (width, height).into())
}

#[test]
fn attaching_a_buffer_assigns_it_and_attaching_none_removes_it() {
    let mut wire = Wire::new();
    let surface = wire.surface();
    let buffer = wire.buffer(4, 4);

    wire.send(surface, ATTACH, &[buffer as i32, 0, 0]);
    assert!(wire.attributes(surface, |a| matches!(
        a.buffer,
        Some(BufferAssignment::NewBuffer(_))
    )));

    wire.send(surface, ATTACH, &[0, 0, 0]);
    assert!(wire.attributes(surface, |a| matches!(a.buffer, Some(BufferAssignment::Removed))));
}

#[test]
fn a_surface_with_nothing_attached_has_no_assignment() {
    let mut wire = Wire::new();
    let surface = wire.surface();

    assert!(wire.attributes(surface, |a| a.buffer.is_none()));
    assert_eq!(wire.attributes(surface, |a| a.buffer_scale), 1);
}

#[test]
fn attaching_with_an_offset_is_a_protocol_error_in_version_five_and_up() {
    for (x, y) in [(1, 0), (0, 1), (-2, 3)] {
        let mut wire = Wire::new();
        let surface = wire.surface();

        wire.send(surface, ATTACH, &[0, x, y]);

        assert_eq!(
            wire.client.protocol_error(),
            Some((surface, INVALID_OFFSET)),
            "{x},{y}"
        );
    }
}

#[test]
fn attaching_with_no_offset_is_fine_and_leaves_no_delta() {
    let mut wire = Wire::new();
    let surface = wire.surface();

    wire.send(surface, ATTACH, &[0, 0, 0]);

    assert_eq!(wire.client.protocol_error(), None);
    assert_eq!(wire.attributes(surface, |a| a.buffer_delta), None);
}

#[test]
fn damage_is_kept_in_the_coordinates_of_the_surface() {
    let mut wire = Wire::new();
    let surface = wire.surface();

    wire.send(surface, DAMAGE, &[1, 2, 30, 40]);

    assert_eq!(
        wire.attributes(surface, |a| a
            .damage
            .iter()
            .map(|d| match d {
                Damage::Surface(rect) => *rect,
                Damage::Buffer(_) => panic!("buffer damage"),
            })
            .collect::<Vec<_>>()),
        vec![rect(1, 2, 30, 40)]
    );
}

#[test]
fn damage_of_a_client_with_a_scale_is_divided_by_it() {
    let mut wire = Wire::new();
    wire.client.compositor_client_state().set_client_scale(2.0);
    let surface = wire.surface();

    wire.send(surface, DAMAGE, &[4, 6, 8, 10]);

    assert_eq!(
        wire.attributes(surface, |a| a
            .damage
            .iter()
            .map(|d| match d {
                Damage::Surface(rect) => *rect,
                Damage::Buffer(_) => panic!("buffer damage"),
            })
            .collect::<Vec<_>>()),
        vec![rect(2, 3, 4, 5)]
    );
}

#[test]
fn damage_that_is_empty_or_upside_down_is_ignored() {
    let mut wire = Wire::new();
    let surface = wire.surface();

    for (width, height) in [(0, 5), (5, 0), (0, 0), (-1, 5), (5, -1)] {
        wire.send(surface, DAMAGE, &[0, 0, width, height]);
        wire.send(surface, DAMAGE_BUFFER, &[0, 0, width, height]);
    }

    assert_eq!(wire.client.protocol_error(), None);
    assert!(wire.attributes(surface, |a| a.damage.is_empty()));
}

#[test]
fn damage_of_one_pixel_is_kept() {
    let mut wire = Wire::new();
    let surface = wire.surface();

    wire.send(surface, DAMAGE, &[0, 0, 1, 1]);
    wire.send(surface, DAMAGE_BUFFER, &[0, 0, 1, 1]);

    assert_eq!(wire.attributes(surface, |a| a.damage.len()), 2);
}

#[test]
fn damage_in_buffer_coordinates_is_not_scaled() {
    let mut wire = Wire::new();
    wire.client.compositor_client_state().set_client_scale(2.0);
    let surface = wire.surface();

    wire.send(surface, DAMAGE_BUFFER, &[4, 6, 8, 10]);

    let buffer_rect = Rectangle::<i32, crate::utils::Buffer>::new((4, 6).into(), (8, 10).into());
    assert_eq!(
        wire.attributes(surface, |a| a
            .damage
            .iter()
            .map(|d| match d {
                Damage::Buffer(rect) => *rect,
                Damage::Surface(_) => panic!("surface damage"),
            })
            .collect::<Vec<_>>()),
        vec![buffer_rect]
    );
}

#[test]
fn every_frame_request_adds_a_callback() {
    let mut wire = Wire::new();
    let surface = wire.surface();
    let first = wire.client.make(surface, FRAME, &[], &[]);
    let _second = wire.client.make(surface, FRAME, &[], &[]);

    assert_eq!(wire.attributes(surface, |a| a.frame_callbacks.len()), 2);
    let _ = first;
}

#[test]
fn a_commit_makes_the_pending_state_current() {
    let mut wire = Wire::new();
    let surface = wire.surface();
    let buffer = wire.buffer(4, 4);
    wire.send(surface, ATTACH, &[buffer as i32, 0, 0]);
    wire.send(surface, SET_BUFFER_SCALE, &[2]);
    wire.send(surface, DAMAGE, &[0, 0, 2, 2]);
    assert_eq!(wire.current(surface, |a| a.damage.len()), 0);
    assert_eq!(wire.current(surface, |a| a.buffer_scale), 1);

    wire.send(surface, COMMIT, &[]);

    // the compositor of the fuzzer takes the buffer to read it, so it is not there to see
    assert_eq!(wire.current(surface, |a| a.damage.len()), 1);
    assert_eq!(wire.current(surface, |a| a.buffer_scale), 2);
    assert_eq!(wire.client.commits_seen(), 1);
}

#[test]
fn a_commit_tells_the_state_the_scale_of_the_client() {
    let mut wire = Wire::new();
    wire.client.compositor_client_state().set_client_scale(2.0);
    let surface = wire.surface();

    wire.send(surface, COMMIT, &[]);

    assert_eq!(wire.current(surface, |a| a.client_scale), 2.0);
}

#[test]
fn the_buffer_transform_is_kept_when_it_is_valid_and_ignored_when_it_is_not() {
    let mut wire = Wire::new();
    let surface = wire.surface();

    wire.send(surface, SET_BUFFER_TRANSFORM, &[1]);
    assert_eq!(
        wire.attributes(surface, |a| a.buffer_transform),
        wayland_server::protocol::wl_output::Transform::_90
    );

    wire.send(surface, SET_BUFFER_TRANSFORM, &[99]);
    assert_eq!(
        wire.attributes(surface, |a| a.buffer_transform),
        wayland_server::protocol::wl_output::Transform::_90
    );
}

#[test]
fn a_buffer_scale_of_one_or_more_is_kept() {
    let mut wire = Wire::new();
    let surface = wire.surface();

    wire.send(surface, SET_BUFFER_SCALE, &[3]);
    assert_eq!(wire.attributes(surface, |a| a.buffer_scale), 3);
    wire.send(surface, SET_BUFFER_SCALE, &[1]);

    assert_eq!(wire.client.protocol_error(), None);
    assert_eq!(wire.attributes(surface, |a| a.buffer_scale), 1);
}

#[test]
fn a_buffer_scale_below_one_is_a_protocol_error() {
    for scale in [0, -1] {
        let mut wire = Wire::new();
        let surface = wire.surface();

        wire.send(surface, SET_BUFFER_SCALE, &[scale]);

        assert_eq!(
            wire.client.protocol_error(),
            Some((surface, INVALID_SCALE)),
            "{scale}"
        );
    }
}

#[test]
fn the_offset_request_sets_the_delta_of_the_buffer() {
    let mut wire = Wire::new();
    let surface = wire.surface();

    wire.send(surface, OFFSET, &[3, -4]);

    assert_eq!(wire.attributes(surface, |a| a.buffer_delta), Some((3, -4).into()));
}

#[test]
fn the_offset_of_a_client_with_a_scale_is_divided_by_it() {
    let mut wire = Wire::new();
    wire.client.compositor_client_state().set_client_scale(2.0);
    let surface = wire.surface();

    wire.send(surface, OFFSET, &[4, 6]);

    assert_eq!(wire.attributes(surface, |a| a.buffer_delta), Some((2, 3).into()));
}

#[test]
fn the_compositor_is_told_of_new_and_destroyed_surfaces() {
    let mut wire = Wire::new();
    let (before, destroyed_before) = (wire.client.surfaces_created(), wire.client.surfaces_destroyed());
    let surface = wire.surface();
    wire.client.messages();
    assert_eq!(wire.client.surfaces_created(), before + 1);
    assert_eq!(wire.client.surfaces_destroyed(), destroyed_before);

    wire.send(surface, 0, &[]);
    wire.client.messages();

    assert_eq!(wire.client.surfaces_destroyed(), destroyed_before + 1);
    assert!(!wire.client.has_object::<WlSurface>(surface));
}

// The cap of `handlers/pending_cap.rs`, written again so that a change of it is seen.
const CAP: usize = 1024;

#[test]
fn damage_past_the_cap_becomes_the_whole_surface_and_stays_bounded() {
    for request in [DAMAGE, DAMAGE_BUFFER] {
        let mut wire = Wire::new();
        let surface = wire.surface();
        for x in 0..(CAP as i32 + 50) {
            wire.send(surface, request, &[x, 0, 1, 1]);
        }

        let (kept, covers) = wire.attributes(surface, |attributes| {
            let first = attributes.damage.first();
            (
                attributes.damage.len(),
                matches!(first, Some(Damage::Surface(r)) if r.size.w > 100_000 && r.size.h > 100_000),
            )
        });
        assert!(kept <= CAP, "{kept} rectangles kept");
        // The rectangle that stands for the surface is the first of those after the cap.
        assert!(covers, "the whole surface covers what was lost");
    }
}

#[test]
fn damage_up_to_the_cap_is_kept_one_by_one() {
    let mut wire = Wire::new();
    let surface = wire.surface();
    for x in 0..CAP as i32 {
        wire.send(surface, DAMAGE, &[x, 0, 1, 1]);
    }

    assert_eq!(wire.attributes(surface, |a| a.damage.len()), CAP);
}

#[test]
fn frame_callbacks_past_the_cap_answer_the_oldest_and_keep_the_newest() {
    let mut wire = Wire::new();
    let surface = wire.surface();
    let callbacks: Vec<u32> = (0..CAP + 3)
        .map(|_| wire.client.make(surface, FRAME, &[], &[]))
        .collect();

    // Taken first: reading the attributes takes the messages too.
    let messages = wire.client.messages();
    assert_eq!(wire.attributes(surface, |a| a.frame_callbacks.len()), CAP);
    const DONE: u16 = 0;
    assert_eq!(wire.client.protocol_error(), None);
    for kept in &callbacks[3..] {
        assert!(events_in(&messages, *kept).is_empty(), "callback {kept}");
    }
    for answered in &callbacks[..3] {
        assert_eq!(
            events_in(&messages, *answered),
            vec![(DONE, vec![0])],
            "callback {answered}"
        );
    }
}
