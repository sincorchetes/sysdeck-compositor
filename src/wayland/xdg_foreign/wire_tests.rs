// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! `zxdg_exporter_v2` and `zxdg_importer_v2` through a fake client: a toplevel that another becomes the child of

use crate::wayland::{
    fuzz::{XdgCall, client::FuzzClient},
    wire::{events_in, string_of, string_words},
};
use wayland_server::Resource;

const EXPORT_TOPLEVEL: u16 = 1;
const IMPORT_TOPLEVEL: u16 = 1;
pub(super) const SET_PARENT_OF: u16 = 1;
const DESTROY: u16 = 0;
const HANDLE: u16 = 0;
pub(super) const IMPORTED_DESTROYED: u16 = 0;
const INVALID_SURFACE: u32 = 0;

/// A client with the exporter and the importer
pub(super) struct Foreign {
    pub(super) client: FuzzClient,
    exporter: u32,
    importer: u32,
}

impl Foreign {
    pub(super) fn new() -> Self {
        let mut client = FuzzClient::new();
        let exporter = client.objects_of("zxdg_exporter_v2")[0];
        let importer = client.objects_of("zxdg_importer_v2")[0];
        client.messages();
        Self {
            client,
            exporter,
            importer,
        }
    }

    /// Exports a surface; gives the exported object
    pub(super) fn export(&mut self, surface: u32) -> u32 {
        self.client.make(self.exporter, EXPORT_TOPLEVEL, &[], &[surface])
    }

    pub(super) fn handle_of(&mut self, exported: u32) -> String {
        let events = events_in(&self.client.messages(), exported);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].0, HANDLE);
        string_of(&events[0].1)
    }

    pub(super) fn import(&mut self, handle: &str) -> u32 {
        let id = self.client.next_object_id();
        self.client.send(
            self.importer,
            IMPORT_TOPLEVEL,
            &[&[id][..], &string_words(handle)].concat(),
        );
        id
    }

    pub(super) fn parent_of(&mut self, window: (u32, u32, u32)) -> Option<u32> {
        self.client.messages();
        let surface = self
            .client
            .resource::<wayland_server::protocol::wl_surface::WlSurface>(window.0);
        let toplevel = self
            .client
            .toplevels()
            .into_iter()
            .find(|t| *t.wl_surface() == surface)?;
        toplevel.parent().map(|parent| parent.id().protocol_id())
    }

    fn parent_changes(&self) -> usize {
        self.client
            .xdg_calls()
            .iter()
            .filter(|call| **call == XdgCall::ParentChanged)
            .count()
    }
}

#[test]
fn an_exported_toplevel_is_told_its_handle() {
    let mut foreign = Foreign::new();
    let window = foreign.client.new_toplevel_window();

    let exported = foreign.export(window.0);

    assert_eq!(foreign.handle_of(exported).len(), 32);
}

#[test]
fn a_surface_that_is_not_a_toplevel_cannot_be_exported() {
    let mut foreign = Foreign::new();
    let surface = foreign.client.new_surface();

    foreign.export(surface);

    assert_eq!(
        foreign.client.protocol_error(),
        Some((foreign.exporter, INVALID_SURFACE))
    );
}

#[test]
fn a_handle_nobody_exported_makes_an_import_that_is_destroyed_at_once() {
    let mut foreign = Foreign::new();

    let imported = foreign.import("no-such-handle");

    assert_eq!(
        events_in(&foreign.client.messages(), imported),
        vec![(IMPORTED_DESTROYED, vec![])]
    );
    foreign.client.send(imported, DESTROY, &[]);
    assert_eq!(foreign.client.protocol_error(), None);
}

#[test]
fn an_import_that_is_made_with_a_good_handle_stays() {
    let mut foreign = Foreign::new();
    let window = foreign.client.new_toplevel_window();
    let exported = foreign.export(window.0);
    let handle = foreign.handle_of(exported);

    let imported = foreign.import(&handle);

    assert!(events_in(&foreign.client.messages(), imported).is_empty());
}

#[test]
fn an_imported_toplevel_makes_another_toplevel_its_child() {
    let mut foreign = Foreign::new();
    let parent = foreign.client.new_toplevel_window();
    let child = foreign.client.new_toplevel_window();
    let exported = foreign.export(parent.0);
    let handle = foreign.handle_of(exported);
    let imported = foreign.import(&handle);
    let before = foreign.parent_changes();

    foreign.client.send(imported, SET_PARENT_OF, &[child.0]);
    foreign.client.send(imported, SET_PARENT_OF, &[child.0]);

    assert_eq!(foreign.parent_of(child), Some(parent.0));
    assert_eq!(foreign.parent_changes(), before + 1);
}

#[test]
fn a_surface_cannot_be_the_child_of_itself() {
    let mut foreign = Foreign::new();
    let window = foreign.client.new_toplevel_window();
    let exported = foreign.export(window.0);
    let handle = foreign.handle_of(exported);
    let imported = foreign.import(&handle);

    foreign.client.send(imported, SET_PARENT_OF, &[window.0]);

    assert_eq!(foreign.client.protocol_error(), Some((imported, INVALID_SURFACE)));
}

#[test]
fn a_surface_that_is_not_a_toplevel_is_ignored_as_a_child() {
    let mut foreign = Foreign::new();
    let parent = foreign.client.new_toplevel_window();
    let plain = foreign.client.new_surface();
    let exported = foreign.export(parent.0);
    let handle = foreign.handle_of(exported);
    let imported = foreign.import(&handle);
    let before = foreign.parent_changes();

    foreign.client.send(imported, SET_PARENT_OF, &[plain]);

    assert_eq!(foreign.client.protocol_error(), None);
    assert_eq!(foreign.parent_changes(), before);
}

#[test]
fn destroying_the_import_ends_the_relationship_it_made() {
    let mut foreign = Foreign::new();
    let parent = foreign.client.new_toplevel_window();
    let child = foreign.client.new_toplevel_window();
    let exported = foreign.export(parent.0);
    let handle = foreign.handle_of(exported);
    let imported = foreign.import(&handle);
    foreign.client.send(imported, SET_PARENT_OF, &[child.0]);
    foreign.client.messages();
    let before = foreign.parent_changes();

    foreign.client.send(imported, DESTROY, &[]);

    assert_eq!(foreign.parent_of(child), None);
    assert_eq!(foreign.parent_changes(), before + 1);
}

#[test]
fn destroying_the_export_tells_the_imports_and_ends_every_relationship() {
    let mut foreign = Foreign::new();
    let parent = foreign.client.new_toplevel_window();
    let first = foreign.client.new_toplevel_window();
    let second = foreign.client.new_toplevel_window();
    let exported = foreign.export(parent.0);
    let handle = foreign.handle_of(exported);
    let imported = foreign.import(&handle);
    foreign.client.send(imported, SET_PARENT_OF, &[first.0]);
    foreign.client.send(imported, SET_PARENT_OF, &[second.0]);
    foreign.client.messages();

    foreign.client.send(exported, DESTROY, &[]);

    let events = events_in(&foreign.client.messages(), imported);
    assert_eq!(events, vec![(IMPORTED_DESTROYED, vec![])]);
    assert_eq!(foreign.parent_of(first), None);
    assert_eq!(foreign.parent_of(second), None);
    let again = foreign.import(&handle);
    assert_eq!(
        events_in(&foreign.client.messages(), again),
        vec![(IMPORTED_DESTROYED, vec![])]
    );
}

#[test]
fn the_compositor_exports_a_toplevel_and_a_client_imports_it() {
    let mut foreign = Foreign::new();
    let parent = foreign.client.new_toplevel_window();
    let child = foreign.client.new_toplevel_window();
    let handle = foreign.client.export_first_toplevel();
    assert_eq!(handle.as_str().len(), 32);
    assert_eq!(&*handle, handle.as_str());

    let imported = foreign.import(handle.as_str());
    foreign.client.send(imported, SET_PARENT_OF, &[child.0]);

    assert_eq!(foreign.parent_of(child), Some(parent.0));
    foreign.client.unexport(handle);
    assert_eq!(foreign.parent_of(child), None);
}

#[test]
fn an_export_ends_with_its_toplevel() {
    let mut foreign = Foreign::new();
    let parent = foreign.client.new_toplevel_window();
    let child = foreign.client.new_toplevel_window();
    let handle = foreign.client.export_first_toplevel();
    let imported = foreign.import(handle.as_str());
    foreign.client.send(imported, SET_PARENT_OF, &[child.0]);
    foreign.client.messages();

    foreign.client.send(parent.2, DESTROY, &[]);
    foreign.client.send(parent.1, DESTROY, &[]);
    foreign.client.send(parent.0, DESTROY, &[]);
    foreign.client.messages();

    assert_eq!(foreign.parent_of(child), None);
}

#[test]
fn the_exporter_and_the_importer_can_be_destroyed() {
    let mut foreign = Foreign::new();

    foreign.client.send(foreign.exporter, DESTROY, &[]);
    foreign.client.send(foreign.importer, DESTROY, &[]);
    foreign.client.messages();

    assert_eq!(foreign.client.protocol_error(), None);
}
