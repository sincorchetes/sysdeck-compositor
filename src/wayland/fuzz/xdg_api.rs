// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! The fuzzer client driven by hand, to read what the xdg shell keeps

use wayland_protocols::xdg::shell::server::xdg_toplevel::XdgToplevel;

use super::{client::FuzzClient, xdg::XdgCall};
use crate::wayland::shell::xdg::{PopupSurface, ToplevelSurface};
use wayland_protocols::xdg::shell::server::xdg_toplevel::WmCapabilities;

impl FuzzClient {
    /// What the clients asked of the xdg shell, oldest first
    #[cfg(test)]
    pub(crate) fn xdg_calls(&self) -> Vec<XdgCall> {
        self.state.xdg.calls.clone()
    }

    /// The toplevels the xdg shell knows
    #[cfg(test)]
    pub(crate) fn toplevels(&self) -> Vec<ToplevelSurface> {
        self.state.xdg_shell.toplevel_surfaces().to_vec()
    }

    /// The popups the xdg shell knows
    #[cfg(test)]
    pub(crate) fn popups(&self) -> Vec<PopupSurface> {
        self.state.xdg_shell.popup_surfaces().to_vec()
    }

    /// Whether the xdg shell finds the toplevel the client knows by this id
    #[cfg(test)]
    pub(crate) fn shell_finds_toplevel(&self, id: u32) -> bool {
        let toplevel = self.resource::<XdgToplevel>(id);
        self.state.xdg_shell.get_toplevel(&toplevel).is_some()
    }

    /// The compositor changes the capabilities that new toplevels start with
    #[cfg(test)]
    pub(crate) fn replace_wm_capabilities(&mut self, capabilities: &[WmCapabilities]) {
        self.state
            .xdg_shell
            .replace_capabilities(capabilities.iter().copied());
    }
}

impl FuzzClient {
    /// A shm buffer of `width` by `height` pixels in argb8888; gives its id
    #[cfg(test)]
    pub(crate) fn shm_buffer(&mut self, width: i32, height: i32) -> u32 {
        let shm = self.objects_of("wl_shm")[0];
        let size = (width * height * 4) as u32;
        let file = tempfile::tempfile().unwrap();
        file.set_len(u64::from(size)).unwrap();
        let pool = self.make_with_fds(shm, 0, &[], &[size], &[std::os::fd::OwnedFd::from(file)]);
        self.make(
            pool,
            0,
            &[],
            &[0, width as u32, height as u32, (width * 4) as u32, 0],
        )
    }
}

impl FuzzClient {
    /// Whether the xdg shell finds the popup the client knows by this id
    #[cfg(test)]
    pub(crate) fn shell_finds_popup(&self, id: u32) -> bool {
        let popup = self.resource::<wayland_protocols::xdg::shell::server::xdg_popup::XdgPopup>(id);
        self.state.xdg_shell.get_popup(&popup).is_some()
    }
}
