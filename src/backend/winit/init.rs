// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Creating the winit backend

use super::*;

#[derive(Debug)]
pub(super) struct EventLoopAsFd(pub(super) EventLoop);

impl AsFd for EventLoopAsFd {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd_ext().unwrap().as_fd()
    }
}

/// Create a new [`WinitGraphicsBackend`], which implements the
/// [`Renderer`](crate::backend::renderer::Renderer) trait and a corresponding [`WinitEventLoop`].
pub fn init<R>() -> Result<(WinitGraphicsBackend<R>, WinitEventLoop), Error>
where
    R: From<GlesRenderer> + Bind<EGLSurface>,
    crate::backend::SwapBuffersError: From<R::Error>,
{
    init_from_attributes(
        WindowAttributes::default()
            .with_surface_size(LogicalSize::new(1280.0, 800.0))
            .with_title("Smithay")
            .with_visible(true),
    )
}

/// Create a new [`WinitGraphicsBackend`], which implements the [`Renderer`](crate::backend::renderer::Renderer)
/// trait, from a given [`WindowAttributes`] struct and a corresponding
/// [`WinitEventLoop`].
pub fn init_from_attributes<R>(
    attributes: WindowAttributes,
) -> Result<(WinitGraphicsBackend<R>, WinitEventLoop), Error>
where
    R: From<GlesRenderer> + Bind<EGLSurface>,
    crate::backend::SwapBuffersError: From<R::Error>,
{
    init_from_attributes_with_gl_attr(
        attributes,
        GlAttributes {
            version: (3, 0),
            profile: None,
            debug: cfg!(debug_assertions),
            vsync: false,
        },
    )
}

/// Create a new [`WinitGraphicsBackend`], which implements the [`Renderer`](crate::backend::renderer::Renderer)
/// trait, from a given [`WindowAttributes`] struct, as well as given
/// [`GlAttributes`] for further customization of the rendering pipeline and a
/// corresponding [`WinitEventLoop`].
pub fn init_from_attributes_with_gl_attr<R>(
    attributes: WindowAttributes,
    gl_attributes: GlAttributes,
) -> Result<(WinitGraphicsBackend<R>, WinitEventLoop), Error>
where
    R: From<GlesRenderer> + Bind<EGLSurface>,
    crate::backend::SwapBuffersError: From<R::Error>,
{
    let span = info_span!("backend_winit", window = tracing::field::Empty);
    let _guard = span.enter();
    info!("Initializing a winit backend");

    let mut event_loop = EventLoop::builder().build().map_err(Error::EventLoopCreation)?;

    let mut window_event_loop_inner = WinitEventLoopInner {
        window_attributes: attributes,
        scale_factor: 1.0,
        pinch_gesture_state: PinchGestureState::default(),
        key_counter: 0,
        // Will be initialized after window creation
        window: None,
        window_create_error: None,
    };
    let mut initial_events = Vec::new();
    let deadline = Instant::now() + WINDOW_CREATION_TIMEOUT;
    let window = loop {
        if let Some(window) = window_event_loop_inner.window.clone() {
            break window;
        }
        if Instant::now() >= deadline {
            return Err(Error::WindowCreationTimeout);
        }
        event_loop
            .pump_events_ext()
            .ok_or(Error::NotSupported)?
            .pump_app_events(
                Some(Duration::from_millis(10)),
                &mut WinitEventLoopApp {
                    inner: &mut window_event_loop_inner,
                    callback: |evt| initial_events.push(evt),
                },
            );
        if let Some(err) = window_event_loop_inner.window_create_error.take() {
            return Err(err);
        }
    };

    span.record("window", window.id().into_raw());
    debug!("Window created");

    let winit_graphics_backend =
        WinitGraphicsBackend::new_with_gl_attr(window.clone(), &span, gl_attributes)?;

    drop(_guard);

    event_loop.set_control_flow(winit::event_loop::ControlFlow::Poll);
    let event_loop = Generic::new(EventLoopAsFd(event_loop), Interest::READ, calloop::Mode::Level);

    Ok((
        winit_graphics_backend,
        WinitEventLoop {
            inner: window_event_loop_inner,
            fake_token: None,
            event_loop,
            initial_events,
            pending_events: Vec::new(),
            span,
        },
    ))
}
