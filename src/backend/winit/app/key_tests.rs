// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The keys, the scale factor and the clock of the window events (see `tests`)

use super::tests::{SIZE, inner, one, run};
use super::*;
use crate::backend::input::{KeyState, KeyboardKeyEvent};
use winit::event::{KeyEvent, SurfaceSizeWriter};
use winit::keyboard::{Key, KeyCode, KeyLocation, NativeKey, PhysicalKey};

#[test]
fn what_winit_has_that_the_backend_does_not_use_is_left_out() {
    assert!(one(WindowEvent::Occluded(true)).is_empty());
    assert!(one(WindowEvent::Moved(PhysicalPosition::new(1, 2))).is_empty());
}

#[test]
fn the_timestamp_is_the_time_now() {
    let mut inner = inner();
    let app = WinitEventLoopApp {
        inner: &mut inner,
        callback: |_| {},
    };

    let first = app.timestamp();
    let second = app.timestamp();

    assert!(second.millis().wrapping_sub(first.millis()) < 1000);
}

fn key(code: KeyCode, state: ElementState, repeat: bool, is_synthetic: bool) -> WindowEvent {
    WindowEvent::KeyboardInput {
        device_id: None,
        event: KeyEvent {
            physical_key: PhysicalKey::Code(code),
            logical_key: Key::Unidentified(NativeKey::Unidentified),
            text: None,
            location: KeyLocation::Standard,
            state,
            repeat,
            text_with_all_modifiers: None,
            key_without_modifiers: Key::Unidentified(NativeKey::Unidentified),
        },
        is_synthetic,
    }
}

fn keys(events: &[WinitEvent]) -> Vec<(u32, u32, KeyState)> {
    events
        .iter()
        .map(|event| match event {
            WinitEvent::Input(InputEvent::Keyboard { event }) => {
                (event.key_code().raw(), event.count(), event.state())
            }
            other => panic!("{other:?}"),
        })
        .collect()
}

#[test]
fn a_key_is_passed_on_with_its_code_and_how_many_keys_are_down() {
    let mut inner = inner();

    let events = run(
        &mut inner,
        SIZE,
        vec![
            key(KeyCode::KeyA, ElementState::Pressed, false, false),
            key(KeyCode::KeyS, ElementState::Pressed, false, false),
            key(KeyCode::KeyA, ElementState::Released, false, false),
            key(KeyCode::KeyS, ElementState::Released, false, false),
            key(KeyCode::KeyS, ElementState::Released, false, false),
        ],
    );

    assert_eq!(
        keys(&events),
        [
            (38, 1, KeyState::Pressed),
            (39, 2, KeyState::Pressed),
            (38, 1, KeyState::Released),
            (39, 0, KeyState::Released),
            (39, 0, KeyState::Released),
        ]
    );
    assert_eq!(
        inner.key_counter, 0,
        "a release with no key down does not go below zero"
    );
}

#[test]
fn a_key_that_repeats_or_that_winit_made_up_is_not_passed_on_nor_counted() {
    let mut inner = inner();

    let events = run(
        &mut inner,
        SIZE,
        vec![
            key(KeyCode::KeyA, ElementState::Pressed, true, false),
            key(KeyCode::KeyA, ElementState::Pressed, false, true),
            key(KeyCode::KeyA, ElementState::Pressed, true, true),
        ],
    );

    assert!(events.is_empty());
    assert_eq!(inner.key_counter, 0);
}

#[test]
fn a_new_scale_factor_is_kept_and_said_with_the_size_of_the_surface() {
    let mut inner = inner();

    let events = run(
        &mut inner,
        PhysicalSize::new(300, 150),
        vec![WindowEvent::ScaleFactorChanged {
            scale_factor: 1.5,
            surface_size_writer: SurfaceSizeWriter::new(std::sync::Weak::new()),
        }],
    );

    assert_eq!(inner.scale_factor, 1.5);
    assert!(matches!(
        events.as_slice(),
        [WinitEvent::Resized { size, scale_factor }] if *size == (300, 150).into() && *scale_factor == 1.5
    ));
}
