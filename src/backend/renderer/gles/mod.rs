// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Implementation of the rendering traits using OpenGL ES 2

// GL calls are all unsafe, so not very helpful in this module.
#![allow(unsafe_op_in_unsafe_fn)]

use core::slice;
use glam::{Affine2, Mat3, Vec2};
use std::{
    collections::HashMap,
    ffi::{CStr, CString},
    fmt,
    marker::PhantomData,
    mem,
    os::raw::c_char,
    ptr,
    rc::Rc,
    sync::{
        Arc, Mutex, RwLock, RwLockWriteGuard, TryLockError,
        atomic::{AtomicBool, AtomicPtr, Ordering},
        mpsc::{self, Sender},
    },
};
use tracing::{Level, debug, error, info, info_span, instrument, span, span::EnteredSpan, trace, warn};

pub mod element;
#[cfg(test)]
mod element_fallback_tests;
#[cfg(test)]
mod element_tests;
#[cfg(test)]
mod element_tint_tests;
mod error;
pub mod format;
mod shaders;
#[cfg(test)]
mod solid_element_tests;
mod texture;
mod uniform;
mod version;

pub use error::*;
use format::*;
pub use shaders::*;
pub use texture::*;
pub use uniform::*;

use crate::backend::renderer::FrameContext;

use self::version::GlVersion;

use super::{
    Bind, Color32F, ContextId, DebugFlags, ExportMem, Frame, ImportDma, ImportMem, Offscreen, Renderer,
    RendererSuper, Texture, TextureFilter, TextureMapping, sync::SyncPoint,
};
use crate::{
    backend::{
        allocator::{
            Buffer, Format, Fourcc,
            dmabuf::{Dmabuf, WeakDmabuf},
            format::{FormatSet, get_bpp, get_opaque, has_alpha},
        },
        egl::{
            EGLContext, EGLDevice, EGLSurface, MakeCurrentError,
            fence::EGLFence,
            ffi::egl::{self as ffi_egl, types::EGLImage},
        },
    },
    utils::{Buffer as BufferCoord, Physical, Rectangle, Size, Transform},
};

#[cfg(feature = "wayland_frontend")]
use super::{ImportDmaWl, ImportMemWl};
#[cfg(feature = "wayland_frontend")]
use crate::wayland::shm::shm_format_to_fourcc;
#[cfg(feature = "wayland_frontend")]
use wayland_server::protocol::wl_buffer;

#[allow(clippy::all, missing_docs, missing_debug_implementations)]
pub mod ffi {
    include!(concat!(env!("OUT_DIR"), "/gl_bindings.rs"));
}

enum CleanupResource {
    Texture(ffi::types::GLuint),
    FramebufferObject(ffi::types::GLuint),
    RenderbufferObject(ffi::types::GLuint),
    EGLImage(EGLImage),
    Mapping(ffi::types::GLuint, *const std::ffi::c_void),
    Program(ffi::types::GLuint),
    Sync(ffi::types::GLsync),
}
unsafe impl Send for CleanupResource {}

#[derive(Debug)]
struct GlesBufferInner {
    dmabuf: WeakDmabuf,
    image: EGLImage,
    rbo: ffi::types::GLuint,
    fbo: ffi::types::GLuint,
    destruction_callback_sender: Sender<CleanupResource>,
}

#[derive(Debug, Clone)]
struct GlesBuffer(Rc<GlesBufferInner>);

/// Offscreen render surface
///
/// Usually more performant than using a texture as a framebuffer.
/// Can be read out, but not used like a texture otherwise.
#[derive(Debug, Clone)]
pub struct GlesRenderbuffer(Arc<GlesRenderbufferInternal>);

#[derive(Debug)]
struct GlesRenderbufferInternal {
    rbo: ffi::types::GLuint,
    format: ffi::types::GLenum,
    has_alpha: bool,
    size: Size<i32, BufferCoord>,
    destruction_callback_sender: Sender<CleanupResource>,
}
unsafe impl Send for GlesRenderbufferInternal {}
unsafe impl Sync for GlesRenderbufferInternal {}

/// A GL framebuffer
#[derive(Debug)]
pub struct GlesTarget<'a>(GlesTargetInternal<'a>);

#[derive(Debug)]
enum GlesTargetInternal<'a> {
    Image {
        // TODO: Ideally we would be able to share the texture between renderers with shared EGLContexts though.
        // But we definitely don't want to add user data to a dmabuf to facilitate this. Maybe use the EGLContexts userdata for storing the buffers?
        buf: GlesBuffer,
        dmabuf: &'a mut Dmabuf,
    },
    Surface {
        surface: &'a mut EGLSurface,
    },
    Texture {
        // The guard borrows from the texture: fields are dropped in the order they are written, so it has
        // to come first. `bind` of a dmabuf extends its lifetime, and what keeps the texture alive then is
        // the reference this variant holds (and the cache of the renderer), never the caller.
        sync_lock: RwLockWriteGuard<'a, TextureSync>,
        texture: GlesTexture,
        fbo: ffi::types::GLuint,
        destruction_callback_sender: Sender<CleanupResource>,
    },
    Renderbuffer {
        buf: &'a mut GlesRenderbuffer,
        fbo: ffi::types::GLuint,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Capabilities of the [`GlesRenderer`]
pub enum Capability {
    /// GlesRenderer supports Instancing for render optimizations
    Instancing,
    /// GlesRenderer supports 10 bit formats
    _10Bit,
    /// GlesRenderer supports creating of Renderbuffers with usable formats
    Renderbuffer,
    /// GlesRenderer supports fencing
    Fencing,
    /// GlesRenderer supports fencing and exporting it to EGL
    ExportFence,
    /// GlesRenderer supports GL debug
    Debug,
}

/// GL resources need to be destroyed with a context active on the current thread,
/// so `Drop` impls don't directly destroy objects, and instead send messages
/// to free resources on periodic calls to `cleanup`.
///
/// Stored as `EGLContext` user data, so shared contexts can share cleanup. And
/// destroying one renderer will not leak resources, but allow another renderer
/// with a shared context to clean them up.
struct GlesCleanup {
    receiver: Mutex<mpsc::Receiver<CleanupResource>>,
    sender: mpsc::Sender<CleanupResource>,
}

/// A renderer utilizing OpenGL ES
pub struct GlesRenderer {
    // state
    min_filter: TextureFilter,
    max_filter: TextureFilter,
    debug_flags: DebugFlags,

    // internals
    egl: EGLContext,
    gl: ffi::Gles2,

    // optionals
    gl_version: GlVersion,
    pub(crate) extensions: Vec<String>,
    is_software: bool,
    capabilities: Vec<Capability>,

    // shaders
    tex_program: GlesTexProgram,
    solid_program: GlesSolidProgram,

    // caches
    buffers: Vec<GlesBuffer>,
    dmabuf_cache: HashMap<WeakDmabuf, GlesTexture>,
    vbos: [ffi::types::GLuint; 2],
    vertices: Vec<f32>,
    non_opaque_damage: Vec<Rectangle<i32, Physical>>,
    opaque_damage: Vec<Rectangle<i32, Physical>>,

    // markers
    _not_send: PhantomData<*mut ()>,

    // debug
    span: tracing::Span,
    gl_debug_span: Option<*mut tracing::Span>,
    // profiling
}

/// Handle to the currently rendered frame during [`GlesRenderer::render`](Renderer::render).
///
/// Leaking this frame will cause a variety of problems:
/// - It might prevent the frame from synchronizing the rendered framebuffer causing glitches.
/// - Depending on the bound target this can deadlock, if the same target is used later in any way.
/// - Additionally parts of the GL state might not be reset correctly, causing unexpected results for later render commands.
/// - The internal GL context and framebuffer will remain valid, no re-creation will be necessary.
pub struct GlesFrame<'frame, 'buffer> {
    renderer: &'frame mut GlesRenderer,
    target: &'frame mut GlesTarget<'buffer>,
    current_projection: Mat3,
    transform: Transform,
    size: Size<i32, Physical>,
    tex_program_override: Option<(GlesTexProgram, Vec<Uniform<'static>>)>,
    finished: AtomicBool,

    span: EnteredSpan,
}

#[cfg(test)]
mod api_tests;
mod bind;
mod buffer;
mod cleanup;
mod color_transform;
#[cfg(test)]
mod context_activation_tests;
mod debug;
#[cfg(test)]
mod draw_fallback_tests;
mod draw_pixel_shader;
mod draw_solid;
#[cfg(test)]
mod draw_tests;
mod draw_texture;
mod draw_texture_from_to;
#[cfg(test)]
mod draw_texture_tests;
mod export_mem;
#[cfg(test)]
mod format_tests;
mod frame_core;
mod frame_guard;
mod frame_trait;
#[cfg(test)]
mod hdr_target_tests;
mod import_dma;
mod import_mem;
mod import_mem_wl;
mod init;
mod renderer_api;
mod renderer_misc;
mod renderer_trait;
#[cfg(test)]
mod scanout_dmabuf_tests;
#[cfg(any(feature = "renderer_test", test))]
mod software;
mod target;
#[cfg(test)]
mod tests;

pub use color_transform::color_transform_uniforms;
use debug::gl_debug_log;
use frame_core::build_texture_mat;
pub use frame_guard::GlesFrameGuard;
use frame_trait::{INSTANCED_VERTS, OUTPUT_VERTS, TRIANGLE_VERTS};
use import_mem_wl::{SUPPORTED_MEM_FORMATS_2, SUPPORTED_MEM_FORMATS_3};
#[cfg(any(feature = "renderer_test", test))]
pub use software::software_renderer;
