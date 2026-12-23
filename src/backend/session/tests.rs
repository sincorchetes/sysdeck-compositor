// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;
use std::fs::File;

/// A session that says what it was asked and answers with fixed values
#[derive(Default)]
struct Recorder {
    calls: Vec<String>,
    active: bool,
}

impl Session for Recorder {
    type Error = ();

    fn open(&mut self, path: &Path, _flags: OFlags) -> Result<OwnedFd, ()> {
        self.calls.push(format!("open {}", path.display()));
        Ok(OwnedFd::from(File::open("/dev/null").map_err(|_| ())?))
    }

    fn close(&mut self, _fd: OwnedFd) -> Result<(), ()> {
        self.calls.push("close".into());
        Ok(())
    }

    fn change_vt(&mut self, vt: i32) -> Result<(), ()> {
        self.calls.push(format!("vt {vt}"));
        if vt == 13 { Err(()) } else { Ok(()) }
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn seat(&self) -> String {
        "seat7".into()
    }
}

fn a_descriptor() -> OwnedFd {
    OwnedFd::from(File::open("/dev/null").unwrap())
}

#[test]
fn the_empty_session_refuses_everything_and_is_on_seat0() {
    let mut session = ();

    assert!(session.open(Path::new("/dev/null"), OFlags::RDONLY).is_err());
    assert!(session.close(a_descriptor()).is_err());
    assert!(session.change_vt(2).is_err());
    assert!(!session.is_active());
    assert_eq!(session.seat(), "seat0");
}

#[test]
fn the_empty_error_has_no_errno() {
    assert_eq!(().as_errno(), None);
}

fn what_a_shared_session_does<S: Session<Error = ()>>(mut shared: S, calls: impl Fn() -> Vec<String>) {
    assert!(shared.open(Path::new("/dev/zero"), OFlags::RDONLY).is_ok());
    assert!(shared.close(a_descriptor()).is_ok());
    assert!(shared.change_vt(2).is_ok());
    assert!(shared.change_vt(13).is_err());
    assert_eq!(shared.seat(), "seat7");
    assert_eq!(
        calls(),
        ["open /dev/zero", "close", "vt 2", "vt 13"].map(String::from)
    );
}

#[test]
fn a_session_in_a_refcell_asks_the_session_inside() {
    let inner = Rc::new(RefCell::new(Recorder::default()));

    what_a_shared_session_does(inner.clone(), || inner.borrow().calls.clone());

    assert!(!inner.is_active());
    inner.borrow_mut().active = true;
    assert!(inner.is_active());
}

#[test]
fn a_session_in_a_mutex_asks_the_session_inside() {
    let inner = Arc::new(Mutex::new(Recorder::default()));

    what_a_shared_session_does(inner.clone(), || inner.lock().unwrap().calls.clone());

    assert!(!inner.is_active());
    inner.lock().unwrap().active = true;
    assert!(inner.is_active());
}

#[cfg(feature = "backend_session_libseat")]
mod libseat_errors {
    use super::super::libseat::Error;
    use super::AsErrno;
    use rustix::io::Errno;

    #[test]
    fn an_error_with_an_errno_gives_it() {
        let errno = Errno::from_raw_os_error(13);

        for error in [
            Error::FailedToOpenSession(errno),
            Error::FailedToOpenDevice(errno),
            Error::FailedToCloseDevice(errno),
            Error::FailedToChangeVt(errno),
        ] {
            assert_eq!(error.as_errno(), Some(13), "{error:?}");
        }
    }

    #[test]
    fn a_lost_session_has_no_errno() {
        assert_eq!(Error::SessionLost.as_errno(), None);
    }
}
