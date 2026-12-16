// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The wp_cursor_shape_manager global and its dispatch.

use super::*;

/// State of the cursor shape manager.
#[derive(Debug)]
pub struct CursorShapeManagerState {
    pub(super) global: GlobalId,
}

impl CursorShapeManagerState {
    /// Register new [CursorShapeManager] global.
    pub fn new<D>(display: &DisplayHandle) -> Self
    where
        D: GlobalDispatch<CursorShapeManager, GlobalData>,
        D: Dispatch<CursorShapeManager, GlobalData>,
        D: SeatHandler,
        D: 'static,
    {
        let global = display.create_global::<D, CursorShapeManager, _>(2, GlobalData);
        Self { global }
    }

    /// [CursorShapeManager] GlobalId getter.
    pub fn global(&self) -> GlobalId {
        self.global.clone()
    }
}

impl<D> GlobalDispatch2<CursorShapeManager, D> for GlobalData
where
    D: Dispatch<CursorShapeManager, GlobalData>,
    D: SeatHandler,
    D: 'static,
{
    fn bind(
        &self,
        _state: &mut D,
        _handle: &DisplayHandle,
        _client: &wayland_server::Client,
        resource: wayland_server::New<CursorShapeManager>,
        data_init: &mut wayland_server::DataInit<'_, D>,
    ) {
        data_init.init(resource, GlobalData);
    }
}

impl<D> Dispatch2<CursorShapeManager, D> for GlobalData
where
    D: Dispatch<CursorShapeDevice, CursorShapeDeviceUserData<D>>,
    D: SeatHandler,
    D: 'static,
{
    fn request(
        &self,
        state: &mut D,
        _client: &wayland_server::Client,
        _resource: &CursorShapeManager,
        request: <CursorShapeManager as wayland_server::Resource>::Request,
        _dhandle: &DisplayHandle,
        data_init: &mut wayland_server::DataInit<'_, D>,
    ) {
        match request {
            ManagerRequest::GetPointer {
                cursor_shape_device,
                pointer,
            } => {
                // A pointer that is gone leaves the device inert, as the protocol says.
                let seat = PointerHandle::from_resource(&pointer).and_then(|handle| {
                    state
                        .seat_state()
                        .seats
                        .iter()
                        .find(|seat| seat.get_pointer().is_some_and(|h| h == handle))
                        .cloned()
                });

                let inner = match seat {
                    Some(seat) => CursorShapeDeviceUserDataInner::Pointer {
                        seat: seat.downgrade(),
                    },
                    None => CursorShapeDeviceUserDataInner::Inert,
                };
                data_init.init(cursor_shape_device, CursorShapeDeviceUserData(inner));
            }
            ManagerRequest::GetTabletToolV2 {
                cursor_shape_device,
                tablet_tool,
            } => {
                data_init.init(
                    cursor_shape_device,
                    CursorShapeDeviceUserData(CursorShapeDeviceUserDataInner::Tablet(
                        tablet_tool.downgrade(),
                    )),
                );
            }
            ManagerRequest::Destroy => {}
            _ => unreachable!(),
        }
    }
}
