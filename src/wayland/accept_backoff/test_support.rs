// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Álvaro Castillo

//! Running a test with the descriptors of the process used up
//!
//! The limit of open descriptors is shared by the whole process, so a test that exhausts it runs in a child
//! process of its own: the parent test runs the test binary again with only that `#[ignore]`d test.

use std::{
    fs::File,
    io,
    os::unix::net::UnixStream,
    process::Command,
    time::{Duration, Instant},
};

use calloop::EventLoop;
use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};

use super::RETRY_AFTER;

const CHILD_VARIABLE: &str = "SYSDECK_TEST_FEW_DESCRIPTORS";

/// The soft limit the child sets, so that using up the descriptors is cheap
const DESCRIPTOR_LIMIT: u64 = 256;

/// Runs the `#[ignore]`d test `test` (its path without the crate) in a child process, and fails if it fails
///
/// The child gets the temporary directory as `XDG_RUNTIME_DIR`, for its Wayland sockets.
pub(crate) fn run_in_child(test: &str) {
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test, "--ignored", "--test-threads=1", "--nocapture"])
        .env(CHILD_VARIABLE, "1")
        .env("XDG_RUNTIME_DIR", std::env::temp_dir())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "the child failed:\n{stdout}\n{stderr}");
    assert!(stdout.contains("1 passed"), "the child ran no test:\n{stdout}");
}

/// Whether this is the child process started by [`run_in_child`]
pub(crate) fn is_child() -> bool {
    std::env::var_os(CHILD_VARIABLE).is_some()
}

/// Opens descriptors until the process has none left; they are free again when the files are dropped
pub(crate) fn use_up_descriptors() -> Vec<File> {
    assert!(is_child(), "only a child process may use up its descriptors");
    let limit = getrlimit(Resource::Nofile);
    let current = limit
        .current
        .map_or(DESCRIPTOR_LIMIT, |soft| soft.min(DESCRIPTOR_LIMIT));
    setrlimit(
        Resource::Nofile,
        Rlimit {
            current: Some(current),
            maximum: limit.maximum,
        },
    )
    .unwrap();

    let mut files = Vec::new();
    loop {
        match File::open("/dev/null") {
            Ok(file) => files.push(file),
            Err(err) => {
                assert_eq!(err.raw_os_error(), Some(rustix::io::Errno::MFILE.raw_os_error()));
                return files;
            }
        }
    }
}

/// Checks that a listening source with one client waiting and no descriptors left waits instead of
/// spinning, and accepts the client once `descriptors` are free
pub(crate) fn assert_pauses_then_accepts(
    event_loop: &mut EventLoop<'_, Vec<UnixStream>>,
    descriptors: Vec<File>,
) {
    // Spinning, each dispatch returns at once; paused, most of them wait for their whole timeout
    let mut accepted = Vec::new();
    let start = Instant::now();
    for _ in 0..10 {
        event_loop.dispatch(Some(RETRY_AFTER / 2), &mut accepted).unwrap();
    }
    assert!(start.elapsed() >= RETRY_AFTER * 2, "spun: {:?}", start.elapsed());
    assert!(accepted.is_empty());

    drop(descriptors);
    let end = Instant::now() + Duration::from_secs(2);
    while accepted.is_empty() && Instant::now() < end {
        event_loop.dispatch(Some(RETRY_AFTER), &mut accepted).unwrap();
    }
    assert_eq!(
        accepted.len(),
        1,
        "the waiting client was not accepted afterwards"
    );
}

/// The error of `accept` when the process has no descriptors left
pub(crate) fn out_of_descriptors() -> io::Error {
    io::Error::from_raw_os_error(rustix::io::Errno::MFILE.raw_os_error())
}
