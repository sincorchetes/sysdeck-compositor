// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Unit tests of the atomic surface

use super::*;

use crate::{
    backend::drm::surface::atomic::to_fixed,
    utils::{Physical, Rectangle},
};

use super::AtomicDrmSurface;

fn is_send<S: Send>() {}

#[test]
fn surface_is_send() {
    is_send::<AtomicDrmSurface>();
}

#[test]
fn test_fixed_point() {
    let geometry: Rectangle<f64, Physical> = Rectangle::from_size((1920.0, 1080.0).into());
    let fixed = to_fixed(geometry.size.w) as u64;
    assert_eq!(125829120, fixed);
}

#[test]
fn test_fractional_fixed_point() {
    let geometry: Rectangle<f64, Physical> = Rectangle::from_size((1920.1, 1080.0).into());
    let fixed = to_fixed(geometry.size.w) as u64;
    assert_eq!(125835674, fixed);
}
