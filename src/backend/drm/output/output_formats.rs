// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The framebuffer formats of each output
//!
//! The manager has one list of formats for all its outputs. An output that needs another one (10 bits per
//! component on an HDR display, while the others stay at 8) has its own list here. It is kept by the manager
//! per crtc, so it is still there when the compositor of that crtc is created again (a new mode of the display,
//! an output that is turned off and on).
//!
//! **A list takes effect when a compositor is created.** Changing it does not change a [`DrmCompositor`] that
//! is already running: that one keeps the format it was created with, until the output is created again.

use super::*;

/// The list of formats of the outputs that have their own, by crtc
pub(super) type OutputFormats = HashMap<crtc::Handle, Vec<DrmFourcc>>;

/// The list of formats of an output that was given an empty one
#[derive(thiserror::Error, Debug, PartialEq, Eq)]
#[error("The list of formats of an output cannot be empty.")]
pub struct EmptyOutputFormats;

/// The formats to create the compositor of `crtc` with: its own list, or the one of the manager
pub(super) fn formats_for<'f>(
    per_output: &'f OutputFormats,
    default: &'f [DrmFourcc],
    crtc: crtc::Handle,
) -> &'f [DrmFourcc] {
    per_output.get(&crtc).map_or(default, Vec::as_slice)
}

/// Keeps `formats` for `crtc`, and gives back the list that it had
pub(super) fn keep(
    per_output: &mut OutputFormats,
    crtc: crtc::Handle,
    formats: Vec<DrmFourcc>,
) -> Result<Option<Vec<DrmFourcc>>, EmptyOutputFormats> {
    if formats.is_empty() {
        return Err(EmptyOutputFormats);
    }
    Ok(per_output.insert(crtc, formats))
}

/// Puts back what `crtc` had before: a list, or none
pub(super) fn put_back(per_output: &mut OutputFormats, crtc: crtc::Handle, before: Option<Vec<DrmFourcc>>) {
    match before {
        Some(formats) => per_output.insert(crtc, formats),
        None => per_output.remove(&crtc),
    };
}

impl<'a, A, F, U, G> LockedDrmOutputManager<'a, A, F, U, G>
where
    A: Allocator,
    F: ExportFramebuffer<<A as Allocator>::Buffer>,
    <F as ExportFramebuffer<<A as Allocator>::Buffer>>::Framebuffer: fmt::Debug + Send + Sync + 'static,
    G: AsFd + 'static,
{
    /// The formats that the compositor of `crtc` is created with: its own list, or the one of the manager
    pub fn output_formats(&self, crtc: crtc::Handle) -> &[DrmFourcc] {
        formats_for(self.output_formats, self.color_formats, crtc)
    }

    /// Gives `crtc` its own list of formats, tried in order, and returns the one it had
    ///
    /// The list is kept for as long as the manager lives, and is used each time the compositor of `crtc` is
    /// created. It takes effect then, and **not before**: a compositor that is running keeps its format.
    pub fn set_output_formats(
        &mut self,
        crtc: crtc::Handle,
        formats: Vec<DrmFourcc>,
    ) -> Result<Option<Vec<DrmFourcc>>, EmptyOutputFormats> {
        keep(self.output_formats, crtc, formats)
    }

    /// Takes the own list of formats away from `crtc`, so that it uses the one of the manager again, and
    /// returns it
    pub fn clear_output_formats(&mut self, crtc: crtc::Handle) -> Option<Vec<DrmFourcc>> {
        self.output_formats.remove(&crtc)
    }
}

impl<'a, A, F, U, G> LockedDrmOutputManager<'a, A, F, U, G>
where
    A: Allocator + std::clone::Clone + std::fmt::Debug,
    <A as Allocator>::Buffer: AsDmabuf,
    <A as Allocator>::Error: Send + Sync + 'static,
    <<A as crate::backend::allocator::Allocator>::Buffer as AsDmabuf>::Error:
        std::marker::Send + std::marker::Sync + 'static,
    F: ExportFramebuffer<<A as Allocator>::Buffer> + std::clone::Clone,
    <F as ExportFramebuffer<<A as Allocator>::Buffer>>::Framebuffer: std::fmt::Debug + Send + Sync + 'static,
    <F as ExportFramebuffer<<A as Allocator>::Buffer>>::Error:
        std::marker::Send + std::marker::Sync + 'static,
    G: AsFd + std::clone::Clone + 'static,
    U: 'static,
{
    /// Like [`initialize_output`](Self::initialize_output), with a list of formats of its own for `crtc`
    ///
    /// The list is tried in order and **is never widened**: if the output cannot be created with any of them,
    /// even with implicit modifiers (which keep the format and drop only the modifier), it is an error, and
    /// not an output in a format the caller did not list. Put an 8 bit format at the end of `formats` to allow it.
    ///
    /// The list is kept as [`set_output_formats`](Self::set_output_formats) does. If the output is not created,
    /// the list that `crtc` had before is put back.
    #[allow(clippy::too_many_arguments)]
    pub fn initialize_output_with_formats<R, E>(
        &mut self,
        crtc: crtc::Handle,
        mode: control::Mode,
        connectors: &[connector::Handle],
        output_mode_source: impl Into<OutputModeSource> + std::fmt::Debug,
        planes: Option<Planes>,
        formats: Vec<DrmFourcc>,
        renderer: &mut R,
        render_elements: &DrmOutputRenderElements<R, E>,
    ) -> DrmOutputManagerResult<DrmOutput<A, F, U, G>, A, F, R>
    where
        E: RenderElement<R>,
        R: Renderer + Bind<Dmabuf>,
        R::TextureId: Texture + 'static,
        R::Error: Send + Sync + 'static,
    {
        let before =
            keep(self.output_formats, crtc, formats).map_err(|_| DrmOutputManagerError::EmptyFormats)?;

        let output = self.initialize_output(
            crtc,
            mode,
            connectors,
            output_mode_source,
            planes,
            renderer,
            render_elements,
        );
        if output.is_err() {
            put_back(self.output_formats, crtc, before);
        }
        output
    }
}

#[cfg(test)]
mod tests;
