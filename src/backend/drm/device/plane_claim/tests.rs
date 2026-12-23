// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;

fn plane(id: u32) -> drm::control::plane::Handle {
    drm::control::from_u32(id).expect("a handle is not zero")
}

fn crtc(id: u32) -> drm::control::crtc::Handle {
    drm::control::from_u32(id).expect("a handle is not zero")
}

#[test]
fn a_plane_that_is_free_is_claimed_for_the_crtc_that_asks() {
    let storage = PlaneClaimStorage::default();

    let claim = storage.claim(plane(1), crtc(10)).expect("a free plane");

    assert_eq!((claim.plane(), claim.crtc()), (plane(1), crtc(10)));
}

#[test]
fn a_plane_claimed_is_given_again_to_the_same_crtc_and_refused_to_another() {
    let storage = PlaneClaimStorage::default();
    let first = storage.claim(plane(1), crtc(10)).unwrap();

    let again = storage.claim(plane(1), crtc(10)).expect("the same crtc");
    let other = storage.claim(plane(1), crtc(11));

    assert!(Arc::ptr_eq(&first.claim, &again.claim), "it is the same claim");
    assert!(other.is_none());
}

#[test]
fn two_planes_are_claimed_apart() {
    let storage = PlaneClaimStorage::default();

    let one = storage.claim(plane(1), crtc(10));
    let two = storage.claim(plane(2), crtc(11));

    assert!(one.is_some() && two.is_some());
}

#[test]
fn a_plane_is_free_again_when_the_last_claim_of_it_is_dropped() {
    let storage = PlaneClaimStorage::default();
    let first = storage.claim(plane(1), crtc(10)).unwrap();
    let copy = first.clone();

    drop(first);
    assert!(
        storage.claim(plane(1), crtc(11)).is_none(),
        "a copy of the claim is alive"
    );
    drop(copy);

    let other = storage.claim(plane(1), crtc(11));
    assert_eq!(other.map(|claim| claim.crtc()), Some(crtc(11)));
}

#[test]
fn a_weak_claim_upgrades_while_a_claim_is_alive_and_not_after() {
    let storage = PlaneClaimStorage::default();
    let claim = storage.claim(plane(1), crtc(10)).unwrap();
    let weak = claim.downgrade();

    assert_eq!(weak.upgrade().map(|claim| claim.plane()), Some(plane(1)));
    drop(claim);

    assert!(weak.upgrade().is_none());
}
