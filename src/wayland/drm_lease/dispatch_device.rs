// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The device and connector objects of the protocol

use super::*;

impl<D> GlobalDispatch2<wp_drm_lease_device_v1::WpDrmLeaseDeviceV1, D> for DrmLeaseDeviceGlobalData
where
    D: DrmLeaseHandler
        + Dispatch<wp_drm_lease_connector_v1::WpDrmLeaseConnectorV1, DrmLeaseConnectorData>
        + Dispatch<wp_drm_lease_device_v1::WpDrmLeaseDeviceV1, DrmLeaseDeviceData>
        + 'static,
{
    fn bind(
        &self,
        state: &mut D,
        dh: &DisplayHandle,
        client: &Client,
        resource: New<wp_drm_lease_device_v1::WpDrmLeaseDeviceV1>,
        data_init: &mut DataInit<'_, D>,
    ) {
        let wp_drm_lease_device = data_init.init(resource, DrmLeaseDeviceData { node: self.node });

        let Ok(fd) = get_non_master_fd(&self.path) else {
            // `released` is a destructor event, and the backend panics when one is sent on the object the
            // bind is still creating. The device is announced complete instead, with no fd and no connectors,
            // and it is not tracked, so it never gets any.
            wp_drm_lease_device.done();
            return;
        };

        let drm_lease_state = state.drm_lease_state(self.node);
        wp_drm_lease_device.drm_fd(fd.as_fd());
        for connector in drm_lease_state.connectors.iter_mut().filter(|c| c.enabled) {
            if let Some(id) = connector.new_instance::<D>(dh, client) {
                wp_drm_lease_device.connector(&id);
                connector.send_info(&id);
            }
        }
        wp_drm_lease_device.done();

        drm_lease_state.known_lease_devices.push(wp_drm_lease_device);
    }

    fn can_view(&self, client: &Client) -> bool {
        (self.filter)(client)
    }
}

#[doc(hidden)]
#[derive(Debug)]
pub struct DrmLeaseDeviceData {
    pub(super) node: DrmNode,
}

impl<D> Dispatch2<wp_drm_lease_device_v1::WpDrmLeaseDeviceV1, D> for DrmLeaseDeviceData
where
    D: DrmLeaseHandler
        + Dispatch<wp_drm_lease_request_v1::WpDrmLeaseRequestV1, DrmLeaseRequestData, D>
        + 'static,
{
    fn request(
        &self,
        _state: &mut D,
        _client: &Client,
        resource: &wp_drm_lease_device_v1::WpDrmLeaseDeviceV1,
        request: <wp_drm_lease_device_v1::WpDrmLeaseDeviceV1 as Resource>::Request,
        _dhandle: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            wp_drm_lease_device_v1::Request::CreateLeaseRequest { id } => {
                data_init.init(
                    id,
                    DrmLeaseRequestData {
                        node: self.node,
                        connectors: Mutex::new(Vec::new()),
                    },
                );
            }
            // `destroyed` takes the device out of the known ones
            wp_drm_lease_device_v1::Request::Release => resource.released(),
            _ => {}
        }
    }

    fn destroyed(
        &self,
        state: &mut D,
        _client: wayland_server::backend::ClientId,
        resource: &wp_drm_lease_device_v1::WpDrmLeaseDeviceV1,
    ) {
        state
            .drm_lease_state(self.node)
            .known_lease_devices
            .retain(|device| device != resource);
    }
}

#[doc(hidden)]
#[derive(Debug)]
pub struct DrmLeaseConnectorData {
    pub(super) node: DrmNode,
}

impl<D> Dispatch2<wp_drm_lease_connector_v1::WpDrmLeaseConnectorV1, D> for DrmLeaseConnectorData
where
    D: DrmLeaseHandler + 'static,
{
    fn request(
        &self,
        _state: &mut D,
        _client: &Client,
        _resource: &wp_drm_lease_connector_v1::WpDrmLeaseConnectorV1,
        _request: <wp_drm_lease_connector_v1::WpDrmLeaseConnectorV1 as Resource>::Request,
        _dhandle: &DisplayHandle,
        _data_init: &mut DataInit<'_, D>,
    ) {
    }

    fn destroyed(
        &self,
        state: &mut D,
        _client: wayland_server::backend::ClientId,
        resource: &wp_drm_lease_connector_v1::WpDrmLeaseConnectorV1,
    ) {
        let drm_lease_state = state.drm_lease_state(self.node);
        drm_lease_state.connectors.iter_mut().for_each(|connector| {
            connector.known_instances.retain(|obj| obj != resource);
        });
    }
}
