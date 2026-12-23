// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The framebuffers of the elements, the cache that keeps them and the buffers that are scanned out

use super::*;
use crate::{
    backend::drm::{Framebuffer, compositor::scanout_buffer::*},
    backend::renderer::utils::Buffer as WaylandBuffer,
    wayland::fuzz::client::FuzzClient,
};
use drm::control::framebuffer;
use drm_fourcc::{DrmFormat, DrmFourcc, DrmModifier};
use wayland_server::protocol::wl_buffer::WlBuffer;

/// A framebuffer that is only a handle and a format
#[derive(Debug, Clone, PartialEq)]
struct Fb(framebuffer::Handle, DrmFormat);

impl AsRef<framebuffer::Handle> for Fb {
    fn as_ref(&self) -> &framebuffer::Handle {
        &self.0
    }
}

impl Framebuffer for Fb {
    fn format(&self) -> DrmFormat {
        self.1
    }
}

fn handle(id: u32) -> framebuffer::Handle {
    drm::control::from_u32(id).expect("a handle is not zero")
}

fn format(code: DrmFourcc) -> DrmFormat {
    DrmFormat {
        code,
        modifier: DrmModifier::Linear,
    }
}

fn cached(id: u32, code: DrmFourcc) -> CachedDrmFramebuffer<Fb> {
    CachedDrmFramebuffer::new(DrmFramebuffer::Exporter(Fb(handle(id), format(code))))
}

/// A client with a buffer, and the server side of it
fn buffer() -> (FuzzClient, WlBuffer) {
    let mut client = FuzzClient::new();
    let id = client.shm_buffer(8, 8);
    client.messages();
    let buffer = client.resource::<WlBuffer>(id);
    (client, buffer)
}

#[test]
fn a_cached_framebuffer_is_its_handle_and_its_format() {
    let framebuffer = cached(7, DrmFourcc::Argb8888);

    assert_eq!(*framebuffer.as_ref(), handle(7));
    assert_eq!(framebuffer.format(), format(DrmFourcc::Argb8888));
    assert!(format!("{framebuffer:?}").contains("CachedDrmFramebuffer"));
}

#[test]
fn two_cached_framebuffers_are_the_same_when_their_handle_is() {
    let one = cached(7, DrmFourcc::Argb8888);

    assert!(one == one.clone());
    assert!(one == cached(7, DrmFourcc::Xrgb8888));
    assert!(one != cached(8, DrmFourcc::Argb8888));
    assert!(Arc::ptr_eq(&one.0, &one.clone().0));
}

#[test]
fn a_scanout_buffer_is_its_framebuffer() {
    let (_client, wl_buffer) = buffer();
    let scanout = DrmScanoutBuffer::<GbmBuffer, Fb> {
        buffer: ScanoutBuffer::Wayland(WaylandBuffer::with_implicit(wl_buffer)),
        fb: cached(9, DrmFourcc::Xrgb8888),
    };

    assert_eq!(*scanout.as_ref(), handle(9));
    assert_eq!(scanout.format(), format(DrmFourcc::Xrgb8888));
    assert_eq!(*scanout.clone().as_ref(), handle(9));
    assert!(format!("{scanout:?}").contains("DrmScanoutBuffer"));
}

#[test]
fn only_a_wayland_buffer_is_kept_for_scanout_and_without_an_acquire_point_it_waits_for_nothing() {
    let (_client, wl_buffer) = buffer();
    let wayland = WaylandBuffer::with_implicit(wl_buffer);

    let kept = ScanoutBuffer::<GbmBuffer>::from_underlying_storage(UnderlyingStorage::Wayland(&wayland));
    let solid = ScanoutBuffer::<GbmBuffer>::from_underlying_storage(UnderlyingStorage::SolidColor(
        Color32F::new(0.0, 0.0, 0.0, 1.0),
    ));

    assert!(matches!(kept, Some(ScanoutBuffer::Wayland(_))));
    assert!(solid.is_none());
    assert!(kept.unwrap().acquire_point(None).is_none());
}

#[test]
fn the_state_of_an_element_on_a_plane_or_rendered_says_how() {
    let zero_copy = RenderElementState::zero_copy(12);
    let rendered = RenderElementState::rendering_with_reason(RenderingReason::ScanoutFailed);

    assert_eq!(zero_copy.visible_area, 12);
    assert!(matches!(
        zero_copy.presentation_state,
        RenderElementPresentationState::ZeroCopy
    ));
    assert!(!zero_copy.needs_capture);
    assert_eq!(rendered.visible_area, 0);
    assert!(matches!(
        rendered.presentation_state,
        RenderElementPresentationState::Rendering {
            reason: Some(RenderingReason::ScanoutFailed)
        }
    ));
    assert!(!rendered.needs_capture);
}

#[test]
fn a_key_is_made_of_a_wayland_buffer_only_and_lives_as_long_as_it() {
    let (mut client, wl_buffer) = buffer();
    let wayland = WaylandBuffer::with_implicit(wl_buffer);
    let storage = UnderlyingStorage::Wayland(&wayland);

    let key = ElementFramebufferCacheKey::from_underlying_storage(&storage, true).expect("a key");

    assert!(key.allow_opaque_fallback);
    assert!(key.is_alive());
    assert!(
        ElementFramebufferCacheKey::from_underlying_storage(
            &UnderlyingStorage::SolidColor(Color32F::new(0.0, 0.0, 0.0, 1.0)),
            false
        )
        .is_none()
    );
    assert!(ElementFramebufferCacheBuffer::from_underlying_storage(&storage).is_some());
    drop(wayland);
    client.disconnect();
    assert!(!key.is_alive());
}

#[test]
fn the_cache_gives_back_what_it_was_given_for_a_key_and_loses_what_is_dead() {
    // two buffers of one client, the second of which the client destroys
    let mut client = FuzzClient::new();
    let (first, second) = (client.shm_buffer(8, 8), client.shm_buffer(8, 8));
    client.messages();
    let (alive, dead) = (
        WaylandBuffer::with_implicit(client.resource::<WlBuffer>(first)),
        WaylandBuffer::with_implicit(client.resource::<WlBuffer>(second)),
    );
    let key = |buffer: &WaylandBuffer, fallback| {
        ElementFramebufferCacheKey::from_underlying_storage(&UnderlyingStorage::Wayland(buffer), fallback)
            .expect("a key")
    };
    let mut cache = ElementFramebufferCache::<Fb>::default();
    assert!(cache.get(&key(&alive, false)).is_none());

    cache.insert(key(&alive, false), Ok(cached(1, DrmFourcc::Argb8888)));
    cache.insert(key(&dead, false), Err(ExportBufferError::Unsupported));

    assert_eq!(
        *cache.get(&key(&alive, false)).unwrap().unwrap().as_ref(),
        handle(1)
    );
    assert!(
        cache.get(&key(&alive, true)).is_none(),
        "the fallback is part of the key"
    );
    assert!(matches!(
        cache.get(&key(&dead, false)),
        Some(Err(ExportBufferError::Unsupported))
    ));
    drop(dead);
    client.send(second, 0, &[]);
    client.messages();
    cache.cleanup();
    assert_eq!(cache.fb_cache.len(), 1);
    assert!(cache.get(&key(&alive, false)).is_some());
}
