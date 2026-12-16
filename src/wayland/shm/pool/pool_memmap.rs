// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! The memory map of a pool and the calls that manage it.

use super::*;

#[derive(Debug)]
pub(super) struct MemMap {
    pub(super) ptr: *mut u8,
    pub(super) size: usize,
}

impl MemMap {
    pub(super) fn new(fd: BorrowedFd<'_>, size: NonZeroUsize) -> Result<MemMap, ()> {
        Ok(MemMap {
            // SAFETY: the fd is open for the whole call and the size is not zero. The file is not
            // checked to be that big: a client that gives a short or later truncated file makes
            // the access fault, and the SIGBUS handler turns the fault into an error.
            ptr: unsafe { map(fd, size) }?,
            size: size.into(),
        })
    }

    pub(super) fn remap(&mut self, fd: BorrowedFd<'_>, newsize: NonZeroUsize) -> Result<(), ()> {
        if self.ptr.is_null() {
            return Err(());
        }
        // memunmap cannot fail, as we are unmapping a pre-existing map
        // SAFETY: `ptr` and `size` describe the map that this value owns, it is not null, and
        // `&mut self` means that nobody is reading it: the pool takes the write lock to remap.
        let _ = unsafe { unmap(self.ptr, self.size) };
        // remap the fd with the new size
        // SAFETY: same as in `new`.
        match unsafe { map(fd, newsize) } {
            Ok(ptr) => {
                // update the parameters
                self.ptr = ptr;
                self.size = usize::from(newsize);
                Ok(())
            }
            Err(()) => {
                // set ourselves in an empty state
                self.ptr = ptr::null_mut();
                self.size = 0;
                Err(())
            }
        }
    }

    pub(super) fn size(&self) -> usize {
        self.size
    }

    pub(super) fn contains(&self, ptr: *mut u8) -> bool {
        // SAFETY: `size` is the length of the map, so the result is one past its end, which
        // pointer arithmetic allows. It is only compared, never dereferenced.
        ptr >= self.ptr && ptr < unsafe { self.ptr.add(self.size) }
    }

    pub(super) fn nullify(&self) -> Result<(), ()> {
        // SAFETY: `ptr` and `size` describe the live map of this value; it is replaced in place
        // by anonymous memory of the same size, so every pointer into it stays valid.
        unsafe { nullify_map(self.ptr, self.size) }
    }
}

impl Drop for MemMap {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            // SAFETY: the map is owned by this value and nothing can use it once it is dropped.
            let _ = unsafe { unmap(self.ptr, self.size) };
        }
    }
}

/// A simple wrapper with some default arguments for `nix::mman::mmap`.
///
/// # Safety
///
/// The memory is shared with a client that can shrink the file, so touching it can raise SIGBUS.
/// Access it only through a pool, which installs the SIGBUS handler first.
pub(super) unsafe fn map(fd: BorrowedFd<'_>, size: NonZeroUsize) -> Result<*mut u8, ()> {
    // SAFETY: the kernel picks the address (null hint, no `FIXED`), so no existing mapping is
    // replaced.
    let ret = unsafe {
        mm::mmap(
            ptr::null_mut(),
            size.into(),
            mm::ProtFlags::READ | mm::ProtFlags::WRITE,
            mm::MapFlags::SHARED,
            fd,
            0,
        )
    };
    ret.map(|p| p as *mut u8).map_err(|_| ())
}

/// A simple wrapper for `nix::mman::munmap`.
#[profiling::function]
///
/// # Safety
///
/// `ptr` and `size` must describe a map that was made by `map` and that nothing uses any more.
pub(super) unsafe fn unmap(ptr: *mut u8, size: usize) -> Result<(), ()> {
    // SAFETY: guaranteed by the caller.
    let ret = unsafe { mm::munmap(ptr as *mut _, size) };
    ret.map_err(|_| ())
}

/// Replaces the map by anonymous zeroed memory of the same size, in place.
///
/// This is what lets an access that faulted on a truncated file finish without a second fault.
///
/// # Safety
///
/// `ptr` and `size` must describe a live map made by `map`.
pub(super) unsafe fn nullify_map(ptr: *mut u8, size: usize) -> Result<(), ()> {
    // SAFETY: `FIXED` replaces exactly the range of the map that the caller owns.
    let ret = unsafe {
        mm::mmap_anonymous(
            ptr as *mut std::ffi::c_void,
            size,
            mm::ProtFlags::READ | mm::ProtFlags::WRITE,
            mm::MapFlags::PRIVATE | mm::MapFlags::FIXED,
        )
    };
    ret.map(|_| ()).map_err(|_| ())
}
