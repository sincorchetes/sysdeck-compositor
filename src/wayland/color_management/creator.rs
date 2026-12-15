// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `wp_image_description_creator_params_v1`: a client builds a description of its own

use std::sync::Mutex;

use wayland_protocols::wp::color_management::v1::server::{
    wp_color_manager_v1::{Primaries, TransferFunction},
    wp_image_description_creator_icc_v1::{self, WpImageDescriptionCreatorIccV1},
    wp_image_description_creator_params_v1::{self, Error, WpImageDescriptionCreatorParamsV1},
    wp_image_description_info_v1::{self, WpImageDescriptionInfoV1},
    wp_image_description_v1::{Cause, WpImageDescriptionV1},
};
use wayland_server::{Client, DataInit, Dispatch, DisplayHandle, Resource, WEnum};

use super::{
    ColorManagementHandler, ImageDescription,
    manager::{ImageDescriptionData, init_failed, init_ready},
    transfer_for_version,
};
use crate::wayland::{Dispatch2, GlobalData};

#[derive(Debug, Default)]
struct Parameters {
    transfer: Option<TransferFunction>,
    primaries: Option<Primaries>,
}

/// User data of a [`WpImageDescriptionCreatorParamsV1`]
#[derive(Debug, Default)]
pub struct CreatorData(Mutex<Parameters>);

impl CreatorData {
    fn set_transfer(&self, creator: &WpImageDescriptionCreatorParamsV1, transfer: TransferFunction) {
        let mut parameters = self.0.lock().unwrap();
        if parameters.transfer.is_some() {
            creator.post_error(Error::AlreadySet, "the transfer function is already set");
        } else {
            parameters.transfer = Some(transfer);
        }
    }

    fn set_primaries(&self, creator: &WpImageDescriptionCreatorParamsV1, primaries: Primaries) {
        let mut parameters = self.0.lock().unwrap();
        if parameters.primaries.is_some() {
            creator.post_error(Error::AlreadySet, "the primaries are already set");
        } else {
            parameters.primaries = Some(primaries);
        }
    }
}

/// The name a transfer function has for a client of version 2, which is the one compositors keep
fn canonical(transfer: TransferFunction) -> TransferFunction {
    transfer_for_version(transfer, 2)
}

fn unsupported(creator: &WpImageDescriptionCreatorParamsV1, what: &str) {
    creator.post_error(Error::UnsupportedFeature, format!("{what} is not supported"));
}

impl<D> Dispatch2<WpImageDescriptionCreatorParamsV1, D> for CreatorData
where
    D: ColorManagementHandler + Dispatch<WpImageDescriptionV1, ImageDescriptionData> + 'static,
{
    fn request(
        &self,
        state: &mut D,
        _: &Client,
        creator: &WpImageDescriptionCreatorParamsV1,
        request: wp_image_description_creator_params_v1::Request,
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        use wp_image_description_creator_params_v1::Request;
        match request {
            Request::SetTfNamed { tf } => {
                let supported = &state.color_management_state().supported().transfers;
                match tf {
                    WEnum::Value(tf) if supported.contains(&canonical(tf)) => {
                        self.set_transfer(creator, canonical(tf));
                    }
                    _ => creator.post_error(Error::InvalidTf, "the transfer function is not supported"),
                }
            }
            Request::SetPrimariesNamed { primaries } => {
                let supported = &state.color_management_state().supported().primaries;
                match primaries {
                    WEnum::Value(primaries) if supported.contains(&primaries) => {
                        self.set_primaries(creator, primaries);
                    }
                    _ => creator.post_error(Error::InvalidPrimariesNamed, "the primaries are not supported"),
                }
            }
            Request::Create { image_description } => {
                let parameters = self.0.lock().unwrap();
                let (Some(transfer), Some(primaries)) = (parameters.transfer, parameters.primaries) else {
                    creator.post_error(
                        Error::IncompleteSet,
                        "the transfer function and the primaries are required",
                    );
                    init_failed(data_init, image_description, Cause::Unsupported, "incomplete");
                    return;
                };
                let description = ImageDescription::named(primaries, transfer);
                if description.chromaticities == [[0; 2]; 4] {
                    init_failed(
                        data_init,
                        image_description,
                        Cause::Unsupported,
                        "unknown primaries",
                    );
                } else {
                    init_ready(data_init, image_description, description, false);
                }
            }
            Request::SetTfPower { .. } => unsupported(creator, "a power curve"),
            Request::SetPrimaries { .. } => unsupported(creator, "custom primaries"),
            Request::SetLuminances { .. } => unsupported(creator, "custom luminances"),
            Request::SetMasteringDisplayPrimaries { .. } => {
                unsupported(creator, "mastering display primaries")
            }
            Request::SetMasteringLuminance { .. } => unsupported(creator, "a mastering luminance"),
            Request::SetMaxCll { .. } | Request::SetMaxFall { .. } => {
                unsupported(creator, "content light levels");
            }
            _ => unreachable!(),
        }
    }
}

impl<D> Dispatch2<WpImageDescriptionCreatorIccV1, D> for GlobalData
where
    D: Dispatch<WpImageDescriptionV1, ImageDescriptionData> + 'static,
{
    /// The manager already raised the error when the creator was asked for
    fn request(
        &self,
        _state: &mut D,
        _: &Client,
        _creator: &WpImageDescriptionCreatorIccV1,
        request: wp_image_description_creator_icc_v1::Request,
        _dh: &DisplayHandle,
        data_init: &mut DataInit<'_, D>,
    ) {
        if let wp_image_description_creator_icc_v1::Request::Create { image_description } = request {
            init_failed(
                data_init,
                image_description,
                Cause::Unsupported,
                "ICC profiles are not supported",
            );
        }
    }
}

impl<D> Dispatch2<WpImageDescriptionInfoV1, D> for GlobalData {
    /// The object only sends events
    fn request(
        &self,
        _state: &mut D,
        _: &Client,
        _info: &WpImageDescriptionInfoV1,
        request: wp_image_description_info_v1::Request,
        _dh: &DisplayHandle,
        _data_init: &mut DataInit<'_, D>,
    ) {
        let _ = request;
        unreachable!()
    }
}
