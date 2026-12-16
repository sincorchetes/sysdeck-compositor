// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Unit tests of the GLES renderer

use super::build_texture_mat;
use crate::utils::{Buffer, Physical, Rectangle, Size, Transform};
use glam::Vec3;

#[test]
fn texture_normal_double_size() {
    let src: Rectangle<f64, Buffer> = Rectangle::from_size((1000f64, 500f64).into());
    let dest: Rectangle<i32, Physical> = Rectangle::new((442, 144).into(), (500, 250).into());
    let texture_size: Size<i32, Buffer> = Size::from((1000, 500));
    let transform = Transform::Normal;

    let tex_mat = build_texture_mat(src, dest, texture_size, transform);

    let top_left = Vec3::new(0f32, 0f32, 1f32);
    let top_right = Vec3::new(dest.size.w as f32, 0f32, 1f32);
    let bottom_right = Vec3::new(dest.size.w as f32, dest.size.h as f32, 1f32);
    let bottom_left = Vec3::new(0f32, dest.size.h as f32, 1f32);

    assert_eq!(tex_mat * top_left, Vec3::new(0f32, 0f32, 1f32));
    assert_eq!(tex_mat * top_right, Vec3::new(1f32, 0f32, 1f32));
    assert_eq!(tex_mat * bottom_right, Vec3::new(1f32, 1f32, 1f32));
    assert_eq!(tex_mat * bottom_left, Vec3::new(0f32, 1f32, 1f32));
}

#[test]
fn texture_scaler_crop() {
    let src: Rectangle<f64, Buffer> = Rectangle::new((42.5f64, 50.5f64).into(), (110f64, 154f64).into());
    let dest: Rectangle<i32, Physical> = Rectangle::new((813, 214).into(), (55, 77).into());
    let texture_size: Size<i32, Buffer> = Size::from((842, 674));
    let transform = Transform::Normal;

    let tex_mat = build_texture_mat(src, dest, texture_size, transform);

    let top_left = Vec3::new(0f32, 0f32, 1f32);
    let top_right = Vec3::new(dest.size.w as f32, 0f32, 1f32);
    let bottom_right = Vec3::new(dest.size.w as f32, dest.size.h as f32, 1f32);
    let bottom_left = Vec3::new(0f32, dest.size.h as f32, 1f32);

    assert_eq!(tex_mat * top_left, Vec3::new(0.05047506f32, 0.07492582f32, 1f32));
    assert_eq!(tex_mat * top_right, Vec3::new(0.1811164f32, 0.07492582f32, 1f32));
    assert_eq!(
        tex_mat * bottom_right,
        Vec3::new(0.1811164f32, 0.30341247f32, 1f32)
    );
    assert_eq!(
        tex_mat * bottom_left,
        Vec3::new(0.05047506f32, 0.30341247f32, 1f32)
    );
}

#[test]
fn texture_normal() {
    let src: Rectangle<f64, Buffer> = Rectangle::from_size((500f64, 250f64).into());
    let dest: Rectangle<i32, Physical> = Rectangle::new((442, 144).into(), (500, 250).into());
    let texture_size: Size<i32, Buffer> = Size::from((500, 250));
    let transform = Transform::Normal;

    let tex_mat = build_texture_mat(src, dest, texture_size, transform);

    let top_left = Vec3::new(0f32, 0f32, 1f32);
    let top_right = Vec3::new(dest.size.w as f32, 0f32, 1f32);
    let bottom_right = Vec3::new(dest.size.w as f32, dest.size.h as f32, 1f32);
    let bottom_left = Vec3::new(0f32, dest.size.h as f32, 1f32);

    assert_eq!(tex_mat * top_left, Vec3::new(0f32, 0f32, 1f32));
    assert_eq!(tex_mat * top_right, Vec3::new(1f32, 0f32, 1f32));
    assert_eq!(tex_mat * bottom_right, Vec3::new(1f32, 1f32, 1f32));
    assert_eq!(tex_mat * bottom_left, Vec3::new(0f32, 1f32, 1f32));
}

#[test]
fn texture_flipped() {
    let src: Rectangle<f64, Buffer> = Rectangle::from_size((500f64, 250f64).into());
    let dest: Rectangle<i32, Physical> = Rectangle::new((442, 144).into(), (500, 250).into());
    let texture_size: Size<i32, Buffer> = Size::from((500, 250));
    let transform = Transform::Flipped;

    let tex_mat = build_texture_mat(src, dest, texture_size, transform);

    let top_left = Vec3::new(0f32, 0f32, 1f32);
    let top_right = Vec3::new(dest.size.w as f32, 0f32, 1f32);
    let bottom_right = Vec3::new(dest.size.w as f32, dest.size.h as f32, 1f32);
    let bottom_left = Vec3::new(0f32, dest.size.h as f32, 1f32);

    assert_eq!(tex_mat * top_left, Vec3::new(1f32, 0f32, 1f32));
    assert_eq!(tex_mat * top_right, Vec3::new(0f32, 0f32, 1f32));
    assert_eq!(tex_mat * bottom_right, Vec3::new(0f32, 1f32, 1f32));
    assert_eq!(tex_mat * bottom_left, Vec3::new(1f32, 1f32, 1f32));
}

#[test]
fn texture_90() {
    let src: Rectangle<f64, Buffer> = Rectangle::from_size((250f64, 500f64).into());
    let dest: Rectangle<i32, Physical> = Rectangle::new((442, 144).into(), (500, 250).into());
    let texture_size: Size<i32, Buffer> = Size::from((250, 500));
    let transform = Transform::_90;

    let tex_mat = build_texture_mat(src, dest, texture_size, transform);

    let top_left = Vec3::new(0f32, 0f32, 1f32);
    let top_right = Vec3::new(dest.size.w as f32, 0f32, 1f32);
    let bottom_right = Vec3::new(dest.size.w as f32, dest.size.h as f32, 1f32);
    let bottom_left = Vec3::new(0f32, dest.size.h as f32, 1f32);

    assert_eq!(tex_mat * top_left, Vec3::new(0f32, 1f32, 1f32));
    assert_eq!(tex_mat * top_right, Vec3::new(0f32, 0f32, 1f32));
    assert_eq!(tex_mat * bottom_right, Vec3::new(1f32, 0f32, 1f32));
    assert_eq!(tex_mat * bottom_left, Vec3::new(1f32, 1f32, 1f32));
}

#[test]
fn texture_180() {
    let src: Rectangle<f64, Buffer> = Rectangle::from_size((500f64, 250f64).into());
    let dest: Rectangle<i32, Physical> = Rectangle::new((442, 144).into(), (500, 250).into());
    let texture_size: Size<i32, Buffer> = Size::from((500, 250));
    let transform = Transform::_180;

    let tex_mat = build_texture_mat(src, dest, texture_size, transform);

    let top_left = Vec3::new(0f32, 0f32, 1f32);
    let top_right = Vec3::new(dest.size.w as f32, 0f32, 1f32);
    let bottom_right = Vec3::new(dest.size.w as f32, dest.size.h as f32, 1f32);
    let bottom_left = Vec3::new(0f32, dest.size.h as f32, 1f32);

    assert_eq!(tex_mat * top_left, Vec3::new(1f32, 1f32, 1f32));
    assert_eq!(tex_mat * top_right, Vec3::new(0f32, 1f32, 1f32));
    assert_eq!(tex_mat * bottom_right, Vec3::new(0f32, 0f32, 1f32));
    assert_eq!(tex_mat * bottom_left, Vec3::new(1f32, 0f32, 1f32));
}

#[test]
fn texture_270() {
    let src: Rectangle<f64, Buffer> = Rectangle::from_size((250f64, 500f64).into());
    let dest: Rectangle<i32, Physical> = Rectangle::new((442, 144).into(), (500, 250).into());
    let texture_size: Size<i32, Buffer> = Size::from((250, 500));
    let transform = Transform::_270;

    let tex_mat = build_texture_mat(src, dest, texture_size, transform);

    let top_left = Vec3::new(0f32, 0f32, 1f32);
    let top_right = Vec3::new(dest.size.w as f32, 0f32, 1f32);
    let bottom_right = Vec3::new(dest.size.w as f32, dest.size.h as f32, 1f32);
    let bottom_left = Vec3::new(0f32, dest.size.h as f32, 1f32);

    assert_eq!(tex_mat * top_left, Vec3::new(1f32, 0f32, 1f32));
    assert_eq!(tex_mat * top_right, Vec3::new(1f32, 1f32, 1f32));
    assert_eq!(tex_mat * bottom_right, Vec3::new(0f32, 1f32, 1f32));
    assert_eq!(tex_mat * bottom_left, Vec3::new(0f32, 0f32, 1f32));
}

#[test]
fn texture_flipped_90() {
    let src: Rectangle<f64, Buffer> = Rectangle::from_size((250f64, 500f64).into());
    let dest: Rectangle<i32, Physical> = Rectangle::new((442, 144).into(), (500, 250).into());
    let texture_size: Size<i32, Buffer> = Size::from((250, 500));
    let transform = Transform::Flipped90;

    let tex_mat = build_texture_mat(src, dest, texture_size, transform);

    let top_left = Vec3::new(0f32, 0f32, 1f32);
    let top_right = Vec3::new(dest.size.w as f32, 0f32, 1f32);
    let bottom_right = Vec3::new(dest.size.w as f32, dest.size.h as f32, 1f32);
    let bottom_left = Vec3::new(0f32, dest.size.h as f32, 1f32);

    assert_eq!(tex_mat * top_left, Vec3::new(0f32, 0f32, 1f32));
    assert_eq!(tex_mat * top_right, Vec3::new(0f32, 1f32, 1f32));
    assert_eq!(tex_mat * bottom_right, Vec3::new(1f32, 1f32, 1f32));
    assert_eq!(tex_mat * bottom_left, Vec3::new(1f32, 0f32, 1f32));
}

#[test]
fn texture_flipped_180() {
    let src: Rectangle<f64, Buffer> = Rectangle::from_size((500f64, 250f64).into());
    let dest: Rectangle<i32, Physical> = Rectangle::new((442, 144).into(), (500, 250).into());
    let texture_size: Size<i32, Buffer> = Size::from((500, 250));
    let transform = Transform::Flipped180;

    let tex_mat = build_texture_mat(src, dest, texture_size, transform);

    let top_left = Vec3::new(0f32, 0f32, 1f32);
    let top_right = Vec3::new(dest.size.w as f32, 0f32, 1f32);
    let bottom_right = Vec3::new(dest.size.w as f32, dest.size.h as f32, 1f32);
    let bottom_left = Vec3::new(0f32, dest.size.h as f32, 1f32);

    assert_eq!(tex_mat * top_left, Vec3::new(0f32, 1f32, 1f32));
    assert_eq!(tex_mat * top_right, Vec3::new(1f32, 1f32, 1f32));
    assert_eq!(tex_mat * bottom_right, Vec3::new(1f32, 0f32, 1f32));
    assert_eq!(tex_mat * bottom_left, Vec3::new(0f32, 0f32, 1f32));
}

#[test]
fn texture_flipped_270() {
    let src: Rectangle<f64, Buffer> = Rectangle::from_size((250f64, 500f64).into());
    let dest: Rectangle<i32, Physical> = Rectangle::new((442, 144).into(), (500, 250).into());
    let texture_size: Size<i32, Buffer> = Size::from((250, 500));
    let transform = Transform::Flipped270;

    let tex_mat = build_texture_mat(src, dest, texture_size, transform);

    let top_left = Vec3::new(0f32, 0f32, 1f32);
    let top_right = Vec3::new(dest.size.w as f32, 0f32, 1f32);
    let bottom_right = Vec3::new(dest.size.w as f32, dest.size.h as f32, 1f32);
    let bottom_left = Vec3::new(0f32, dest.size.h as f32, 1f32);

    assert_eq!(tex_mat * top_left, Vec3::new(1f32, 1f32, 1f32));
    assert_eq!(tex_mat * top_right, Vec3::new(1f32, 0f32, 1f32));
    assert_eq!(tex_mat * bottom_right, Vec3::new(0f32, 0f32, 1f32));
    assert_eq!(tex_mat * bottom_left, Vec3::new(0f32, 1f32, 1f32));
}
