// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Properties of the buffers and of the planes a client sends

use super::*;

fn plane(index: u32, offset: u32, stride: u32, file_size: Option<u64>) -> PlaneBounds {
    PlaneBounds {
        index,
        offset,
        stride,
        file_size,
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn any_buffer_is_made_or_ends_the_client_with_an_error_in_the_params(
        width in any::<i32>(),
        height in any::<i32>(),
        format in prop_oneof![Just(ARGB8888), any::<u32>()],
        offset in any::<u32>(),
        stride in any::<u32>(),
        file_size in 0u64..65536,
        plane_index in 0u32..8,
    ) {
        let mut fixture = Fixture::new();
        let fd = Fixture::file(file_size);
        fixture.add(&fd, plane_index, offset, stride, 0);

        fixture.create(width, height, format);

        let error = fixture.client.protocol_error();
        let imported = fixture.client.state().imported_dmabufs;
        match error {
            Some((object, _)) => {
                prop_assert_eq!(object, fixture.params);
                prop_assert_eq!(imported, 0);
            }
            None => prop_assert_eq!(imported, 1),
        }
    }

    #[test]
    fn the_bounds_of_any_plane_are_checked_without_a_panic_and_accepted_ones_fit(
        width in any::<i32>(),
        height in any::<i32>(),
        index in 0u32..8,
        offset in any::<u32>(),
        stride in any::<u32>(),
        file_size in proptest::option::of(any::<u64>()),
    ) {
        let result = check_bounds(width, height, &[plane(index, offset, stride, file_size)]);

        if result.is_ok() {
            prop_assert!(width >= 1 && height >= 1);
            let end = u64::from(stride) * height as u64 + u64::from(offset);
            prop_assert!(end <= u64::from(u32::MAX));
            if let Some(size) = file_size {
                prop_assert!(u64::from(offset) + u64::from(stride) <= size);
                if index == 0 {
                    prop_assert!(end <= size);
                }
            }
        }
    }
}
