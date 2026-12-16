// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The tablet seat, its weak handle and its shared state

use super::*;

/// Handle to a tablet seat
///
/// TabletSeat extends [`Seat`] with graphic tablet specific functionality. They can be used to
/// advertise available graphics tablets and tools.
pub struct TabletSeat<D: TabletSeatHandler> {
    pub(crate) arc: Arc<Mutex<Inner<D>>>,
}

impl<D: TabletSeatHandler> TabletSeat<D> {
    /// Create a weak reference to this tablet seat
    pub fn downgrade(&self) -> WeakTabletSeat<D> {
        WeakTabletSeat(Arc::downgrade(&self.arc))
    }
}

impl<D: TabletSeatHandler> Default for TabletSeat<D> {
    fn default() -> Self {
        Self {
            arc: Default::default(),
        }
    }
}

impl<D: TabletSeatHandler> Clone for TabletSeat<D> {
    fn clone(&self) -> Self {
        Self {
            arc: self.arc.clone(),
        }
    }
}

impl<D: TabletSeatHandler> fmt::Debug for TabletSeat<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TabletSeat").field("arc", &self.arc).finish()
    }
}

impl<D: TabletSeatHandler> PartialEq for TabletSeat<D> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.arc, &other.arc)
    }
}

impl<D: TabletSeatHandler> Eq for TabletSeat<D> {}

impl<D: TabletSeatHandler> Hash for TabletSeat<D> {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.arc).hash(state)
    }
}

/// Weak variant of a [`TabletSeat`].
///
/// Does not keep associated user data alive, and can be used to refer to a potentially already
/// destroyed seat.
#[derive(Debug)]
pub struct WeakTabletSeat<D: TabletSeatHandler>(pub(super) Weak<Mutex<Inner<D>>>);

impl<D: TabletSeatHandler> Clone for WeakTabletSeat<D> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<D: TabletSeatHandler> WeakTabletSeat<D> {
    /// A reference to no tablet seat, for an object that is inert from the start
    pub fn dangling() -> Self {
        Self(Weak::new())
    }

    /// Try to retrieve the original `TabletSeat`, if it still exists
    pub fn upgrade(&self) -> Option<TabletSeat<D>> {
        self.0.upgrade().map(|arc| TabletSeat { arc })
    }

    /// Check if the tablet seat is still alive
    pub fn is_alive(&self) -> bool {
        self.0.strong_count() != 0
    }
}

pub(crate) struct Inner<D: TabletSeatHandler> {
    pub(crate) tablets: HashMap<TabletDescriptor, Tablet>,
    pub(crate) tools: HashMap<TabletToolDescriptor, TabletToolHandle<D>>,
    #[cfg(feature = "wayland_frontend")]
    pub(crate) instances:
        Vec<WlWeak<wayland_protocols::wp::tablet::zv2::server::zwp_tablet_seat_v2::ZwpTabletSeatV2>>,
}

#[cfg(not(feature = "wayland_frontend"))]
impl<D: TabletSeatHandler> fmt::Debug for Inner<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Inner")
            .field("tablets", &self.tablets)
            .field("tools", &self.tools)
            .finish()
    }
}

#[cfg(feature = "wayland_frontend")]
impl<D: TabletSeatHandler> fmt::Debug for Inner<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Inner")
            .field("tablets", &self.tablets)
            .field("tools", &self.tools)
            .field("instances", &self.instances)
            .finish()
    }
}

impl<D: TabletSeatHandler> Default for Inner<D> {
    fn default() -> Self {
        Self {
            tablets: HashMap::default(),
            tools: HashMap::default(),
            #[cfg(feature = "wayland_frontend")]
            instances: Vec::default(),
        }
    }
}

impl<D: TabletSeatHandler + 'static> Inner<D> {
    pub(crate) fn add_tablet(
        &mut self,
        tablet_desc: &TabletDescriptor,
        default: impl FnOnce(TabletDescriptor) -> Tablet,
    ) -> Tablet {
        self.tablets.remove(tablet_desc);

        self.tablets
            .entry(tablet_desc.clone())
            .or_insert_with(|| default(tablet_desc.clone()))
            .clone()
    }

    pub(crate) fn add_tool<F>(
        &mut self,
        tool_desc: &TabletToolDescriptor,
        default_grab: F,
        default: impl FnOnce(TabletToolDescriptor, F) -> TabletToolHandle<D>,
    ) -> TabletToolHandle<D>
    where
        F: Fn() -> Box<dyn TabletToolGrab<D>> + Send + 'static,
    {
        self.tools.remove(tool_desc);

        self.tools
            .entry(tool_desc.clone())
            .or_insert_with(|| default(tool_desc.clone(), default_grab))
            .clone()
    }
}
