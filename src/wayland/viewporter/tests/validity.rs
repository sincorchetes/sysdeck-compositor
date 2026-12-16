// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use super::*;

#[test]
fn a_surface_without_viewport_is_always_valid() {
    let fixture = Fixture::without_viewport();

    let valid = with_states(&fixture.surface, |states| {
        ensure_viewport_valid(states, (10, 10).into())
    });

    assert!(valid);
}

#[test]
fn a_source_inside_the_buffer_is_valid() {
    let mut fixture = Fixture::new();
    fixture.set_source(2.0, 2.0, 8.0, 8.0);
    fixture.commit();

    let valid = with_states(&fixture.surface, |states| {
        ensure_viewport_valid(states, (10, 10).into())
    });

    assert!(valid);
    assert_eq!(fixture.error(), None);
}

#[test]
fn a_source_outside_the_buffer_is_a_protocol_error() {
    for (x, y, w, h) in [
        (2.0, 0.0, 9.0, 10.0),
        (0.0, 2.0, 10.0, 9.0),
        (0.0, 0.0, 11.0, 10.0),
    ] {
        let mut fixture = Fixture::new();
        fixture.set_source(x, y, w, h);
        fixture.set_destination(10, 10);
        fixture.commit();

        let valid = with_states(&fixture.surface, |states| {
            ensure_viewport_valid(states, (10, 10).into())
        });

        assert!(!valid, "{x} {y} {w} {h}");
        assert_eq!(fixture.error(), Some((VIEWPORT, OUT_OF_BUFFER)));
    }
}

#[test]
fn the_size_of_a_viewport_is_the_destination_or_the_whole_part_of_the_source() {
    let both = ViewportCachedState {
        src: Some(Rectangle::new((0.0, 0.0).into(), (10.9, 20.9).into())),
        dst: Some((3, 4).into()),
    };
    let source_only = ViewportCachedState { dst: None, ..both };
    let destination_only = ViewportCachedState { src: None, ..both };

    assert_eq!(both.size(), Some((3, 4).into()));
    assert_eq!(source_only.size(), Some((10, 20).into()));
    assert_eq!(destination_only.size(), Some((3, 4).into()));
    assert_eq!(ViewportCachedState::default().size(), None);
}

#[test]
fn a_commit_of_the_cached_state_keeps_both_values_and_merges_over_the_old() {
    let dh = Display::<RawState>::new().unwrap().handle();
    let mut newer = ViewportCachedState {
        src: Some(Rectangle::new((1.0, 1.0).into(), (2.0, 2.0).into())),
        dst: Some((5, 5).into()),
    };
    let committed = newer.commit(&dh);
    let mut older = ViewportCachedState::default();

    committed.merge_into(&mut older, &dh);

    assert_eq!(older.src, newer.src);
    assert_eq!(older.dst, newer.dst);
    newer.src = None;
    let mut keeps_nothing = ViewportCachedState {
        src: Some(Rectangle::new((1.0, 1.0).into(), (2.0, 2.0).into())),
        dst: Some((5, 5).into()),
    };
    newer.merge_into(&mut keeps_nothing, &dh);
    assert_eq!(keeps_nothing.src, None, "an unset source replaces the old one");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn any_source_rectangle_is_kept_or_refused_by_the_rules_of_the_protocol(words in prop::array::uniform4(any::<u32>())) {
        let mut fixture = Fixture::new();

        fixture.client.send(VIEWPORT, SET_SOURCE, &words);

        let [x, y, w, h] = words.map(|word| word as i32 as f64 / 256.0);
        let unset = [x, y, w, h] == [-1.0; 4];
        let valid = x >= 0.0 && y >= 0.0 && w > 0.0 && h > 0.0;
        let error = fixture.error();
        if unset || valid {
            prop_assert_eq!(error, None);
        } else {
            prop_assert_eq!(error, Some((VIEWPORT, BAD_VALUE)));
        }
    }

    #[test]
    fn any_destination_is_kept_or_refused_by_the_rules_of_the_protocol(w in any::<i32>(), h in any::<i32>()) {
        let mut fixture = Fixture::new();

        fixture.set_destination(w, h);

        let error = fixture.error();
        if (w == -1 && h == -1) || (w > 0 && h > 0) {
            prop_assert_eq!(error, None);
        } else {
            prop_assert_eq!(error, Some((VIEWPORT, BAD_VALUE)));
        }
    }

    #[test]
    fn the_size_of_a_viewport_is_the_destination_when_there_is_one(
        w in 0.0f64..1e12,
        h in 0.0f64..1e12,
        dst in proptest::option::of((1..i32::MAX, 1..i32::MAX)),
    ) {
        let state = ViewportCachedState {
            src: Some(Rectangle::new((0.0, 0.0).into(), (w, h).into())),
            dst: dst.map(Size::from),
        };

        let size = state.size();

        prop_assert_eq!(size.is_some(), true);
        if let Some(dst) = dst {
            prop_assert_eq!(size, Some(dst.into()));
        }
    }
}
