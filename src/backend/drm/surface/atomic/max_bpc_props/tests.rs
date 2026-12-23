// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use std::num::NonZeroU32;

use super::*;

fn conn(n: u32) -> connector::Handle {
    NonZeroU32::new(n).unwrap().into()
}

fn prop(n: u32) -> property::Handle {
    NonZeroU32::new(n).unwrap().into()
}

fn with(conn_id: u32, prop_id: u32, range: (u64, u64)) -> ConnectorBpc {
    ConnectorBpc {
        conn: conn(conn_id),
        prop: Some((prop(prop_id), range)),
    }
}

fn without(conn_id: u32) -> ConnectorBpc {
    ConnectorBpc {
        conn: conn(conn_id),
        prop: None,
    }
}

#[test]
fn the_range_of_a_property_is_read_from_the_ranges_and_not_from_the_other_types() {
    use property::ValueType;

    assert_eq!(range_of(&ValueType::UnsignedRange(6, 12)), Some((6, 12)));
    assert_eq!(range_of(&ValueType::SignedRange(-4, 12)), Some((0, 12)));
    assert_eq!(range_of(&ValueType::SignedRange(2, 10)), Some((2, 10)));
    assert_eq!(range_of(&ValueType::Boolean), None);
    assert_eq!(range_of(&ValueType::Blob), None);
}

#[test]
fn a_number_of_bits_is_written_to_each_connector_that_accepts_it() {
    let connectors = [with(1, 10, (8, 12)), with(2, 20, (6, 16))];

    let writes = forced(&connectors, 10).unwrap();

    assert_eq!(writes, [(conn(1), prop(10), 10), (conn(2), prop(20), 10)]);
}

#[test]
fn the_ends_of_the_range_are_accepted_and_what_is_past_them_is_not() {
    let connectors = [with(1, 10, (8, 12))];

    assert!(forced(&connectors, 8).is_ok());
    assert!(forced(&connectors, 12).is_ok());
    assert_eq!(
        forced(&connectors, 7),
        Err(BpcError::OutOfRange {
            conn: conn(1),
            bpc: 7,
            range: (8, 12)
        })
    );
    assert_eq!(
        forced(&connectors, 13),
        Err(BpcError::OutOfRange {
            conn: conn(1),
            bpc: 13,
            range: (8, 12)
        })
    );
    assert!(forced(&connectors, 0).is_err());
    assert!(forced(&connectors, 255).is_err());
}

#[test]
fn a_connector_of_a_cloned_output_that_has_no_property_is_left_as_it_is() {
    let connectors = [without(1), with(2, 20, (6, 16)), without(3)];

    let writes = forced(&connectors, 10).unwrap();

    assert_eq!(writes, [(conn(2), prop(20), 10)]);
}

#[test]
fn nothing_is_forced_when_no_connector_has_the_property_or_there_is_none() {
    assert_eq!(
        forced(&[without(1), without(2)], 10),
        Err(BpcError::NoConnectorHasIt)
    );
    assert_eq!(forced(&[], 10), Err(BpcError::NoConnectorHasIt));
}

#[test]
fn one_connector_that_does_not_accept_the_value_stops_the_request_for_all() {
    let connectors = [with(1, 10, (6, 16)), with(2, 20, (8, 8))];

    let error = forced(&connectors, 10).unwrap_err();

    assert_eq!(
        error,
        BpcError::OutOfRange {
            conn: conn(2),
            bpc: 10,
            range: (8, 8)
        }
    );
}

#[test]
fn the_original_value_is_given_back_to_each_connector_that_had_one() {
    let connectors = [with(1, 10, (6, 16)), with(2, 20, (6, 16)), without(3)];
    let originals = HashMap::from([(conn(1), 8), (conn(3), 12)]);

    let writes = restored(&connectors, &originals);

    assert_eq!(writes, [(conn(1), prop(10), 8)]);
}

#[test]
fn an_original_value_that_the_range_does_not_accept_now_is_brought_into_it() {
    let originals = HashMap::from([(conn(1), 12), (conn(2), 6), (conn(3), 10)]);
    let connectors = [with(1, 10, (6, 8)), with(2, 20, (8, 12)), with(3, 30, (6, 12))];

    let writes = restored(&connectors, &originals);

    assert_eq!(
        writes,
        [
            (conn(1), prop(10), 8),
            (conn(2), prop(20), 8),
            (conn(3), prop(30), 10)
        ]
    );
}

#[test]
fn a_range_that_is_upside_down_gives_its_lower_end() {
    let originals = HashMap::from([(conn(1), 5)]);

    let writes = restored(&[with(1, 10, (10, 6))], &originals);

    assert_eq!(writes, [(conn(1), prop(10), 10)]);
}

fn state(max_bpc: Option<u8>) -> State {
    State {
        active: true,
        mode: Mode::from(drm_ffi::drm_mode_modeinfo::default()),
        blob: property::Value::Unknown(0),
        vrr: false,
        hdr: None,
        max_bpc,
        connectors: [conn(1)].into_iter().collect(),
    }
}

#[test]
fn a_state_that_differs_only_in_the_bits_it_forces_is_a_state_that_needs_a_commit() {
    assert_eq!(state(None), state(None));
    assert_eq!(state(Some(10)), state(Some(10)));
    assert_ne!(state(None), state(Some(10)));
    assert_ne!(state(Some(8)), state(Some(10)));
}

#[test]
fn clearing_a_state_stops_forcing_the_bits() {
    let mut cleared = state(Some(10));

    cleared.clear();

    assert_eq!(cleared.max_bpc, None);
}

#[test]
fn the_step_is_to_force_what_is_asked_or_to_restore_what_was_forced() {
    assert_eq!(step(Some(10), None), Step::Force(10));
    assert_eq!(step(Some(8), Some(10)), Step::Force(8));
    assert_eq!(step(None, Some(10)), Step::Restore);
    assert_eq!(step(None, None), Step::Keep);
}

#[test]
fn a_connector_that_leaves_gets_its_value_back_only_if_the_bits_were_forced() {
    assert!(gives_back_removed(Some(10), &[conn(1)]));
    assert!(!gives_back_removed(None, &[conn(1)]));
    assert!(!gives_back_removed(Some(10), &[]));
}

#[test]
fn the_value_of_a_property_is_the_one_paired_with_its_handle() {
    let values = [(prop(3), 7), (prop(5), 12)];

    assert_eq!(value_of(values, prop(5)), Some(12));
    assert_eq!(value_of(values, prop(3)), Some(7));
    assert_eq!(value_of(values, prop(9)), None);
}

#[test]
fn what_is_kept_of_a_connector_that_is_not_in_the_surface_any_more_is_dropped() {
    let mut originals: HashMap<_, _> = [(conn(1), 8), (conn(2), 10), (conn(3), 12)].into();
    let keep: HashSet<_> = [conn(2)].into();

    forget_except(&mut originals, &keep);

    assert_eq!(originals, HashMap::from([(conn(2), 10)]));
}
