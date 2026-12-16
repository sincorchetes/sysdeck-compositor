// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! SIGBUS handling for pools whose file got truncated.

use super::*;

/// Installs the SIGBUS handler, once for the whole process.
///
/// A failure of `sigaction` is an error, not a panic: it is a reply of the kernel. The accesses
/// to a pool must refuse to run without the handler, since a client that truncates its file would
/// otherwise kill the compositor.
pub(super) fn place_sigbus_handler() -> Result<(), ()> {
    OLD_SIGBUS_HANDLER
        .get_or_init(|| {
            // SAFETY: `sigaction` is zeroed because a plain struct initializer needs every field to
            // be public, and libc does not promise that for all targets; an all-zero `sigaction`
            // is a valid value. `sigbus_handler` has the signature that `SA_SIGINFO` expects, and
            // both pointers passed to `libc::sigaction` point to live, writable locals.
            unsafe {
                let mut action: libc::sigaction = mem::zeroed();
                action.sa_sigaction = sigbus_handler as *const () as _;
                action.sa_flags = libc::SA_SIGINFO | libc::SA_NODEFER;

                let mut old_action = mem::zeroed();
                if libc::sigaction(libc::SIGBUS, &action, &mut old_action) == -1 {
                    let e = rustix::io::Errno::from_raw_os_error(errno::errno().0);
                    tracing::error!("sigaction failed for the SIGBUS handler: {e:?}");
                    return None;
                }

                Some(old_action)
            }
        })
        .as_ref()
        .map(|_| ())
        .ok_or(())
}

/// Puts back the handler that was installed before ours and raises SIGBUS again, so that the
/// fault is not hidden when it is not one that we know how to recover from.
///
/// # Safety
///
/// Meant to be called from the SIGBUS handler: it ends the process, or the previous handler does.
pub(super) unsafe fn reraise_sigbus() {
    // SAFETY: the old action was filled by `sigaction` in `place_sigbus_handler`, and the null
    // pointer for the previous action is allowed. This runs in a signal handler, so it must not
    // allocate or panic: there is no `unwrap` here.
    unsafe {
        if let Some(Some(old_action)) = OLD_SIGBUS_HANDLER.get() {
            libc::sigaction(libc::SIGBUS, old_action, ptr::null_mut());
        }
        libc::raise(libc::SIGBUS);
    }
}

extern "C" fn sigbus_handler(_signum: libc::c_int, info: *mut libc::siginfo_t, _context: *mut libc::c_void) {
    // SAFETY: the kernel gives a valid `siginfo_t` to a handler installed with `SA_SIGINFO`.
    let faulty_ptr = unsafe { siginfo_si_addr(info) } as *mut u8;
    SIGBUS_GUARD.with(|guard| {
        let (memmap, _) = guard.get();
        // SAFETY: the pointer is either null or the map that this thread is accessing right now;
        // `AccessGuard` keeps it set only while the pool is locked, so the map is alive.
        match unsafe { memmap.as_ref() }.map(|m| (m, m.contains(faulty_ptr))) {
            Some((m, true)) => {
                // we are in a faulty memory pool !
                // remember that it was faulty
                guard.set((memmap, true));
                // nullify the pool
                if m.nullify().is_err() {
                    // something terrible occurred !
                    // SAFETY: see `reraise_sigbus`.
                    unsafe { reraise_sigbus() }
                }
            }
            _ => {
                // something else occurred, let's die honorably
                // SAFETY: see `reraise_sigbus`.
                unsafe { reraise_sigbus() }
            }
        }
    });
}

/// This was shamelessly stolen from rustc's source
/// so I expect it to work whenever rust works
/// I guess it's good enough?
///
/// SAFETY:
/// The returned pointer points to a struct. Make sure that you use it
/// appropriately.
#[cfg(any(target_os = "linux", target_os = "android"))]
pub(super) unsafe fn siginfo_si_addr(info: *mut libc::siginfo_t) -> *mut libc::c_void {
    #[repr(C)]
    #[allow(non_camel_case_types)]
    struct siginfo_t {
        a: [libc::c_int; 3], // si_signo, si_errno, si_code
        si_addr: *mut libc::c_void,
    }

    // SAFETY: on Linux the fault address follows the three ints of the header, which is what the
    // struct above describes.
    unsafe { (*(info as *const siginfo_t)).si_addr }
}

#[cfg(not(any(target_os = "linux", target_os = "android")))]
pub(super) unsafe fn siginfo_si_addr(info: *mut libc::siginfo_t) -> *mut libc::c_void {
    // SAFETY: `info` is the `siginfo_t` that the kernel gave to the handler.
    unsafe { (*info).si_addr as _ }
}
