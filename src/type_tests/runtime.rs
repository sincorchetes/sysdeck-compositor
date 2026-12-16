// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use crate::backend::drm::compositor::{FrameError, RenderFrameError};
use crate::input::keyboard::KeyboardHandle;
use crate::input::pointer::PointerHandle;
use crate::input::{Seat, SeatHandler, SeatState};
use crate::utils::user_data::{UserData, UserDataMap};
use crate::utils::{Clock, Monotonic, Realtime, SealedFile, Time};
use crate::wayland::compositor::{CompositorClientState, CompositorHandler, CompositorState};
use crate::wayland::pointer_constraints::PointerConstraintsHandler;
use crate::wayland::shm::{BufferData, ShmState};
use static_assertions::{assert_impl_all, assert_not_impl_any};
use wayland_server::Client;
use wayland_server::protocol::wl_surface::WlSurface;

impl CompositorHandler for Handler {
    fn compositor_state(&mut self) -> &mut CompositorState {
        unreachable!("only the types are checked")
    }
    fn client_compositor_state<'a>(&self, _client: &'a Client) -> &'a CompositorClientState {
        unreachable!("only the types are checked")
    }
    fn commit(&mut self, _surface: &WlSurface) {}
}

impl PointerConstraintsHandler for Handler {}

struct Handler;

impl SeatHandler for Handler {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;
    fn seat_state(&mut self) -> &mut SeatState<Self> {
        unreachable!("only the types are checked")
    }
}

assert_impl_all!(UserData: Send, Sync);
assert_impl_all!(UserDataMap: Send, Sync);
assert_impl_all!(Clock<Monotonic>: Send, Sync);
assert_impl_all!(Clock<Realtime>: Send, Sync);
assert_impl_all!(Time<Monotonic>: Copy, Send, Sync);
assert_impl_all!(SealedFile: Send, Sync);
assert_impl_all!(BufferData: Copy, Send, Sync);
assert_impl_all!(ShmState: Send, Sync);

assert_impl_all!(PointerHandle<Handler>: Clone);
assert_impl_all!(KeyboardHandle<Handler>: Clone);
assert_impl_all!(Seat<Handler>: Clone);

type TestError = std::io::Error;
assert_impl_all!(FrameError<TestError, TestError, TestError>: std::error::Error, Send, Sync);
assert_not_impl_any!(RenderFrameError<TestError, TestError, TestError, TestError>: Copy);
