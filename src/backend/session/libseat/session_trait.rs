// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The Session implementation of the libseat session.

use super::*;

impl Session for LibSeatSession {
    type Error = Error;

    #[instrument(parent = &self.span, skip(self))]
    fn open(&mut self, path: &Path, _flags: OFlags) -> Result<OwnedFd, Self::Error> {
        if let Some(session) = self.internal.upgrade() {
            debug!("Opening device: {:?}", path);

            let opened = session.seat.borrow_mut().open_device(&path);
            let device =
                opened.map_err(|err| Error::FailedToOpenDevice(Errno::from_raw_os_error(err.into())))?;
            let raw_fd = device.as_fd().as_raw_fd();

            // An fd number the kernel hands out again while its entry is still here belonged to a
            // device that was dropped without `close`: give that one back to the seat now, or its
            // id would never be released.
            let stale = session.devices.borrow_mut().insert(raw_fd, device);
            if let Some(stale) = stale {
                if let Err(err) = session.seat.borrow_mut().close_device(stale) {
                    warn!("Failed to release a device that was dropped without close: {err:?}");
                }
            }

            // SAFETY: `libseat::Device` does not close fd on drop
            Ok(unsafe { OwnedFd::from_raw_fd(raw_fd) })
        } else {
            Err(Error::SessionLost)
        }
    }

    #[instrument(parent = &self.span, skip(self))]
    fn close(&mut self, fd: OwnedFd) -> Result<(), Self::Error> {
        if let Some(session) = self.internal.upgrade() {
            debug!("Closing device: {:?}", fd);

            if let Some(dev) = session.devices.borrow_mut().remove(&fd.as_fd().as_raw_fd()) {
                session
                    .seat
                    .borrow_mut()
                    .close_device(dev)
                    .map_err(|err| Error::FailedToCloseDevice(Errno::from_raw_os_error(err.into())))
            } else {
                Ok(())
            }
            // `fd` is closed on drop
        } else {
            Err(Error::SessionLost)
        }
    }

    #[instrument(parent = &self.span, skip(self))]
    fn change_vt(&mut self, vt: i32) -> Result<(), Self::Error> {
        if let Some(session) = self.internal.upgrade() {
            debug!("Session switch: {:?}", vt);
            session
                .seat
                .borrow_mut()
                .switch_session(vt)
                .map_err(|err| Error::FailedToChangeVt(Errno::from_raw_os_error(err.into())))
        } else {
            Err(Error::SessionLost)
        }
    }

    fn is_active(&self) -> bool {
        if let Some(internal) = self.internal.upgrade() {
            internal.active.load(Ordering::SeqCst)
        } else {
            false
        }
    }

    fn seat(&self) -> String {
        self.seat_name.clone()
    }
}
