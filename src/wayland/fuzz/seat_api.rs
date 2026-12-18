// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The fuzzer client driven by hand, to ask the seat about what it keeps for the client

use super::client::FuzzClient;

impl FuzzClient {
    /// Whether the seat recognizes the first `wl_seat` of the client as its own
    #[cfg(test)]
    pub(crate) fn seat_owns_a_resource(&self) -> bool {
        match self.objects_of("wl_seat").first() {
            Some(id) => self
                .selection_seat()
                .owns(&self.resource::<wayland_server::protocol::wl_seat::WlSeat>(*id)),
            None => false,
        }
    }

    /// How many `wl_seat` the client has, as the seat counts them
    #[cfg(test)]
    pub(crate) fn seat_resources_of_client(&self) -> usize {
        self.selection_seat().client_seats(&self.client).len()
    }

    /// Whether the seat has a global
    #[cfg(test)]
    pub(crate) fn seat_has_global(&self) -> bool {
        self.selection_seat().global().is_some()
    }
}

impl FuzzClient {
    /// Whether `PointerHandle::from_resource` finds the `wl_pointer`, and how many pointers the seat knows
    /// of the client
    #[cfg(test)]
    pub(crate) fn pointers_of_client(&self, pointer: u32) -> (bool, usize) {
        use crate::input::pointer::PointerHandle;
        use wayland_server::protocol::wl_pointer::WlPointer;

        let handle = self
            .selection_seat()
            .get_pointer()
            .expect("the pointer of the fuzzer");
        let found = self
            .has_object::<WlPointer>(pointer)
            .then(|| {
                PointerHandle::<super::state::FuzzState>::from_resource(&self.resource::<WlPointer>(pointer))
            })
            .flatten()
            .is_some();
        (found, handle.client_pointers(&self.client).count())
    }
}

impl FuzzClient {
    /// Whether `KeyboardHandle::from_resource` finds the `wl_keyboard`, and how many keyboards the seat knows
    /// of the client
    #[cfg(test)]
    pub(crate) fn keyboards_of_client(&self, keyboard: u32) -> (bool, usize) {
        use crate::input::keyboard::KeyboardHandle;
        use wayland_server::protocol::wl_keyboard::WlKeyboard;

        let handle = self
            .selection_seat()
            .get_keyboard()
            .expect("the keyboard of the fuzzer");
        let found = self
            .has_object::<WlKeyboard>(keyboard)
            .then(|| {
                KeyboardHandle::<super::state::FuzzState>::from_resource(
                    &self.resource::<WlKeyboard>(keyboard),
                )
            })
            .flatten()
            .is_some();
        (found, handle.client_keyboards(&self.client).count())
    }

    /// Whether `TouchHandle::from_resource` finds the `wl_touch`, and how many touches the seat knows of the
    /// client
    #[cfg(test)]
    pub(crate) fn touches_of_client(&self, touch: u32) -> (bool, usize) {
        use crate::input::touch::TouchHandle;
        use wayland_server::protocol::wl_touch::WlTouch;

        let handle = self
            .selection_seat()
            .get_touch()
            .expect("the touch of the fuzzer");
        let found = self
            .has_object::<WlTouch>(touch)
            .then(|| TouchHandle::<super::state::FuzzState>::from_resource(&self.resource::<WlTouch>(touch)))
            .flatten()
            .is_some();
        (found, handle.client_touch(&self.client).count())
    }
}
