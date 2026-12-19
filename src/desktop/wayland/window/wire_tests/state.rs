// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! A window as the desktop holds it: who it is, whether it is active, its pings and its data

use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
};

use super::*;
use crate::{desktop::space::SpaceElement, wayland::seat::WaylandFocus};

const PING: u16 = 0;

fn hash_of(value: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// A second toplevel of the client, as a window
fn another(windowed: &mut Windowed) -> Window {
    windowed.menus.shell.toplevel();
    let toplevel = windowed.menus.shell.client.toplevels()[1].clone();
    Window::new_wayland_window(toplevel)
}

#[test]
fn a_window_is_the_same_as_itself_and_not_as_another() {
    let mut windowed = Windowed::new();
    let second = another(&mut windowed);

    assert_eq!(windowed.window, windowed.window.clone());
    assert_ne!(windowed.window, second);
    assert_ne!(windowed.window.id(), second.id());
    assert_eq!(hash_of(&windowed.window), hash_of(&windowed.window.clone()));
    assert_ne!(hash_of(&windowed.window), hash_of(&second));
    assert!(windowed.window.is_wayland());
}

#[test]
fn a_window_is_alive_until_its_client_goes_and_says_which_surface_it_is() {
    let mut windowed = Windowed::new();
    let weak = windowed.window.downgrade();

    assert!(windowed.window.alive());
    assert_eq!(
        WaylandFocus::wl_surface(&windowed.window).map(|surface| surface.into_owned()),
        Some(windowed.surface())
    );
    assert_eq!(weak.upgrade(), Some(windowed.window.clone()));
    assert_eq!(
        windowed
            .window
            .toplevel()
            .map(|toplevel| toplevel.wl_surface().clone()),
        Some(windowed.surface())
    );

    windowed.menus.shell.client.disconnect();
    assert!(!windowed.window.alive());
}

#[test]
fn a_weak_window_does_not_upgrade_when_the_window_is_gone() {
    let windowed = Windowed::new();
    let weak = windowed.window.downgrade();

    drop(windowed);

    assert!(weak.upgrade().is_none());
}

#[test]
fn a_window_is_activated_and_deactivated_and_says_whether_that_changed_it() {
    let windowed = Windowed::new();

    // the compositor of the fuzzer gives a new window the focus
    assert!(!windowed.window.set_activated(true));
    assert!(windowed.window.set_activated(false));
    assert!(!windowed.window.set_activated(false));
    assert!(windowed.window.set_activated(true));
}

#[test]
fn a_window_can_be_pinged_once_until_it_answers() {
    let mut windowed = Windowed::new();
    let wm_base = windowed.menus.shell.wm_base();
    windowed.menus.shell.client.messages();

    assert!(windowed.window.send_ping(Serial::from(7)).is_ok());
    assert_eq!(
        events_in(&windowed.menus.shell.client.messages(), wm_base),
        vec![(PING, vec![7])]
    );
    assert!(matches!(
        windowed.window.send_ping(Serial::from(8)),
        Err(PingError::PingAlreadyPending(_))
    ));
}

#[test]
fn a_window_whose_client_is_gone_cannot_be_pinged() {
    let mut windowed = Windowed::new();
    windowed.menus.shell.client.disconnect();

    assert!(windowed.window.send_ping(Serial::from(7)).is_err());
}

#[test]
fn the_z_index_of_a_window_is_the_shell_one_until_it_is_overridden() {
    let windowed = Windowed::new();
    let shell = SpaceElement::z_index(&windowed.window);

    windowed.window.override_z_index(shell.wrapping_add(3));

    assert_eq!(SpaceElement::z_index(&windowed.window), shell.wrapping_add(3));
}

#[test]
fn a_window_keeps_the_data_of_the_desktop() {
    let windowed = Windowed::new();

    windowed.window.user_data().insert_if_missing(|| 7u32);

    assert_eq!(windowed.window.user_data().get::<u32>().copied(), Some(7));
}
