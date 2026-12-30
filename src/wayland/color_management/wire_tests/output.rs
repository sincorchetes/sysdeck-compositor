// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wp_color_management_output_v1`: the description of an output, and when it changes

use super::*;

const OUTPUT_DESTROY: u16 = 0;
const GET_IMAGE_DESCRIPTION: u16 = 1;
const IMAGE_DESCRIPTION_CHANGED: u16 = 0;

fn watching(colors: &mut Colors) -> u32 {
    let output = colors.client.objects_of("wl_output")[0];
    let object = colors.client.make(colors.manager, GET_OUTPUT, &[], &[output]);
    colors.client.messages();
    object
}

#[test]
fn the_description_of_an_output_is_ready_with_the_identity_the_compositor_gave() {
    let mut colors = Colors::new();
    let object = watching(&mut colors);
    let description = colors.client.make(object, GET_IMAGE_DESCRIPTION, &[], &[]);
    assert_eq!(
        colors.events(description),
        vec![Colors::ready_event(2, &ImageDescription::srgb())]
    );
}

#[test]
fn a_client_of_version_one_is_told_the_short_identity_of_the_output() {
    let (mut colors, _) = Colors::at_version(1);
    let object = watching(&mut colors);
    let description = colors.client.make(object, GET_IMAGE_DESCRIPTION, &[], &[]);
    assert_eq!(
        colors.events(description),
        vec![Colors::ready_event(1, &ImageDescription::srgb())]
    );
}

#[test]
fn every_client_object_of_the_output_hears_that_it_changed() {
    let mut colors = Colors::new();
    let first = watching(&mut colors);
    let second = watching(&mut colors);
    colors.client.color_output_changed();
    let messages = colors.client.messages();
    assert_eq!(
        events_in(&messages, first),
        vec![(IMAGE_DESCRIPTION_CHANGED, vec![])]
    );
    assert_eq!(
        events_in(&messages, second),
        vec![(IMAGE_DESCRIPTION_CHANGED, vec![])]
    );
}

#[test]
fn a_destroyed_object_hears_nothing_and_the_others_still_do() {
    let mut colors = Colors::new();
    let first = watching(&mut colors);
    let second = watching(&mut colors);
    colors.client.send(first, OUTPUT_DESTROY, &[]);
    colors.client.messages();
    colors.client.color_output_changed();
    let messages = colors.client.messages();
    assert!(events_in(&messages, first).is_empty());
    assert_eq!(events_in(&messages, second).len(), 1);
    assert!(colors.client.protocol_error().is_none());
}

#[test]
fn a_change_with_no_watcher_says_nothing() {
    let mut colors = Colors::new();
    colors.client.color_output_changed();
    assert!(colors.client.messages().is_empty());
}

#[test]
fn destroyed_objects_do_not_pile_up_in_the_state() {
    let mut colors = Colors::new();
    for _ in 0..100 {
        let object = watching(&mut colors);
        colors.client.send(object, OUTPUT_DESTROY, &[]);
        colors.client.messages();
    }
    // a prune happens once the list reaches 16 entries
    assert!(colors.client.color_output_watchers() <= 16);
    colors.client.color_output_changed();
    assert_eq!(colors.client.color_output_watchers(), 0);
}
