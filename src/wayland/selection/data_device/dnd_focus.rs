// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The drag and drop focus of a surface

use super::*;

impl<D: SeatHandler + DataDeviceHandler + 'static> DndFocus<D> for WlSurface {
    type OfferData<S: Source> = WlOfferData<S>;

    fn enter<S: Source>(
        &self,
        _data: &mut D,
        dh: &DisplayHandle,
        source: Arc<S>,
        seat: &Seat<D>,
        location: Point<f64, Logical>,
        serial: &Serial,
    ) -> Option<Self::OfferData<S>> {
        let seat_data = seat
            .user_data()
            .get::<RefCell<SeatData<D::SelectionUserData>>>()
            .unwrap()
            .borrow();
        let mut offers = Vec::with_capacity(1);
        let offer_state = Arc::new(Mutex::new(WlOfferState {
            active: true,
            dropped: false,
            accepted: true,
            finished: false,
            chosen_action: WlDndAction::empty(),
        }));

        if source.is_client_local(self) {
            for device in seat_data
                .known_data_devices()
                .filter(|d| d.id().same_client_as(&self.id()))
            {
                device.enter((*serial).into(), self, location.x, location.y, None);
            }
            None
        } else if let Some(metadata) = source.metadata() {
            let handle = dh.backend_handle();
            let client = handle.get_client(self.id()).ok()?;

            for device in seat_data
                .known_data_devices()
                .filter(|d| d.id().same_client_as(&self.id()))
            {
                // create a data offer
                let offer = handle
                    .create_object::<D>(
                        client.clone(),
                        WlDataOffer::interface(),
                        device.version(),
                        Arc::new(WlDndDataOffer {
                            state: offer_state.clone(),
                            source: Mutex::new(Some(source.clone())),
                        }),
                    )
                    .unwrap();
                let offer = WlDataOffer::from_id(dh, offer).unwrap();

                // advertize the offer to the client
                device.data_offer(&offer);

                for mime_type in metadata.mime_types.iter().cloned() {
                    offer.offer(mime_type);
                }
                if offer.version() >= wl_data_offer::EVT_SOURCE_ACTIONS_SINCE {
                    offer.source_actions(DndAction::convert_slice(&metadata.dnd_actions));
                }

                device.enter((*serial).into(), self, location.x, location.y, Some(&offer));

                offers.push(offer);
            }

            Some(WlOfferData {
                state: offer_state,
                source,
                wl_offers: offers,
                last_source_actions: metadata.dnd_actions,
            })
        } else {
            None
        }
    }

    fn motion<S: Source>(
        &self,
        _data: &mut D,
        offer: Option<&mut WlOfferData<S>>,
        seat: &Seat<D>,
        location: Point<f64, Logical>,
        time: InputTime,
    ) {
        let seat_data = seat
            .user_data()
            .get::<RefCell<SeatData<D::SelectionUserData>>>()
            .unwrap()
            .borrow();

        if let Some(offer) = offer {
            if let Some(new_metadata) = offer.source.metadata() {
                if offer.last_source_actions != new_metadata.dnd_actions {
                    for wl_offer in &offer.wl_offers {
                        if wl_offer.version() >= wl_data_offer::EVT_SOURCE_ACTIONS_SINCE {
                            wl_offer.source_actions(DndAction::convert_slice(&new_metadata.dnd_actions));
                        }
                    }

                    offer.last_source_actions = new_metadata.dnd_actions;
                }
            };
        }

        for device in seat_data.known_data_devices() {
            if device.id().same_client_as(&self.id()) {
                device.motion(time.millis(), location.x, location.y);
            }
        }
    }

    fn leave<S: Source>(&self, _data: &mut D, _offer: Option<&mut WlOfferData<S>>, seat: &Seat<D>) {
        let seat_data = seat
            .user_data()
            .get::<RefCell<SeatData<D::SelectionUserData>>>()
            .unwrap()
            .borrow();
        for device in seat_data.known_data_devices() {
            if device.id().same_client_as(&self.id()) {
                device.leave();
            }
        }
    }

    fn drop<S: Source>(&self, _data: &mut D, offer: Option<&mut WlOfferData<S>>, seat: &Seat<D>) {
        let seat_data = seat
            .user_data()
            .get::<RefCell<SeatData<D::SelectionUserData>>>()
            .unwrap()
            .borrow();
        for device in seat_data.known_data_devices() {
            if let Some(ref offer) = offer {
                if device.version() >= wl_data_offer::REQ_SET_ACTIONS_SINCE
                    && offer.state.lock().unwrap().chosen_action.is_empty()
                {
                    continue;
                }
            }
            if device.id().same_client_as(&self.id()) {
                device.drop();
            }
        }
    }
}
