// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! These run on the noop backend of libseat (see `.cargo/config.toml`)

use super::*;
use calloop::EventLoop;
use std::os::fd::AsFd;

fn a_session() -> (LibSeatSession, LibSeatSessionNotifier) {
    LibSeatSession::new().expect("the noop backend of libseat opens a seat")
}

#[test]
fn a_new_session_is_on_seat0_and_the_noop_backend_enables_it() {
    let (session, notifier) = a_session();

    assert_eq!(session.seat(), "seat0");
    assert_eq!(notifier.session().seat(), "seat0");
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut event_loop: EventLoop<'_, ()> = EventLoop::try_new().unwrap();
    let sink = events.clone();
    event_loop
        .handle()
        .insert_source(notifier, move |event, _, _| sink.borrow_mut().push(event))
        .unwrap();
    event_loop.dispatch(std::time::Duration::ZERO, &mut ()).unwrap();

    assert!(matches!(
        events.borrow().as_slice(),
        [] | [SessionEvent::ActivateSession]
    ));
    assert!(session.is_active());
}

#[test]
fn a_device_is_kept_until_it_is_closed() {
    let (mut session, notifier) = a_session();

    let fd = session.open(Path::new("/dev/null"), OFlags::RDONLY).unwrap();
    assert!(
        notifier
            .internal
            .devices
            .borrow()
            .contains_key(&fd.as_fd().as_raw_fd())
    );
    session.close(fd).unwrap();

    assert!(notifier.internal.devices.borrow().is_empty());
}

#[test]
fn a_path_that_cannot_be_opened_is_an_error_with_its_errno() {
    let (mut session, _notifier) = a_session();

    let error = session
        .open(Path::new("/does/not/exist"), OFlags::RDONLY)
        .unwrap_err();

    assert!(matches!(error, Error::FailedToOpenDevice(_)), "{error:?}");
    assert!(error.as_errno().is_some());
}

#[test]
fn a_session_whose_notifier_is_gone_is_lost() {
    let (mut session, notifier) = a_session();
    let fd = session.open(Path::new("/dev/null"), OFlags::RDONLY).unwrap();
    drop(notifier);

    assert!(!session.is_active());
    assert!(matches!(
        session.open(Path::new("/dev/null"), OFlags::RDONLY),
        Err(Error::SessionLost)
    ));
    assert!(matches!(session.close(fd), Err(Error::SessionLost)));
    assert!(matches!(session.change_vt(2), Err(Error::SessionLost)));
}

#[test]
fn the_notifier_can_be_moved_in_the_event_loop_and_out_of_it() {
    let (_session, notifier) = a_session();
    let mut event_loop: EventLoop<'_, ()> = EventLoop::try_new().unwrap();
    let handle = event_loop.handle();

    let token = handle.insert_source(notifier, |_, _, _| {}).unwrap();
    event_loop.dispatch(std::time::Duration::ZERO, &mut ()).unwrap();
    handle.update(&token).unwrap();
    event_loop.dispatch(std::time::Duration::ZERO, &mut ()).unwrap();
    handle.remove(token);

    event_loop.dispatch(std::time::Duration::ZERO, &mut ()).unwrap();
}
