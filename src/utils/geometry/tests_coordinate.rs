// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Tests of the numeric types that geometry is made of

use std::num::Saturating;

use super::Coordinate;

#[test]
fn min_and_max_of_equal_floats_return_the_other_operand() {
    // 0.0 and -0.0 are equal but tell which operand was returned by their sign
    assert!(Coordinate::min(0.0f64, -0.0).is_sign_negative());
    assert!(Coordinate::max(0.0f64, -0.0).is_sign_negative());
    assert!(Coordinate::min(-0.0f32, 0.0).is_sign_positive());
    assert!(Coordinate::max(-0.0f32, 0.0).is_sign_positive());
}

#[test]
fn min_and_max_pick_the_smaller_and_the_larger() {
    assert_eq!(Coordinate::min(3i32, 5), 3);
    assert_eq!(Coordinate::min(5i32, 3), 3);
    assert_eq!(Coordinate::max(3i32, 5), 5);
    assert_eq!(Coordinate::max(5i32, 3), 5);
    assert_eq!(Coordinate::min(-3i8, 2), -3);
    assert_eq!(Coordinate::max(1.5f64, -2.5), 1.5);
}

#[test]
fn zero_is_the_additive_identity_of_every_type() {
    assert_eq!(<u8 as Coordinate>::ZERO, 0);
    assert_eq!(<u128 as Coordinate>::ZERO, 0);
    assert_eq!(<i16 as Coordinate>::ZERO, 0);
    assert_eq!(<i64 as Coordinate>::ZERO, 0);
    assert_eq!(<Saturating<i32> as Coordinate>::ZERO, Saturating(0));
    assert_eq!(<f32 as Coordinate>::ZERO, 0.0);
    assert_eq!(<f64 as Coordinate>::ZERO, 0.0);
}

#[test]
fn integer_operations_saturate_at_the_bounds() {
    assert_eq!(Coordinate::saturating_add(u8::MAX, 1), u8::MAX);
    assert_eq!(Coordinate::saturating_sub(0u8, 1), 0);
    assert_eq!(Coordinate::saturating_mul(200u8, 2), u8::MAX);
    assert_eq!(Coordinate::saturating_add(i8::MAX, 1), i8::MAX);
    assert_eq!(Coordinate::saturating_sub(i8::MIN, 1), i8::MIN);
    assert_eq!(Coordinate::saturating_mul(i8::MIN, 2), i8::MIN);
    assert_eq!(Coordinate::saturating_mul(i8::MIN, -2), i8::MAX);
    assert_eq!(Coordinate::upscale(i32::MAX, 2), i32::MAX);
    assert_eq!(Coordinate::upscale(-4i32, 3), -12);
    assert_eq!(Coordinate::saturating_add(i128::MAX, 1), i128::MAX);
}

#[test]
fn saturating_wrappers_saturate_too() {
    let max = Saturating(i32::MAX);
    assert_eq!(Coordinate::saturating_add(max, Saturating(1)), max);
    assert_eq!(
        Coordinate::saturating_sub(Saturating(i32::MIN), Saturating(1)),
        Saturating(i32::MIN)
    );
    assert_eq!(Coordinate::saturating_mul(max, Saturating(2)), max);
    assert_eq!(Coordinate::upscale(max, Saturating(2)), max);
    assert_eq!(Coordinate::downscale(Saturating(9), Saturating(2)), Saturating(4));
    assert_eq!(Coordinate::abs(Saturating(-5)), Saturating(5));
    assert!(Coordinate::non_negative(Saturating(0)));
    assert!(!Coordinate::non_negative(Saturating(-1)));
    assert_eq!(Coordinate::to_f64(Saturating(-3i16)), -3.0);
    assert_eq!(
        <Saturating<i8> as Coordinate>::from_f64(1000.0),
        Saturating(i8::MAX)
    );
}

#[test]
fn floating_point_operations_do_not_saturate() {
    assert_eq!(Coordinate::saturating_add(1.5f64, 2.0), 3.5);
    assert_eq!(Coordinate::saturating_sub(1.5f64, 2.0), -0.5);
    assert_eq!(Coordinate::saturating_mul(1.5f32, 2.0), 3.0);
    assert_eq!(Coordinate::upscale(1.5f64, 4.0), 6.0);
    assert_eq!(Coordinate::downscale(1.5f64, 0.5), 3.0);
    assert!(Coordinate::downscale(1.0f64, 0.0).is_infinite());
}

#[test]
fn from_f64_saturates_instead_of_wrapping() {
    assert_eq!(<u8 as Coordinate>::from_f64(-5.0), 0);
    assert_eq!(<u8 as Coordinate>::from_f64(300.0), u8::MAX);
    assert_eq!(<i8 as Coordinate>::from_f64(-300.0), i8::MIN);
    assert_eq!(<i32 as Coordinate>::from_f64(f64::NAN), 0);
    assert_eq!(<i32 as Coordinate>::from_f64(f64::INFINITY), i32::MAX);
    assert_eq!(<i32 as Coordinate>::from_f64(2.9), 2);
    assert_eq!(<f32 as Coordinate>::from_f64(0.5), 0.5);
}

#[test]
fn to_f64_is_exact_for_small_values() {
    assert_eq!(Coordinate::to_f64(7u8), 7.0);
    assert_eq!(Coordinate::to_f64(-7i64), -7.0);
    assert_eq!(Coordinate::to_f64(0.25f32), 0.25);
}

#[test]
fn sign_and_absolute_value_of_every_kind_of_number() {
    assert!(Coordinate::non_negative(0u32));
    assert!(Coordinate::non_negative(0i32));
    assert!(!Coordinate::non_negative(-1i32));
    assert!(Coordinate::non_negative(0.0f64));
    assert!(!Coordinate::non_negative(-0.5f64));
    assert_eq!(Coordinate::abs(9u16), 9);
    assert_eq!(Coordinate::abs(-9i16), 9);
    assert_eq!(Coordinate::abs(-0.5f32), 0.5);
}

#[test]
fn downscale_of_an_integer_truncates_towards_zero() {
    assert_eq!(Coordinate::downscale(7u8, 2), 3);
    assert_eq!(Coordinate::downscale(-7i8, 2), -3);
    assert_eq!(Coordinate::downscale(i64::MIN, -1), i64::MAX);
    assert_eq!(Coordinate::downscale(5i16, 0), i16::MAX);
    assert_eq!(Coordinate::downscale(-5i16, 0), i16::MIN);
}

#[test]
fn downscale_of_a_saturating_integer_by_zero_saturates() {
    assert_eq!(
        Coordinate::downscale(Saturating(7i32), Saturating(0)),
        Saturating(i32::MAX)
    );
}

#[test]
fn the_absolute_value_of_the_minimum_saturates() {
    assert_eq!(Coordinate::abs(i32::MIN), i32::MAX);
}

#[test]
fn a_saturating_integer_keeps_the_rules_of_the_plain_one_for_downscale_and_abs() {
    assert_eq!(
        Coordinate::downscale(Saturating(-7i32), Saturating(0)),
        Saturating(i32::MIN)
    );
    assert_eq!(
        Coordinate::downscale(Saturating(i64::MIN), Saturating(-1)),
        Saturating(i64::MAX)
    );
    assert_eq!(Coordinate::abs(Saturating(i8::MIN)), Saturating(i8::MAX));
    assert_eq!(Coordinate::abs(Saturating(-5i16)), Saturating(5));
}

#[test]
fn the_absolute_value_of_a_point_at_the_minimum_does_not_overflow() {
    use super::{Logical, Point};

    let size = Point::<i32, Logical>::new(i32::MIN, -3).to_size_abs();

    assert_eq!((size.w, size.h), (i32::MAX, 3));
}
