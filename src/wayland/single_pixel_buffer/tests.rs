// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of the single pixel buffers a client can ask for

use proptest::prelude::*;
use wayland_server::protocol::wl_buffer::WlBuffer;

use super::*;
use crate::wayland::buffer::raw_client::{RawClient, RawState};

const CREATE_BUFFER: u16 = 1;
const BUFFER_DESTROY: u16 = 0;
const BUFFER: u32 = 2;

fn pixel(r: u32, g: u32, b: u32, a: u32) -> SinglePixelBufferUserData {
    SinglePixelBufferUserData { r, g, b, a }
}

/// A client that asked for a buffer of one pixel
fn client_with_buffer(rgba: [u32; 4]) -> (RawClient, WlBuffer) {
    let mut client = RawClient::new();
    let manager = client
        .client
        .create_resource::<WpSinglePixelBufferManagerV1, GlobalData, RawState>(
            &client.handle(),
            1,
            GlobalData,
        )
        .unwrap();
    let [r, g, b, a] = rgba;
    client.send(RawClient::id_of(&manager), CREATE_BUFFER, &[BUFFER, r, g, b, a]);
    let buffer = client
        .client
        .object_from_protocol_id::<WlBuffer>(&client.handle(), BUFFER)
        .unwrap();
    (client, buffer)
}

#[test]
fn a_buffer_asked_for_by_a_client_has_the_color_it_sent() {
    let (mut client, buffer) = client_with_buffer([1, 2, 3, 4]);

    let data = get_single_pixel_buffer(&buffer).unwrap();

    assert_eq!((data.r, data.g, data.b, data.a), (1, 2, 3, 4));
    assert_eq!(client.protocol_error(), None);
}

#[test]
fn the_compositor_is_told_when_the_client_destroys_the_buffer() {
    let (mut client, _buffer) = client_with_buffer([0; 4]);
    assert_eq!(client.state().destroyed_buffers, 0);

    client.send(BUFFER, BUFFER_DESTROY, &[]);

    assert_eq!(client.state().destroyed_buffers, 1);
    assert_eq!(client.protocol_error(), None);
}

#[test]
fn a_client_that_binds_the_manager_through_the_registry_can_ask_for_a_buffer_and_keep_it_after_destroying_it()
{
    // a client takes its ids one after the other: the registry is 2, so the manager is 3
    const MANAGER: u32 = 3;
    const MANAGER_DESTROY: u16 = 0;
    let mut client = RawClient::new();
    client.bind_interface("wp_single_pixel_buffer_manager_v1", 1, MANAGER);

    client.send(MANAGER, CREATE_BUFFER, &[4, 1, 2, 3, 4]);
    client.send(MANAGER, MANAGER_DESTROY, &[]);

    assert_eq!(client.protocol_error(), None);
    let buffer = client
        .client
        .object_from_protocol_id::<WlBuffer>(&client.handle(), 4)
        .unwrap();
    let data = get_single_pixel_buffer(&buffer).unwrap();
    assert_eq!((data.r, data.g, data.b, data.a), (1, 2, 3, 4));
}

#[test]
fn a_request_the_protocol_does_not_have_never_panics() {
    const MANAGER: u32 = 3;
    const NO_SUCH_REQUEST: u16 = 42;
    let mut client = RawClient::new();
    client.bind_interface("wp_single_pixel_buffer_manager_v1", 1, MANAGER);

    // The backend refuses it before it reaches our handler; what is held is that nothing panics.
    client.send(MANAGER, NO_SUCH_REQUEST, &[]);

    assert_eq!(client.state().destroyed_buffers, 0);
}

#[test]
fn a_request_a_buffer_does_not_have_neither_panics_nor_destroys_it() {
    let (mut client, buffer) = client_with_buffer([5, 6, 7, 8]);

    client.send(BUFFER, 42, &[]);

    assert_eq!(client.state().destroyed_buffers, 0);
    let data = get_single_pixel_buffer(&buffer).unwrap();
    assert_eq!((data.r, data.g, data.b, data.a), (5, 6, 7, 8));
}

#[test]
fn a_pixel_is_opaque_only_when_alpha_is_at_its_maximum() {
    assert!(!pixel(0, 0, 0, u32::MAX).has_alpha());
    assert!(pixel(0, 0, 0, u32::MAX - 1).has_alpha());
    assert!(pixel(u32::MAX, u32::MAX, u32::MAX, 0).has_alpha());
}

#[test]
fn the_channels_go_to_eight_bits_from_the_extremes_to_the_middle() {
    assert_eq!(pixel(0, 0, 0, 0).rgba8888(), [0, 0, 0, 0]);
    assert_eq!(pixel(u32::MAX, u32::MAX, u32::MAX, u32::MAX).rgba8888(), [255; 4]);
    assert_eq!(
        pixel(0x8000_0000, 0x4000_0000, 0xc000_0000, 0x2000_0000).rgba8888(),
        [127, 63, 191, 31]
    );
}

#[test]
fn each_channel_keeps_its_own_place_in_the_output() {
    assert_eq!(pixel(u32::MAX, 0, 0, 0).rgba8888(), [255, 0, 0, 0]);
    assert_eq!(pixel(0, u32::MAX, 0, 0).rgba8888(), [0, 255, 0, 0]);
    assert_eq!(pixel(0, 0, u32::MAX, 0).rgba8888(), [0, 0, 255, 0]);
    assert_eq!(pixel(0, 0, 0, u32::MAX).rgba8888(), [0, 0, 0, 255]);
    assert_eq!(pixel(u32::MAX, 0, 0, 0).rgba32f(), [1.0, 0.0, 0.0, 0.0]);
    assert_eq!(pixel(0, u32::MAX, 0, 0).rgba32f(), [0.0, 1.0, 0.0, 0.0]);
    assert_eq!(pixel(0, 0, u32::MAX, 0).rgba32f(), [0.0, 0.0, 1.0, 0.0]);
    assert_eq!(pixel(0, 0, 0, u32::MAX).rgba32f(), [0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn the_float_color_is_a_fraction_of_the_maximum() {
    let [r, g, b, a] = pixel(0x8000_0000, 0x4000_0000, 0xc000_0000, 0).rgba32f();

    assert!((r - 0.5).abs() < 1e-6);
    assert!((g - 0.25).abs() < 1e-6);
    assert!((b - 0.75).abs() < 1e-6);
    assert_eq!(a, 0.0);
}

proptest! {
    #[test]
    fn any_color_stays_in_range_in_both_forms(r in any::<u32>(), g in any::<u32>(), b in any::<u32>(), a in any::<u32>()) {
        let data = pixel(r, g, b, a);

        for channel in data.rgba32f() {
            prop_assert!((0.0..=1.0).contains(&channel));
        }
        let bytes = data.rgba8888();
        for (byte, wide) in bytes.iter().zip([r, g, b, a]) {
            prop_assert_eq!(u32::from(*byte), wide / (u32::MAX / 255));
        }
    }

    #[test]
    fn a_brighter_channel_never_gives_a_smaller_byte(low in any::<u32>(), high in any::<u32>()) {
        let (low, high) = (low.min(high), low.max(high));

        prop_assert!(pixel(low, 0, 0, 0).rgba8888()[0] <= pixel(high, 0, 0, 0).rgba8888()[0]);
    }

    #[test]
    fn a_client_can_ask_for_any_color_and_keep_the_connection(r in any::<u32>(), g in any::<u32>(), b in any::<u32>(), a in any::<u32>()) {
        let (mut client, buffer) = client_with_buffer([r, g, b, a]);

        let data = get_single_pixel_buffer(&buffer).unwrap();

        prop_assert_eq!((data.r, data.g, data.b, data.a), (r, g, b, a));
        prop_assert_eq!(client.protocol_error(), None);
    }
}
