// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

use super::*;
use calloop::EventLoop;
use std::cell::Cell;
use std::rc::Rc;

fn a_pipe() -> (OwnedFd, OwnedFd) {
    rustix::pipe::pipe().unwrap()
}

fn write_one_byte(fd: &OwnedFd) {
    rustix::io::write(fd, &[1]).unwrap();
}

fn a_dmabuf_of(fds: Vec<OwnedFd>) -> Dmabuf {
    let mut builder = Dmabuf::builder((1, 1), Fourcc::Argb8888, Modifier::Linear, DmabufFlags::empty());
    for fd in fds {
        builder.add_plane(Arc::new(fd), 0, 4);
    }
    builder.build().unwrap()
}

const READ: Interest = Interest::READ;

#[test]
fn a_source_without_interest_is_already_ready() {
    let (read, _write) = a_pipe();

    let result = DmabufSource::new(a_dmabuf_of(vec![read]), Interest::EMPTY);

    assert!(matches!(result, Err(AlreadyReady)));
}

#[test]
fn a_plane_that_is_ready_makes_the_source_already_ready() {
    let (read, write) = a_pipe();
    write_one_byte(&write);

    assert!(matches!(
        DmabufSource::new(a_dmabuf_of(vec![read]), READ),
        Err(AlreadyReady)
    ));
}

#[test]
fn it_waits_for_every_plane_and_then_calls_back_once_and_releases_the_blocker() {
    let (read_a, write_a) = a_pipe();
    let (read_b, write_b) = a_pipe();
    let dmabuf = a_dmabuf_of(vec![read_a, read_b]);
    let (blocker, source) = dmabuf.generate_blocker(READ).unwrap();
    let calls = Rc::new(Cell::new(0));
    let mut event_loop: EventLoop<'_, ()> = EventLoop::try_new().unwrap();
    let counter = calls.clone();
    event_loop
        .handle()
        .insert_source(source, move |_, _, _| {
            counter.set(counter.get() + 1);
            Ok(())
        })
        .unwrap();
    let mut dispatch = || {
        event_loop
            .dispatch(std::time::Duration::from_millis(50), &mut ())
            .unwrap()
    };

    dispatch();
    assert_eq!((calls.get(), blocker.state()), (0, BlockerState::Pending));

    write_one_byte(&write_a);
    dispatch();
    assert_eq!((calls.get(), blocker.state()), (0, BlockerState::Pending));

    write_one_byte(&write_b);
    dispatch();
    assert_eq!((calls.get(), blocker.state()), (1, BlockerState::Released));

    dispatch();
    assert_eq!(calls.get(), 1);
}

#[test]
fn a_source_that_is_removed_does_not_call_back() {
    let (read, write) = a_pipe();
    let dmabuf = a_dmabuf_of(vec![read]);
    let (blocker, source) = dmabuf.generate_blocker(READ).unwrap();
    let mut event_loop: EventLoop<'_, ()> = EventLoop::try_new().unwrap();
    let token = event_loop
        .handle()
        .insert_source(source, |_, _, _| panic!("removed"))
        .unwrap();

    event_loop.handle().remove(token);
    write_one_byte(&write);
    event_loop
        .dispatch(std::time::Duration::from_millis(20), &mut ())
        .unwrap();

    assert_eq!(blocker.state(), BlockerState::Pending);
}

#[test]
fn a_source_whose_plane_is_done_is_still_removed_cleanly() {
    let (read_a, write_a) = a_pipe();
    let (read_b, _write_b) = a_pipe();
    let dmabuf = a_dmabuf_of(vec![read_a, read_b]);
    let (_blocker, source) = dmabuf.generate_blocker(READ).unwrap();
    let mut event_loop: EventLoop<'_, ()> = EventLoop::try_new().unwrap();
    let token = event_loop
        .handle()
        .insert_source(source, |_, _, _| Ok(()))
        .unwrap();
    write_one_byte(&write_a);
    event_loop
        .dispatch(std::time::Duration::from_millis(50), &mut ())
        .unwrap();

    event_loop.handle().remove(token);

    event_loop
        .dispatch(std::time::Duration::from_millis(20), &mut ())
        .unwrap();
}

#[test]
fn done_turns_an_active_or_done_subsource_into_done_and_leaves_an_empty_one() {
    let (read, _write) = a_pipe();
    let generic = || Generic::new(Arc::new(a_pipe().0), READ, Mode::OneShot);
    let mut active = Subsource::Active(generic());
    let mut done = Subsource::Done(generic());
    let mut empty = Subsource::Empty;
    drop(read);

    active.done();
    done.done();
    empty.done();

    assert!(matches!(active, Subsource::Done(_)));
    assert!(matches!(done, Subsource::Done(_)));
    assert!(matches!(empty, Subsource::Empty));
}
