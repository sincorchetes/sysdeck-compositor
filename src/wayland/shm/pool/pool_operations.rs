// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Resizing and access of the pool.

use super::*;

pub enum ResizeError {
    InvalidSize,
    MremapFailed,
}

/// Marks a pool as the one that this thread is reading or writing, so that the SIGBUS handler
/// knows which map to neutralize.
///
/// The mark is cleared when the guard is dropped, also when the closure that accesses the memory
/// panics: otherwise every later access from the same thread would find the mark set and panic
/// as a recursive access.
struct AccessGuard;

impl AccessGuard {
    /// Nested access is not supported. It is a misuse by the compositor and never something that
    /// a client can cause, so it is a panic. The panic happens before the mark is touched, so the
    /// access that is already running keeps its mark.
    fn enter(map: &MemMap) -> Self {
        SIGBUS_GUARD.with(|guard| {
            let (p, _) = guard.get();
            if !p.is_null() {
                panic!("Recursive access to a SHM pool content is not supported.");
            }
            guard.set((map as *const MemMap, false));
        });
        AccessGuard
    }

    /// Whether the SIGBUS handler caught a fault in the map since `enter`.
    fn sigbus_caught(&self) -> bool {
        SIGBUS_GUARD.with(|guard| guard.get().1)
    }
}

impl Drop for AccessGuard {
    fn drop(&mut self) {
        SIGBUS_GUARD.with(|guard| guard.set((ptr::null(), false)));
    }
}

impl InnerPool {
    #[instrument(level = "trace", skip_all, name = "wayland_shm")]
    /// Maps the client's file. The descriptor is closed as soon as the map exists: keeping one
    /// per pool would let a client use up the compositor's descriptors.
    pub fn new(fd: OwnedFd, size: NonZeroUsize) -> Result<InnerPool, OwnedFd> {
        let memmap = match MemMap::new(fd.as_fd(), size) {
            Ok(memmap) => memmap,
            Err(_) => {
                return Err(fd);
            }
        };
        trace!(fd = ?fd, size = ?size, "Creating new shm pool");
        Ok(InnerPool {
            map: RwLock::new(memmap),
        })
    }

    pub fn resize(&self, newsize: NonZeroUsize) -> Result<(), ResizeError> {
        let mut guard = self.map.write().unwrap();
        let oldsize = guard.size();

        if oldsize > usize::from(newsize) {
            return Err(ResizeError::InvalidSize);
        }

        trace!(map = ?guard.ptr, oldsize = oldsize, newsize = ?newsize, "Resizing shm pool");
        guard.remap(newsize).map_err(|()| {
            debug!(map = ?guard.ptr, oldsize = oldsize, newsize = ?newsize, "SHM pool resize failed");
            ResizeError::MremapFailed
        })
    }

    pub fn size(&self) -> usize {
        self.map.read().unwrap().size
    }

    /// Runs `f` over the mapped memory while the SIGBUS handler watches it.
    ///
    /// The caller holds the lock of the map, so the map cannot be resized or unmapped while `f`
    /// runs. The result is an error when the client truncated the file and the access faulted.
    fn access<T>(&self, map: &MemMap, f: impl FnOnce(*mut u8, usize) -> T) -> Result<T, ()> {
        let access = AccessGuard::enter(map);
        let t = f(map.ptr, map.size);

        if access.sigbus_caught() {
            debug!(map = ?map.ptr, "SIGBUS caught on access on shm pool");
            Err(())
        } else {
            Ok(t)
        }
    }

    #[instrument(level = "trace", skip_all, name = "wayland_shm")]
    pub fn with_data<T, F: FnOnce(*const u8, usize) -> T>(&self, f: F) -> Result<T, ()> {
        // Without the handler a truncated file would kill the compositor: refuse the access.
        place_sigbus_handler()?;

        let pool_guard = self.map.read().unwrap();

        trace!(map = ?pool_guard.ptr, "Buffer access on shm pool");
        self.access(&pool_guard, |ptr, len| f(ptr as *const u8, len))
    }

    #[instrument(level = "trace", skip_all, name = "wayland_shm")]
    pub fn with_data_mut<T, F: FnOnce(*mut u8, usize) -> T>(&self, f: F) -> Result<T, ()> {
        // Without the handler a truncated file would kill the compositor: refuse the access.
        place_sigbus_handler()?;

        // This is actually a write access.
        #[allow(clippy::readonly_write_lock)]
        let pool_guard = self.map.write().unwrap();

        trace!(map = ?pool_guard.ptr, "Mutable buffer access on shm pool");
        self.access(&pool_guard, f)
    }
}

impl Pool {
    pub fn new(fd: OwnedFd, size: NonZeroUsize) -> Result<Self, OwnedFd> {
        InnerPool::new(fd, size).map(|p| Self { inner: Some(p) })
    }

    pub fn resize(&self, newsize: NonZeroUsize) -> Result<(), ResizeError> {
        self.inner.as_ref().unwrap().resize(newsize)
    }

    pub fn size(&self) -> usize {
        self.inner.as_ref().unwrap().size()
    }

    pub fn with_data<T, F: FnOnce(*const u8, usize) -> T>(&self, f: F) -> Result<T, ()> {
        self.inner.as_ref().unwrap().with_data(f)
    }

    pub fn with_data_mut<T, F: FnOnce(*mut u8, usize) -> T>(&self, f: F) -> Result<T, ()> {
        self.inner.as_ref().unwrap().with_data_mut(f)
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        hand_off(DROP_THIS.as_ref(), self.inner.take().unwrap());
    }
}

/// Gives the pool to the dropping thread, or drops it here when there is no such thread or it
/// is gone: a failed send hands the pool back, and it is dropped at the end of this call.
pub(super) fn hand_off(sender: Option<&Sender<InnerPool>>, inner: InnerPool) {
    match sender {
        Some(sender) => {
            let _ = sender.send(inner);
        }
        None => drop(inner),
    }
}
