// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use proptest::prelude::*;

use super::{client::FuzzClient, rng::Rng};
use crate::wayland::test_support::within_a_few_seconds;

const STEPS: usize = 400;

fn run(seed: u64, steps: usize) -> (usize, usize) {
    let mut rng = Rng::new(seed);
    let mut client = FuzzClient::new();
    // `FUZZ_DESKTOP=1` runs as a window manager does: the layers are mapped and the buffers are kept
    if std::env::var_os("FUZZ_DESKTOP").is_some() {
        client.keep_buffers();
        client.map_layers();
    }
    // `FUZZ_HDR=1` runs against a compositor that offers HDR10
    if std::env::var_os("FUZZ_HDR").is_some() {
        client.offer_hdr();
    }
    for _ in 0..steps {
        client.step(&mut rng);
    }
    (client.requests, client.reconnections)
}

#[test]
fn the_client_is_offered_the_protocols_under_test() {
    let client = FuzzClient::new();

    let offered = client.interfaces_offered();

    for interface in [
        "wl_compositor",
        "wl_subcompositor",
        "wl_shm",
        "xdg_wm_base",
        "wp_viewporter",
        "wp_single_pixel_buffer_manager_v1",
        "wp_fractional_scale_manager_v1",
    ] {
        assert!(
            offered.contains(&interface),
            "{interface} is not offered: {offered:?}"
        );
    }
}

#[test]
fn a_run_is_the_same_for_the_same_seed() {
    assert_eq!(run(9, 150), run(9, 150));
}

#[test]
fn the_client_gets_past_the_first_checks_into_the_protocols() {
    let mut seen = std::collections::BTreeSet::new();
    let mut errors = std::collections::BTreeMap::new();
    for seed in 0..40 {
        let mut rng = Rng::new(seed);
        let mut client = FuzzClient::new();
        for _ in 0..1500 {
            client.step(&mut rng);
        }
        seen.extend(client.seen);
        for (error, count) in client.errors {
            *errors.entry(error).or_insert(0usize) += count;
        }
    }
    assert!(
        !errors.is_empty(),
        "the requests are never wrong, so the checks of the compositor are not tried"
    );

    for interface in [
        "wl_surface",
        "wl_seat",
        "wl_pointer",
        "wl_keyboard",
        "wl_data_device",
        "wl_region",
        "wl_subsurface",
        "wl_shm_pool",
        "wl_buffer",
        "xdg_surface",
        "xdg_toplevel",
        "xdg_positioner",
        "wp_viewport",
        "ext_image_capture_source_v1",
        "wp_color_management_surface_v1",
        "zwlr_layer_surface_v1",
        "wp_linux_drm_syncobj_surface_v1",
    ] {
        assert!(seen.contains(interface), "no run made a {interface}: {seen:?}");
    }
    assert!(
        super::reads::BUFFERS_READ.load(std::sync::atomic::Ordering::Relaxed) > 0,
        "no run committed a buffer the compositor could read"
    );
}

#[test]
fn a_subsurface_can_be_made_by_hand() {
    let mut client = FuzzClient::new();
    let compositor = client.bind_global("wl_compositor");
    let subcompositor = client.bind_global("wl_subcompositor");
    let surface = client.make(compositor, 0, &[], &[]);
    let parent = client.make(compositor, 0, &[], &[]);

    client.make(subcompositor, 1, &[], &[surface, parent]);

    assert_eq!(client.protocol_error(), None);
}

#[test]
fn fuzz_replay() {
    let Ok(seed) = std::env::var("FUZZ_SEED") else {
        return;
    };
    run(seed.parse().expect("FUZZ_SEED is a number"), 10 * STEPS);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(std::env::var("FUZZ_CASES").ok().and_then(|n| n.parse().ok()).unwrap_or(25)))]

    #[test]
    fn no_sequence_of_requests_takes_the_compositor_down(seed in any::<u64>()) {
        let finished = within_a_few_seconds(move || run(seed, STEPS));

        prop_assert!(finished.is_some(), "seed {seed} panicked or did not finish in time");
    }
}

#[test]
fn a_surface_that_commits_a_buffer_of_the_seeded_pool_has_its_pixels_read() {
    use std::sync::atomic::Ordering;

    let mut client = FuzzClient::new();
    let surface = client.objects_of("wl_surface")[0];
    let buffer = client.objects_of("wl_buffer")[0];
    let before = super::reads::BUFFERS_READ.load(Ordering::Relaxed);

    client.send(surface, 1, &[buffer, 0, 0]);
    client.send(surface, 6, &[]);

    assert_eq!(client.protocol_error(), None);
    assert!(super::reads::BUFFERS_READ.load(Ordering::Relaxed) > before);
}
