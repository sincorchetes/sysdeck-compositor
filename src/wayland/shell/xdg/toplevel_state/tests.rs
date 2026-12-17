// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use xdg_toplevel::{State, WmCapabilities};

use super::*;
use crate::wayland::test_support::TestServer;

mod states {
    use super::*;

    fn set_of(states: &[State]) -> ToplevelStateSet {
        let mut set = ToplevelStateSet::default();
        for state in states {
            set.set(*state);
        }
        set
    }

    #[test]
    fn a_state_that_was_set_is_contained_and_one_that_was_not_is_not() {
        let set = set_of(&[State::Activated]);

        assert!(set.contains(State::Activated));
        assert!(!set.contains(State::Maximized));
    }

    #[test]
    fn setting_a_state_says_whether_it_was_new() {
        let mut set = ToplevelStateSet::default();

        assert!(set.set(State::Maximized));
        assert!(!set.set(State::Maximized), "the same state is not added twice");
        assert_eq!(Vec::from(set), vec![State::Maximized]);
    }

    #[test]
    fn unsetting_a_state_says_whether_it_was_there() {
        let mut set = set_of(&[State::Maximized, State::Activated]);

        assert!(set.unset(State::Maximized));
        assert!(!set.unset(State::Maximized));
        assert!(!set.unset(State::Fullscreen));
        assert_eq!(Vec::from(set), vec![State::Activated], "the other states stay");
    }

    #[test]
    fn the_states_come_out_in_the_order_they_went_in() {
        let set = set_of(&[State::Activated, State::Maximized, State::Fullscreen]);

        let states: Vec<State> = set.into_iter().collect();

        assert_eq!(states, [State::Activated, State::Maximized, State::Fullscreen]);
    }

    #[test]
    fn a_client_of_the_newest_version_gets_every_state() {
        let all = [
            State::Maximized,
            State::TiledLeft,
            State::ConstrainedTop,
            State::Suspended,
        ];

        assert_eq!(set_of(&all).into_filtered_states(7), all);
    }

    #[test]
    fn a_client_of_version_1_gets_only_the_states_it_knows() {
        let set = set_of(&[
            State::Maximized,
            State::Fullscreen,
            State::Resizing,
            State::Activated,
            State::TiledLeft,
            State::TiledRight,
            State::TiledTop,
            State::TiledBottom,
            State::Suspended,
            State::ConstrainedLeft,
            State::ConstrainedRight,
            State::ConstrainedTop,
            State::ConstrainedBottom,
        ]);

        assert_eq!(
            set.into_filtered_states(1),
            [
                State::Maximized,
                State::Fullscreen,
                State::Resizing,
                State::Activated
            ]
        );
    }

    #[test]
    fn the_tiled_states_come_with_version_2() {
        let tiled = [
            State::TiledLeft,
            State::TiledRight,
            State::TiledTop,
            State::TiledBottom,
        ];

        assert!(set_of(&tiled).into_filtered_states(1).is_empty());
        assert_eq!(set_of(&tiled).into_filtered_states(2), tiled);
    }

    #[test]
    fn the_suspended_state_comes_with_version_6() {
        let set = set_of(&[State::Suspended]);

        assert!(set.clone().into_filtered_states(5).is_empty());
        assert_eq!(set.into_filtered_states(6), [State::Suspended]);
    }

    #[test]
    fn the_constrained_states_come_with_version_7() {
        let constrained = [
            State::ConstrainedLeft,
            State::ConstrainedRight,
            State::ConstrainedTop,
            State::ConstrainedBottom,
        ];

        assert!(set_of(&constrained).into_filtered_states(6).is_empty());
        assert_eq!(set_of(&constrained).into_filtered_states(7), constrained);
    }
}

mod capabilities {
    use super::*;

    #[test]
    fn a_capability_that_was_set_is_contained_and_one_that_was_not_is_not() {
        let mut set = WmCapabilitySet::default();
        set.set(WmCapabilities::Maximize);

        assert!(set.contains(WmCapabilities::Maximize));
        assert!(!set.contains(WmCapabilities::Fullscreen));
    }

    #[test]
    fn setting_a_capability_says_whether_it_was_new() {
        let mut set = WmCapabilitySet::default();

        assert!(set.set(WmCapabilities::Maximize));
        assert!(!set.set(WmCapabilities::Maximize));
    }

    #[test]
    fn unsetting_a_capability_says_whether_it_was_there() {
        let mut set = WmCapabilitySet::from([WmCapabilities::Maximize, WmCapabilities::Minimize]);

        assert!(set.unset(WmCapabilities::Maximize));
        assert!(!set.unset(WmCapabilities::Maximize));
        assert!(set.contains(WmCapabilities::Minimize));
    }

    #[test]
    fn replacing_the_capabilities_drops_the_old_ones() {
        let mut set = WmCapabilitySet::from([WmCapabilities::Maximize]);

        set.replace([WmCapabilities::Fullscreen, WmCapabilities::Minimize]);

        assert!(!set.contains(WmCapabilities::Maximize));
        assert_eq!(set.capabilities().count(), 2);
    }
}

#[test]
fn a_clone_of_a_toplevel_state_keeps_everything() {
    let mut state = ToplevelState {
        size: Some((800, 600).into()),
        bounds: Some((1920, 1080).into()),
        decoration_mode: Some(zxdg_toplevel_decoration_v1::Mode::ServerSide),
        ..Default::default()
    };
    state.states.set(State::Activated);
    state.capabilities.set(WmCapabilities::Maximize);

    let copy = state.clone();

    assert_eq!(copy, state);
    assert_ne!(copy, ToplevelState::default());
}

mod cached {
    use super::*;

    fn state(width: i32) -> SurfaceCachedState {
        SurfaceCachedState {
            geometry: Some(Rectangle::new((1, 2).into(), (width, 4).into())),
            min_size: (5, 6).into(),
            max_size: (7, 8).into(),
        }
    }

    #[test]
    fn committing_gives_the_state_that_was_pending() {
        let server = TestServer::new();
        let mut pending = state(3);

        let committed = pending.commit(&server.handle());

        assert_eq!(committed.geometry, state(3).geometry);
        assert_eq!(committed.min_size, state(3).min_size);
        assert_eq!(committed.max_size, state(3).max_size);
    }

    #[test]
    fn merging_replaces_what_was_there_with_the_new_state() {
        let server = TestServer::new();
        let mut current = state(3);

        state(30).merge_into(&mut current, &server.handle());

        assert_eq!(current.geometry, state(30).geometry);
    }
}
