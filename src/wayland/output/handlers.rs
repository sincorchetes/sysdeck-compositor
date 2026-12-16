// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

use std::sync::{Arc, atomic::Ordering};

use portable_atomic::AtomicF64;
use tracing::{trace, warn, warn_span};
use wayland_protocols::xdg::xdg_output::zv1::server::{
    zxdg_output_manager_v1::{self, ZxdgOutputManagerV1},
    zxdg_output_v1::{self, ZxdgOutputV1},
};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, New, Resource,
    protocol::wl_output::{self, Mode as WMode, WlOutput},
};

use crate::wayland::{Dispatch2, GlobalData, GlobalDispatch2, compositor::CompositorHandler};

use super::{Output, OutputHandler, OutputUserData, WlOutputData, xdg::XdgOutput};

/*
 * Wl Output
 */

impl<D> GlobalDispatch2<WlOutput, D> for WlOutputData
where
    D: Dispatch<WlOutput, OutputUserData>,
    D: OutputHandler,
    D: CompositorHandler,
    D: 'static,
{
    fn bind(
        &self,
        state: &mut D,
        _dh: &DisplayHandle,
        client: &Client,
        resource: New<WlOutput>,
        data_init: &mut DataInit<'_, D>,
    ) {
        let client_scale = state.client_compositor_state(client).clone_client_scale();
        let output = data_init.init(
            resource,
            OutputUserData {
                output: self.output.downgrade(),
                last_client_scale: AtomicF64::new(client_scale.load(Ordering::Acquire)),
                client_scale,
            },
        );

        let mut inner = self.output.inner.0.lock().unwrap();

        let span = warn_span!("output_bind", name = inner.name);
        let _enter = span.enter();

        trace!("New WlOutput global instantiated");

        if inner.modes.is_empty() {
            warn!("Output is used with no modes set");
        }
        if inner.current_mode.is_none() {
            warn!("Output is used with no current mod set");
        }
        if inner.preferred_mode.is_none() {
            warn!("Output is used with not preferred mode set");
        }

        inner.send_geometry_to(&output);

        for &mode in &inner.modes {
            let mut flags = WMode::empty();
            if Some(mode) == inner.current_mode {
                flags |= WMode::Current;
            }
            if Some(mode) == inner.preferred_mode {
                flags |= WMode::Preferred;
            }
            output.mode(flags, mode.size.w, mode.size.h, mode.refresh);
        }

        if output.version() >= 4 {
            output.name(inner.name.clone());
            output.description(inner.description.clone())
        }

        if output.version() >= 2 {
            output.scale(inner.scale.integer_scale());
            output.done();
        }

        // Send enter for surfaces already on this output.
        for surface in &inner.surfaces {
            if let Ok(surface) = surface.upgrade() {
                if surface.client().as_ref() == Some(client) {
                    surface.enter(&output);
                }
            }
        }

        inner.instances.push(output.downgrade());

        drop(inner);
        state.output_bound(self.output.clone(), output);
    }

    fn can_view(&self, client: &Client) -> bool {
        (self.filter)(client)
    }
}

impl<D> Dispatch2<WlOutput, D> for OutputUserData {
    fn request(
        &self,
        _state: &mut D,
        _client: &Client,
        _resource: &WlOutput,
        _request: wl_output::Request,
        _dhandle: &DisplayHandle,
        _data_init: &mut DataInit<'_, D>,
    ) {
    }

    fn destroyed(&self, _state: &mut D, _client_id: wayland_server::backend::ClientId, output: &WlOutput) {
        if let Some(o) = self.output.upgrade() {
            o.inner
                .0
                .lock()
                .unwrap()
                .instances
                .retain(|o| o.id() != output.id());
        }
    }
}

/*
 * XDG Output
 */

impl<D> GlobalDispatch2<ZxdgOutputManagerV1, D> for GlobalData
where
    D: Dispatch<ZxdgOutputManagerV1, GlobalData>,
    D: Dispatch<ZxdgOutputV1, XdgOutputUserData>,
    D: 'static,
{
    fn bind(
        &self,
        _state: &mut D,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: New<ZxdgOutputManagerV1>,
        data_init: &mut DataInit<'_, D>,
    ) {
        data_init.init(resource, GlobalData);
    }
}

impl<D> Dispatch2<ZxdgOutputManagerV1, D> for GlobalData
where
    D: Dispatch<ZxdgOutputV1, XdgOutputUserData>,
    D: CompositorHandler,
    D: 'static,
{
    fn request(
        &self,
        state: &mut D,
        client: &Client,
        _resource: &ZxdgOutputManagerV1,
        request: zxdg_output_manager_v1::Request,
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            zxdg_output_manager_v1::Request::GetXdgOutput {
                id,
                output: wl_output,
            } => {
                let client_scale = state.client_compositor_state(client).clone_client_scale();
                let user_data = xdg_output_user_data(&wl_output, client_scale);
                let xdg_output = user_data.xdg_output.clone();
                // The object is made in any case, a request that makes one has to
                let id = data_init.init(id, user_data);

                // An output that was unplugged while the request was on its way has nothing to report:
                // the object stays as it is, silent, until the client destroys it
                if let Some(xdg_output) = xdg_output {
                    xdg_output.add_instance(&id, &wl_output);
                }
            }
            zxdg_output_manager_v1::Request::Destroy => {}
            _ => {}
        }
    }
}

/// User data of Xdg Output
#[derive(Debug)]
pub struct XdgOutputUserData {
    /// `None` if the output was gone when the object was asked for
    xdg_output: Option<XdgOutput>,
    pub(super) last_client_scale: AtomicF64,
    pub(super) client_scale: Arc<AtomicF64>,
}

/// The user data of a `zxdg_output_v1` for the output a `wl_output` stands for
fn xdg_output_user_data(wl_output: &WlOutput, client_scale: Arc<AtomicF64>) -> XdgOutputUserData {
    let xdg_output = Output::from_resource(wl_output).map(|output| {
        let mut inner = output.inner.0.lock().unwrap();
        if let Some(existing) = inner.xdg_output.clone() {
            existing
        } else {
            let created = XdgOutput::new(&inner);
            inner.xdg_output = Some(created.clone());
            created
        }
    });

    XdgOutputUserData {
        xdg_output,
        last_client_scale: AtomicF64::new(client_scale.load(Ordering::Acquire)),
        client_scale,
    }
}

impl<D> Dispatch2<ZxdgOutputV1, D> for XdgOutputUserData {
    fn request(
        &self,
        _state: &mut D,
        _client: &Client,
        _resource: &ZxdgOutputV1,
        _request: zxdg_output_v1::Request,
        _dhandle: &DisplayHandle,
        _data_init: &mut DataInit<'_, D>,
    ) {
    }

    fn destroyed(
        &self,
        _state: &mut D,
        _client_id: wayland_server::backend::ClientId,
        xdg_output: &ZxdgOutputV1,
    ) {
        if let Some(own) = &self.xdg_output {
            own.inner
                .lock()
                .unwrap()
                .instances
                .retain(|o| o.id() != xdg_output.id());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        output::{PhysicalProperties, Subpixel},
        wayland::test_support::TestServer,
    };

    fn an_output() -> Output {
        Output::new(
            "test".into(),
            PhysicalProperties {
                size: (300, 200).into(),
                subpixel: Subpixel::Unknown,
                make: "make".into(),
                model: "model".into(),
                serial_number: "serial".into(),
            },
        )
    }

    #[test]
    fn an_output_that_exists_gets_its_xdg_output() {
        let server = TestServer::new();
        let output = an_output();
        let wl_output = server.wl_output(&output);

        let first = xdg_output_user_data(&wl_output, Arc::new(AtomicF64::new(1.0)));
        let second = xdg_output_user_data(&wl_output, Arc::new(AtomicF64::new(1.0)));

        let (first, second) = (first.xdg_output.unwrap(), second.xdg_output.unwrap());
        assert!(
            Arc::ptr_eq(&first.inner, &second.inner),
            "one xdg output per output"
        );
    }

    #[test]
    fn an_output_that_was_unplugged_gets_a_silent_xdg_output_not_a_panic() {
        let server = TestServer::new();
        let output = an_output();
        let wl_output = server.wl_output(&output);
        drop(output);

        let user_data = xdg_output_user_data(&wl_output, Arc::new(AtomicF64::new(1.0)));

        assert!(user_data.xdg_output.is_none());
    }
}
