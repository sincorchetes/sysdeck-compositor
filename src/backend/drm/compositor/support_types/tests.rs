// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;

fn plane(id: u32) -> plane::Handle {
    drm::control::from_u32(id).expect("a handle is not zero")
}

fn no_ids() -> OverlayPlaneElementIds {
    OverlayPlaneElementIds {
        plane_ids: Vec::new(),
    }
}

#[test]
fn only_a_failed_export_gives_a_reason_to_render() {
    assert!(matches!(
        Option::<RenderingReason>::from(ExportBufferError::ExportFailed),
        Some(RenderingReason::ScanoutFailed)
    ));
    assert!(Option::<RenderingReason>::from(ExportBufferError::NoUnderlyingStorage).is_none());
    assert!(Option::<RenderingReason>::from(ExportBufferError::Unsupported).is_none());
}

#[test]
fn a_plane_keeps_its_id_while_the_element_on_it_is_the_same() {
    let mut ids = no_ids();
    let element = Id::new();

    let first = ids.plane_id_for_element_id(&plane(3), &element);
    let again = ids.plane_id_for_element_id(&plane(3), &element);

    assert_eq!(first, again);
    assert_eq!(ids.plane_ids.len(), 1);
}

#[test]
fn a_plane_gets_a_new_id_when_another_element_is_put_on_it() {
    let mut ids = no_ids();
    let first = ids.plane_id_for_element_id(&plane(3), &Id::new());

    let other = ids.plane_id_for_element_id(&plane(3), &Id::new());

    assert_ne!(first, other);
    assert_eq!(ids.plane_ids.len(), 1, "the plane is still one");
}

#[test]
fn two_planes_have_two_ids_even_for_the_same_element() {
    let mut ids = no_ids();
    let element = Id::new();

    let one = ids.plane_id_for_element_id(&plane(3), &element);
    let two = ids.plane_id_for_element_id(&plane(4), &element);

    assert_ne!(one, two);
    assert_eq!(ids.plane_ids.len(), 2);
}

#[test]
fn an_id_is_known_while_its_plane_is_and_a_removed_plane_takes_only_its_own() {
    let mut ids = no_ids();
    let one = ids.plane_id_for_element_id(&plane(3), &Id::new());
    let two = ids.plane_id_for_element_id(&plane(4), &Id::new());
    assert!(ids.contains_plane_id(&one) && ids.contains_plane_id(&two));
    assert!(!ids.contains_plane_id(&Id::new()));

    ids.remove_plane(&plane(3));

    assert!(!ids.contains_plane_id(&one));
    assert!(ids.contains_plane_id(&two));
    ids.remove_plane(&plane(9));
    assert_eq!(ids.plane_ids.len(), 1);
}
