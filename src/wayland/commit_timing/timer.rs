// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2017 Victor Berger, Victoria Brekenfeld and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! Commit timer objects and the wire timestamp conversion.

use super::*;

// Internal marker to track if a commit timer object is currently associated with a surface.
// Used to realize the `AlreadyExists` protocol check.
pub(super) struct CommitTimerMarker(pub(super) Option<WpCommitTimerV1>);

#[doc(hidden)]
#[derive(Debug)]
pub struct CommitTimerData(pub(super) Weak<WlSurface>);

impl<D> Dispatch2<WpCommitTimerV1, D> for CommitTimerData
where
    D: 'static,
{
    fn request(
        &self,
        _state: &mut D,
        _client: &wayland_server::Client,
        resource: &WpCommitTimerV1,
        request: wp_commit_timer_v1::Request,
        _dhandle: &DisplayHandle,
        _data_init: &mut DataInit<'_, D>,
    ) {
        match request {
            wp_commit_timer_v1::Request::SetTimestamp {
                tv_sec_hi,
                tv_sec_lo,
                tv_nsec,
            } => {
                let Ok(surface) = self.0.upgrade() else {
                    resource.post_error(
                        wp_commit_timer_v1::Error::SurfaceDestroyed,
                        "the surface associated with this commit timer object has been destroyed",
                    );
                    return;
                };

                let Some(timestamp) = timestamp_from_wire(tv_sec_hi, tv_sec_lo, tv_nsec) else {
                    resource.post_error(
                        wp_commit_timer_v1::Error::InvalidTimestamp,
                        "the timestamp is out of range or its tv_nsec is not below one second",
                    );
                    return;
                };

                let already_has_timestamp = with_states(&surface, move |states| {
                    let mut commit_timer_state = states
                        .data_map
                        .get_or_insert(CommitTimerStateUserData::default)
                        .borrow_mut();

                    if commit_timer_state.timestamp.is_some() {
                        return true;
                    }

                    commit_timer_state.timestamp = Some(timestamp);
                    false
                });

                if already_has_timestamp {
                    resource.post_error(
                        wp_commit_timer_v1::Error::TimestampExists,
                        "the surface already has a timestamp associated for this commit",
                    );
                }
            }
            wp_commit_timer_v1::Request::Destroy => {
                if let Ok(surface) = self.0.upgrade() {
                    with_states(&surface, |states| {
                        states
                            .data_map
                            .get::<RefCell<CommitTimerMarker>>()
                            .unwrap()
                            .borrow_mut()
                            .0 = None;
                    });
                }
            }
            _ => unreachable!(),
        }
    }
}

/// The timestamp a client asked for, or `None` when the seconds do not fit in a signed 64-bit
/// number (they would turn negative, and the commit would be applied at once) or `tv_nsec` is not
/// below one second.
pub(super) fn timestamp_from_wire(tv_sec_hi: u32, tv_sec_lo: u32, tv_nsec: u32) -> Option<Timestamp> {
    let tv_sec = (u64::from(tv_sec_hi) << 32) | u64::from(tv_sec_lo);
    let tv_sec = rustix::time::Secs::try_from(tv_sec).ok()?;
    if tv_nsec >= 1_000_000_000 {
        return None;
    }
    Some(Timestamp(Timespec {
        tv_sec,
        tv_nsec: rustix::time::Nsecs::from(tv_nsec),
    }))
}
