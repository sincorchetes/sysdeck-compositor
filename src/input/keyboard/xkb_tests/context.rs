// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The context a filter or a grab changes the xkb state through: layouts, modifier masks and what it flags

use super::*;

/// What the context changes, kept apart so that a test can read it after the context is gone
struct Parts {
    xkb: Mutex<Xkb>,
    mods: ModifiersState,
    mods_changed: bool,
    leds: LedState,
    leds_changed: bool,
    mapping: LedMapping,
}

impl Parts {
    fn new(layouts: &str) -> Self {
        let xkb = xkb_of(layouts);
        let mapping = LedMapping::from_keymap(&xkb.keymap);
        Self {
            xkb: Mutex::new(xkb),
            mods: ModifiersState::default(),
            mods_changed: false,
            leds: LedState::default(),
            leds_changed: false,
            mapping,
        }
    }

    fn context(&mut self) -> XkbContext<'_> {
        XkbContext {
            xkb: &self.xkb,
            mods_state: &mut self.mods,
            mods_changed: &mut self.mods_changed,
            leds_state: &mut self.leds,
            leds_changed: &mut self.leds_changed,
            leds_mapping: &self.mapping,
        }
    }

    fn layout(&self) -> Layout {
        self.xkb.lock().unwrap().active_layout()
    }
}

#[test]
fn the_context_gives_the_xkb_it_works_on() {
    let mut parts = Parts::new("us");

    let context = parts.context();

    assert!(std::ptr::eq(context.xkb(), &parts.xkb));
}

#[test]
fn setting_a_layout_switches_to_it_and_flags_the_change() {
    let mut parts = Parts::new("us,de");

    parts.context().set_layout(Layout(1));

    assert_eq!(parts.layout(), Layout(1));
    assert!(parts.mods_changed);
}

#[test]
fn setting_the_layout_that_is_active_flags_nothing() {
    let mut parts = Parts::new("us,de");

    parts.context().set_layout(Layout(0));

    assert_eq!(parts.layout(), Layout(0));
    assert!(!parts.mods_changed);
}

#[test]
fn a_mask_sets_the_modifiers_and_the_leds_and_flags_both() {
    let mut parts = Parts::new("us");
    let caps = 1 << parts.xkb.lock().unwrap().keymap.mod_get_index(xkb::MOD_NAME_CAPS);

    parts.context().set_modifier_mask(0, 0, caps, 0);

    assert!(parts.mods.caps_lock);
    assert!(parts.mods_changed);
    assert_eq!(parts.leds.caps, Some(true));
    assert!(parts.leds_changed);
}

#[test]
fn a_mask_that_changes_nothing_flags_no_modifiers() {
    let mut parts = Parts::new("us");

    parts.context().set_modifier_mask(0, 0, 0, 0);

    assert!(!parts.mods_changed);
}

#[test]
fn a_mask_takes_the_layout_group_it_is_given() {
    let mut parts = Parts::new("us,de");

    parts.context().set_modifier_mask(0, 0, 0, 1);

    assert_eq!(parts.layout(), Layout(1));
}

#[test]
fn the_next_layout_cycles_through_all_and_wraps_to_the_first() {
    let mut parts = Parts::new("us,de,ru");

    let mut seen = Vec::new();
    for _ in 0..4 {
        parts.context().cycle_next_layout();
        seen.push(parts.layout());
    }

    assert_eq!(seen, [Layout(1), Layout(2), Layout(0), Layout(1)]);
}

#[test]
fn the_previous_layout_cycles_through_all_and_wraps_to_the_last() {
    let mut parts = Parts::new("us,de,ru");

    let mut seen = Vec::new();
    for _ in 0..4 {
        parts.context().cycle_prev_layout();
        seen.push(parts.layout());
    }

    assert_eq!(seen, [Layout(2), Layout(1), Layout(0), Layout(2)]);
}

#[test]
fn a_context_can_be_printed_with_its_modifiers() {
    let mut parts = Parts::new("us");

    let text = format!("{:?}", parts.context());

    assert!(text.starts_with("XkbContext"), "{text}");
    assert!(text.contains("mods_changed"), "{text}");
}
