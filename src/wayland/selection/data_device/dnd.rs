// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The offers and the logic of a drag and drop

use super::*;

#[derive(Debug)]
pub(super) struct WlOfferState {
    pub(super) active: bool,
    pub(super) dropped: bool,
    pub(super) accepted: bool,
    pub(super) finished: bool,
    pub(super) chosen_action: WlDndAction,
}

pub(super) struct WlDndDataOffer<S: Source> {
    pub(super) state: Arc<Mutex<WlOfferState>>,
    pub(super) source: Mutex<Option<Arc<S>>>,
}

impl<D, S> ObjectData<D> for WlDndDataOffer<S>
where
    D: DataDeviceHandler,
    D: 'static,
    S: Source,
{
    fn request(
        self: Arc<Self>,
        dh: &Handle,
        handler: &mut D,
        _client_id: ClientId,
        msg: Message<ObjectId, OwnedFd>,
    ) -> Option<Arc<dyn ObjectData<D>>> {
        let dh = DisplayHandle::from(dh.clone());
        if let Ok((resource, request)) = WlDataOffer::parse_request(&dh, msg) {
            handle_dnd(handler, &resource, request, &self);
        }

        None
    }

    fn destroyed(
        self: Arc<Self>,
        _handle: &Handle,
        _data: &mut D,
        _client_id: ClientId,
        _object_id: ObjectId,
    ) {
    }
}

pub(super) fn handle_dnd<D, S>(
    handler: &mut D,
    offer: &WlDataOffer,
    request: wl_data_offer::Request,
    data: &WlDndDataOffer<S>,
) where
    D: DataDeviceHandler,
    D: 'static,
    S: Source,
{
    use self::wl_data_offer::Request;
    let mut source = data.source.lock().unwrap();
    let mut data = data.state.lock().unwrap();
    match request {
        Request::Accept { mime_type, .. } => {
            if let Some(source) = source.as_ref() {
                data.accepted = match &mime_type {
                    Some(mtype) => source
                        .metadata()
                        .is_some_and(|meta| meta.mime_types.contains(mtype)),
                    None => false,
                };
                source.accepted(mime_type);
            } else if data.finished {
                offer.post_error(
                    wl_data_offer::Error::InvalidFinish,
                    "Accept request after Finish.",
                );
            }
        }
        Request::Receive { mime_type, fd } => {
            if let Some(source) = source.as_ref() {
                // check if the source and associated mime type is still valid
                let valid = source
                    .metadata()
                    .is_some_and(|meta| meta.mime_types.contains(&mime_type))
                    && source.alive()
                    && data.active;
                if valid {
                    source.send(&mime_type, fd);
                }
            } else if data.finished {
                offer.post_error(
                    wl_data_offer::Error::InvalidFinish,
                    "Receive request after Finish.",
                );
            }
        }
        Request::Destroy => {
            if data.dropped && !data.finished {
                if let Some(source) = source.as_ref() {
                    match after_drop(offer.version(), data.accepted) {
                        AfterDrop::Finish => source.finished(),
                        AfterDrop::Cancel => source.cancel(),
                    }
                }
            }
        }
        Request::Finish => {
            if data.chosen_action.is_empty() {
                offer.post_error(
                    wl_data_offer::Error::InvalidFinish,
                    "Cannot finish a data offer with no valid action.",
                );
                return;
            }
            if let Some(source) = source.take() {
                if data.accepted {
                    source.finished();
                }
            } else if data.finished {
                offer.post_error(
                    wl_data_offer::Error::InvalidFinish,
                    "Cannot finish a data offer, which was finished already.",
                );
            }
            data.active = false;
            data.finished = true;
        }
        Request::SetActions {
            dnd_actions,
            preferred_action,
        } => {
            if let Some(source) = source.as_ref() {
                let dnd_actions = dnd_actions.into_result().unwrap_or(WlDndAction::None);
                let preferred_action = preferred_action.into_result().unwrap_or(WlDndAction::None);

                // preferred_action must only contain one bitflag at the same time
                if ![
                    WlDndAction::None,
                    WlDndAction::Move,
                    WlDndAction::Copy,
                    WlDndAction::Ask,
                ]
                .contains(&preferred_action)
                {
                    offer.post_error(wl_data_offer::Error::InvalidAction, "Invalid preferred action.");
                    return;
                }

                let source_actions = source
                    .metadata()
                    .map(|meta| DndAction::convert_slice(&meta.dnd_actions))
                    .unwrap_or_else(WlDndAction::empty);
                let possible_actions = source_actions & dnd_actions;
                let chosen_action = handler.action_choice(possible_actions, preferred_action);
                // check that the user provided callback respects that one precise action should be chosen
                debug_assert!(
                    [
                        WlDndAction::None,
                        WlDndAction::Move,
                        WlDndAction::Copy,
                        WlDndAction::Ask
                    ]
                    .contains(&chosen_action),
                    "Only one precise action should be chosen"
                );
                if chosen_action != data.chosen_action {
                    data.chosen_action = chosen_action;
                    if offer.version() >= wl_data_offer::EVT_ACTION_SINCE {
                        offer.action(chosen_action);
                    }
                    // A handler that chose several actions is a bug of its own; the source then hears None.
                    source.choose_action(
                        DndAction::unwrap_single(&DndAction::vec_from_wl(chosen_action))
                            .unwrap_or(DndAction::None),
                    );
                }
            } else if data.finished {
                offer.post_error(
                    wl_data_offer::Error::InvalidFinish,
                    "SetActions request after Finish.",
                );
            }
        }
        _ => unreachable!(),
    }
}

/// Type implementing [`OfferData`] for wl_data_offer based DnD sources
#[derive(Debug)]
pub struct WlOfferData<S: Source> {
    pub(super) state: Arc<Mutex<WlOfferState>>,
    pub(super) source: Arc<S>,
    pub(super) last_source_actions: SmallVec<[DndAction; 3]>,
    #[allow(dead_code)]
    pub(super) wl_offers: Vec<wl_data_offer::WlDataOffer>,
}

impl<S: Source> OfferData for WlOfferData<S> {
    fn disable(&self) {
        self.state.lock().unwrap().active = false;
        self.source.choose_action(DndAction::None);
        for offer in &self.wl_offers {
            if let Some(data) = offer
                .object_data()
                .and_then(|arc| arc.downcast_ref::<WlDndDataOffer<S>>())
            {
                data.source.lock().unwrap().take();
            }
        }
    }

    fn drop(&self) {
        self.state.lock().unwrap().dropped = true;
    }

    fn validated(&self) -> bool {
        let data = self.state.lock().unwrap();
        let requires_action = self
            .wl_offers
            .iter()
            .any(|o| o.version() >= wl_data_offer::REQ_SET_ACTIONS_SINCE);
        data.accepted && (!requires_action || !data.chosen_action.is_empty())
    }
}
