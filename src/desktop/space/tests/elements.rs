// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Stacking: mapping, raising, lowering, relocating and unmapping the elements of a space

use super::*;

/// A space with three elements of the same z index mapped in the order a, b, c
fn three() -> (Space<Item>, [Item; 3]) {
    let items = [
        Item::new("a", 10, 10),
        Item::new("b", 10, 10),
        Item::new("c", 10, 10),
    ];
    let mut space = Space::default();
    for item in &items {
        space.map_element(item.clone(), (0, 0), false);
    }
    (space, items)
}

#[test]
fn a_space_is_the_same_as_itself_and_not_as_another() {
    let (first, second) = (Space::<Item>::default(), Space::<Item>::default());

    assert_eq!(first, first);
    assert_ne!(first, second);
    assert_ne!(first.id(), second.id());
}

#[test]
fn an_element_that_is_mapped_goes_on_top_and_mapping_it_again_moves_it_to_the_top() {
    let (mut space, [a, ..]) = three();
    assert_eq!(order(&space), ["a", "b", "c"]);

    space.map_element(a.clone(), (5, 6), false);

    assert_eq!(order(&space), ["b", "c", "a"]);
    assert_eq!(space.element_location(&a), Some((5, 6).into()));
}

#[test]
fn an_element_keeps_the_outputs_it_was_on_when_it_is_mapped_again() {
    let (mut space, [a, ..]) = three();
    let output = output("out");
    space.map_output(&output, (0, 0));
    space.refresh();
    assert_eq!(space.outputs_for_element(&a).len(), 1);

    space.map_element(a.clone(), (5, 6), false);

    assert_eq!(space.outputs_for_element(&a).len(), 1);
}

#[test]
fn the_element_that_is_mapped_active_is_activated_and_the_others_are_not() {
    let items = [Item::new("a", 10, 10), Item::new("b", 10, 10)];
    let mut space = Space::default();
    space.map_element(items[0].clone(), (0, 0), true);
    assert_eq!(items[0].calls(), ["activate true"]);

    space.map_element(items[1].clone(), (0, 0), true);

    assert_eq!(items[0].calls(), ["activate false"]);
    assert_eq!(items[1].calls(), ["activate true"]);
}

#[test]
fn an_element_that_is_not_activated_is_left_as_it_was() {
    let (_space, items) = three();

    assert!(items.iter().all(|item| item.calls().is_empty()));
}

#[test]
fn an_element_mapped_above_another_goes_right_above_it() {
    let (mut space, [_, b, _]) = three();
    let d = Item::new("d", 10, 10);

    space.map_element_above(d, (1, 2), &b, false);

    assert_eq!(order(&space), ["a", "b", "d", "c"]);
}

#[test]
fn an_element_that_was_mapped_below_another_goes_to_where_that_was_and_one_above_goes_above_it() {
    let (mut space, [a, b, c]) = three();

    space.map_element_above(a.clone(), (7, 8), &c, false);
    assert_eq!(order(&space), ["b", "c", "a"]);
    assert_eq!(space.element_location(&a), Some((7, 8).into()));

    space.map_element_above(a, (7, 8), &b, false);
    assert_eq!(order(&space), ["b", "a", "c"]);
    let _ = (b, c);
}

#[test]
fn an_element_mapped_or_raised_above_itself_stays_where_it_is() {
    let (mut space, [_, b, _]) = three();

    space.map_element_above(b.clone(), (4, 5), &b, false);
    assert_eq!(order(&space), ["a", "b", "c"]);
    assert_eq!(space.element_location(&b), Some((4, 5).into()));

    space.raise_element_above(&b, &b, false);
    assert_eq!(order(&space), ["a", "b", "c"]);
}

#[test]
fn an_element_mapped_above_one_that_is_not_mapped_is_not_mapped() {
    let (mut space, _) = three();

    space.map_element_above(Item::new("d", 10, 10), (0, 0), &Item::new("x", 10, 10), false);

    assert_eq!(order(&space), ["a", "b", "c"]);
}

#[test]
fn the_activation_goes_to_the_element_mapped_above_another() {
    let (mut space, [_, b, _]) = three();
    let d = Item::new("d", 10, 10);

    space.map_element_above(d.clone(), (0, 0), &b, true);

    assert_eq!(d.calls(), ["activate true"]);
    assert_eq!(b.calls(), ["activate false"]);
}

#[test]
fn elements_are_kept_in_the_order_of_their_z_index_and_then_of_their_stacking() {
    let top = Item::shaped("top", rect(0, 0, 10, 10), rect(0, 0, 10, 10), 60);
    let low = Item::shaped("low", rect(0, 0, 10, 10), rect(0, 0, 10, 10), 20);
    let middle = Item::shaped("middle", rect(0, 0, 10, 10), rect(0, 0, 10, 10), 30);
    let mut space = Space::default();

    space.map_element(top.clone(), (0, 0), false);
    space.map_element(low, (0, 0), false);
    space.map_element(middle, (0, 0), false);
    assert_eq!(order(&space), ["low", "middle", "top"]);

    space.raise_element(&Item(Rc::clone(&top.0)), false);
    assert_eq!(
        order(&space),
        ["low", "middle", "top"],
        "it cannot go over the higher ones"
    );
}

#[test]
fn an_element_is_raised_to_the_top_and_one_that_is_not_mapped_is_left_alone() {
    let (mut space, [a, ..]) = three();

    space.raise_element(&a, false);
    assert_eq!(order(&space), ["b", "c", "a"]);

    space.raise_element(&Item::new("x", 10, 10), false);
    assert_eq!(order(&space), ["b", "c", "a"]);
}

#[test]
fn raising_an_element_can_activate_it() {
    let (mut space, [a, b, c]) = three();

    space.raise_element(&a, true);

    assert_eq!(a.calls(), ["activate true"]);
    assert_eq!(b.calls(), ["activate false"]);
    assert_eq!(c.calls(), ["activate false"]);
}

#[test]
fn an_element_raised_above_another_goes_right_above_it_from_below_and_from_above() {
    let d = Item::new("d", 10, 10);
    let (mut space, [a, b, c]) = three();
    space.map_element(d.clone(), (0, 0), false);

    space.raise_element_above(&a, &c, false);
    assert_eq!(order(&space), ["b", "c", "a", "d"]);

    space.raise_element_above(&d, &b, false);
    assert_eq!(order(&space), ["b", "d", "c", "a"]);

    space.raise_element_above(&d, &a, false);
    assert_eq!(order(&space), ["b", "c", "a", "d"]);
}

#[test]
fn raising_above_an_element_that_is_not_mapped_or_one_that_is_not_mapped_does_nothing() {
    let (mut space, [a, ..]) = three();
    let stranger = Item::new("x", 10, 10);

    space.raise_element_above(&a, &stranger, false);
    space.raise_element_above(&stranger, &a, false);

    assert_eq!(order(&space), ["a", "b", "c"]);
}

#[test]
fn raising_above_another_can_activate_the_element() {
    let (mut space, [a, b, c]) = three();

    space.raise_element_above(&a, &c, true);

    assert_eq!(a.calls(), ["activate true"]);
    assert_eq!(b.calls(), ["activate false"]);
    assert_eq!(c.calls(), ["activate false"]);
}

#[test]
fn an_element_is_lowered_to_the_bottom_and_one_that_is_not_mapped_is_left_alone() {
    let (mut space, [_, _, c]) = three();

    space.lower_element(&c);
    assert_eq!(order(&space), ["c", "a", "b"]);
    assert!(c.calls().is_empty(), "lowering does not activate");

    space.lower_element(&Item::new("x", 10, 10));
    assert_eq!(order(&space), ["c", "a", "b"]);
}

#[test]
fn an_element_that_is_relocated_changes_its_place_and_nothing_else() {
    let (mut space, [a, b, _]) = three();
    space.map_element(a.clone(), (1, 1), true);
    a.calls();
    b.calls();

    space.relocate_element(&b, (30, 40));
    space.relocate_element(&Item::new("x", 10, 10), (9, 9));

    assert_eq!(space.element_location(&b), Some((30, 40).into()));
    assert_eq!(space.element_location(&a), Some((1, 1).into()));
    assert_eq!(order(&space), ["b", "c", "a"]);
    assert!(a.calls().is_empty() && b.calls().is_empty());
}

#[test]
fn an_element_that_is_unmapped_is_gone_and_told_it_left_the_outputs_it_was_on() {
    let (mut space, [_, b, _]) = three();
    let output = output("out");
    space.map_output(&output, (0, 0));
    space.refresh();
    b.calls();

    space.unmap_elem(&b);

    assert_eq!(order(&space), ["a", "c"]);
    assert_eq!(b.calls(), ["leave out"]);
    assert_eq!(space.element_location(&b), None);

    space.unmap_elem(&b);
    assert_eq!(order(&space), ["a", "c"]);
}
