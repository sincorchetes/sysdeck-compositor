// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use std::cell::RefCell;

use tracing::error;
use wayland_protocols::wp::primary_selection::zv1::server::{
    zwp_primary_selection_device_manager_v1::{
        self as primary_device_manager, ZwpPrimarySelectionDeviceManagerV1 as PrimaryDeviceManager,
    },
    zwp_primary_selection_device_v1::ZwpPrimarySelectionDeviceV1 as PrimaryDevice,
    zwp_primary_selection_source_v1::ZwpPrimarySelectionSourceV1 as PrimarySource,
};
use wayland_server::{Dispatch, DisplayHandle};

use crate::{
    input::{Seat, SeatHandler},
    wayland::{
        Dispatch2, GlobalData, GlobalDispatch2,
        selection::{device::SelectionDevice, seat_data::SeatData},
    },
};

use super::PrimarySelectionHandler;
use super::{PrimaryDeviceManagerGlobalData, device::PrimaryDeviceUserData, source::PrimarySourceUserData};

impl<D> GlobalDispatch2<PrimaryDeviceManager, D> for PrimaryDeviceManagerGlobalData
where
    D: Dispatch<PrimaryDeviceManager, GlobalData>,
    D: Dispatch<PrimarySource, PrimarySourceUserData>,
    D: Dispatch<PrimaryDevice, PrimaryDeviceUserData>,
    D: PrimarySelectionHandler,
    D: 'static,
{
    fn bind(
        &self,
        _state: &mut D,
        _handle: &DisplayHandle,
        _client: &wayland_server::Client,
        resource: wayland_server::New<PrimaryDeviceManager>,
        data_init: &mut wayland_server::DataInit<'_, D>,
    ) {
        data_init.init(resource, GlobalData);
    }

    fn can_view(&self, client: &wayland_server::Client) -> bool {
        (self.filter)(client)
    }
}

impl<D> Dispatch2<PrimaryDeviceManager, D> for GlobalData
where
    D: Dispatch<PrimarySource, PrimarySourceUserData>,
    D: Dispatch<PrimaryDevice, PrimaryDeviceUserData>,
    D: PrimarySelectionHandler,
    D: SeatHandler,
    D: 'static,
{
    fn request(
        &self,
        _state: &mut D,
        client: &wayland_server::Client,
        _resource: &PrimaryDeviceManager,
        request: primary_device_manager::Request,
        dhandle: &DisplayHandle,
        data_init: &mut wayland_server::DataInit<'_, D>,
    ) {
        match request {
            primary_device_manager::Request::CreateSource { id } => {
                data_init.init(id, PrimarySourceUserData::new(dhandle.clone()));
            }
            primary_device_manager::Request::GetDevice { id, seat: wl_seat } => {
                match Seat::<D>::from_resource(&wl_seat) {
                    Some(seat) => {
                        seat.user_data()
                            .insert_if_missing(|| RefCell::new(SeatData::<D::SelectionUserData>::new()));

                        let device =
                            SelectionDevice::Primary(data_init.init(id, PrimaryDeviceUserData { wl_seat }));

                        let seat_data = seat
                            .user_data()
                            .get::<RefCell<SeatData<D::SelectionUserData>>>()
                            .unwrap();

                        seat_data.borrow_mut().add_device(device);
                    }
                    None => {
                        error!(
                            primary_selection_device = ?id,
                            client = ?client,
                            "Unmanaged seat given to a primary selection device."
                        );
                    }
                }
            }
            primary_device_manager::Request::Destroy => {}
            _ => unreachable!(),
        }
    }
}
