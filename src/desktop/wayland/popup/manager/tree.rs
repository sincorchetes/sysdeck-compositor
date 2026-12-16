// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The tree of popups that a manager keeps

use super::*;

#[derive(Debug, Default, Clone)]
pub(super) struct PopupTree(pub(super) Arc<Mutex<PopupTreeInner>>);

#[derive(Debug, Default, Clone)]
pub(super) struct PopupTreeInner {
    pub(super) children: Vec<PopupNode>,
    pub(super) registered: bool,
}

#[derive(Debug, Clone)]
pub(super) struct PopupNode {
    pub(super) surface: PopupKind,
    pub(super) children: Vec<PopupNode>,
}

impl PopupTree {
    pub(super) fn iter_popups(&self) -> impl Iterator<Item = (PopupKind, Point<i32, Logical>)> + use<> {
        self.0
            .lock()
            .unwrap()
            .children
            .iter()
            // A newly created xdg_popup is stacked on top of all previously created xdg_popups. We
            // push new ones to the end of the vector, so we should iterate in reverse, from newest
            // to oldest.
            .rev()
            .filter(|node| node.surface.alive())
            .flat_map(|n| n.iter_popups_relative_to((0, 0)).map(|(p, l)| (p.clone(), l)))
            .collect::<Vec<_>>()
            .into_iter()
    }

    pub(super) fn insert(&self, popup: PopupKind) {
        let tree = &mut *self.0.lock().unwrap();
        for child in tree.children.iter_mut() {
            if child.try_insert(&popup) {
                return;
            }
        }
        tree.children.push(PopupNode::new(popup));
    }

    pub(super) fn dismiss_popup(&self, popup: &PopupKind) {
        let mut tree = self.0.lock().unwrap();

        let mut i = 0;
        while i < tree.children.len() {
            let child = &mut tree.children[i];

            if child.dismiss_popup(popup) {
                let _ = tree.children.remove(i);
                break;
            } else {
                i += 1;
            }
        }
    }

    pub(super) fn cleanup_and_get_alive(&mut self) -> bool {
        let mut tree = self.0.lock().unwrap();
        tree.children
            .retain_mut(|child| child.cleanup_and_get_alive(false));
        !tree.children.is_empty()
    }

    /// Marks whether this tree is registered in the PopupManager's popup_trees
    ///
    /// Returns true if the registration status changed
    pub(super) fn set_registered(&self, registered: bool) -> bool {
        let mut tree = self.0.lock().unwrap();
        let was_registered = tree.registered;
        tree.registered = registered;
        was_registered != registered
    }
}

impl PopupNode {
    pub(super) fn new(surface: PopupKind) -> Self {
        PopupNode {
            surface,
            children: Vec::new(),
        }
    }

    pub(super) fn iter_popups_relative_to<P: Into<Point<i32, Logical>>>(
        &self,
        loc: P,
    ) -> impl Iterator<Item = (&PopupKind, Point<i32, Logical>)> {
        let relative_to = loc.into() + self.surface.location();
        self.children
            .iter()
            // A newly created xdg_popup is stacked on top of all previously created xdg_popups. We
            // push new ones to the end of the vector, so we should iterate in reverse, from newest
            // to oldest.
            .rev()
            .filter(|node| node.surface.alive())
            .flat_map(move |x| {
                Box::new(x.iter_popups_relative_to(relative_to))
                    as Box<dyn Iterator<Item = (&PopupKind, Point<i32, Logical>)>>
            })
            .chain(std::iter::once((&self.surface, relative_to)))
    }

    pub(super) fn try_insert(&mut self, popup: &PopupKind) -> bool {
        let parent = popup.parent().unwrap();
        if self.surface.wl_surface() == &parent {
            self.children.push(PopupNode::new(popup.clone()));
            true
        } else {
            for child in &mut self.children {
                if child.try_insert(popup) {
                    return true;
                }
            }
            false
        }
    }

    pub(super) fn send_done(&self) {
        for child in self.children.iter().rev() {
            child.send_done();
        }

        self.surface.send_done();
    }

    pub(super) fn dismiss_popup(&mut self, popup: &PopupKind) -> bool {
        if self.surface.wl_surface() == popup.wl_surface() {
            self.send_done();
            return true;
        }

        let mut i = 0;
        while i < self.children.len() {
            let child = &mut self.children[i];

            if child.dismiss_popup(popup) {
                let _ = self.children.remove(i);
                return false;
            } else {
                i += 1;
            }
        }

        false
    }

    pub(super) fn cleanup_and_get_alive(&mut self, xdg_parent_destroyed: bool) -> bool {
        let alive = self.surface.alive();
        let mut xdg_destroyed = false;

        if let PopupKind::Xdg(_) = self.surface {
            if alive && xdg_parent_destroyed {
                self.surface.wl_surface().post_error(
                    xdg_wm_base::Error::NotTheTopmostPopup,
                    "xdg_popup was destroyed while it was not the topmost popup",
                );
            }
            xdg_destroyed = !alive;
        }

        self.children
            .retain_mut(|child| child.cleanup_and_get_alive(xdg_destroyed));

        alive
    }
}

/// Whether the root a caller gave is the one the popup really has
pub(super) fn root_matches(given: Option<&WlSurface>, found: &WlSurface) -> bool {
    given == Some(found)
}
