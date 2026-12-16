// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use super::*;

fn shaper() -> DamageShaper {
    DamageShaper::default()
}

// Check that tiles align and not overlap.
fn check_tiles(tiles: &[Tile]) {
    let mut xs: Vec<i32> = tiles.iter().map(|tile| tile.bbox.loc.x).collect();
    let rows = xs.iter().filter(|&&x| tiles[0].bbox.loc.x == x).count();
    xs.dedup();
    let cols = xs.len();

    let mut bbox = tiles[0].bbox;
    for col in 0..cols {
        for row in 0..rows {
            let tile = &tiles[col * rows + row];
            assert_eq!(bbox, tile.bbox);
            if let Some(damage) = tile.damage {
                // Ensure that all tile damage is within them.
                assert!(tile.bbox.loc.x <= damage.loc.x && damage.size.w <= tile.bbox.size.w);
                assert!(
                    tile.bbox.loc.y - tile.bbox.size.h * tile.merged_tiles <= damage.loc.y
                        && damage.size.h <= tile.bbox.loc.y + tile.bbox.size.h
                );
            }
            bbox.loc.y += bbox.size.h;
        }
        bbox.loc.y = tiles[0].bbox.loc.y;
        bbox.loc.x += bbox.size.w;
    }
}

fn damage_area(damage: &[Rectangle<i32, Physical>]) -> i32 {
    let mut area = 0;
    for rect in damage {
        area += rect.size.w * rect.size.h;
    }
    area
}

#[test]
fn tile_shaping() {
    let mut damage = vec![
        Rectangle::<i32, Physical>::new((98, 406).into(), (36, 48).into()),
        Rectangle::<i32, Physical>::new((158, 502).into(), (828, 168).into()),
        Rectangle::<i32, Physical>::new((122, 694).into(), (744, 528).into()),
        Rectangle::<i32, Physical>::new((194, 1318).into(), (420, 72).into()),
        Rectangle::<i32, Physical>::new((146, 1414).into(), (312, 48).into()),
        Rectangle::<i32, Physical>::new((32, 406).into(), (108, 1152).into()),
    ];

    let mut shaper = shaper();
    let mut to_shape = damage.clone();
    shaper.shape_damage(&mut to_shape);
    check_tiles(&shaper.tiles_cache);

    // Re-shaping shouldn't trigger tile based algorithm and it should result in the same
    // damage, given that end damage is not overlapping.
    let mut to_shape_again = to_shape.clone();
    shaper.shape_damage(&mut to_shape_again);
    to_shape_again.sort_by_key(|rect| rect.loc.x);
    to_shape.sort_by_key(|rect| rect.loc.x);
    assert_eq!(to_shape, to_shape_again);
    assert!(shaper.tiles_cache.is_empty());

    // Having big chunk of damage shouldn't trigger tiling.
    let bbox = Rectangle::<i32, Physical>::from_size((3840, 2160).into());
    damage.push(bbox);
    shaper.shape_damage(&mut damage);
    assert_eq!(damage[0], bbox);
    assert!(shaper.tiles_cache.is_empty());
}

#[test]
fn small_damage() {
    let mut shaper = shaper();
    let mut damage = vec![];
    shaper.shape_damage(&mut damage);
    assert!(damage.is_empty());

    let rect = Rectangle::<i32, Physical>::from_size((5, 5).into());
    damage.push(rect);
    shaper.shape_damage(&mut damage);
    assert!(damage.len() == 1);
    assert_eq!(damage[0], rect);
}

#[test]
fn shape_pixels() {
    let mut shaper = shaper();
    let mut damage = vec![];
    shaper.shape_damage(&mut damage);
    assert!(damage.is_empty());

    let w = 384;
    let h = 216;

    for x in 0..w {
        for y in 0..h {
            let rect = Rectangle::<i32, Physical>::new((x, y).into(), (1, 1).into());
            damage.push(rect);
        }
    }

    let mut to_shape = damage.clone();
    shaper.shape_damage(&mut to_shape);
    assert!(shaper.tiles_cache.is_empty());
    assert_eq!(damage_area(&to_shape), w * h);
    to_shape.sort_by_key(|rect| rect.loc.x);
    assert_eq!(damage, to_shape);

    let w1 = 216;
    let h1 = 144;
    let overlap1 = Rectangle::<i32, Physical>::from_size((w1, h1).into());
    let overlap2 = Rectangle::<i32, Physical>::new((w1, h1).into(), (w - w1, h - h1).into());
    damage.push(overlap1);
    damage.push(overlap2);

    shaper.shape_damage(&mut damage);
    assert!(shaper.tiles_cache.is_empty());
    assert_eq!(damage_area(&damage), w * h);
    assert!(damage.contains(&overlap1));
    assert!(damage.contains(&overlap2));
}
