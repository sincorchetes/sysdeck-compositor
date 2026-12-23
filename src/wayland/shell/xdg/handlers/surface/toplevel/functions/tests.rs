// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;

#[test]
fn the_states_go_on_the_wire_as_one_word_each_in_the_order_of_the_machine() {
    let bytes = words_as_bytes([xdg_toplevel::State::Maximized, xdg_toplevel::State::Activated]);

    assert_eq!(bytes, [1u32.to_ne_bytes(), 4u32.to_ne_bytes()].concat());
}

#[test]
fn no_states_are_an_empty_array() {
    assert!(words_as_bytes(Vec::<xdg_toplevel::State>::new()).is_empty());
}

#[test]
fn the_capabilities_go_on_the_wire_the_same_way() {
    let bytes = words_as_bytes([
        xdg_toplevel::WmCapabilities::Maximize,
        xdg_toplevel::WmCapabilities::Fullscreen,
    ]);

    assert_eq!(bytes, [2u32.to_ne_bytes(), 3u32.to_ne_bytes()].concat());
}

#[test]
fn every_state_keeps_its_value_in_the_bytes() {
    let states = [
        xdg_toplevel::State::Maximized,
        xdg_toplevel::State::Fullscreen,
        xdg_toplevel::State::Resizing,
        xdg_toplevel::State::Activated,
        xdg_toplevel::State::TiledLeft,
        xdg_toplevel::State::Suspended,
    ];

    let words: Vec<u32> = words_as_bytes(states)
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_ne_bytes(*word))
        .collect();

    assert_eq!(words, states.map(u32::from));
}

/// What a toplevel is given when it is made: a window of 800x600 that has the focus, in a screen of 1920x1080
mod configure {
    use crate::wayland::{fuzz::client::FuzzClient, wire::Message};

    const GET_XDG_SURFACE: u16 = 2;
    const GET_TOPLEVEL: u16 = 1;
    const CREATE_SURFACE: u16 = 0;
    const COMMIT: u16 = 6;

    const CONFIGURE: u16 = 0;
    const CONFIGURE_BOUNDS: u16 = 2;
    const WM_CAPABILITIES: u16 = 3;

    /// The events of the toplevel a client of the given version gets, as (opcode, arguments), and the
    /// serial of the `xdg_surface.configure` that ends them
    fn events_at(version: u32) -> (Vec<(u16, Vec<u8>)>, Option<u32>) {
        let mut client = FuzzClient::new();
        let compositor = client.bind_global("wl_compositor");
        let wm_base = client.bind_global_at("xdg_wm_base", version);
        let surface = client.make(compositor, CREATE_SURFACE, &[], &[]);
        let xdg_surface = client.make(wm_base, GET_XDG_SURFACE, &[], &[surface]);
        let toplevel = client.make(xdg_surface, GET_TOPLEVEL, &[], &[]);
        client.send(surface, COMMIT, &[]);

        let mut events = Vec::new();
        let mut serial = None;
        for message in client.messages() {
            if let Message::Event { object, opcode, args } = message {
                if object == toplevel {
                    events.push((opcode, args));
                } else if object == xdg_surface && opcode == 0 {
                    serial = Some(u32::from_ne_bytes(args[0..4].try_into().unwrap()));
                }
            }
        }
        (events, serial)
    }

    fn words(bytes: &[u8]) -> Vec<u32> {
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|word| u32::from_ne_bytes(*word))
            .collect()
    }

    #[test]
    fn a_client_of_version_6_gets_the_bounds_the_capabilities_and_then_the_configure() {
        let (events, serial) = events_at(6);

        let opcodes: Vec<_> = events.iter().map(|(opcode, _)| *opcode).collect();
        assert_eq!(opcodes, [CONFIGURE_BOUNDS, WM_CAPABILITIES, CONFIGURE]);
        assert_eq!(words(&events[0].1), [1920, 1080]);
        assert!(serial.is_some(), "the configure of the xdg_surface closes it");
    }

    #[test]
    fn the_configure_carries_the_size_and_the_states_as_an_array_of_words() {
        let (events, _) = events_at(6);

        let (_, args) = events.iter().find(|(opcode, _)| *opcode == CONFIGURE).unwrap();
        // width, height, the length of the array in bytes, the array
        assert_eq!(words(args), [800, 600, 4, 4]);
    }

    #[test]
    fn the_capabilities_are_an_array_of_words_too() {
        let (events, _) = events_at(6);

        let (_, args) = events
            .iter()
            .find(|(opcode, _)| *opcode == WM_CAPABILITIES)
            .unwrap();
        let capabilities = words(args);
        assert_eq!(capabilities[0] as usize, 4 * (capabilities.len() - 1));
        assert!(capabilities.len() > 1, "the compositor says what it can do");
    }

    #[test]
    fn a_client_of_version_4_gets_the_bounds_and_not_the_capabilities() {
        let (events, _) = events_at(4);

        let opcodes: Vec<_> = events.iter().map(|(opcode, _)| *opcode).collect();
        assert_eq!(opcodes, [CONFIGURE_BOUNDS, CONFIGURE]);
    }

    #[test]
    fn a_client_of_version_3_gets_neither() {
        let (events, _) = events_at(3);

        let opcodes: Vec<_> = events.iter().map(|(opcode, _)| *opcode).collect();
        assert_eq!(opcodes, [CONFIGURE]);
    }
}

mod parent {
    use super::*;
    use crate::wayland::fuzz::client::FuzzClient;
    use wayland_server::protocol::wl_surface::WlSurface;

    /// A toplevel of the client: the surface it was made from and the toplevel
    fn toplevel(client: &mut FuzzClient) -> (WlSurface, xdg_toplevel::XdgToplevel) {
        let compositor = client.bind_global("wl_compositor");
        let wm_base = client.bind_global("xdg_wm_base");
        let surface = client.make(compositor, 0, &[], &[]);
        let xdg_surface = client.make(wm_base, 2, &[], &[surface]);
        let toplevel = client.make(xdg_surface, 1, &[], &[]);
        (client.resource(surface), client.resource(toplevel))
    }

    #[test]
    fn a_toplevel_has_no_parent_when_it_is_made() {
        let mut client = FuzzClient::new();
        let (_, window) = toplevel(&mut client);

        assert_eq!(get_parent(&window), None);
    }

    #[test]
    fn the_parent_a_toplevel_is_given_is_the_one_it_reports() {
        let mut client = FuzzClient::new();
        let (parent, _) = toplevel(&mut client);
        let (_, child) = toplevel(&mut client);

        assert!(set_parent(&child, Some(parent.clone())));

        assert_eq!(get_parent(&child), Some(parent));
    }

    #[test]
    fn a_toplevel_loses_its_parent_when_it_is_given_none() {
        let mut client = FuzzClient::new();
        let (parent, _) = toplevel(&mut client);
        let (_, child) = toplevel(&mut client);
        assert!(set_parent(&child, Some(parent)));

        assert!(set_parent(&child, None));

        assert_eq!(get_parent(&child), None);
    }

    #[test]
    fn a_surface_that_is_not_a_toplevel_cannot_be_a_parent() {
        let mut client = FuzzClient::new();
        let (_, child) = toplevel(&mut client);
        let compositor = client.bind_global("wl_compositor");
        let plain = client.make(compositor, 0, &[], &[]);
        let plain: WlSurface = client.resource(plain);

        assert!(!set_parent(&child, Some(plain)));

        assert_eq!(get_parent(&child), None);
    }

    #[test]
    fn a_toplevel_cannot_be_its_own_parent() {
        let mut client = FuzzClient::new();
        let (surface, window) = toplevel(&mut client);

        assert!(!set_parent(&window, Some(surface)));

        assert_eq!(get_parent(&window), None);
    }
}
