// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `xdg_popup`: made from a positioner, configured by the compositor, grabbed, repositioned and dismissed

use super::*;
use crate::{utils::Serial, wayland::fuzz::XdgCall};
use wayland_server::Resource;

const POPUP_DESTROY: u16 = 0;
const GRAB: u16 = 1;
const POPUP_DONE: u16 = 1;
const INVALID_POPUP_PARENT: u32 = 3;
const INVALID_POSITIONER: u32 = 5;
const NOT_CONSTRUCTED: u32 = 1;
const ALREADY_CONSTRUCTED: u32 = 2;
const UNCONFIGURED_BUFFER: u32 = 3;
const INVALID_GRAB: u32 = 0;
const ROLE: u32 = 0;

/// A toplevel with a popup, the first one after the compositor has told the client its geometry
pub(super) fn with_popup() -> (Shell, Window, PopupWindow) {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let popup = shell.popup(window);
    shell.client.messages();
    (shell, window, popup)
}

pub(super) fn seat(shell: &Shell) -> u32 {
    shell.client.objects_of("wl_seat")[0]
}

/// The serial of the configure the popup was told
pub(super) fn configure_serial(shell: &mut Shell, popup: PopupWindow) -> u32 {
    shell
        .events(popup.xdg_surface)
        .iter()
        .find(|(opcode, _)| *opcode == CONFIGURE)
        .map(|(_, words)| words[0])
        .expect("a configure")
}

#[test]
fn a_popup_is_known_to_the_compositor_with_its_parent() {
    let (shell, window, popup) = with_popup();

    assert!(shell.client.xdg_calls().contains(&XdgCall::NewPopup));
    assert_eq!(shell.client.popups().len(), 1);
    assert!(shell.client.shell_finds_popup(popup.popup));
    assert_eq!(
        shell.client.popups()[0]
            .get_parent_surface()
            .map(|s| s.id().protocol_id()),
        Some(window.surface)
    );
}

#[test]
fn a_positioner_without_size_or_anchor_cannot_make_a_popup() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let wm_base = shell.wm_base();
    let positioner = shell.client.make(wm_base, CREATE_POSITIONER, &[], &[]);

    shell.popup_of(window.xdg_surface, positioner);

    assert_eq!(shell.client.protocol_error(), Some((wm_base, INVALID_POSITIONER)));
}

#[test]
fn a_popup_cannot_be_its_own_parent_or_the_parent_of_its_parent() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let wm_base = shell.wm_base();
    let first = shell.popup(window);
    let positioner = shell.positioner(false);
    shell.client.messages();

    shell.client.make(
        first.xdg_surface,
        GET_POPUP,
        &[],
        &[first.xdg_surface, positioner],
    );

    assert_eq!(
        shell.client.protocol_error(),
        Some((wm_base, INVALID_POPUP_PARENT))
    );
}

#[test]
fn a_popup_without_a_parent_cannot_be_mapped() {
    let mut shell = Shell::new();
    let positioner = shell.positioner(false);
    let popup = shell.popup_of(0, positioner);

    shell.client.send(popup.surface, 6, &[]);

    assert_eq!(
        shell.client.protocol_error(),
        Some((popup.xdg_surface, NOT_CONSTRUCTED))
    );
}

#[test]
fn an_xdg_surface_cannot_have_two_popups() {
    let (mut shell, window, popup) = with_popup();
    let positioner = shell.positioner(false);

    shell.client.make(
        popup.xdg_surface,
        GET_POPUP,
        &[],
        &[window.xdg_surface, positioner],
    );

    assert_eq!(
        shell.client.protocol_error(),
        Some((popup.xdg_surface, ALREADY_CONSTRUCTED))
    );
}

#[test]
fn a_surface_with_another_role_cannot_become_a_popup() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let wm_base = shell.wm_base();
    let positioner = shell.positioner(false);
    let surface = shell.surface();
    let server = shell
        .client
        .resource::<wayland_server::protocol::wl_surface::WlSurface>(surface);
    crate::wayland::compositor::give_role(&server, "another").unwrap();
    let xdg_surface = shell.xdg_surface(surface);

    shell
        .client
        .make(xdg_surface, GET_POPUP, &[], &[window.xdg_surface, positioner]);

    assert_eq!(shell.client.protocol_error(), Some((wm_base, ROLE)));
}

#[test]
fn a_grab_is_told_to_the_compositor_when_the_popup_is_first_committed() {
    let (mut shell, _, popup) = with_popup();
    let seat = seat(&shell);

    shell.client.send(popup.popup, GRAB, &[seat, 33]);
    shell.client.messages();
    assert!(
        !shell
            .client
            .xdg_calls()
            .iter()
            .any(|call| matches!(call, XdgCall::Grab { .. }))
    );

    shell.client.send(popup.surface, 6, &[]);
    shell.client.messages();

    assert!(shell.client.xdg_calls().contains(&XdgCall::Grab { serial: 33 }));
}

#[test]
fn a_grab_after_the_popup_is_mapped_is_a_protocol_error() {
    let (mut shell, _, popup) = with_popup();
    let seat = seat(&shell);
    shell.client.popups().remove(0).send_configure().unwrap();
    let serial = configure_serial(&mut shell, popup);
    shell.client.send(popup.xdg_surface, ACK_CONFIGURE, &[serial]);
    let buffer = shell.client.shm_buffer(4, 4);
    shell.client.send(popup.surface, 1, &[buffer, 0, 0]);
    shell.client.send(popup.surface, 6, &[]);
    shell.client.messages();

    shell.client.send(popup.popup, GRAB, &[seat, 33]);
    shell.client.send(popup.surface, 6, &[]);

    assert_eq!(shell.client.protocol_error(), Some((popup.popup, INVALID_GRAB)));
}

#[test]
fn a_buffer_before_the_first_ack_is_a_protocol_error() {
    let (mut shell, _, popup) = with_popup();
    let buffer = shell.client.shm_buffer(4, 4);
    shell.client.send(popup.surface, 1, &[buffer, 0, 0]);

    shell.client.send(popup.surface, 6, &[]);

    assert_eq!(
        shell.client.protocol_error(),
        Some((popup.xdg_surface, UNCONFIGURED_BUFFER))
    );
}

#[test]
fn dismissing_a_popup_tells_the_client() {
    let (mut shell, _, popup) = with_popup();

    shell.client.popups()[0].send_popup_done();

    assert_eq!(shell.events(popup.popup), vec![(POPUP_DONE, vec![])]);
}

#[test]
fn destroying_a_popup_tells_the_compositor_and_forgets_it() {
    let (mut shell, _, popup) = with_popup();
    let handle = shell.client.popups().remove(0);
    assert!(handle.alive());

    shell.client.send(popup.popup, POPUP_DESTROY, &[]);
    shell.client.messages();

    assert!(shell.client.xdg_calls().contains(&XdgCall::PopupDestroyed));
    assert!(shell.client.popups().is_empty());
    assert!(!handle.alive());
}

#[test]
fn popups_are_equal_when_they_are_the_same_surface() {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    shell.popup(window);
    shell.popup(window);
    let popups = shell.client.popups();

    assert!(popups[0] == shell.client.popups()[0]);
    assert!(popups[0] != popups[1]);
    assert!(popups[0].client() == popups[1].client());
    let _ = Serial::from(0);
}
