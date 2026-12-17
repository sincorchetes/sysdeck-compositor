// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use xdg_positioner::{Anchor, ConstraintAdjustment, Gravity};

use super::*;
use crate::{
    utils::{Point, Size},
    wayland::fuzz::client::FuzzClient,
};

const SET_SIZE: u16 = 1;
const SET_ANCHOR_RECT: u16 = 2;
const SET_ANCHOR: u16 = 3;
const SET_GRAVITY: u16 = 4;
const SET_CONSTRAINT_ADJUSTMENT: u16 = 5;
const SET_OFFSET: u16 = 6;
const SET_REACTIVE: u16 = 7;
const SET_PARENT_SIZE: u16 = 8;
const SET_PARENT_CONFIGURE: u16 = 9;

const CREATE_POSITIONER: u16 = 1;
const INVALID_INPUT: u32 = 0;

/// A client with a positioner it has just made
struct Fixture {
    client: FuzzClient,
    id: u32,
}

impl Fixture {
    fn new() -> Self {
        let mut client = FuzzClient::new();
        let wm_base = client.bind_global("xdg_wm_base");
        let id = client.make(wm_base, CREATE_POSITIONER, &[], &[]);
        Self { client, id }
    }

    fn send(&mut self, opcode: u16, words: &[u32]) {
        self.client.send(self.id, opcode, words);
    }

    /// What the positioner holds on the server
    fn state(&self) -> PositionerState {
        let positioner: XdgPositioner = self.client.resource(self.id);
        *positioner
            .data::<XdgPositionerUserData>()
            .unwrap()
            .inner
            .lock()
            .unwrap()
    }

    /// Whether the compositor ended the connection because of the positioner
    fn invalid_input(&mut self) -> bool {
        self.client.protocol_error() == Some((self.id, INVALID_INPUT))
    }
}

fn word(value: i32) -> u32 {
    value as u32
}

mod size {
    use super::*;

    #[test]
    fn a_positioner_starts_with_nothing_set() {
        let fixture = Fixture::new();

        assert_eq!(fixture.state(), PositionerState::default());
    }

    #[test]
    fn the_size_is_kept() {
        let mut fixture = Fixture::new();

        fixture.send(SET_SIZE, &[30, 20]);

        assert_eq!(fixture.state().rect_size, Size::from((30, 20)));
        assert!(!fixture.invalid_input());
    }

    #[test]
    fn the_smallest_size_is_one_by_one() {
        let mut fixture = Fixture::new();

        fixture.send(SET_SIZE, &[1, 1]);

        assert_eq!(fixture.state().rect_size, Size::from((1, 1)));
        assert!(!fixture.invalid_input());
    }

    #[test]
    fn a_size_with_a_side_that_is_not_positive_is_a_protocol_error() {
        for (width, height) in [(0, 5), (5, 0), (-1, 5), (5, -1), (0, 0), (i32::MIN, i32::MIN)] {
            let mut fixture = Fixture::new();

            fixture.send(SET_SIZE, &[word(width), word(height)]);

            assert!(fixture.invalid_input(), "{width}x{height}");
        }
    }

    #[test]
    fn the_anchor_rectangle_is_kept() {
        let mut fixture = Fixture::new();

        fixture.send(SET_ANCHOR_RECT, &[word(-3), word(4), 30, 20]);

        assert_eq!(
            fixture.state().anchor_rect,
            Rectangle::new((-3, 4).into(), (30, 20).into())
        );
        assert!(!fixture.invalid_input());
    }

    #[test]
    fn the_smallest_anchor_rectangle_is_one_by_one() {
        let mut fixture = Fixture::new();

        fixture.send(SET_ANCHOR_RECT, &[0, 0, 1, 1]);

        assert_eq!(fixture.state().anchor_rect.size, Size::from((1, 1)));
        assert!(!fixture.invalid_input());
    }

    #[test]
    fn an_anchor_rectangle_with_a_side_that_is_not_positive_is_a_protocol_error() {
        for (width, height) in [(0, 5), (5, 0), (-1, 5), (5, -1), (0, 0), (i32::MIN, i32::MIN)] {
            let mut fixture = Fixture::new();

            fixture.send(SET_ANCHOR_RECT, &[1, 2, word(width), word(height)]);

            assert!(fixture.invalid_input(), "{width}x{height}");
        }
    }
}

mod placement {
    use super::*;

    #[test]
    fn the_anchor_is_kept() {
        let mut fixture = Fixture::new();

        fixture.send(SET_ANCHOR, &[Anchor::BottomRight as u32]);

        assert_eq!(fixture.state().anchor_edges, Anchor::BottomRight);
    }

    #[test]
    fn an_anchor_that_does_not_exist_leaves_the_old_one() {
        let mut fixture = Fixture::new();
        fixture.send(SET_ANCHOR, &[Anchor::Top as u32]);

        fixture.send(SET_ANCHOR, &[99]);

        assert_eq!(fixture.state().anchor_edges, Anchor::Top);
    }

    #[test]
    fn the_gravity_is_kept() {
        let mut fixture = Fixture::new();

        fixture.send(SET_GRAVITY, &[Gravity::TopLeft as u32]);

        assert_eq!(fixture.state().gravity, Gravity::TopLeft);
    }

    #[test]
    fn a_gravity_that_does_not_exist_leaves_the_old_one() {
        let mut fixture = Fixture::new();
        fixture.send(SET_GRAVITY, &[Gravity::Left as u32]);

        fixture.send(SET_GRAVITY, &[99]);

        assert_eq!(fixture.state().gravity, Gravity::Left);
    }

    #[test]
    fn the_constraint_adjustment_is_kept_as_the_flags_the_client_sent() {
        let mut fixture = Fixture::new();
        let flags = ConstraintAdjustment::SlideX | ConstraintAdjustment::FlipY;

        fixture.send(SET_CONSTRAINT_ADJUSTMENT, &[flags.bits()]);

        assert_eq!(fixture.state().constraint_adjustment, flags);
    }

    #[test]
    fn the_offset_is_kept_and_may_be_negative() {
        let mut fixture = Fixture::new();

        fixture.send(SET_OFFSET, &[word(-7), 9]);

        assert_eq!(fixture.state().offset, Point::from((-7, 9)));
    }
}

mod reactive {
    use super::*;

    #[test]
    fn a_positioner_is_not_reactive_until_the_client_says_so() {
        let mut fixture = Fixture::new();
        assert!(!fixture.state().reactive);

        fixture.send(SET_REACTIVE, &[]);

        assert!(fixture.state().reactive);
    }

    #[test]
    fn the_parent_size_is_kept() {
        let mut fixture = Fixture::new();

        fixture.send(SET_PARENT_SIZE, &[640, 480]);

        assert_eq!(fixture.state().parent_size, Some(Size::from((640, 480))));
        assert!(!fixture.invalid_input());
    }

    #[test]
    fn a_parent_size_with_a_side_of_zero_unsets_it() {
        for (width, height) in [(0, 480), (640, 0), (0, 0)] {
            let mut fixture = Fixture::new();
            fixture.send(SET_PARENT_SIZE, &[640, 480]);

            fixture.send(SET_PARENT_SIZE, &[word(width), word(height)]);

            assert_eq!(fixture.state().parent_size, None, "{width}x{height}");
            assert!(!fixture.invalid_input(), "zero is how the protocol unsets it");
        }
    }

    #[test]
    fn a_parent_size_of_one_by_one_is_kept() {
        let mut fixture = Fixture::new();

        fixture.send(SET_PARENT_SIZE, &[1, 1]);

        assert_eq!(fixture.state().parent_size, Some(Size::from((1, 1))));
    }

    #[test]
    fn a_negative_parent_size_is_a_protocol_error() {
        for (width, height) in [(-1, 5), (5, -1), (-1, -1), (i32::MIN, 5)] {
            let mut fixture = Fixture::new();

            fixture.send(SET_PARENT_SIZE, &[word(width), word(height)]);

            assert!(fixture.invalid_input(), "{width}x{height}");
        }
    }

    #[test]
    fn the_serial_of_the_parent_configure_is_kept() {
        let mut fixture = Fixture::new();
        assert_eq!(fixture.state().parent_configure, None);

        fixture.send(SET_PARENT_CONFIGURE, &[42]);

        assert_eq!(fixture.state().parent_configure, Some(Serial::from(42)));
    }

    #[test]
    fn a_positioner_the_client_destroys_is_gone() {
        let mut fixture = Fixture::new();

        fixture.send(0, &[]);

        assert!(fixture.client.protocol_error().is_none());
        assert!(!fixture.client.has_object::<XdgPositioner>(fixture.id));
    }
}
