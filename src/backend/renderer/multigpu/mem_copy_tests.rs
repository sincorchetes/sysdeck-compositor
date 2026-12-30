// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;
use crate::backend::renderer::test::{DummyRenderer, DummyTexture};

/// A device around the [`DummyRenderer`], whose `ImportMem` checks the length of the data the way
/// the GLES renderer does. `mem_copy` asks it for nothing but the renderer.
#[derive(Debug, Default)]
struct DummyDevice(DummyRenderer);

impl ApiDevice for DummyDevice {
    type Renderer = DummyRenderer;

    fn renderer(&self) -> &DummyRenderer {
        &self.0
    }

    fn renderer_mut(&mut self) -> &mut DummyRenderer {
        &mut self.0
    }

    fn allocator(&mut self) -> &mut dyn Allocator<Buffer = Dmabuf, Error = AnyError> {
        unimplemented!("mem_copy does not allocate")
    }

    fn node(&self) -> &DrmNode {
        unimplemented!("mem_copy does not ask for the node")
    }

    fn can_do_cross_device_imports(&self) -> bool {
        false
    }
}

struct DummyApi;

impl GraphicsApi for DummyApi {
    type Device = DummyDevice;
    type Error = std::io::Error;

    fn enumerate(&self, _list: &mut Vec<DummyDevice>) -> Result<(), std::io::Error> {
        Ok(())
    }

    fn identifier() -> &'static str {
        "dummy"
    }
}

fn rect(x: i32, y: i32, w: i32, h: i32) -> Rectangle<i32, BufferCoords> {
    Rectangle::new((x, y).into(), (w, h).into())
}

fn dummy_texture(device: &mut DummyDevice) -> DummyTexture {
    let size = texture().size;
    let data = vec![0; (size.w * size.h * 4) as usize];
    device
        .renderer_mut()
        .import_memory(&data, Fourcc::Abgr8888, size, false)
        .expect("a whole texture of memory")
}

/// Runs `mem_copy` onto a target texture that exists already, with `mappings` made in advance.
fn copy_onto_an_existing_texture(
    mappings: Option<Vec<Rectangle<i32, BufferCoords>>>,
    damage: &[Rectangle<i32, BufferCoords>],
) -> Result<(), String> {
    let (mut src, mut target) = (DummyDevice::default(), DummyDevice::default());
    let src_texture = dummy_texture(&mut src);
    let mappings = mappings.map(|regions| {
        regions
            .into_iter()
            .map(|region| {
                let mapping = src
                    .renderer_mut()
                    .copy_texture(&src_texture, region, Fourcc::Abgr8888);
                (Box::new(mapping.expect("a mapping")), region)
            })
            .collect()
    });
    let mut slot = Some((mappings, Some(Box::new(dummy_texture(&mut target)))));
    mem_copy::<DummyApi, DummyApi>(&src_texture, Some(damage), &mut slot, &mut src, &mut target)
        .map_err(|err| err.to_string())
}

#[test]
fn a_damage_mapping_made_in_advance_updates_an_existing_texture() {
    let damage = rect(8, 4, 16, 8);
    assert_eq!(
        copy_onto_an_existing_texture(Some(vec![damage]), &[damage]),
        Ok(())
    );
}

#[test]
fn new_damage_updates_an_existing_texture() {
    let damage = [rect(8, 4, 16, 8), rect(40, 20, 4, 4)];
    assert_eq!(copy_onto_an_existing_texture(Some(Vec::new()), &damage), Ok(()));
}

#[test]
fn a_whole_mapping_made_in_advance_updates_an_existing_texture() {
    let damage = rect(8, 4, 16, 8);
    assert_eq!(
        copy_onto_an_existing_texture(Some(vec![texture()]), &[damage]),
        Ok(())
    );
}

#[test]
fn without_a_target_texture_the_whole_texture_is_imported() {
    let (mut src, mut target) = (DummyDevice::default(), DummyDevice::default());
    let src_texture = dummy_texture(&mut src);
    let damage = rect(8, 4, 16, 8);
    let mapping = src
        .renderer_mut()
        .copy_texture(&src_texture, damage, Fourcc::Abgr8888);
    let mut slot = Some((Some(vec![(Box::new(mapping.expect("a mapping")), damage)]), None));

    let res = mem_copy::<DummyApi, DummyApi>(&src_texture, Some(&[damage]), &mut slot, &mut src, &mut target);

    assert!(res.is_ok());
    let imported = slot
        .and_then(|(_, texture)| texture)
        .expect("an imported texture");
    assert_eq!(imported.size(), texture().size);
}

#[test]
fn without_a_target_texture_empty_damage_still_imports_it() {
    let (mut src, mut target) = (DummyDevice::default(), DummyDevice::default());
    let src_texture = dummy_texture(&mut src);
    let mut slot = Some((None, None));

    let res = mem_copy::<DummyApi, DummyApi>(&src_texture, Some(&[]), &mut slot, &mut src, &mut target);

    assert!(res.is_ok());
    assert!(slot.and_then(|(_, texture)| texture).is_some());
}

fn texture() -> Rectangle<i32, BufferCoords> {
    rect(0, 0, 64, 32)
}

#[test]
fn a_mapping_of_the_damage_alone_is_not_the_whole_texture() {
    let damage = rect(8, 4, 16, 8);
    assert!(!is_whole_texture(damage, damage.size, texture()));
}

#[test]
fn a_mapping_of_the_whole_texture_is_the_whole_texture() {
    assert!(is_whole_texture(texture(), texture().size, texture()));
}

#[test]
fn a_region_of_the_whole_texture_with_a_smaller_mapping_is_not_the_whole_texture() {
    assert!(!is_whole_texture(texture(), (64, 31).into(), texture()));
}

#[test]
fn without_damage_the_whole_texture_is_uploaded() {
    assert_eq!(upload_regions(None, texture()), vec![texture()]);
}

#[test]
fn damage_is_clipped_to_the_texture() {
    let regions = upload_regions(Some(&[rect(60, 30, 10, 10), rect(100, 100, 4, 4)]), texture());
    assert_eq!(regions, vec![rect(60, 30, 4, 2)]);
}

#[test]
fn touching_damage_is_merged_and_apart_damage_is_kept_apart() {
    let regions = upload_regions(
        Some(&[rect(0, 0, 4, 4), rect(4, 0, 4, 4), rect(40, 20, 2, 2)]),
        texture(),
    );
    assert_eq!(regions, vec![rect(0, 0, 8, 4), rect(40, 20, 2, 2)]);
}

#[test]
fn empty_damage_uploads_nothing() {
    assert!(upload_regions(Some(&[]), texture()).is_empty());
}
