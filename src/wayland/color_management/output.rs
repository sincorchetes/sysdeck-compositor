// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wp_color_management_output_v1`: the description of an output

use wayland_protocols::wp::color_management::v1::server::{
    wp_color_management_output_v1::{self, WpColorManagementOutputV1},
    wp_image_description_v1::{Cause, WpImageDescriptionV1},
};
use wayland_server::{Client, DataInit, Dispatch, DisplayHandle};

use super::{
    ColorManagementHandler,
    manager::{ImageDescriptionData, init_failed, init_ready},
};
use crate::{
    output::{Output, WeakOutput},
    wayland::Dispatch2,
};

/// User data of a [`WpColorManagementOutputV1`]
#[derive(Debug)]
pub struct OutputData(Option<WeakOutput>);

impl OutputData {
    pub(crate) fn new(output: Option<Output>) -> Self {
        Self(output.as_ref().map(Output::downgrade))
    }

    /// The output the object is about, unless it is gone
    pub fn output(&self) -> Option<Output> {
        self.0.as_ref().and_then(WeakOutput::upgrade)
    }
}

impl<D> Dispatch2<WpColorManagementOutputV1, D> for OutputData
where
    D: ColorManagementHandler + Dispatch<WpImageDescriptionV1, ImageDescriptionData> + 'static,
{
    fn request(
        &self,
        state: &mut D,
        _: &Client,
        _object: &WpColorManagementOutputV1,
        request: wp_color_management_output_v1::Request,
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            wp_color_management_output_v1::Request::Destroy => {}
            wp_color_management_output_v1::Request::GetImageDescription { image_description } => {
                match self.output() {
                    Some(output) => {
                        let description = state.output_image_description(&output);
                        init_ready(data_init, image_description, description, true);
                    }
                    None => init_failed(
                        data_init,
                        image_description,
                        Cause::NoOutput,
                        "the output no longer exists",
                    ),
                }
            }
            _ => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::OutputData;
    use crate::output::{Output, PhysicalProperties, Subpixel};

    fn output() -> Output {
        Output::new(
            "test".into(),
            PhysicalProperties {
                size: (0, 0).into(),
                subpixel: Subpixel::Unknown,
                make: String::new(),
                model: String::new(),
                serial_number: String::new(),
            },
        )
    }

    #[test]
    fn the_object_does_not_keep_its_output_alive() {
        let output = output();
        let data = OutputData::new(Some(output.clone()));
        assert!(data.output().is_some());
        drop(output);
        assert!(data.output().is_none());
    }

    #[test]
    fn an_object_about_no_output_has_none() {
        assert!(OutputData::new(None).output().is_none());
    }
}
