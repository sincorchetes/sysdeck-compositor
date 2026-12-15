// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The trait of the numbers that geometry types are made of

use std::fmt;
use std::ops::{Add, Sub};

/// Trait for types serving as a coordinate for other geometry utils
pub trait Coordinate:
    Sized + Add<Self, Output = Self> + Sub<Self, Output = Self> + PartialOrd + Default + Copy + fmt::Debug
{
    /// A Coordinate that is 0
    const ZERO: Self;
    /// Downscale the coordinate
    #[must_use = "this returns the result of the operation, without modifying the original"]
    fn downscale(self, scale: Self) -> Self;
    /// Upscale the coordinate
    #[must_use = "this returns the result of the operation, without modifying the original"]
    fn upscale(self, scale: Self) -> Self;
    /// Convert the coordinate to a f64
    #[must_use = "this returns the result of the operation, without modifying the original"]
    fn to_f64(self) -> f64;
    /// Convert to this coordinate from a f64
    fn from_f64(v: f64) -> Self;
    /// Compare and return the smaller one
    #[must_use = "this returns the result of the operation, without modifying the original"]
    fn min(self, other: Self) -> Self {
        if self < other { self } else { other }
    }
    /// Compare and return the larger one
    #[must_use = "this returns the result of the operation, without modifying the original"]
    fn max(self, other: Self) -> Self {
        if self > other { self } else { other }
    }
    /// Test if the coordinate is not negative
    fn non_negative(self) -> bool;
    /// Returns the absolute value of this coordinate
    #[must_use = "this returns the result of the operation, without modifying the original"]
    fn abs(self) -> Self;

    /// Saturating integer addition. Computes self + other, saturating at the numeric bounds instead of overflowing.
    #[must_use = "this returns the result of the operation, without modifying the original"]
    fn saturating_add(self, other: Self) -> Self;
    /// Saturating integer subtraction. Computes self - other, saturating at the numeric bounds instead of overflowing.
    #[must_use = "this returns the result of the operation, without modifying the original"]
    fn saturating_sub(self, other: Self) -> Self;
    /// Saturating integer multiplication. Computes self * other, saturating at the numeric bounds instead of overflowing.
    #[must_use = "this returns the result of the operation, without modifying the original"]
    fn saturating_mul(self, other: Self) -> Self;
}
