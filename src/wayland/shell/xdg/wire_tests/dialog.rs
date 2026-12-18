// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `xdg_wm_dialog_v1` and `xdg_dialog_v1`: a toplevel that says it is a dialog, and whether it is modal

use super::*;
use crate::wayland::{fuzz::XdgCall, shell::xdg::dialog::ToplevelDialogHint};

const GET_XDG_DIALOG: u16 = 1;
const DIALOG_DESTROY: u16 = 0;
const SET_MODAL: u16 = 1;
const UNSET_MODAL: u16 = 2;
const ALREADY_USED: u32 = 0;

fn hints(shell: &Shell) -> Vec<ToplevelDialogHint> {
    shell
        .client
        .xdg_calls()
        .into_iter()
        .filter_map(|call| match call {
            XdgCall::DialogHint(hint) => Some(hint),
            _ => None,
        })
        .collect()
}

/// A toplevel with a dialog object
fn dialog() -> (Shell, Window, u32, u32) {
    let mut shell = Shell::new();
    let window = shell.toplevel();
    let manager = shell.client.objects_of("xdg_wm_dialog_v1")[0];
    let dialog = shell
        .client
        .make(manager, GET_XDG_DIALOG, &[], &[window.toplevel]);
    shell.client.messages();
    (shell, window, manager, dialog)
}

#[test]
fn a_toplevel_that_gets_a_dialog_object_is_a_dialog() {
    let (shell, _, _, _) = dialog();

    assert_eq!(hints(&shell), vec![ToplevelDialogHint::Dialog]);
}

#[test]
fn a_toplevel_cannot_have_two_dialog_objects() {
    let (mut shell, window, manager, _) = dialog();

    shell
        .client
        .make(manager, GET_XDG_DIALOG, &[], &[window.toplevel]);

    assert_eq!(shell.client.protocol_error(), Some((manager, ALREADY_USED)));
}

#[test]
fn modal_and_not_modal_are_told_only_when_they_change() {
    let (mut shell, _, _, dialog) = dialog();

    shell.client.send(dialog, SET_MODAL, &[]);
    shell.client.send(dialog, SET_MODAL, &[]);
    shell.client.send(dialog, UNSET_MODAL, &[]);
    shell.client.send(dialog, UNSET_MODAL, &[]);
    shell.client.messages();

    assert_eq!(
        hints(&shell),
        vec![
            ToplevelDialogHint::Dialog,
            ToplevelDialogHint::Modal,
            ToplevelDialogHint::Dialog
        ]
    );
}

#[test]
fn destroying_the_dialog_object_makes_the_toplevel_a_plain_window_again() {
    let (mut shell, window, manager, dialog) = dialog();

    shell.client.send(dialog, DIALOG_DESTROY, &[]);
    shell.client.messages();

    assert_eq!(
        hints(&shell),
        vec![ToplevelDialogHint::Dialog, ToplevelDialogHint::Unknown]
    );
    shell
        .client
        .make(manager, GET_XDG_DIALOG, &[], &[window.toplevel]);
    shell.client.messages();
    assert_eq!(shell.client.protocol_error(), None);
    assert_eq!(hints(&shell).len(), 3);
}

#[test]
fn the_dialog_object_of_a_destroyed_toplevel_does_nothing() {
    let (mut shell, window, _, dialog) = dialog();
    shell.client.send(window.toplevel, 0, &[]);
    shell.client.messages();

    shell.client.send(dialog, SET_MODAL, &[]);
    shell.client.send(dialog, DIALOG_DESTROY, &[]);
    shell.client.messages();

    assert_eq!(shell.client.protocol_error(), None);
    assert_eq!(hints(&shell), vec![ToplevelDialogHint::Dialog]);
}

#[test]
fn the_dialog_manager_can_be_destroyed() {
    let (mut shell, _, manager, _) = dialog();

    shell.client.send(manager, 0, &[]);
    shell.client.messages();

    assert_eq!(shell.client.protocol_error(), None);
    assert!(shell.client.objects_of("xdg_wm_dialog_v1").is_empty());
}
