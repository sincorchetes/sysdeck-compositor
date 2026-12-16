// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of the client space and of the equality and the old constructors of the geometry types

use super::{Client, Logical, Point, Rectangle, Size};

type P = Point<i32, Logical>;
type S = Size<i32, Logical>;
type R = Rectangle<i32, Logical>;

#[test]
fn a_logical_value_goes_to_the_client_space_and_back() {
    let point = P::new(3, 4);
    let client = point.to_client(2);
    assert_eq!((client.x, client.y), (6, 8));
    assert_eq!(client.to_logical(2), point);

    let size = S::new(3, 4);
    let client = size.to_client((2, 3));
    assert_eq!((client.w, client.h), (6, 12));
    assert_eq!(client.to_logical((2, 3)), size);

    let rect = Rectangle::<i32, Client>::new((6, 8).into(), (10, 20).into());
    assert_eq!(rect.to_logical(2), R::new((3, 4).into(), (5, 10).into()));
}

#[test]
fn the_precise_conversion_to_the_client_space_rounds() {
    let client: Point<i32, Client> = P::new(3, 5).to_client_precise_round(1.5);
    assert_eq!((client.x, client.y), (5, 8));
}

#[test]
fn points_sizes_and_rectangles_are_equal_only_when_every_part_is() {
    assert_ne!(P::new(1, 2), P::new(9, 2));
    assert_ne!(P::new(1, 2), P::new(1, 9));
    assert_ne!(S::new(1, 2), S::new(9, 2));
    assert_ne!(S::new(1, 2), S::new(1, 9));

    let rect = R::new((1, 2).into(), (3, 4).into());
    assert_ne!(rect, R::new((9, 2).into(), (3, 4).into()));
    assert_ne!(rect, R::new((1, 9).into(), (3, 4).into()));
    assert_ne!(rect, R::new((1, 2).into(), (9, 4).into()));
    assert_ne!(rect, R::new((1, 2).into(), (3, 9).into()));
    assert_eq!(rect, R::new((1, 2).into(), (3, 4).into()));
}

#[test]
#[allow(deprecated)]
fn the_deprecated_constructors_still_build_the_same_rectangles() {
    assert_eq!(
        R::from_loc_and_size((1, 2), (3, 4)),
        R::new((1, 2).into(), (3, 4).into())
    );
    assert_eq!(
        R::from_extemities((1, 2), (4, 6)),
        R::from_extremities((1, 2), (4, 6))
    );
}
