// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tracking popups: where they are, who they belong to, how they are dismissed and how they go

use super::*;

const NOT_THE_TOPMOST_POPUP: u32 = 2;

fn listed(menus: &Menus) -> Vec<(PopupKind, Point<i32, Logical>)> {
    PopupManager::popups_for_surface(&menus.root()).collect()
}

#[test]
fn a_popup_that_was_mapped_is_listed_with_its_place_and_found_by_its_surface() {
    let mut menus = Menus::new();
    let (window, kind) = menus.menu();
    menus.map(window, &kind, (7, 9));

    assert_eq!(listed(&menus), vec![(kind.clone(), (7, 9).into())]);
    assert_eq!(menus.manager.find_popup(&menus.surface_of(window)), Some(kind));
    assert_eq!(
        PopupManager::popups_for_surface(&menus.surface_of(window)).count(),
        0
    );
}

#[test]
fn nested_popups_are_listed_newest_first_each_at_the_sum_of_its_parents() {
    let mut menus = Menus::new();
    let (first, first_kind) = menus.menu();
    menus.map(first, &first_kind, (7, 9));
    let (second, second_kind) = menus.menu_of(first.xdg_surface);
    menus.map(second, &second_kind, (100, 200));
    let (sibling, sibling_kind) = menus.menu();
    menus.map(sibling, &sibling_kind, (3, 4));

    assert_eq!(
        listed(&menus),
        vec![
            (sibling_kind, (3, 4).into()),
            (second_kind, (107, 209).into()),
            (first_kind, (7, 9).into()),
        ]
    );
}

#[test]
fn the_place_of_a_popup_in_its_toplevel_is_the_sum_of_the_places_of_the_popups_above_it() {
    let mut menus = Menus::new();
    let (first, first_kind) = menus.menu();
    menus.map(first, &first_kind, (7, 9));
    let (second, second_kind) = menus.menu_of(first.xdg_surface);
    menus.map(second, &second_kind, (100, 200));
    let (third, third_kind) = menus.menu_of(second.xdg_surface);
    menus.map(third, &third_kind, (1000, 2000));

    assert_eq!(get_popup_toplevel_coords(&first_kind), (0, 0).into());
    assert_eq!(get_popup_toplevel_coords(&second_kind), (7, 9).into());
    assert_eq!(get_popup_toplevel_coords(&third_kind), (107, 209).into());
    assert_eq!(
        find_popup_root_surface(&third_kind).ok(),
        Some(menus.root()),
        "the root is the toplevel at the end of the chain"
    );
}

#[test]
fn a_popup_without_a_parent_waits_to_be_mapped_and_is_found_while_it_lives() {
    let mut menus = Menus::new();
    let (window, kind) = menus.orphan();
    let surface = menus.surface_of(window);

    assert_eq!(menus.manager.find_popup(&surface), Some(kind.clone()));
    assert_eq!(menus.manager.kept().0, 1);
    assert!(listed(&menus).is_empty());

    let root = menus.root();
    menus.adopt(window, &root);
    menus.manager.commit(&surface);

    assert!((menus.manager.kept().0 == 0));
    assert_eq!(listed(&menus).len(), 1);
    assert_eq!(menus.manager.find_popup(&surface), Some(kind));
}

#[test]
fn a_commit_of_a_surface_that_is_not_a_popup_changes_nothing() {
    let mut menus = Menus::new();
    let (_window, _kind) = menus.orphan();
    let root = menus.root();

    menus.manager.commit(&root);

    assert_eq!(menus.manager.kept().0, 1);
}

#[test]
fn a_popup_that_was_destroyed_is_no_longer_found_and_is_forgotten_by_the_cleanup() {
    let mut menus = Menus::new();
    let (orphan, _) = menus.orphan();
    let orphan_surface = menus.surface_of(orphan);
    let (window, kind) = menus.menu();
    menus.map(window, &kind, (7, 9));
    menus.destroy(orphan);
    menus.destroy(window);
    menus.shell.client.messages();

    assert!(menus.manager.find_popup(&orphan_surface).is_none());
    assert!(listed(&menus).is_empty());
    menus.manager.cleanup();
    assert!((menus.manager.kept().0 == 0));
    assert!((menus.manager.kept().1 == 0));
}

#[test]
fn a_tree_with_a_popup_left_stays_after_the_cleanup() {
    let mut menus = Menus::new();
    let (first, first_kind) = menus.menu();
    menus.map(first, &first_kind, (7, 9));
    let (second, second_kind) = menus.menu();
    menus.map(second, &second_kind, (3, 4));
    menus.destroy(first);
    menus.shell.client.messages();

    menus.manager.cleanup();

    assert_eq!(menus.manager.kept().1, 1);
    assert_eq!(menus.shell.client.protocol_error(), None);
    assert_eq!(listed(&menus), vec![(second_kind, (3, 4).into())]);
}

#[test]
fn a_popup_that_is_dismissed_is_told_so_and_leaves_the_list_with_those_on_top_of_it() {
    let mut menus = Menus::new();
    let (first, first_kind) = menus.menu();
    menus.map(first, &first_kind, (7, 9));
    let (second, second_kind) = menus.menu_of(first.xdg_surface);
    menus.map(second, &second_kind, (100, 200));
    let (sibling, sibling_kind) = menus.menu();
    menus.map(sibling, &sibling_kind, (3, 4));
    menus.shell.client.messages();

    assert!(PopupManager::dismiss_popup(&menus.root(), &first_kind).is_ok());

    let messages = menus.shell.client.messages();
    let done = |window: PopupWindow| crate::wayland::wire::events_in(&messages, window.popup);
    assert_eq!(
        done(second),
        vec![(POPUP_DONE, vec![])],
        "the child is told first"
    );
    assert_eq!(done(first), vec![(POPUP_DONE, vec![])]);
    assert_eq!(done(sibling), vec![], "a popup of another branch is left");
    assert_eq!(listed(&menus), vec![(sibling_kind, (3, 4).into())]);
}

#[test]
fn a_nested_popup_that_is_dismissed_leaves_its_parent_where_it_was() {
    let mut menus = Menus::new();
    let (first, first_kind) = menus.menu();
    menus.map(first, &first_kind, (7, 9));
    let (second, second_kind) = menus.menu_of(first.xdg_surface);
    menus.map(second, &second_kind, (100, 200));
    menus.shell.client.messages();

    assert!(PopupManager::dismiss_popup(&menus.root(), &second_kind).is_ok());

    assert_eq!(menus.events(second), vec![(POPUP_DONE, vec![])]);
    assert_eq!(menus.events(first), vec![]);
    assert_eq!(listed(&menus), vec![(first_kind, (7, 9).into())]);
}

#[test]
fn a_popup_cannot_be_dismissed_on_a_surface_that_is_gone() {
    let mut menus = Menus::new();
    let (window, kind) = menus.menu();
    menus.map(window, &kind, (7, 9));
    let root = menus.root();
    menus.shell.client.disconnect();

    assert!(PopupManager::dismiss_popup(&root, &kind).is_err());
}

#[test]
fn a_popup_that_is_destroyed_under_another_that_is_still_there_is_a_protocol_error() {
    let mut menus = Menus::new();
    let (first, first_kind) = menus.menu();
    menus.map(first, &first_kind, (7, 9));
    let (second, second_kind) = menus.menu_of(first.xdg_surface);
    menus.map(second, &second_kind, (100, 200));
    menus.destroy(first);
    menus.shell.client.messages();

    menus.manager.cleanup();

    let (_, code) = menus.shell.client.protocol_error().expect("an error");
    assert_eq!(code, NOT_THE_TOPMOST_POPUP);
}

#[test]
fn a_popup_of_another_branch_is_left_alone_when_a_popup_is_dismissed() {
    let mut menus = Menus::new();
    let (first, first_kind) = menus.menu();
    menus.map(first, &first_kind, (7, 9));
    let (second, second_kind) = menus.menu_of(first.xdg_surface);
    menus.map(second, &second_kind, (100, 200));
    let (sibling, sibling_kind) = menus.menu();
    menus.map(sibling, &sibling_kind, (3, 4));
    menus.shell.client.messages();

    assert!(PopupManager::dismiss_popup(&menus.root(), &sibling_kind).is_ok());

    let told = menus.events_of(&[sibling, first, second]);
    assert_eq!(told[0], vec![(POPUP_DONE, vec![])]);
    assert_eq!(told[1], vec![]);
    assert_eq!(told[2], vec![]);
    assert_eq!(
        listed(&menus),
        vec![(second_kind, (107, 209).into()), (first_kind, (7, 9).into())]
    );
}

#[test]
fn a_toplevel_that_gets_popups_again_after_it_lost_them_is_tracked_again() {
    let mut menus = Menus::new();
    let (first, first_kind) = menus.menu();
    menus.map(first, &first_kind, (7, 9));
    menus.destroy(first);
    menus.shell.client.messages();
    menus.manager.cleanup();
    assert_eq!(menus.manager.kept().1, 0);

    let (second, second_kind) = menus.menu();
    menus.map(second, &second_kind, (3, 4));

    assert_eq!(menus.manager.kept().1, 1);
    assert_eq!(listed(&menus), vec![(second_kind, (3, 4).into())]);
}

#[test]
fn the_geometry_a_client_sets_on_a_popup_is_the_geometry_of_it() {
    let mut menus = Menus::new();
    let (window, kind) = menus.menu();
    menus.map(window, &kind, (7, 9));
    assert_eq!(kind.geometry(), Rectangle::default());

    menus
        .shell
        .client
        .send(window.xdg_surface, SET_WINDOW_GEOMETRY, &[1, 2, 30, 20]);
    menus.shell.client.send(window.surface, SURFACE_COMMIT, &[]);
    menus.shell.client.messages();

    assert_eq!(kind.geometry(), Rectangle::new((1, 2).into(), (30, 20).into()));
}

#[test]
fn a_manager_can_be_printed_with_its_trees() {
    let mut menus = Menus::new();
    let (window, kind) = menus.menu();
    menus.map(window, &kind, (7, 9));

    let text = format!("{:?}", menus.manager);

    assert!(text.starts_with("PopupManager"), "{text}");
    assert!(text.contains("popup_trees"), "{text}");
}
