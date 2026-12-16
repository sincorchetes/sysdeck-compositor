// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The data device handlers of the wl_data_device_manager objects

use std::cell::RefCell;

use tracing::error;
use wayland_server::{
    Dispatch, DisplayHandle,
    protocol::{
        wl_data_device::WlDataDevice,
        wl_data_device_manager::{self, WlDataDeviceManager},
        wl_data_source::WlDataSource,
    },
};

use crate::{
    input::Seat,
    wayland::selection::{device::SelectionDevice, seat_data::SeatData},
    wayland::{Dispatch2, GlobalData, GlobalDispatch2},
};

use super::DataDeviceHandler;
use super::{device::DataDeviceUserData, source::DataSourceUserData};

impl<D> GlobalDispatch2<WlDataDeviceManager, D> for GlobalData
where
    D: Dispatch<WlDataDeviceManager, GlobalData>,
    D: Dispatch<WlDataSource, DataSourceUserData>,
    D: Dispatch<WlDataDevice, DataDeviceUserData>,
    D: DataDeviceHandler,
    D: 'static,
{
    fn bind(
        &self,
        _state: &mut D,
        _handle: &DisplayHandle,
        _client: &wayland_server::Client,
        resource: wayland_server::New<WlDataDeviceManager>,
        data_init: &mut wayland_server::DataInit<'_, D>,
    ) {
        data_init.init(resource, GlobalData);
    }
}

impl<D> Dispatch2<WlDataDeviceManager, D> for GlobalData
where
    D: Dispatch<WlDataSource, DataSourceUserData>,
    D: Dispatch<WlDataDevice, DataDeviceUserData>,
    D: DataDeviceHandler,
    D: 'static,
{
    fn request(
        &self,
        _state: &mut D,
        client: &wayland_server::Client,
        _resource: &WlDataDeviceManager,
        request: wl_data_device_manager::Request,
        dhandle: &DisplayHandle,
        data_init: &mut wayland_server::DataInit<'_, D>,
    ) {
        match request {
            wl_data_device_manager::Request::CreateDataSource { id } => {
                data_init.init(id, DataSourceUserData::new(dhandle.clone()));
            }
            wl_data_device_manager::Request::GetDataDevice { id, seat: wl_seat } => {
                match Seat::<D>::from_resource(&wl_seat) {
                    Some(seat) => {
                        seat.user_data()
                            .insert_if_missing(|| RefCell::new(SeatData::<D::SelectionUserData>::new()));

                        let device =
                            SelectionDevice::DataDevice(data_init.init(id, DataDeviceUserData { wl_seat }));

                        let seat_data = seat
                            .user_data()
                            .get::<RefCell<SeatData<D::SelectionUserData>>>()
                            .unwrap();
                        seat_data.borrow_mut().add_device(device);
                    }
                    None => {
                        error!(client = ?client, data_device = ?id, "Unmanaged seat given to a data device.");
                    }
                }
            }
            _ => unreachable!(),
        }
    }
}
