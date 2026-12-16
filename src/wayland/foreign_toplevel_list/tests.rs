// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Unit tests of the foreign toplevel list

use super::*;

struct State {
    list: ForeignToplevelListState,
}

impl ForeignToplevelListHandler for State {
    fn foreign_toplevel_list_state(&mut self) -> &mut ForeignToplevelListState {
        &mut self.list
    }
}

crate::delegate_dispatch2!(State);

fn titles(list: &ForeignToplevelListState) -> Vec<String> {
    list.toplevels
        .iter()
        .filter_map(|h| h.upgrade())
        .map(|h| h.title())
        .collect()
}

#[test]
fn remove_toplevel_after_a_dropped_handle_keeps_the_others() {
    let display = wayland_server::Display::<State>::new().unwrap();
    let mut state = State {
        list: ForeignToplevelListState::new::<State>(&display.handle()),
    };
    let a = state.list.new_toplevel::<State>("a", "a");
    let b = state.list.new_toplevel::<State>("b", "b");
    let c = state.list.new_toplevel::<State>("c", "c");

    // Closed and dropped without remove_toplevel, to be cleaned up lazily.
    a.send_closed();
    drop(a);
    state.list.remove_toplevel(&c);
    assert!(c.is_closed());
    assert_eq!(titles(&state.list), ["b"]);

    state.list.cleanup_closed_handles();
    assert_eq!(titles(&state.list), ["b"]);
    assert!(!b.is_closed());
}
