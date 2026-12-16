// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! A point on a DRM timeline.

use super::*;

/// Point on a DRM timeline syncobj
#[derive(Clone, Debug)]
pub struct DrmSyncPoint {
    pub(in crate::wayland::drm_syncobj) timeline: DrmTimeline,
    pub(in crate::wayland::drm_syncobj) point: u64,
}

impl DrmSyncPoint {
    /// Borrow the [`DrmTimeline`] this point lives on.
    pub fn timeline(&self) -> &DrmTimeline {
        &self.timeline
    }

    /// Numeric timeline value for this point.
    pub fn point(&self) -> u64 {
        self.point
    }

    /// Create an eventfd that will be signaled by the syncpoint
    #[cfg(any(target_os = "linux", target_os = "freebsd", target_os = "android"))]
    pub fn eventfd(&self) -> io::Result<Arc<OwnedFd>> {
        let fd = rustix::event::eventfd(
            0,
            rustix::event::EventfdFlags::CLOEXEC | rustix::event::EventfdFlags::NONBLOCK,
        )?;
        let mut ctx = self.timeline.0.dev_ctx.lock().unwrap();
        ctx.device
            .upgrade()
            .ok_or::<io::Error>(io::ErrorKind::InvalidInput.into())?
            .syncobj_eventfd(ctx.syncobj, self.point, fd.as_fd(), false)?;

        let fd = Arc::new(fd);
        ctx.event_fds.retain(|(_, fd)| fd.upgrade().is_some());
        ctx.event_fds.push((self.point, Arc::downgrade(&fd)));
        Ok(fd)
    }

    /// Create an eventfd that will be signaled by the syncpoint
    #[cfg(not(any(target_os = "linux", target_os = "freebsd", target_os = "android")))]
    pub fn eventfd(&self) -> io::Result<Arc<OwnedFd>> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }

    /// Signal the sync point.
    pub fn signal(&self) -> io::Result<()> {
        let ctx = self.timeline.0.dev_ctx.lock().unwrap();
        ctx.device
            .upgrade()
            .ok_or::<io::Error>(io::ErrorKind::InvalidInput.into())?
            .syncobj_timeline_signal(&[ctx.syncobj], &[self.point])
    }

    /// Wait for sync point.
    pub fn wait(&self, timeout_nsec: i64) -> io::Result<()> {
        let ctx = self.timeline.0.dev_ctx.lock().unwrap();
        ctx.device
            .upgrade()
            .ok_or::<io::Error>(io::ErrorKind::InvalidInput.into())?
            .syncobj_timeline_wait(&[ctx.syncobj], &[self.point], timeout_nsec, false, false, false)?;
        Ok(())
    }

    /// Export DRM sync file for sync point.
    pub fn export_sync_file(&self) -> io::Result<OwnedFd> {
        let ctx = self.timeline.0.dev_ctx.lock().unwrap();
        let Some(device) = ctx.device.upgrade() else {
            return Err(io::ErrorKind::InvalidInput.into());
        };

        let syncobj = device.create_syncobj(false)?;
        if let Err(err) = device.syncobj_timeline_transfer(ctx.syncobj, syncobj, self.point, 0) {
            let _ = device.destroy_syncobj(syncobj);
            return Err(err);
        };

        let res = device.syncobj_to_fd(syncobj, true);
        let _ = device.destroy_syncobj(syncobj);
        res
    }

    /// Import a DRM sync file fd as the materialized fence at this
    /// timeline point. Symmetric counterpart of
    /// [`DrmSyncPoint::export_sync_file`].
    ///
    /// Internally creates a fresh binary syncobj, imports the sync
    /// file fence into it via the `IMPORT_SYNC_FILE` ioctl (raw
    /// because the `drm` crate's public wrapper hardcodes the
    /// destination handle to `0`, which the kernel rejects with
    /// `ENOENT` — only the two-step `drmSyncobjCreate` +
    /// `drmSyncobjImportSyncFile(existing_handle, fd)` pattern is
    /// supported, mirroring libdrm). Then transfers the temp's
    /// point 0 into this timeline at `self.point` and destroys the
    /// temp.
    ///
    /// Mirrors `wlr_drm_syncobj_timeline_import_sync_file`. Used by
    /// compositors that drive Vulkan explicit sync via
    /// `VK_EXTERNAL_SEMAPHORE_HANDLE_TYPE_SYNC_FD_BIT` and need to
    /// inject the resulting sync-file fence into the client's
    /// release point.
    pub fn import_sync_file(&self, fd: BorrowedFd<'_>) -> io::Result<()> {
        use rustix::ioctl::{Updater, ioctl, opcode::read_write};
        use std::os::fd::AsRawFd;

        let ctx = self.timeline.0.dev_ctx.lock().unwrap();
        let Some(device) = ctx.device.upgrade() else {
            return Err(io::ErrorKind::InvalidInput.into());
        };

        let tmp = device.create_syncobj(false)?;

        const DRM_IOCTL_SYNCOBJ_FD_TO_HANDLE: rustix::ioctl::Opcode =
            read_write::<drm_ffi::drm_syncobj_handle>(drm_ffi::DRM_IOCTL_BASE, 0xC2);

        let mut args = drm_ffi::drm_syncobj_handle {
            handle: tmp.into(),
            flags: drm_ffi::DRM_SYNCOBJ_FD_TO_HANDLE_FLAGS_IMPORT_SYNC_FILE,
            fd: fd.as_raw_fd(),
            pad: 0,
            point: 0,
        };
        // SAFETY: `device.as_fd()` is a valid DRM device fd;
        // `drm_ffi::drm_syncobj_handle` is the type expected by the
        // DRM_IOCTL_SYNCOBJ_FD_TO_HANDLE ioctl.
        let res = unsafe {
            ioctl(
                device.as_fd(),
                Updater::<DRM_IOCTL_SYNCOBJ_FD_TO_HANDLE, _>::new(&mut args),
            )
        };
        if let Err(err) = res {
            let _ = device.destroy_syncobj(tmp);
            return Err(err.into());
        }

        let res = device.syncobj_timeline_transfer(tmp, ctx.syncobj, 0, self.point);
        let _ = device.destroy_syncobj(tmp);
        res
    }

    /// Create an [`calloop::EventSource`] and [`Blocker`] for this sync point.
    ///
    /// This will fail if `drmSyncobjEventfd` isn't supported by the device. See
    /// [`supports_syncobj_eventfd`](crate::wayland::drm_syncobj::supports_syncobj_eventfd).
    pub fn generate_blocker(&self) -> io::Result<(DrmSyncPointBlocker, DrmSyncPointSource)> {
        let fd = self.eventfd()?;
        let signal = Arc::new(AtomicBool::new(false));
        let blocker = DrmSyncPointBlocker {
            signal: signal.clone(),
        };
        let source = DrmSyncPointSource {
            source: Generic::new(fd, Interest::READ, Mode::Level),
            signal,
        };
        Ok((blocker, source))
    }
}
