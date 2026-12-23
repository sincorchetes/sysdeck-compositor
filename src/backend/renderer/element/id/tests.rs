// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! What makes two ids the same: their identity, their namespace, and their hash
//!
//! The id of a surface is the one of its Wayland resource, and any other is a number that the generator gives
//! and takes back when the last copy of the id goes.

use std::hash::{DefaultHasher, Hash, Hasher};

use super::*;

fn hash_of(value: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// The number the generator gave to an id that is not of a Wayland resource
fn number_of(id: &Id) -> usize {
    let InnerId::External(external) = &id.inner else {
        panic!("this id was made with Id::new");
    };
    external.0
}

#[test]
fn an_id_is_the_same_as_itself_and_its_clones_and_as_no_other() {
    let id = Id::new();
    let other = Id::new();

    assert_eq!(id, id.clone());
    assert_ne!(id, other);
    assert_ne!(other, id);
}

#[test]
fn a_namespace_makes_the_same_id_another_one_and_taking_it_off_gives_the_first_back() {
    let id = Id::new();

    assert_ne!(id, id.namespaced(1));
    assert_eq!(id.namespaced(1), id.namespaced(1));
    assert_ne!(id.namespaced(1), id.namespaced(2));
    assert_eq!(id.namespaced(1).unnamespaced(), id);
    assert_eq!(id.unnamespaced(), id);
    assert_ne!(
        Id::new().namespaced(1),
        id.namespaced(1),
        "the same namespace of another id"
    );
}

#[test]
fn the_hash_of_an_id_follows_what_makes_it_the_same() {
    let id = Id::new();
    let other = Id::new();

    assert_eq!(hash_of(&id), hash_of(&id.clone()));
    assert_ne!(hash_of(&id), hash_of(&other));
    assert_ne!(hash_of(&id), hash_of(&id.namespaced(1)));
    assert_eq!(hash_of(&id.namespaced(1)), hash_of(&id.namespaced(1)));
}

#[test]
fn a_weak_id_is_the_same_as_the_weak_id_of_the_same_id_and_the_namespace_counts() {
    let id = Id::new();
    let other = Id::new();

    assert_eq!(id.downgrade(), id.downgrade());
    assert_ne!(id.downgrade(), other.downgrade());
    assert_ne!(id.downgrade(), id.namespaced(1).downgrade());
    assert_eq!(id.namespaced(1).downgrade(), id.namespaced(1).downgrade());
}

#[test]
fn an_id_is_the_same_as_its_weak_id_and_not_as_the_weak_id_of_another() {
    let id = Id::new();
    let other = Id::new();

    assert!(id == id.downgrade());
    assert!(id != other.downgrade());
    assert!(id != id.namespaced(1).downgrade());
}

#[test]
fn the_hash_of_a_weak_id_is_the_one_of_its_id_so_that_they_find_each_other() {
    let id = Id::new();
    let other = Id::new();

    assert_eq!(hash_of(&id.downgrade()), hash_of(&id));
    assert_ne!(hash_of(&id.downgrade()), hash_of(&other.downgrade()));
    assert_eq!(hash_of(&id.namespaced(3).downgrade()), hash_of(&id.namespaced(3)));
    assert_ne!(hash_of(&id.namespaced(3).downgrade()), hash_of(&id.downgrade()));
}

#[test]
fn a_weak_id_gives_the_id_back_while_one_is_left_and_nothing_after() {
    let id = Id::new();
    let namespaced = id.namespaced(5);
    let weak = id.downgrade();
    let weak_namespaced = namespaced.downgrade();

    assert_eq!(weak.upgrade(), Some(id.clone()));
    assert_eq!(weak_namespaced.upgrade(), Some(namespaced.clone()));
    drop(namespaced);
    assert!(weak.upgrade().is_some(), "a copy with a namespace is a copy");
    drop(id);

    assert!(weak.upgrade().is_none());
    assert!(weak_namespaced.upgrade().is_none());
}

#[test]
fn the_number_of_an_id_is_given_back_to_the_generator_when_the_last_copy_goes() {
    let id = Id::new();
    let number = number_of(&id);
    let copy = id.namespaced(9);

    drop(id);
    drop(copy);

    // `remove` says if the number was still taken. The generator does not give a number again until it has gone
    // round, so nobody else took it in between: if it is still taken, the last copy did not give it back.
    assert!(
        !super::external_id::remove(number),
        "the number is still taken after the last copy went"
    );
}

#[test]
fn the_numbers_the_generator_gives_are_not_the_same_while_ids_are_alive() {
    let ids: Vec<Id> = (0..16).map(|_| Id::new()).collect();
    let mut numbers: Vec<usize> = ids.iter().map(number_of).collect();
    numbers.sort_unstable();
    numbers.dedup();

    assert_eq!(numbers.len(), ids.len());
}

#[cfg(feature = "wayland_frontend")]
mod of_a_resource {
    use wayland_server::protocol::wl_surface::WlSurface;

    use super::*;
    use crate::wayland::fuzz::client::FuzzClient;

    const CREATE_SURFACE: u16 = 0;

    fn two_surfaces() -> (FuzzClient, WlSurface, WlSurface) {
        let mut client = FuzzClient::new();
        let compositor = client.bind_global("wl_compositor");
        let first = client.make(compositor, CREATE_SURFACE, &[], &[]);
        let second = client.make(compositor, CREATE_SURFACE, &[], &[]);
        let (first, second) = (client.resource(first), client.resource(second));
        (client, first, second)
    }

    #[test]
    fn the_id_of_a_resource_is_always_the_same_and_the_id_of_another_resource_is_not() {
        let (_client, first, second) = two_surfaces();

        assert_eq!(Id::from(&first), Id::from_wayland_resource(&first));
        assert_ne!(Id::from(&first), Id::from(&second));
        assert_ne!(Id::from(&first), Id::new(), "a number is not a resource");
        assert_ne!(Id::new(), Id::from(&first));
    }

    #[test]
    fn the_namespace_and_the_hash_of_the_id_of_a_resource_work_as_those_of_any_other() {
        let (_client, first, second) = two_surfaces();
        let id = Id::from(&first);

        assert_ne!(id, id.namespaced(1));
        assert_eq!(id.namespaced(1).unnamespaced(), id);
        assert_eq!(hash_of(&id), hash_of(&Id::from(&first)));
        assert_ne!(hash_of(&id), hash_of(&Id::from(&second)));
        assert_ne!(hash_of(&id), hash_of(&id.namespaced(1)));
    }

    #[test]
    fn the_weak_id_of_a_resource_is_the_same_as_that_of_the_same_resource_only() {
        let (_client, first, second) = two_surfaces();
        let id = Id::from(&first);

        assert_eq!(id.downgrade(), Id::from(&first).downgrade());
        assert_ne!(id.downgrade(), Id::from(&second).downgrade());
        assert_ne!(
            id.downgrade(),
            Id::new().downgrade(),
            "a number is not a resource"
        );
        assert_ne!(Id::new().downgrade(), id.downgrade());
        assert!(id == id.downgrade());
        assert!(id != Id::from(&second).downgrade());
        assert_eq!(hash_of(&id.downgrade()), hash_of(&id));
        assert_ne!(hash_of(&id.downgrade()), hash_of(&Id::from(&second).downgrade()));
    }

    #[test]
    fn the_weak_id_of_a_resource_gives_its_id_back_with_its_namespace() {
        let (_client, first, _second) = two_surfaces();
        let id = Id::from(&first).namespaced(4);

        assert_eq!(id.downgrade().upgrade(), Some(id));
    }
}
