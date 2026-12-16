// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Geometry types: points, sizes and rectangles in typed coordinate spaces
//!
//! Each type is in a file of its own; the methods that depend on the coordinate space
//! (`Logical`, `Physical`, `Buffer`) are in the `*_kinds` files.

mod coordinate;
mod coordinate_impls;
mod frame_extents;
mod kinds;
mod point;
mod point_kinds;
mod rectangle;
mod rectangle_kinds;
mod rectangle_ops;
mod scale;
mod size;
mod size_kinds;
mod transform;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_arithmetic;
#[cfg(all(test, feature = "wayland_frontend"))]
mod tests_client;
#[cfg(test)]
mod tests_coordinate;
#[cfg(test)]
mod tests_frame_extents;
#[cfg(test)]
mod tests_properties;
#[cfg(test)]
mod tests_transform;

pub use self::coordinate::Coordinate;
pub use self::frame_extents::FrameExtents;
#[cfg(feature = "wayland_frontend")]
pub(crate) use self::kinds::Client;
pub use self::kinds::{Buffer, Logical, Physical, Raw};
pub use self::point::Point;
pub use self::rectangle::Rectangle;
pub use self::scale::Scale;
pub use self::size::Size;
pub use self::transform::Transform;
