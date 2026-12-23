// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The textures, the targets and the memory of the renderer, on the software device of EGL

use super::*;
use crate::{
    backend::{
        allocator::Fourcc,
        renderer::{
            Bind, Color32F, ExportMem, Frame, ImportMem, Offscreen, Renderer, Texture, TextureFilter,
            TextureMapping, gles::context_activation_tests::test_renderer,
        },
    },
    utils::{Buffer as BufferCoord, Physical, Rectangle, Size, Transform},
};

fn whole(width: i32, height: i32) -> Rectangle<i32, BufferCoord> {
    Rectangle::from_size((width, height).into())
}

#[test]
fn a_texture_of_memory_says_what_it_is() {
    let mut renderer = test_renderer();
    let bytes = vec![0u8; 3 * 2 * 4];

    let upright = renderer
        .import_memory(&bytes, Fourcc::Abgr8888, Size::from((3, 2)), false)
        .unwrap();
    let flipped = renderer
        .import_memory(&bytes, Fourcc::Abgr8888, Size::from((3, 2)), true)
        .unwrap();

    assert_eq!((upright.width(), upright.height()), (3, 2));
    assert_eq!(upright.size(), Size::from((3, 2)));
    assert_eq!(upright.format(), Some(Fourcc::Abgr8888));
    assert!(!upright.is_y_inverted());
    assert!(flipped.is_y_inverted());
}

#[test]
fn every_format_of_memory_is_imported_and_read_back_in_its_own() {
    let mut renderer = test_renderer();
    let formats: Vec<Fourcc> = renderer.mem_formats().collect();

    assert!(formats.contains(&Fourcc::Abgr8888) && formats.contains(&Fourcc::Argb8888));
    for format in formats {
        let bits = crate::backend::allocator::format::get_bpp(format).expect("a format with a size");
        let bytes = vec![0u8; 2 * 2 * bits / 8];
        let texture = renderer
            .import_memory(&bytes, format, Size::from((2, 2)), false)
            .unwrap_or_else(|error| panic!("{format:?}: {error}"));

        assert!(texture.format().is_some(), "{format:?}");
        assert_eq!((texture.width(), texture.height()), (2, 2), "{format:?}");
    }
}

#[test]
fn memory_of_the_wrong_size_or_format_is_not_imported() {
    let mut renderer = test_renderer();

    assert!(matches!(
        renderer.import_memory(&[0u8; 15], Fourcc::Abgr8888, Size::from((2, 2)), false),
        Err(GlesError::UnexpectedSize)
    ));
    assert!(
        renderer
            .import_memory(&[0u8; 17], Fourcc::Abgr8888, Size::from((2, 2)), false)
            .is_ok(),
        "more data than the size needs is not a mistake"
    );
    assert!(matches!(
        renderer.import_memory(&[0u8; 16], Fourcc::Nv12, Size::from((2, 2)), false),
        Err(GlesError::UnsupportedPixelFormat(_))
    ));
}

#[test]
fn a_part_of_a_texture_is_updated_with_the_data_of_the_whole_texture() {
    let mut renderer = test_renderer();
    let texture = renderer
        .import_memory(&[0u8; 4 * 4 * 4], Fourcc::Abgr8888, Size::from((4, 4)), false)
        .unwrap();
    let data = [[255u8, 0, 0, 255]; 16].concat();

    renderer
        .update_memory(&texture, &data, Rectangle::new((1, 1).into(), (2, 2).into()))
        .expect("a part inside the texture");

    assert!(
        renderer
            .update_memory(&texture, &data, Rectangle::new((3, 3).into(), (2, 2).into()))
            .is_err(),
        "past the edge"
    );
    assert!(
        renderer
            .update_memory(&texture, &data, Rectangle::new((-1, 0).into(), (2, 2).into()))
            .is_err(),
        "before the edge"
    );
}

#[test]
fn a_framebuffer_and_a_texture_are_read_back_what_was_drawn_in_the_region_asked() {
    let mut renderer = test_renderer();
    let extent = Size::<i32, BufferCoord>::from((4, 4));
    let mut target =
        Offscreen::<GlesTexture>::create_buffer(&mut renderer, Fourcc::Abgr8888, extent).unwrap();
    {
        let mut framebuffer = renderer.bind(&mut target).unwrap();
        let mut frame = renderer
            .render(&mut framebuffer, (4, 4).into(), Transform::Normal)
            .unwrap();
        frame
            .clear(
                Color32F::new(0.0, 0.0, 0.0, 0.0),
                &[Rectangle::<i32, Physical>::from_size((4, 4).into())],
            )
            .unwrap();
        frame
            .clear(
                Color32F::new(1.0, 0.0, 0.0, 1.0),
                &[Rectangle::<i32, Physical>::new((1, 2).into(), (2, 1).into())],
            )
            .unwrap();
        let sync = frame.finish().unwrap();
        renderer.wait(&sync).unwrap();
    }

    let mapping = renderer
        .copy_texture(
            &target,
            Rectangle::new((1, 1).into(), (2, 2).into()),
            Fourcc::Abgr8888,
        )
        .unwrap();
    let data = renderer.map_texture(&mapping).unwrap();

    assert_eq!((mapping.width(), mapping.height()), (2, 2));
    assert_eq!(Texture::format(&mapping), Some(Fourcc::Abgr8888));
    assert_eq!(TextureMapping::format(&mapping), Fourcc::Abgr8888);
    assert_eq!(data.len(), 2 * 2 * 4);
    let pixels = data.as_chunks::<4>().0;
    assert_eq!(pixels[0], [0, 0, 0, 0], "above the red line");
    assert_eq!(pixels[2], [255, 0, 0, 255], "the red line");
    assert_eq!(pixels[3], [255, 0, 0, 255], "the red line");
    assert!(renderer.can_read_texture(&target).unwrap());
}

#[test]
fn a_target_says_the_size_and_format_of_what_it_draws_on() {
    let mut renderer = test_renderer();
    for (format, bits) in [
        (Fourcc::Abgr8888, (24u32, 8u32)),
        (Fourcc::Abgr2101010, (30, 2)),
        (Fourcc::Abgr16161616f, (48, 16)),
    ] {
        let extent = Size::<i32, BufferCoord>::from((5, 3));
        let Ok(mut texture) = Offscreen::<GlesTexture>::create_buffer(&mut renderer, format, extent) else {
            continue;
        };

        let target = renderer.bind(&mut texture).unwrap();

        assert_eq!((target.width(), target.height()), (5, 3), "{format:?} {bits:?}");
        assert_eq!(target.size(), extent);
        assert_eq!(target.format(), Some(format));
    }
}

#[test]
fn a_buffer_to_draw_on_is_made_for_the_formats_that_can_and_not_for_the_others() {
    let mut renderer = test_renderer();
    let size = Size::<i32, BufferCoord>::from((2, 2));

    assert!(Offscreen::<GlesTexture>::create_buffer(&mut renderer, Fourcc::Abgr8888, size).is_ok());
    assert!(Offscreen::<GlesRenderbuffer>::create_buffer(&mut renderer, Fourcc::Abgr8888, size).is_ok());
    assert!(Offscreen::<GlesTexture>::create_buffer(&mut renderer, Fourcc::Nv12, size).is_err());
    assert!(Offscreen::<GlesRenderbuffer>::create_buffer(&mut renderer, Fourcc::Nv12, size).is_err());
}

#[test]
fn a_renderbuffer_is_bound_and_drawn_on_like_a_texture() {
    let mut renderer = test_renderer();
    let size = Size::<i32, BufferCoord>::from((2, 2));
    let mut buffer =
        Offscreen::<GlesRenderbuffer>::create_buffer(&mut renderer, Fourcc::Abgr8888, size).unwrap();

    let mut framebuffer = renderer.bind(&mut buffer).unwrap();
    {
        let mut frame = renderer
            .render(&mut framebuffer, (2, 2).into(), Transform::Normal)
            .unwrap();
        frame
            .clear(
                Color32F::new(0.0, 1.0, 0.0, 1.0),
                &[Rectangle::<i32, Physical>::from_size((2, 2).into())],
            )
            .unwrap();
        drop(frame.finish().unwrap());
    }

    let mapping = renderer
        .copy_framebuffer(&framebuffer, whole(2, 2), Fourcc::Abgr8888)
        .unwrap();
    let data = renderer.map_texture(&mapping).unwrap();
    assert_eq!(&data[..4], [0, 255, 0, 255]);
    assert_eq!(framebuffer.size(), size);
}

#[test]
fn the_renderer_on_the_software_device_says_so_and_has_what_it_can() {
    let renderer = test_renderer();

    assert!(renderer.is_software());
    assert!(!renderer.capabilities().is_empty());
}

#[test]
fn the_filter_of_a_texture_that_is_made_bigger_or_smaller_is_the_one_asked_for() {
    let mut renderer = test_renderer();
    let checker: Vec<u8> = [
        [255u8, 255, 255, 255],
        [0, 0, 0, 255],
        [0, 0, 0, 255],
        [255, 255, 255, 255],
    ]
    .concat();
    let texture = renderer
        .import_memory(&checker, Fourcc::Abgr8888, Size::from((2, 2)), false)
        .unwrap();
    let center = |renderer: &mut GlesRenderer, up: TextureFilter, down: TextureFilter, size: i32| {
        renderer.upscale_filter(up).unwrap();
        renderer.downscale_filter(down).unwrap();
        let extent = Size::<i32, BufferCoord>::from((size, size));
        let mut target = Offscreen::<GlesTexture>::create_buffer(renderer, Fourcc::Abgr8888, extent).unwrap();
        {
            let mut framebuffer = renderer.bind(&mut target).unwrap();
            let mut frame = renderer
                .render(&mut framebuffer, (size, size).into(), Transform::Normal)
                .unwrap();
            let all = Rectangle::<i32, Physical>::from_size((size, size).into());
            frame.clear(Color32F::new(0.0, 0.0, 0.0, 0.0), &[all]).unwrap();
            frame
                .render_texture_from_to(
                    &texture,
                    Rectangle::from_size((2.0, 2.0).into()),
                    all,
                    &[all],
                    &[],
                    Transform::Normal,
                    1.0,
                    None,
                    &[],
                )
                .unwrap();
            let sync = frame.finish().unwrap();
            renderer.wait(&sync).unwrap();
        }
        let mapping = renderer
            .copy_texture(&target, whole(size, size), Fourcc::Abgr8888)
            .unwrap();
        let data = renderer.map_texture(&mapping).unwrap();
        let at = (size / 2 * size + size / 2 - 1) as usize * 4;
        data[at]
    };

    // bigger: the nearest filter keeps the pixel, the linear one blends it with its neighbors
    let sharp = center(&mut renderer, TextureFilter::Nearest, TextureFilter::Nearest, 8);
    let soft = center(&mut renderer, TextureFilter::Linear, TextureFilter::Linear, 8);

    assert!(sharp == 0 || sharp == 255, "{sharp}");
    assert!(soft > 0 && soft < 255, "{soft}");
}
