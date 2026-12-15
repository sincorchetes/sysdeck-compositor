# proto-E: buffer-sharing and capture protocols vs. XML (read-only audit)

Repo: the fork (src/wayland/...). Known list checked first: B-001..B-161, S-001..S-019.
Severity: S1 client crash, S2 broken real use, S3 needs specific sequence or unenforced spec rule, S4 latent.
Paths below are relative to src/wayland/ unless they start with backend/. XML: wp = wayland-protocols-0.32.13/protocols.
Line numbers for dmabuf/dispatch.rs are approximate (+-3) because the file was read without numbering; mod.rs lines are exact.

New finding ids used in this file: E-01 ... (not yet in LISTADO-BUGS.md).

---------------------------------------------------------------------------------------------------

## linux-dmabuf-v1 (wp/stable/linux-dmabuf/linux-dmabuf-v1.xml): zwp_linux_dmabuf_v1, zwp_linux_buffer_params_v1, zwp_linux_dmabuf_feedback_v1

| # | XML rule | code | verdict | sev | client-reachable | fix |
|---|---|---|---|---|---|---|
| 1 | "Objects created through this interface, especially wl_buffers, will remain valid" (destroy, xml:93-97) | dmabuf/dispatch.rs Destroy arm is empty; wl_buffer data is the Dmabuf | OK | - | - | - |
| 2 | global version: 3 without feedback, "get_default_feedback since 4", params v6 | dmabuf/mod.rs:716 (6 with feedback else 3) | OK | - | - | - |
| 3 | "Starting version 4, the format event is deprecated and must not be sent" / modifier since 3 | dmabuf/dispatch.rs bind: only when version < 4; format only if Invalid or Linear present for <3 | OK | - | - | - |
| 4 | get_surface_feedback: "If the surface is destroyed before the feedback object, the feedback object becomes inert" | dispatch.rs Destroy upgrades Weak; known_instances live in surface data | OK | - | - | - |
| 5 | get_default_feedback / get_surface_feedback new_id | dispatch.rs: both always `data_init.init` | OK | - | - | - |
| 6 | surface feedback state is one per surface | mod.rs:521-560 `SurfaceDmabufFeedbackState` is stored once per surface, not per global; with two dmabuf globals the second global's `new_surface_feedback` is never consulted | VERIFY (needs two dmabuf globals) | S4 | no (compositor config) | key the state by global id |
| 7 | add: "invalid_format protocol error is sent if the format + modifier pair was not advertised as supported" (v4+, xml:248) | mod.rs:1082 checks only `formats.contains_key(&format)`; the modifier is never checked against `formats[format]` (dispatch.rs add arm stores any modifier) | MISSING (E-01) | S3 | yes | in create_dmabuf: `self.formats.get(&format).is_some_and(\|m\| m.contains(&modifier))` else InvalidFormat |
| 8 | add: v5 "invalid_format if all planes don't use the same modifier" | dispatch.rs ~277-290 (`version() >= 5`) | OK (error posted but plane already pushed; harmless, client dies) | - | - | - |
| 9 | add: PLANE_IDX if plane_idx too large; PLANE_SET if already set | dispatch.rs ~240-262 (`>= MAX_PLANES`=4; duplicate scan) | OK | - | - | - |
| 10 | add/create after create: "the only legal request is destroy ... ALREADY_USED" (xml:328-331) | add and create call `ensure_unused` | OK for add/create/create_immed | - | - | - |
| 11 | same rule, request set_sampling_device (v6) | dispatch.rs:293 SetSamplingDevice has no `ensure_unused` | MISSING (E-02) | S4 | yes | call `ensure_unused` first |
| 12 | set_sampling_device: "If the array is too small ... or larger than required, invalid_dev_t_size" | dispatch.rs:293-301 (`try_into` to [u8; size_of dev_t]) | OK | - | - | - |
| 13 | create: "mismatch between the number of planes and the format ... INCOMPLETE" (xml:317-321) | mod.rs:1172-1181 only checks indices are 0..n consecutive; backend/allocator/dmabuf.rs:169-175 only rejects zero planes. No plane count per fourcc | MISSING (E-03) | S3 | yes | table fourcc -> plane count (or `Fourcc::plane_count`), post Incomplete on mismatch |
| 14 | create: "non-positive width or height ... INVALID_DIMENSIONS" | mod.rs:1091-1103 no `return None` | KNOWN: B-005, B-137 | - | - | - |
| 15 | create: bad offset/stride -> OUT_OF_BOUNDS | mod.rs:1110-1160; `plane.offset + plane.stride` is u32 add (1140); seek failure skips the check; end-of-plane check only for plane 0 (1150) | KNOWN: B-006, B-136 (plane>0 end unchecked is intentional for subsampling, S4) | - | - | - |
| 16 | create: flags bitfield, "compositors that cannot guarantee reasonable image quality are recommended to just reject all interlaced buffers" | mod.rs:226 `from_bits_retain` keeps unknown bits and accepts interlaced/bottom_first | VERIFY: does the renderer honour or ignore INTERLACED? Test: import with flags=2 and look at output | S4 | yes | mask to known bits; reject INTERLACED |
| 17 | create (async): failure -> `failed`, success -> `created` with a wl_buffer | mod.rs:879-921 Falliable path; `failed` at 955-963; global gone -> `failed` (dispatch.rs create arm) | OK | - | - | - |
| 18 | create_immed: on failure kill with listed errors or mark failed; "no event on success" | dispatch.rs create_immed arm: errors post_error and return without init; wayland-backend allows a missing init after a protocol error (wayland-backend 0.3.17 rs/server_impl/common_poll.rs:288-296, sys/server_impl/mod.rs:1653-1658) | OK (rule 6) | - | - | - |
| 19 | create_immed: "global destroyed" case | dispatch.rs: `InvalidWlBuffer` kill | OK | - | - | - |
| 20 | `ImportNotifier::successful` for create when client died | mod.rs:907-913 posts InvalidWlBuffer on a dead object (no effect) | OK | - | - | - |
| 21 | feedback: "one main_device event (unless the client bound version 6 or above), tranches (target_device, flags, formats, tranche_done), then done" (xml:443-446) | mod.rs:454-486 | OK | - | - | - |
| 22 | tranche_flags: "With version 6 and above, the compositor must set at least one flag in each tranche" | mod.rs:470-474 only strips Sampling for <=5; a user preference tranche added with empty flags is sent with flags=0 at v6 | VERIFY (depends on caller; sysdeck-wm tranche flags) | S4 | no | `if flags.is_empty() && v>=6 { flags |= Sampling }` |
| 23 | "With version 6 and above, the compositor must always advertise at least one tranche with the sampling flag" | main tranche (mod.rs:322-327) Sampling; dropped if fully covered by a same-device same-flag pref tranche (409-418, fine) or if its `version_range` or empty `formats` removes it (467, 416) | VERIFY (empty format list builds zero tranches) | S4 | no | assert formats non-empty in build() |
| 24 | main_device: "must send at least one preference tranche with tranche_target_device equal to main_device" | same as 23 | VERIFY | S4 | no | same |
| 25 | format_table: "Compositors are not allowed to mutate the table file contents once this event has been sent" | SealedFile built once in build() (mod.rs:405) | OK | - | - | - |
| 26 | tranche_formats: indices are 16-bit | mod.rs:479 `(*i as u16)` silently wraps for >65535 pairs | VERIFY (needs >65535 format+modifier pairs, not realistic) | S4 | no | assert len <= 65536 in build() |
| 27 | tranche_formats: "must not send duplicate format + modifier pairs within the same tranche or across two different tranches with the same target device and flags" | builder IndexSet + duplicate scan mod.rs:360-381; main tranche subtraction 409-414 | OK | - | - | - |
| 28 | feedback: "avoid sending the exact same parameters multiple times in a row" | mod.rs:534, 757 equality short-circuit | OK | - | - | - |
| 29 | feedback destroy; dead objects | dispatch.rs Destroy retains in known lists; Weak entries of clients that disconnect without destroy stay in `known_default_feedbacks` forever (never pruned, mod.rs:761-764 only filters on send) | VERIFY S4 leak (create 1e6 feedback objects, disconnect, watch memory) | S4 | yes | prune dead Weak in set_default_feedback |
| 30 | wl_buffer.destroy for dmabuf buffers | dispatch.rs `destroyed` -> `buffer_destroyed` | OK | - | - | - |

---------------------------------------------------------------------------------------------------

## linux-drm-syncobj-v1 (wp/staging/linux-drm-syncobj/linux-drm-syncobj-v1.xml)

| # | XML rule | code | verdict | sev | client-reachable | fix |
|---|---|---|---|---|---|---|
| 1 | manager destroy: "Other objects shall not be affected" | drm_syncobj/mod.rs Destroy {} | OK | - | - | - |
| 2 | get_surface: "If the given wl_surface already has an explicit synchronization object associated, the surface_exists protocol error is raised" | mod.rs:325-340 reads `RefCell<Option<..>>`; first call OK. But `Destroy` (mod.rs:421-430) sets the cell to `None`, and the next `get_surface` at mod.rs:357 uses `insert_if_missing`, which does NOT replace the existing `RefCell(None)`: the new object is never recorded. Result: commit_hook (mod.rs:240-296) sees `None` and performs none of the checks for the new object, and `surface_exists` is never raised again while it lives (E-04) | VIOLATED | S3 | yes | write `*cell.borrow_mut() = Some(obj)` when the cell exists |
| 3 | get_surface new_id | all paths init or post_error | OK | - | - | - |
| 4 | import_timeline: "If the FD cannot be imported, the invalid_timeline error is raised" | mod.rs:365-390 (errors on DrmTimeline::new, no device, orphaned global). `import_device` is `None` while `close_device` guard is held, so a client importing in that window is killed (mod.rs:376) | OK for spec; the "No device" kill is policy (S4) | S4 | yes (race with device change) | reply with an object that fails later, or queue |
| 5 | timeline destroy: "timeline points set by set_acquire_point and set_release_point are not unset" | points hold `DrmTimeline` Arc clones (sync_point.rs); `destroyed` only prunes `known_timelines` (mod.rs:524-535) | OK | - | - | - |
| 6 | set_acquire_point / set_release_point: "double-buffered, applied on next commit", "replaces the old one" | pending in `DrmSyncobjCachedState` (mod.rs:464-468, 491-495), taken by `commit` (mod.rs:115) | OK | - | - | - |
| 7 | set_*_point: "If the associated wl_surface was destroyed, a no_surface error is raised" | mod.rs:448-454, 475-481 | OK | - | - | - |
| 8 | no_buffer: "pending acquire point set but no pending buffer"; and the same text for the release point | commit_hook mod.rs:256-258 handles acquire only. Release point without buffer falls to the `NoAcquirePoint` branch (mod.rs:266-268), wrong code | VIOLATED (wrong error) | S4 | yes | test `release_point.is_some() && new_buffer.is_none()` -> NoBuffer first |
| 9 | no_acquire_point / no_release_point: "pending buffer attached but no pending acquire point (release point)"; "Clients must set both acquire and release points if and only if a non-null buffer is attached" | commit_hook has branches for (acq only), (rel only), (both); there is no branch for a buffer attached with neither point (mod.rs:252-296). A client that keeps the syncobj_surface alive can commit buffers with no points and is not killed (E-05) | MISSING | S3 | yes | add `new_buffer.is_some() && both none` -> NoAcquirePoint |
| 10 | conflicting_points: "acquire and release timelines identical -> acquire point must be strictly less than release point" | mod.rs:271-281 (`release.point <= acquire.point` and `acquire.timeline == release.timeline`). Timeline equality is `Arc::ptr_eq` (sync_point.rs PartialEq), so the same syncobj imported twice (two import_timeline of one fd) is a different `DrmTimeline` and the conflict is not detected | VERIFY (import one syncobj fd twice, set acq=rel point) | S4 | yes | compare the kernel syncobj (e.g. dup'd fd inode) |
| 11 | unsupported_buffer: "attached buffer does not support explicit synchronization" | mod.rs:282-290, only dmabuf allowed, only evaluated when both points are set (so combined with row 9 a non-dmabuf buffer with no points passes) | OK (see row 9) | - | - | - |
| 12 | surface destroy: "Any timeline point set ... since the last commit may be discarded. Any point set before the last commit will not be affected" | mod.rs:421-440 clears pending, signals pending release, keeps current | OK | - | - | - |
| 13 | "The delivery of wl_buffer.release events becomes undefined" | backend/renderer/utils/wayland.rs:68-79 Drop sends release() and signals the release point | OK | - | - | - |
| 14 | set_release_point: point is "signalled by the compositor when it has finished its usage of the buffer attached ... for the relevant commit" | backend/renderer/utils/wayland.rs:168-178: points are taken only when `!self.buffer.is_some_and(\|b\| b == buffer)`. When the same wl_buffer is attached again with new points, the new release (and acquire) point stays in the `current` cache and is dropped at the next commit without `signal()` (Cacheable::commit moves pending, old current dropped). A client waiting on that release point stalls (E-06) | VIOLATED | S3 | yes (re-attach of the same buffer is legal) | in that branch signal the new release point immediately (or replace the held Buffer) |
| 15 | release signalled when the surface dies | mod.rs:303-317 destruction_hook signals pending + current | OK | - | - | - |
| 16 | merge into cached state of a synchronized subsurface | mod.rs:122-133 signals the replaced release point, then replaces both | OK | - | - | - |
| 17 | validate timeline arg of set_*_point | mod.rs:456-461, 483-488 `.data::<DrmSyncobjTimelineData>().unwrap()` always present (every timeline is inited with it) | OK | - | - | - |
| 18 | point value 64 bits | `(hi as u64) << 32 + lo` cannot overflow | OK | - | - | - |
| 19 | compositor blocks waiting for acquire | sync_point.rs `Fence::wait` -> `wait(i64::MAX)` blocks the compositor thread until a client-provided point signals; `generate_blocker` is not called anywhere in this crate (the blocker is installed by sysdeck-wm) | VERIFY: grep sysdeck-wm for `Fence::wait`/`wait(` on client acquire points; test: acquire point never signalled | S3 | yes | never call blocking wait on client points; use eventfd blocker only |
| 20 | invalid points the kernel rejects (point 0 on timeline, etc.) | `generate_blocker` returns Err (sync_point.rs) and the handler must decide | VERIFY in sysdeck-wm (kill client or ignore) | S4 | yes | - |

---------------------------------------------------------------------------------------------------

## drm-lease-v1 (wp/staging/drm-lease/drm-lease-v1.xml)

| # | XML rule | code | verdict | sev | client-reachable | fix |
|---|---|---|---|---|---|---|
| 1 | device: drm_fd first, then connectors, then done (xml:34-38, 105) | drm_lease/mod.rs:696-709 (drm_fd, connector + info per enabled connector, done) | OK | - | - | - |
| 2 | drm_fd is "a non-master fd ... the compositor must not authenticate it" | mod.rs:373-392 | OK | - | - | - |
| 3 | connector: "Immediately after the connector object is created the compositor will send a name, a description, a connector_id and a done event" | bind/resume use `send_info` (mod.rs:670-675, includes done). `add_connector` (mod.rs:458-471) sends name, description, connector_id and only `instance.done()` on the device; the connector object never gets its own `done` (E-07) | VIOLATED | S2 | no (compositor hotplug path, affects every client bound at that time) | add `lease_connector.done()` after connector_id (use `send_info`) |
| 4 | withdrawn: "The client may still issue a lease request including this connector, but the compositor will send wp_drm_lease_v1.finished without issuing a lease fd" | submit (mod.rs:817-839) searches `known_instances` of live connectors; a withdrawn connector (removed at 490, or drained by `suspend_internal` at 523, which also runs when ANOTHER client leases that connector, mod.rs:876) is not found -> `WrongDevice` post_error, client killed (E-08) | VIOLATED | S2 | yes (race with hotplug or with another client's lease) | keep withdrawn instances in a per-request list and answer `finished` |
| 5 | connector destroy: "Neither existing lease requests nor leases will be affected" | request keeps the connector handle in `DrmLeaseRequestData.connectors` (mod.rs:811); destroying the connector object runs `destroyed` (mod.rs:783-793) which drops it from `known_instances`; submit then finds no match -> `WrongDevice` kill (E-09) | VIOLATED | S3 | yes | store `connector::Handle` at request time, not the object |
| 6 | request_connector: "Requesting a connector twice will raise duplicate_connector" / "different lease device -> wrong_device" | both raised at submit (mod.rs:823-837), not at request_connector (request arm just pushes, mod.rs:811) | VIOLATED (late) | S4 | yes | validate in request_connector |
| 7 | request_connector unbounded | mod.rs:811 pushes without cap or dedupe until submit | VERIFY memory growth with 1e6 requests | S4 | yes | detect duplicate at request time (also fixes memory) |
| 8 | submit: "Not requesting any connectors ... will raise the empty_lease error" | mod.rs:841-847 | KNOWN: B-007 (no return) | - | - | - |
| 9 | submit new_id, "compositor will immediately destroy this object" | all branches init `id` or kill; request object destroyed by backend (destructor type) | OK | - | - | - |
| 10 | lease: lease_fd at most once; reject -> finished without lease_fd | mod.rs:854-904 (lease_fd then registers; rejected/failed: init + finished) | OK | - | - | - |
| 11 | lease destroy: "compositor should use drmModeRevokeLease ... should advertise the connector again" | `destroyed` -> `remove_lease` (mod.rs:588-607) revokes + `resume_internal`. BUT `withdraw_connector` (mod.rs:506-507) deletes the `DrmLeaseRef` of every active lease touching that connector without revoking or notifying; later `destroyed` finds nothing, `lease_destroyed` is never called, and the kernel lease stays alive until the compositor drops its own `DrmLease` (E-10) | VIOLATED | S3 | yes (hotplug while a client holds a lease) | in withdraw_connector call `force_close` or keep the ref and call `lease_destroyed` |
| 12 | finished: "compositor will send no further events after finished"; revoke on unplug/master loss | DrmLease Drop sends finished (mod.rs:253-264) | OK | - | - | - |
| 13 | `DrmLease` is `Clone` (mod.rs:206) and `Drop` revokes (253): dropping any clone revokes the lease for all | latent API trap | VERIFY (sysdeck-wm/lease.rs clones?) | S4 | no | remove Clone or wrap fields in one Arc with the Drop |
| 14 | device release: "compositor will immediately send a released event and destroy the object" | mod.rs:750-756 sends `released` and removes from known list; the resource is not destroyed server side (the event type is destructor in XML; confirm wayland-server treats it) | VERIFY (bind+release loop, watch object count) | S4 | yes | `handle.destroy_object` after released |
| 15 | released only as the response to `release` | mod.rs:698 sends `released` when `get_non_master_fd` fails (object stays live, a later `release` sends a second `released`); `Drop for DrmLeaseState` (639) sends it unsolicited | VIOLATED (duplicate/unsolicited event) | S4 | yes | track a `released` flag; ignore requests afterwards |
| 16 | device "a drm_fd event" per bind, fd open | mod.rs:696 opens a new DRM fd per bind, no cap (client can bind many times; the global is filtered, `new_with_filter`) | VERIFY S4 | S4 | yes (filtered clients) | cap binds |
| 17 | resume: only re-announce what is suspended | mod.rs:558-578 creates a new connector instance for every connector in the filter even if it already has live instances (`resume()` without `suspend()`) | VERIFY | S4 | no | skip connectors with `enabled == true` |
| 18 | connector events before device `done` | mod.rs:465-470 order connector, name, description, id, device.done (and see row 3) | OK except row 3 | - | - | - |
| 19 | error enum wrong_device 0, duplicate_connector 1, empty_lease 2 | all three raised | OK | - | - | - |

---------------------------------------------------------------------------------------------------

## color-management-v1 (wp/staging/color-management/color-management-v1.xml, version 3 in XML; global speaks 2: color_management/mod.rs:84)

| # | XML rule | code | verdict | sev | client-reachable | fix |
|---|---|---|---|---|---|---|
| 1 | manager bind: supported_intent / feature / tf_named / primaries_named once each, then done (xml:526-585); "must not advertise deprecated" | manager.rs:70-88 (Perceptual, Parametric, tf per version via `transfer_for_version`, primaries, done) | OK | - | - | - |
| 2 | get_surface: "If a wp_color_management_surface_v1 object already exists ... surface_exists" | manager.rs:197-216 (`SurfaceMark` atomic), released in `SurfaceData::destroyed` (surface.rs:122-134) | OK | - | - | - |
| 3 | create_icc_creator / create_windows_scrgb: unsupported_feature when not advertised | manager.rs:131-151, `init` after error | OK | - | - | - |
| 4 | create_windows_bt2100 (v3) | not reachable, global v2 | OK | - | - | - |
| 5 | get_image_description (v2) | manager.rs:152-160: always `failed(unsupported)`; no reference object can exist | OK | - | - | - |
| 6 | creator params: set_tf_named: "Only names advertised ... Other values shall raise invalid_tf" | creator.rs:77-85 maps the name through `canonical` (version 2 name) before checking, so a v2 client sending deprecated `srgb` (9) or a v1 client sending `compound_power_2_4` (14, "since 2") is accepted though never advertised to that version (E-11) | VIOLATED | S4 | yes | check the raw value against what `transfer_for_version(_, client_version)` advertised |
| 7 | set_primaries_named invalid_primaries_named | creator.rs:88-94 | OK | - | - | - |
| 8 | set_tf_*/set_primaries already_set | creator.rs:33-48 | OK | - | - | - |
| 9 | set_tf_power / set_primaries / set_luminances / mastering / max_cll / max_fall: "Otherwise this request raises the protocol error unsupported_feature" | creator.rs:115-124 all raise UnsupportedFeature (features not advertised) | OK; invalid_luminance and the max_cll/max_fall check can never fire (part of S-016) | - | - | - |
| 10 | create: incomplete_set; "ready event will eventually be sent"; "does not allow get_information" | creator.rs:98-117, `init_ready(.., false)` | OK | - | - | - |
| 11 | ICC creator: create/set_icc_file | icc creator is created only after the manager already killed the client (manager.rs:136-141); requests ignored except create -> failed | OK (killed anyway) | - | - | - |
| 12 | wp_image_description_v1: "Any other request [on a not ready object] shall result in the not_ready protocol error"; destroy always allowed | manager.rs:230-262, `ready_description` 266-275 | OK | - | - | - |
| 13 | get_information: no_information when not allowed | manager.rs:236-246 | OK | - | - | - |
| 14 | get_information answer path | info events are only sent in `ColorManagementState::flush_information` (mod.rs:151-155). Nothing in this crate calls it (grep over src/): if sysdeck-wm omits it, every `get_information` never gets `done` | VERIFY in sysdeck-wm (call after dispatch_clients) | S2 | yes | call it in the main loop; or send in a calloop idle |
| 15 | queue cap | mod.rs:157-169 global cap | KNOWN: B-144 | - | - | - |
| 16 | info: "if the image description is parametric, it must send primaries, named_primaries, tf, luminances, target_primaries, target_luminance" (xml:1553-1559) | description.rs `describe` (primaries, primaries_named, tf_named, luminances, done); target_primaries and target_luminance are never sent (E-12) | MISSING | S4 | yes | send target_primaries = primaries, target_luminance = luminance range |
| 17 | info: events sent exactly once, then done (destructor) | describe sends once; `done` destroys | OK | - | - | - |
| 18 | ready2/ready: identity non-zero, stable per record, no recycling | description.rs identity (SipHash13 deterministic, `.max(1)`), v1 32-bit fold | OK (collision of 64-bit hash theoretical; v1 fold collision may merge two records for old clients, allowed: "may be recycled") | - | - | - |
| 19 | output: get_image_description "If this protocol object is inert, ... failed with no_output" and "compositor removing the output global makes the object inert" | output.rs:42-55 uses `OutputData(Option<Output>)` holding a strong Output; it is `None` only if `Output::from_resource` failed at get_output. Removal of an output global later does not make the object inert (E-13) | VIOLATED | S4 | yes (monitor unplug) | store a Weak output and test `output.is_alive()`/global removed |
| 20 | output: "image_description_changed ... followed by one wl_output.done event" | mod.rs:175-186 sends only image_description_changed | MISSING | S4 | yes | send `wl_output.done` to the watcher's client's wl_output |
| 21 | surface.set_image_description: inert -> `inert` error | surface.rs:78-86 | OK | - | - | - |
| 22 | set_image_description: "render_intent value must be one advertised ... otherwise render_intent" | surface.rs:87-94 | OK | - | - | - |
| 23 | set_image_description: "Image descriptions which are not ready ... are forbidden, protocol error image_description is raised" (surface_v1 error 1) | surface.rs:95-97 -> `ready_description` posts `wp_image_description_v1::not_ready` (manager.rs:268-274) instead of `wp_color_management_surface_v1::image_description` (E-14) | VIOLATED (wrong interface/code) | S4 | yes | post `wp_color_management_surface_v1::Error::ImageDescription` on the surface object |
| 24 | double-buffered; copy semantics; destroy = unset; surface destroyed -> inert | surface.rs:40-57 Cacheable (commit clones pending, merge replaces), set_pending, destroyed unsets | OK | - | - | - |
| 25 | feedback: inert -> `inert` error; get_preferred / get_preferred_parametric | surface.rs:204-219 | OK | - | - | - |
| 26 | feedback preferred_changed (deprecated 2) / preferred_changed2 | surface.rs:178-190 by version | OK | - | - | - |
| 27 | failed / ready events for "low_version" | never produced (v1 clients always get ready); cause low_version not needed | OK | - | - | - |
| 28 | new_id: every request creates the object or kills | OK across manager/output/surface/feedback/creator paths | OK | - | - | - |
| 29 | `_ => unreachable!()` in manager/creator/surface/info requests | backend delivers only opcodes of the bound version (global v2); create_windows_bt2100 is v3 | OK (becomes reachable if VERSION is raised to 3 without a match arm) | S4 | no | - |

---------------------------------------------------------------------------------------------------

## ext-image-capture-source-v1 (wp/staging/ext-image-capture-source/ext-image-capture-source-v1.xml)

| # | XML rule | code | verdict | sev | client-reachable | fix |
|---|---|---|---|---|---|---|
| 1 | source destroy "at any time" | image_capture_source/mod.rs:285-309 (`destroyed` marks dead, handler) | OK | - | - | - |
| 2 | manager destroy: "objects created by the manager will remain valid" | Destroy {} in both managers | OK | - | - | - |
| 3 | create_source new_id | output (mod.rs:~395-415) and toplevel (mod.rs:590-609) always init | OK | - | - | - |
| 4 | create_source for an output/toplevel that no longer exists | source object is created but `*_source_created` is not called (documented); the later create_session gets `capture_constraints` = None -> `stopped` (image_copy_capture/mod.rs:1048-1052) | OK | - | - | - |

---------------------------------------------------------------------------------------------------

## ext-image-copy-capture-v1 (wp/staging/ext-image-copy-capture/ext-image-copy-capture-v1.xml)

| # | XML rule | code | verdict | sev | client-reachable | fix |
|---|---|---|---|---|---|---|
| 1 | manager.create_session: "If the options bitfield is invalid, invalid_option" | image_copy_capture/mod.rs:1017-1020 `unwrap_or(false)` | KNOWN: S-005 | - | - | - |
| 2 | create_session: paint_cursors honoured; "must not be composited if flag not set" | stored in `draw_cursors`, compositor decides | OK (policy) | - | - | - |
| 3 | session constraints: "zero or more shm_format and dmabuf_format, zero or one dmabuf_device, exactly one buffer_size, then done" | SessionRef::update_constraints mod.rs:258-287; cursor variant 429-457; get_capture_session replay mod.rs:1221-1241 | OK | - | - | - |
| 4 | constraints are re-sent when they change; stale frames then fail with buffer_constraints | frames copy the constraints at create_frame (mod.rs:1132); active frame not failed on update | KNOWN: B-103 | - | - | - |
| 5 | session.stopped, "client should destroy" | Session::drop mod.rs:338-358 (fails active frame, sends stopped) | OK | - | - | - |
| 6 | create_frame: duplicate_frame while a frame object exists | mod.rs:1125-1131, 1173-1179; active_frame cleared on frame destroy (1378-1408) only for sessions present in `state.sessions`/`cursor_sessions`; a session that was rejected at creation (1048-1052, never pushed) or removed by `cleanup()` after stop keeps its `active_frame` after the frame object is destroyed, so the next create_frame kills the client (E-15) | VIOLATED | S4 | yes (client that keeps using a rejected/stopped session) | clear active_frame through the frame's own Weak session handle (FrameInner.session_obj is already stored) |
| 7 | frame.attach_buffer after capture: already_captured | mod.rs:1281-1284 silent return | KNOWN: S-004 | - | - | - |
| 8 | frame.damage_buffer: negative x/y, non-positive size: invalid_buffer_damage; after capture: already_captured | mod.rs:1287-1295 silent return | KNOWN: S-004 | - | - | - |
| 9 | damage_buffer "may be sent multiple times" | mod.rs:1296 pushes with no cap: one client can grow `damage` without bound (E-16); also `x+width` can exceed i32 and the compositor consumer (sysdeck-wm frame handler) must not add them unchecked (family of B-134) | VIOLATED/VERIFY | S3 | yes | cap 64 rects, then bounding box (as B-004 fix); clamp to buffer size |
| 10 | capture: "may only be sent once, or else already_captured"; "buffer must be attached ... or no_buffer" | mod.rs:1309-1320 silent return / `fail(BufferConstraints)` | KNOWN: S-004 | - | - | - |
| 11 | frame failure: "If the capture fails, the compositor must send the failed event" | `FrameInner::fail` (mod.rs:625-633) sets `failed` but sends the event only if `capture_requested`. After Session::drop/stop fails an un-captured frame, a later `capture` returns silently at mod.rs:1309-1311 and the client never gets `failed` (E-17) | VIOLATED | S3 | yes (race with stop) | in Capture, if `failed.is_some()` send `failed(reason)` |
| 12 | failure_reason `stopped` | session stop gives `Stopped` only to an already captured frame; a frame created on a stopped session has `constraints == None` and fails with `buffer_constraints` (mod.rs:1329-1332), which tells the client to re-allocate and retry | VIOLATED | S4 | yes | create_frame on a stopped session: record Stopped |
| 13 | success sequence: "frame metadata (transform, damage, presentation_time in any order) followed by ready" | Frame::success mod.rs:711-742 | OK | - | - | - |
| 14 | "The first captured frame in a session will always carry full damage" | Frame::success `damage: None` sends no damage events although the doc comment says None = full damage (mod.rs:709-728) | VIOLATED (doc/impl mismatch) | S4 | no (compositor argument) | send the full-buffer rect when None |
| 15 | presentation_time: tv_nsec in [0,999999999] | uses `subsec_nanos()` | OK | - | - | - |
| 16 | "After receiving ready/failed, the client must destroy the object" | no check needed | OK | - | - | - |
| 17 | buffer must match the constraints | validate_shm_buffer/validate_dmabuf (mod.rs:164-202): accepts a larger buffer, checks format; dmabuf node vs advertised `dmabuf_device` not compared | VERIFY (test: dmabuf from another GPU) | S4 | yes | compare `dmabuf.node()` with constraints.dma.node |
| 18 | attach_buffer: the client may destroy the wl_buffer before the compositor renders | `frame_aborted` doc says "buffer destroyed before capture" (mod.rs:826-833) but it is only called on frame destruction; the held `WlBuffer` may be dead when the handler writes (FrameRef::buffer() clone, mod.rs:658-665) | VERIFY in sysdeck-wm (check `buffer.is_alive()` before rendering) | S3 | yes | check liveness; fail with Unknown |
| 19 | `FrameRef::buffer()` `expect("no buffer attached")` | only reachable via compositor misuse (Frame is handed out only after validation) | OK | - | - | - |
| 20 | cursor session: get_capture_session "must not be sent more than once, or duplicate_session" | mod.rs:1208-1211 returns before `data_init.init` and without error -> backend panic | KNOWN: B-002 | - | - | - |
| 21 | cursor session events: enter before position/hotspot; leave; no position after leave; hotspot only while inside | set_cursor_pos mod.rs:482-505 (enter, hotspot, position), set_cursor_hotspot 508-524 | OK | - | - | - |
| 22 | session destroy "doesn't affect frame objects" | after destroy the session leaves `sessions` (cleanup); a later `capture` finds no session -> `failed(unknown)` (mod.rs:1370-1371) rather than completing | OK (acceptable) | - | - | - |
| 23 | lock order | Session::drop locks session then frame (mod.rs:338-352); Capture locks frame, releases, then session (1307-1345) | OK (no inversion found) | - | - | - |
| 24 | new_id paths | create_session, create_pointer_cursor_session, create_frame (error path), get_capture_session: all init or error, except row 20 | OK except B-002 | - | - | - |

---------------------------------------------------------------------------------------------------

## wl_buffer release timing, shm path (core wayland.xml wl_buffer.release; code in backend/renderer/utils/wayland.rs, compositor/*)

| # | rule | code | verdict | sev | client-reachable | fix |
|---|---|---|---|---|---|---|
| 1 | "Sent when this wl_buffer is no longer used by the compositor" (exactly once per use) | InnerBuffer Drop (backend/renderer/utils/wayland.rs:68-79): release when the last `Buffer` clone is gone; the surface keeps the Buffer until replaced, so an shm buffer is released only after the next buffer is committed (conservative, legal; a single-buffer client waits) | OK | S4 note | - | optional: release shm right after upload |
| 2 | same buffer attached again while current | wayland.rs:168 skips the new `Buffer`, new WlBuffer clone dropped without a second release | OK for release; see syncobj row 14 | - | - | - |
| 3 | release for a buffer that is replaced in a cached (synchronized subsurface) state | compositor/handlers.rs:118-132 releases the replaced buffer if different | OK | - | - | - |
| 4 | release on surface destroy for current and pending buffers | compositor/tree.rs:149-155 | OK | - | - | - |
| 5 | buffer rejected by `update_buffer` | wayland.rs:157-163: when `buffer_dimensions` is None the new `buffer` goes out of scope after `reset()` with no `release()`; the client never gets a release for that wl_buffer (E-18) | VIOLATED | S3 | yes (a buffer of a kind that has no dimensions: failed EGL buffer, shm gone) | `buffer.release()` before `return` |
| 6 | explicit sync: release event undefined | same Drop sends both | OK | - | - | - |

---------------------------------------------------------------------------------------------------

## Counts (rows by verdict, this report)

- linux-dmabuf: 30 rows: OK 18, MISSING 3 (E-01, E-02, E-03), KNOWN 3 (B-005/B-137, B-006/B-136), VERIFY 7, VIOLATED 0
- syncobj: 20 rows: OK 11, VIOLATED 3 (E-04, E-06, row 8), MISSING 1 (E-05), VERIFY 4 (rows 10, 19, 20 and policy row 4 as OK)
- drm-lease: 19 rows: OK 7, VIOLATED 7 (E-07 .. E-10, rows 6, 15), KNOWN 1 (B-007), VERIFY 5
- color-management: 29 rows: OK 20, VIOLATED 5 (E-11, E-13, E-14, rows 19/23 counted once each), MISSING 2 (E-12, wl_output.done), KNOWN 1 (B-144), VERIFY 1
- capture source: 4 rows, all OK
- image-copy-capture: 24 rows: OK 9, KNOWN 7 (S-004 x3, S-005, B-002, B-103 and one more S-004), VIOLATED 6 (E-15, E-16, E-17, rows 12, 14), VERIFY 2
- release timing: 6 rows: OK 5, VIOLATED 1 (E-18)

New finding ids (not in LISTADO-BUGS.md):
- E-01 S3 dmabuf modifier never validated against advertised pairs (mod.rs:1082)
- E-02 S4 set_sampling_device after create not already_used (dispatch.rs:293)
- E-03 S3 plane count not checked against the fourcc (mod.rs:1172-1181)
- E-04 S3 syncobj get_surface after destroy: checks disabled, surface_exists lost (drm_syncobj/mod.rs:357)
- E-05 S3 syncobj: buffer with neither point accepted (mod.rs:252-296)
- E-06 S3 syncobj: release point stalled when the same wl_buffer is re-attached (backend/renderer/utils/wayland.rs:168-178)
- E-07 S2 drm_lease add_connector never sends connector.done (drm_lease/mod.rs:458-471)
- E-08 S2 drm_lease submit on a withdrawn/suspended connector kills the client with wrong_device (mod.rs:817-839)
- E-09 S3 drm_lease destroying a requested connector object before submit kills the client (mod.rs:783-793, 811, 817)
- E-10 S3 drm_lease withdraw_connector forgets active leases: no revoke, no lease_destroyed (mod.rs:506-507)
- E-11 S4 color-management creator accepts transfer names not advertised for the client version (creator.rs:77-85)
- E-12 S4 color-management info omits target_primaries and target_luminance (description.rs describe)
- E-13 S4 color-management output never becomes inert when the output global is removed (output.rs:42-55)
- E-14 S4 set_image_description with a not-ready description posts the wrong error (manager.rs:268, surface.rs:95)
- E-15 S4 copy-capture active_frame not cleared for rejected/stopped/removed sessions (mod.rs:1378-1408)
- E-16 S3 copy-capture damage_buffer accumulates without cap (mod.rs:1296)
- E-17 S3 copy-capture capture on a frame that already failed sends no `failed` (mod.rs:1309-1311, 625-633)
- E-18 S3 update_buffer drops a rejected new buffer without release (backend/renderer/utils/wayland.rs:157-163)
- Small: drm_lease device `released` sent twice or unsolicited (row 15), request_connector duplicate/wrong_device detected late (row 6), color `image_description_changed` without wl_output.done (row 20), syncobj release-only without buffer reports no_acquire_point instead of no_buffer (row 8).

S1 (client crash) found in this scope: none new. B-002 (known) is the only panic path seen. New-id handling of every request in the scope was checked (all init the object or post_error before returning, which wayland-backend accepts).

## Rules not checked, and why

- shm pool/buffer creation and resize rules (wl_shm, wl_shm_pool): outside the assignment, only release timing was read.
- wl_surface.attach/commit state machine and buffer_scale/transform checks: other auditor's scope.
- Blocking/timing semantics of the compositor's own acquire-fence handling: lives in sysdeck-wm (not in this repo); rows syncobj 19-20, color 14, capture 17-18 are marked VERIFY for that reason.
- Real behaviour of the import path (`dmabuf_imported` handler in sysdeck-wm): whether it rejects 1-plane NV12, interlaced, or wrong-modifier buffers could not be read; E-01/E-03 severity depends on it.
- ICC creator error codes (bad_fd, bad_size, out_of_file): unreachable because create_icc_creator kills the client first.
- Parametric luminance rules (invalid_luminance, max_cll/max_fall): requests are refused with unsupported_feature, so these cannot be exercised.
- extended_target_volume, windows_bt2100, v3 additions: not advertised.
- Whether wayland-server destroys a resource after a destructor *event* (drm-lease `released`, row 14): needs a test with an object-count probe.
- GL/EGL/Vulkan consumers of `acquire_point` in backend/drm/compositor/mod.rs:219-232 (plane assignment) were not read beyond the grep.
