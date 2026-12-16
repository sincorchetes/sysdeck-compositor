// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The guard that borrows a frame as its renderer

use super::*;

/// Guard type wrapping the underlying [`GlesRenderer`] of a [`GlesFrame`].
#[derive(Debug)]
pub struct GlesFrameGuard<'a, 'frame, 'buffer> {
    renderer: &'a mut &'frame mut GlesRenderer,
    target: &'a mut &'frame mut GlesTarget<'buffer>,
    old_size: Size<i32, Physical>,
    old_transform: Transform,
}

impl AsRef<GlesRenderer> for GlesFrameGuard<'_, '_, '_> {
    fn as_ref(&self) -> &GlesRenderer {
        self.renderer
    }
}

impl AsMut<GlesRenderer> for GlesFrameGuard<'_, '_, '_> {
    fn as_mut(&mut self) -> &mut GlesRenderer {
        self.renderer
    }
}

impl<'a, 'frame, 'buffer> FrameContext<'a, 'frame, 'buffer, GlesRenderer> for GlesFrame<'frame, 'buffer>
where
    'frame: 'a,
{
    type Guard = GlesFrameGuard<'a, 'frame, 'buffer>;

    fn renderer(&'a mut self) -> Self::Guard {
        GlesFrameGuard {
            renderer: &mut self.renderer,
            target: &mut self.target,
            old_size: self.size,
            old_transform: self.transform,
        }
    }
}

impl Drop for GlesFrameGuard<'_, '_, '_> {
    fn drop(&mut self) {
        if let Err(err) = self.target.0.make_current(&self.renderer.gl, &self.renderer.egl) {
            warn!(?err, "Failed to restore previous render target");
            return;
        }

        let mut output_size = self.old_size;
        if let Transform::_90 | Transform::_270 | Transform::Flipped90 | Transform::Flipped270 =
            self.old_transform
        {
            mem::swap(&mut output_size.w, &mut output_size.h);
        }

        unsafe {
            self.renderer.gl.Viewport(0, 0, output_size.w, output_size.h);

            self.renderer.gl.Scissor(0, 0, output_size.w, output_size.h);
            self.renderer.gl.Enable(ffi::SCISSOR_TEST);

            self.renderer.gl.Enable(ffi::BLEND);
            self.renderer.gl.BlendFunc(ffi::ONE, ffi::ONE_MINUS_SRC_ALPHA);
        }
    }
}
