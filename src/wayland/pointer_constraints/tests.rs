// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Unit tests of the pointer constraints

use super::*;
use crate::input::SeatState;
use DisconnectReason::ProtocolError;
use compositor::{CompositorClientState, CompositorHandler, CompositorState, SurfaceUserData};
use std::{os::unix::net::UnixStream, sync::Arc};
use wayland_server::backend::{ClientData, ClientId, DisconnectReason};
use zwp_pointer_constraints_v1::Error::AlreadyConstrained;

#[derive(Default)]
struct TestClientData {
    compositor: CompositorClientState,
    on_disconnect: Mutex<Option<(WlSurface, PointerHandle<TestState>)>>,
    disconnect_check: Mutex<Option<(bool, bool)>>,
}

impl ClientData for TestClientData {
    fn disconnected(&self, _: ClientId, reason: DisconnectReason) {
        if let Some((surface, pointer)) = self.on_disconnect.lock().unwrap().take() {
            let unlocked = surface
                .data::<SurfaceUserData>()
                .unwrap()
                .inner
                .try_lock()
                .is_ok();
            if unlocked {
                with_pointer_constraint(&surface, &pointer, |_| ());
            }
            let matched = matches!(reason, ProtocolError(e) if e.code == AlreadyConstrained as u32);
            *self.disconnect_check.lock().unwrap() = Some((unlocked, matched));
        }
    }
}

struct TestState {
    compositor: CompositorState,
    seat: SeatState<Self>,
    new_constraints: usize,
    destroyed: Vec<ObjectId>,
    manager: ZwpPointerConstraintsV1,
    surface: WlSurface,
    pointer: PointerHandle<Self>,
}

impl CompositorHandler for TestState {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor
    }
    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client.get_data::<TestClientData>().unwrap().compositor
    }
    fn commit(&mut self, _: &WlSurface) {}
}
impl SeatHandler for TestState {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;
    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat
    }
}
impl PointerConstraintsHandler for TestState {
    fn new_constraint(&mut self, surface: &WlSurface, pointer: &PointerHandle<Self>) {
        assert!(
            surface
                .data::<SurfaceUserData>()
                .unwrap()
                .inner
                .try_lock()
                .is_ok()
        );
        assert!(with_pointer_constraint(surface, pointer, |c| c.is_some()));
        self.new_constraints += 1;
    }
    fn remove_constraint(&mut self, _: &WlSurface, _: &PointerHandle<Self>, reason: ConstraintRemove) {
        if let ConstraintRemove::Destroyed(c) = reason {
            self.destroyed.push(c.id());
        }
    }
}
crate::delegate_dispatch2!(TestState);

impl TestState {
    fn with_client(test: impl FnOnce(&mut Self, &Client, &mut DisplayHandle, &UnixStream)) {
        let mut display = wayland_server::Display::new().unwrap();
        let mut dh = display.handle();
        let (server, peer) = UnixStream::pair().unwrap();
        let data = Arc::new(TestClientData::default());
        let client = dh.insert_client(server, data).unwrap();
        let mut state = Self {
            compositor: CompositorState::new::<Self>(&dh),
            seat: SeatState::new(),
            new_constraints: 0,
            destroyed: Vec::new(),
            manager: client.create_resource::<_, _, Self>(&dh, 1, GlobalData).unwrap(),
            surface: SurfaceUserData::test_surface::<Self>(&client, &dh),
            pointer: PointerHandle::new(),
        };
        test(&mut state, &client, &mut dh, &peer);
        drop(peer);
        display.dispatch_clients(&mut state).unwrap();
    }

    fn add(&mut self, client: &Client, dh: &DisplayHandle, locked: bool) -> ObjectId {
        let surface = self.surface.clone();
        let arc = Arc::downgrade(&self.pointer.arc);
        let data = PointerConstraintUserData { surface, arc };
        let lifetime = WEnum::Value(Lifetime::Oneshot);
        let region = Some(RegionAttributes::default());
        let constraint = if locked {
            let lock = client.create_resource::<_, _, Self>(dh, 1, data).unwrap();
            PointerConstraint::locked(lock, lifetime, region)
        } else {
            let confine = client.create_resource::<_, _, Self>(dh, 1, data).unwrap();
            PointerConstraint::confined(confine, lifetime, region)
        };
        let id = constraint.id();
        let (surface, pointer) = (&self.surface.clone(), &self.pointer.clone());
        add_constraint(self, &self.manager.clone(), surface, pointer, constraint);
        id
    }
}

#[test]
fn defunct_oneshot_leaves_replacement_untouched() {
    for (old_locked, new_locked) in [(true, true), (false, false), (false, true), (true, false)] {
        TestState::with_client(|state, client, dh, _| {
            let backend = dh.backend_handle();
            let (surface, pointer) = (&state.surface.clone(), &state.pointer.clone());
            let stale = state.add(client, dh, old_locked);
            with_pointer_constraint(surface, pointer, |c| {
                let c = c.unwrap();
                c.activate();
                c.deactivate();
            });
            let live = state.add(client, dh, new_locked);
            for (id, locked) in [(&stale, old_locked), (&live, new_locked)] {
                set_region(surface, pointer, id, None);
                let hint = (5., 6.).into();
                if locked {
                    set_cursor_position_hint(surface, pointer, id, hint);
                }
                commit_hook(state, dh, surface);
                with_pointer_constraint(surface, pointer, |c| {
                    let c = c.unwrap();
                    assert_eq!(c.id(), live);
                    assert_eq!(c.region().is_none(), *id == live);
                    if let PointerConstraint::Locked(lock) = &*c {
                        assert_eq!(lock.cursor_position_hint(), (*id == live).then_some(hint));
                    }
                });
                let resource = backend.get_object_data(id.clone()).unwrap();
                resource.destroyed(&backend, state, client.id(), id.clone());
                assert_eq!(state.destroyed.len(), usize::from(*id == live));
            }
            assert_eq!(state.destroyed, [live]);
            assert!(with_pointer_constraint(surface, pointer, |c| c.is_none()));
        });
    }
}

#[test]
fn duplicate_preserves_original_and_posts_error_after_unlocking() {
    TestState::with_client(|state, client, dh, peer| {
        let id = state.add(client, dh, true);
        assert_eq!(state.new_constraints, 1);
        let data = client.get_data::<TestClientData>().unwrap();
        *data.on_disconnect.lock().unwrap() = Some((state.surface.clone(), state.pointer.clone()));
        state.add(client, dh, false);
        assert_eq!(state.new_constraints, 1);
        dh.flush_clients().unwrap();
        // The protocol error is the only event sent to this client.
        assert!(rustix::io::ioctl_fionread(peer).unwrap() > 0);
        if let Some((unlocked, matched)) = *data.disconnect_check.lock().unwrap() {
            assert!(unlocked, "surface mutex held during post_error");
            assert!(matched, "expected AlreadyConstrained protocol error");
        }
        let live = with_pointer_constraint(&state.surface, &state.pointer, |c| c.unwrap().id());
        assert_eq!(live, id);
    });
}
