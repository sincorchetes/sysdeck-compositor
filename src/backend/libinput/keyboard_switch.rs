// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Keyboard and switch events of the libinput backend

use super::*;

impl backend::Event<LibinputInputBackend> for event::keyboard::KeyboardKeyEvent {
    fn time(&self) -> InputTime {
        InputTime::from_micros(event::keyboard::KeyboardEventTrait::time_usec(self))
    }

    fn device(&self) -> libinput::Device {
        event::EventTrait::device(self)
    }
}

impl backend::KeyboardKeyEvent<LibinputInputBackend> for event::keyboard::KeyboardKeyEvent {
    fn key_code(&self) -> backend::Keycode {
        use input::event::keyboard::KeyboardEventTrait;
        (self.key() + 8).into()
    }

    fn state(&self) -> backend::KeyState {
        use input::event::keyboard::KeyboardEventTrait;
        self.key_state().into()
    }

    fn count(&self) -> u32 {
        self.seat_key_count()
    }
}

impl backend::Event<LibinputInputBackend> for event::switch::SwitchToggleEvent {
    fn time(&self) -> InputTime {
        InputTime::from_micros(event::switch::SwitchEventTrait::time_usec(self))
    }

    fn device(&self) -> <LibinputInputBackend as InputBackend>::Device {
        event::EventTrait::device(self)
    }
}

impl backend::SwitchToggleEvent<LibinputInputBackend> for event::switch::SwitchToggleEvent {
    fn switch(&self) -> Option<backend::Switch> {
        event::switch::SwitchToggleEvent::switch(self).and_then(|switch| {
            Some(match switch {
                event::switch::Switch::Lid => backend::Switch::Lid,
                event::switch::Switch::TabletMode => backend::Switch::TabletMode,
                _ => return None,
            })
        })
    }

    fn state(&self) -> backend::SwitchState {
        match event::switch::SwitchToggleEvent::switch_state(self) {
            event::switch::SwitchState::Off => backend::SwitchState::Off,
            event::switch::SwitchState::On => backend::SwitchState::On,
        }
    }
}
