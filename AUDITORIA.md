# AUDITORIA: audit of sysdeck-compositor

Started 2026-12-15 on `main` at `14517cf1` (94,000 lines of Rust). This file is the record of the audit:
what was found, how, and what is still to read. **The audit is not finished.** Section 8 says what is
covered and what is not; do not read an absence of findings as a clean bill of health outside it.

Findings are marked **confirmed** (the code was read and the trigger is written down) or **not traced**
(suspected, not followed to the end). The consumer is `sysdeck-wm`; "reachable" says whether a client of
the compositor, or the hardware, can get there.

## 1. Bugs

### 1.0 Highest severity: a client crashes the compositor, or may corrupt its memory, through its cursor
`copy_element_to_cursor_bo` (`src/backend/drm/compositor/mod.rs:4056-4142`) copies the shm buffer of the
cursor surface of a client into the buffer of the hardware cursor plane (`ARGB8888`, normally 64x64,
16 KiB). It takes the length of the **whole client buffer** (`data.stride * data.height`) and never
compares it with the size of the cursor buffer. The element is only checked to be at most the cursor
plane size (`:3018`), and the source rectangle to start at `(0, 0)` with scale 1 (`:4077-4083`).

Path in sysdeck-wm: `wl_pointer.set_cursor` sets `CursorImageStatus::Surface`, `screen/cursor.rs`
turns it into `render_elements_from_surface_tree(.., Kind::Cursor)` and the output is rendered with
`FrameFlags::DEFAULT`, which allows the cursor plane. Any client can reach it, with its own cursor.
Conditions: the output scale is 1 (the function returns `false` for any scaling), the buffer is
`ARGB8888`, and the output has a hardware cursor plane and a GBM device. Nothing of this was run: it is
read from the code.

1. **Panic, by arithmetic** (`:4092-4102`, the branch `src_stride != bo_stride`). The loop runs over all
   `src_height` rows of the client buffer and slices `dst[row * bo_stride .. row * bo_stride +
   src_stride]` of the mapped cursor buffer. A `wl_shm` buffer only has to satisfy `stride >= width * 4`
   (`shm/handlers.rs:129-148`), so a 24x24 cursor with `stride = 16384` already makes
   `row * 256 + 16384` pass the 16384 bytes of the mapping at row 1: `slice index out of range`, panic.
   No viewporter is needed. A viewporter source crop to a corner with a large buffer does the same.
2. **Out-of-bounds write, if `gbm_bo_write` does not check the length** (`:4089-4091`, the branch
   `src_stride == bo_stride`). `bo.write(src)` is the `gbm` crate's `write`, which calls
   `gbm_bo_write(bo, ptr, buffer.len())` with no check (`gbm-0.18.0/src/buffer_object.rs:379-387`; its doc
   leaves that to the caller). A buffer 64 pixels wide (stride 256, the stride of the cursor buffer) and
   1000 high, with `wp_viewport.set_source(0, 0, 64, 32)`, gives `src.len() = 256,000` against a buffer of
   16,384. **Not verified:** that Mesa's `gbm_bo_write` does not bound `count`; I believe it does not
   (it is a `memcpy` into the mapping) but I did not read it nor run it.
3. **Wrong picture, no crash.** Each row copies `src_stride` bytes (the padding too) to the place of
   row `row * bo_stride`, so a cursor with `stride > 4 * width` overwrites the next rows of the cursor
   buffer. The right length per row is `min(4 * width, bo_stride)`.

**Fixed** (`fix/cursor-copy-bounds`). The copy is now `copy_cursor_rows`, a function on slices: it reads
and writes only `element_size.w * 4` bytes of each of the `element_size.h` rows, takes the stride of the
mapping (`mbo.stride()`, which is not always the one of the buffer) for the destination, clears the rest
of the buffer, and returns `false` instead of slicing out of range. `bo.write` is gone, so nothing
passes `gbm_bo_write` a length from the client any more. Seven tests build the cases above (a wide
stride, a crop of a tall buffer, a short source, a short destination, empty and huge sizes) without a
GPU. Before the fix, the loop of item 1 run on a 24x24 buffer with stride 16384 panicked at row 1 with
`range end index 16640 out of range for slice of length 16384` (reproduced with the old loop in a
separate program). Item 2 was not reproduced; whether Mesa bounds the length stays unverified.

### 1.1 Panic that a client can trigger: an object that is never initialized
`wayland-backend` (`rs/server_impl/common_poll.rs`) panics with "Callback creating object ... did not
provide any object data" when a request that carries a `new_id` returns without calling
`data_init.init(..)` and without a protocol error that kills the client.

1. **`ext_image_copy_capture_cursor_session_v1.get_capture_session` sent twice** (confirmed).
   `src/wayland/image_copy_capture/mod.rs:1205-1211`: the second call does `return` after a comment that
   says "Protocol error". The error of the spec, `duplicate_session`, is never posted.
   Reachable by any client that can bind the protocol (in sysdeck: the portal and the session programs).
2. **`wp_cursor_shape_manager_v1.get_pointer`** (confirmed). `src/wayland/cursor_shape.rs:195-212`: two
   silent `return`s before `data_init.init(..)` when the `wl_pointer` has no live handle or its seat no
   longer has the pointer. The spec says the object "becomes inert" then, so it has to be created.
   Reachable by any client after `Seat::remove_pointer()`. `sysdeck-wm` calls `add_pointer()` once and
   never removes it, so today it is **latent**.

### 1.2 Validation that does not stop
3. **`dmabuf` create** (confirmed). `src/wayland/dmabuf/mod.rs:1090-1103`: after the `InvalidDimensions`
   error for width or height below 1 there is no `return None`, so a `Dmabuf` of invalid size is built.
4. **`dmabuf` offset plus stride** (confirmed). `src/wayland/dmabuf/mod.rs:1140`:
   `(plane.offset + plane.stride) as u64` adds two `u32` first. In release it wraps and skips the check
   for planes above 0; with overflow checks on it panics.
5. **`xdg_surface.set_window_geometry`** (confirmed). `handlers/surface.rs:247-252`: the surface has a role
   that is neither toplevel nor popup, the error is posted and the code goes on.
6. **`post_error(..)` as the last statement of an `if` block** (38 sites, 4 read). The client is
   disconnected after the error, but the handler keeps running with the request it just refused. The list
   is in section 7.2.

### 1.3 Latent: library functions with an `unwrap` that a sequence of requests can reach
7. **`get_popup_toplevel_coords`** (confirmed). `src/desktop/wayland/popup/manager.rs:242-275`: it ends
   in `.parent.as_ref().cloned().unwrap()`. `xdg_surface.get_popup` accepts `parent = null`, so a popup A
   with no parent used as the parent of a popup B makes it panic. `sysdeck-wm` is safe today because
   `keep_on_screen` calls `find_popup_root_surface` first, which returns an error in that case.
8. **`PopupManager::grab_popup`** (not traced to a trigger). `assert_eq!` on the root surface and
   `root.wl_surface().unwrap()` rely on what the caller computed.
9. **`PopupManager::commit`** drops a popup that reached its first commit with no parent (the comment says
   it "would have raised a protocol error", which is not true today, see 2.1). No crash, the popup is
   just never tracked.
10. **`data_offer.set_actions`** (confirmed). `data_device/mod.rs:367`: `.expect("We have selected a
    single value at this point.")` depends on `DataDeviceHandler::action_choice` returning one action.
    The default chooser does, and sysdeck-wm does not override it.

## 2. Gaps against the specifications

The specs (`wayland-protocols`, `wlr-protocols`, `wayland-rs` misc, `wayland.xml`) were read and each
`error` enum was compared with the module that implements it: **38 protocols, 148 error entries, 37 never
emitted**. Of those 37, 18 were read; the rest are in section 8.

### 2.1 Errors the spec requires and the code does not raise
| Where | Spec error | What the code does |
| --- | --- | --- |
| `xdg_surface.get_popup` | `invalid_positioner` | accepts a positioner with no size or anchor rectangle |
| `xdg_surface.get_popup` | `invalid_popup_parent` | accepts a parent without a role |
| `xdg_popup.destroy` and `grab` | `not_the_topmost_popup` | partly: only `grab` and the cleanup post it |
| `image_copy_capture` frame | `already_captured`, `no_buffer`, `invalid_buffer_damage` | ignores, or sends `failed` |
| `image_copy_capture` manager | `invalid_option` | not checked |
| `image_copy_capture` cursor session | `duplicate_session` | panic, see 1.1 |
| `wl_surface.set_buffer_transform` | `invalid_transform` | ignores the request |
| `wlr_layer.get_layer_surface` | `already_constructed` | only the first commit is checked |
| `wl_data_offer.set_actions` | `invalid_action_mask`, `invalid_action` | unknown bits become `None` |
| `wp_commit_timer_v1.set_timestamp` | `invalid_timestamp` | `tv_nsec` is not checked; comparison is by `Ord`, no panic |

### 2.2 Error raised, but not the one of the spec (the client is disconnected either way)
| Where | Code posts | Spec says |
| --- | --- | --- |
| `xdg_surface.ack_configure`, wrong serial | `xdg_wm_base::invalid_surface_state` | `xdg_surface::invalid_serial` |
| `xdg_surface.destroy` before its role | `xdg_wm_base::role` | `xdg_surface::defunct_role_object` |
| `wl_subcompositor.get_subsurface`, parent is the surface or a descendant | `bad_surface` ("already has a role") | `bad_parent` |

### 2.3 Entries that are not findings
`wl_display.*` and `wl_fixes` are raised by `wayland-server`; `presentation-time` `invalid_*` are for the
client; `virtual_keyboard.unauthorized` and `security_context.nested` are the policy of the compositor
(sysdeck filters the globals); ICC creation answers "unsupported".

### 2.4 Read and fine
`shm` (every client number is checked, in an order that avoids overflow), `viewporter` (five errors
present, its `unwrap`s are internal invariants), `drm_syncobj`, `session_lock` (an invalid unlock is
refused in the `if` branch and the unlock is in the `else`), `xdg_foreign`, `fifo`, `fractional_scale`,
`alpha_modifier`, `content_type`, `xdg_activation`, `pointer_constraints`, the subsurface tree
(`tree.rs:357-364` refuses a cycle).

## 3. Security

- No memory-safety finding in the code read. The one client-controlled arithmetic that can wrap is 1.2.4.
- A client cannot make the compositor allocate by a number it sends: the only `with_capacity` and
  `resize` calls use lengths of the compositor's own lists. Not covered: the growth of lists by repeated
  requests (for example `image_copy_capture` damage rectangles, which are pushed with no bound).
- `PopupManager` and the pool code call `panic!`, `assert_eq!` and `unwrap` on invariants of the caller
  (1.3). They are API misuse, not remote input, but a panic takes down every session.
- Panic points outside tests: **1,364**: 575 `lock().unwrap()` (mutex poisoning, left as is), 79 on user
  data, 489 other `unwrap`, 35 `expect`, 186 `panic!`/`unreachable!`/`unimplemented!`. Most of the 489 are
  invariants (the viewporter ones were read and are). `_ => unreachable!()` arms of request matches are
  by construction (`wayland-server` validates opcodes and version). The list by file is in section 7.1.
- `RenderElement::capture_framebuffer` ends in `unimplemented!()` by default
  (`src/backend/renderer/element/mod.rs`): an element that says it is a framebuffer effect without
  implementing it takes the compositor down. It should be an error.

## 4. Legacy

Already removed on 2026-12-15 (kept in git history): the XWM, the X11, Vulkan and libei backends, the
pixman and glow renderers, the legacy (non-atomic) DRM path, `SMITHAY_USE_LEGACY`.

Still in the tree:
- **`use_system_lib`**: `EGL_WL_bind_display`, the `wl_drm`-based buffer import that predates
  `linux-dmabuf`. 44 sites in 10 files (`backend/egl`, `renderer/gles`, `renderer/multigpu`,
  `drm/exporter`, `renderer/element/surface`, ...). sysdeck-wm does not enable it. **Candidate to remove.**
- **`tracy_gpu_profiling`**: 6 sites in 2 files. Optional profiling; keep or remove by decision.
- `backend_gbm_has_fd_for_plane` and `backend_gbm_has_create_with_modifiers2`: set by `build.rs` after a
  probe of `libgbm` (the two `test_gbm_*.c` files). Needed while older `libgbm` has to be supported.
- `#[deprecated] Window::new` (`desktop/wayland/window.rs`), kept for the old constructor name.
- `renderer_test`: needed by the doctests; keep.

## 5. Performance

Read so far (not measured; no profile was run):
- `PopupTree::iter_popups` and `PopupNode::iter_popups_relative_to` (`popup/manager.rs`) allocate on every
  call: a `Vec` per call and a `Box<dyn Iterator>` per node of the tree. `PopupManager::popups_for_surface`
  is called by `Window::bbox_with_popups`, `send_frame` and the other per-frame window functions, so this
  runs every frame for every window with a popup. An iterator that does not allocate would remove it.
- The `Mutex` around the bounding box of each `Window` (`desktop/wayland/window.rs`): a lock per query.
  Not measured.
- `DrmCompositor` and `GlesRenderer` are the hot paths and have **not** been read function by function yet.

## 6. Code that can be removed

Method (objective): build sysdeck-wm in debug against this tree; the linker drops what nothing reaches
(`--gc-sections`), so a function defined in the `smithay` rlib and absent from the `sysdeck-wm` binary
cannot be reached from sysdeck-wm. Generic functions only exist in the binary and count as used, so this
is a lower bound. Commands: `nm -C --defined-only` on the binary and on the rlib, strip the `::h<hash>`,
`comm -13`.

Result: **4,334** functions defined in the library, **1,221** of them not in the binary, and **943**
after dropping the code that `derive`, closures, `Drop` and the standard traits generate. The full list is
in `AUDITORIA-unreached-functions.txt`.

By module (functions not reached, top of the list):

| Module | Not reached |
| --- | --- |
| `backend::renderer::gles` | 90 |
| `backend::drm::surface` | 60 |
| `backend::renderer::element` | 59 |
| `backend::allocator::dmabuf` | 56 |
| `backend::egl::error` | 39 |
| `backend::winit::input` | 38 |
| `desktop::wayland::window` | 30 |
| `backend::drm::device` | 27 |
| `wayland::shell::wlr_layer` | 26 |
| `wayland::shell::xdg` | 23 |
| `backend::input::tablet` | 22 |
| `backend::drm::compositor` | 22 |
| `wayland::tablet_manager::tablet_tool` | 20 |
| `backend::drm::dumb` | 20 |
| `wayland::image_copy_capture` | 19 |
| `wayland::drm_syncobj::sync_point` | 18 |

How to read it: most of these are public methods of types that sysdeck-wm uses (getters, builders,
alternative constructors): unreached, but part of an API that is cheap to keep. The groups worth a
decision are those with a whole feature behind them:
- `backend::input::tablet` and `wayland::tablet_manager`: the tablet protocol is **planned** in
  `docs/design/compositor-protocols.md` of sysdeck ("Only with the focus"), not built yet. Keep.
- `backend::drm::dumb` and `allocator::dumb` (dumb buffers, CPU-rendered scanout): 32 plus 10 functions
  (the table counts only the names that start with the module path). Candidate.
- `backend::allocator::udmabuf` (10): a software dmabuf allocator. Candidate.
- `backend::winit::input` (38): the winit input events that the nested mode does not use (touch, tablet,
  gestures). Not checked against sysdeck's plans.
- `use_system_lib` (section 4), about 44 sites.

## 7. Appendices

### 7.1 Panic points by area (outside tests and comments; "to look at" = other `unwrap`, `expect`, panic family)
| Area | Files | To look at |
| --- | --- | --- |
| `wayland/` | 96 | 380 |
| `backend/renderer` | 15 | 131 |
| `backend/drm` | 11 | 70 |
| `input/` | 12 | 49 |
| `backend/` other | 15 | 43 |
| `desktop/` | 10 | 35 |
| `utils/`, `output.rs` | 4 | 2 |

Highest files: `renderer/multigpu/mod.rs` (72), `input/keyboard/mod.rs` (70), `drm/surface/atomic.rs`
(49), `image_copy_capture/mod.rs` (48), `input/tablet/tool/mod.rs` (39), `shell/xdg/mod.rs` (38),
`pointer_gestures.rs` (38).

### 7.2 `post_error` that does not end the handler (38 sites; bold = read)
`desktop/wayland/popup/manager.rs:429`; `color_management/creator.rs:38,47`;
`color_management/manager.rs:208,285`; `commit_timing/mod.rs:309`; `compositor/handlers.rs:200`;
`dmabuf/dispatch.rs:283`; **`dmabuf/mod.rs:1092,1099`**; `drm_lease/mod.rs:842`;
`drm_syncobj/mod.rs:256,261,266,274,284`; `security_context/mod.rs:191,200,209`;
`selection/data_device/mod.rs:270,288,314,371`; **`session_lock/lock.rs:128,137`** (fine);
`shell/xdg/handlers/positioner.rs:39,49,85`; **`shell/xdg/handlers/surface.rs:84,248`**;
`shell/xdg/handlers/surface/toplevel.rs:47,67`; `shell/xdg/handlers/wm_base.rs:95`;
`shell/xdg/mod.rs:1670,1996,2065`; `viewporter/mod.rs:329,360`.

## 8. Coverage

| Method | Covers | Result |
| --- | --- | --- |
| Error enums of every spec against the module | 38 protocols, 148 entries | 37 not emitted |
| Request that creates an object returns before `.init(` without an error | the 80 such arms of the fork | 2 arms, both confirmed |
| `GlobalDispatch::bind` that returns before `.init(` | 64 `fn bind` | 0 |
| `post_error` as last statement of an `if` | `wayland/`, `input/`, `desktop/` | 38 sites, 4 read |
| `upgrade().unwrap()`, client-sized allocation | whole tree | none reachable |
| Panic points by kind | whole tree | 1,364 |
| Functions not reached from sysdeck-wm | the whole library | 943 |
| Read function by function, against the spec | `shm`, `viewporter`, `xdg_surface` requests, `image_copy_capture` frames, `desktop/wayland/popup/manager.rs`, `data_offer.set_actions`, `wlr_layer.get_layer_surface`, `commit_timing` timestamp, `cursor_shape`, `dmabuf` create | section 1, 2 |

**Not covered yet**
- The "must" rules of the specs that carry no error code, and the order of events.
- 19 of the 37 spec gaps: `text_input`, the ICC creator of `color_management`, `data_control`
  (`invalid_offer`), `security_context.invalid_metadata`, `wl_fixes`.
- The other 34 sites of 7.2.
- The state machines of `seat/pointer`, `seat/touch`, `selection/source`, `input_method`, `tablet_manager`,
  `foreign_toplevel_list`, `idle_*`, `output`.
- What `PopupManager` does with a popup whose parent has no role (1.3.7 says it cannot panic in
  sysdeck-wm; the rest is not followed).
- `backend/drm`: read, except four files that sysdeck-wm does not use and that were only skimmed
  (section 9, about 950 lines).
- `backend/renderer` (gles 5,700, multigpu 4,300, element 4,900, damage 1,400), `backend/egl`,
  `backend/allocator`, `input/` (9,000) and `desktop/` (5,000) function by function, for errors,
  performance and security.
- Both heuristics (new_id arms and `post_error` blocks) read text, not the syntax tree: a form they do
  not recognize is missed.

## 9. `backend/drm`, read function by function (in progress)

Read in full: `surface/atomic.rs` (1,696 lines), `device/atomic.rs` (346), `compositor/mod.rs` (4,305),
`output.rs` (1,030), `compositor/frame_result.rs` and `elements.rs`, `gbm.rs`, `exporter/gbm.rs`,
`device/fd.rs`, `device/mod.rs`, `mod.rs`. **Skimmed only:** `surface/gbm.rs`, `dumb.rs`,
`exporter/mod.rs`, `exporter/dumb.rs` (about 950 lines; sysdeck-wm does not use them, see 9.6).

Two facts about the consumer that set the severity: sysdeck-wm unwinds on panic (it does not use
`panic = abort`; `crash.rs` reports it), and today it touches every `DrmSurface` from the main thread
(its other threads are the watchdog, the capture and XWayland). Its design plans one drawing thread per
monitor, so the lock findings below are **latent**, not live.

### 9.1 Bugs
1. **Lock-order inversion between `commit` and `page_flip`** (confirmed by reading, not run).
   `AtomicDrmSurface::commit` (`surface/atomic.rs:780-782`) takes `state` (write), then `used_planes`,
   then `pending` (read). `page_flip` (`:898-907`) takes `used_planes` first and then calls
   `self.state.read()` to pass `vrr` to `build_request`. Two threads on the same surface, one in each
   function, deadlock. Fix: read `vrr` before taking `used_planes`.
2. **`vrr_supported` takes the same `RwLock` for reading twice** (`:584-590`: `props` and then
   `self.prop_mapping.read()` again). A writer that arrives in between (`ensure_props_known`,
   `reset_state`, both write `prop_mapping`) blocks the second read, which deadlocks. Fix: use `props`.
3. **`AtomicDrmDevice::reset_state` panics on a property it did not read**
   (`device/atomic.rs:186-223`: four `.expect("Unknown property ...")`). `map_props` ignores a failed
   `get_property` (`if let Ok(info) = ...`, `:328`), so one transient ioctl failure leaves `CRTC_ID`,
   `FB_ID`, `MODE_ID` or `ACTIVE` out of the map and the next `reset_state` (resume, VT switch,
   `activate(true)`) takes the compositor down. It should return the error.
4. **Mode property blobs are not kept consistent** (`surface/atomic.rs`). `use_mode` (`:573-574`)
   overwrites `pending.blob` without destroying it when it differs from `current.blob`, which leaks a
   kernel blob per repeated mode change before a commit. `commit` (`:835`) destroys `current.blob`
   after the test commit and *before* the real commit; if the real one fails, `current` keeps a blob
   id that no longer exists.
5. **`initialize_output` can leave the other outputs degraded** (`output.rs:441`, `:468`): a `?` in the
   fallback loops returns with some compositors already set to implicit modifiers and no restore.

### 9.2 Code quality
6. **Two implementations of `AtomicRequest`**, chosen by `#[cfg(debug_assertions)]`
   (`surface/atomic.rs:1125-1626`, about 400 lines). The debug one stores properties in nested
   `HashMap`s (deduplicated), the release one adds them to an `AtomicModeReq` directly. Debug builds and
   the tests therefore run a different code path from the release build. One implementation would do.
7. **`unsafe { std::mem::zeroed() }` for a `Mode`** (`:81`, `:161`). A `drm_mode_modeinfo` is plain
   data and zero is valid, but sysdeck's rule is no new `unsafe`; a safe default constructor removes it.
8. **`Mutex::get_mut().unwrap()` on every compositor in `output.rs`** (24 sites). A panic while a thread
   holds one of these mutexes poisons it and every later output operation panics too. With unwinding
   panics (as in sysdeck-wm) that turns one failure into a compositor-wide one.

### 9.3 Performance (read, not measured)
9. **`PropMapping` is `HashMap<handle, HashMap<String, handle>>`** and every request looks properties up
   by name (`conn_prop_handle(conn, "CRTC_ID")`, `plane_prop_handle(plane, "FB_ID")`, ...). One
   `page_flip` does about 15-20 string-keyed lookups per plane (two levels, SipHash), every frame, per
   output. Resolving the property handles once per plane, crtc and connector, when the mapping is built,
   removes all of them.
10. **`test_state_internal` allocates on every call** (`:737-742`): it clones the two connector
    `HashSet`s and collects the planes into a `Vec`. The compositor calls it during plane assignment, so
    several times per frame. Borrowing instead of cloning avoids it. In release `AtomicRequest::build`
    also clones the request (`:1623-1625`).
11. **`create_test_buffer`** creates a dumb buffer of the full mode size plus a framebuffer for each
    connector add or remove, mode change and VRR toggle. These are modeset-time paths, not per frame.

### 9.4 Read and fine
`State::current_state` and `State::clear`, `add_connector`, `remove_connector`, `set_connectors`
(each does a test commit before changing `pending`), `commit`'s modeset path, `clear_plane`,
`clear_state`, the `Drop` impls (`TestBuffer`, `AtomicDrmSurface`, `AtomicDrmDevice`: they restore or
clear only while the device is active), `to_fixed`, `DrmRotation`, `AtomicDrmDevice::new` (it snapshots
every property of the device to restore it on drop).

### 9.5 `compositor/mod.rs` (4,305 lines, read in full)

**Bugs**
1. **The cursor copy** is section 1.0 (`:4056-4142`).
2. **`DrmCompositor::new` panics with an empty `color_formats`** (`:1257`): `Err(error.unwrap())` and
   `error` is `None` when the loop never runs. It should return an error. `DrmOutputManager` passes
   `self.color_formats`, so an empty list from the caller reaches it.
3. **`render_frame` leaves the renderer's debug flags replaced when `bind` fails** (`:2150-2151` set them,
   `:2199-2201` return with `?` before `:2207` restores them). The renderer is shared by every output.
4. **`render_frame` loses state on an early error** (`:1726-1728`, `:1767-1770`): `opaque_regions` and
   `element_states` have been taken out of `self` when `claim_plane` fails, so the framebuffer cache of
   every element is rebuilt on the next frame. Performance, not correctness.
5. **`frame_submitted` drops the `user_data` of the frame that did finish** (`:2576-2582`): the frame is
   swapped into `current_frame`, then `self.submit()?` for the queued one can fail and return before
   `Ok(Some(user_data))`. sysdeck-wm would not get the presentation feedback of that frame.
6. **`1 << index` on a `u32`** for the overlay and cursor bitmasks (`:3452-3473`, `:3747`, `:3761`): a
   device with 32 or more planes of a kind panics in debug and wraps in release. Latent: the usual
   hardware has fewer than 10.

**Code quality**
7. **`new` and `with_format` repeat about 80 lines** (`:1111-1258` and `:1278-1413`): the signaled
   syncobj, sorting the planes, the driver query, the NVIDIA check and `supports_fencing`.
8. **4,305 lines in one file**; `lean-ctx` marks it as a hotspot. The natural parts are the plane
   assignment (`try_assign_*`, `element_config`), the frame state (`FrameState`, `PlaneState`) and the
   cursor plane.
9. `unwrap`/`expect` points (27 of "other"): all read, and all but the ones above rest on an invariant
   that the code sets a few lines earlier (the primary plane has a config after `set_state`; an element
   state was just inserted in `element_states`).

**Performance** (read, not measured; this is the per-frame path of every output)
10. **Allocations in `render_frame`**: `output_elements`, `primary_plane_elements`,
    `overlay_plane_elements` (an `IndexMap`), `render_element_states` (a `HashMap` with SipHash and a
    cloned `Id` per element) and the `elements` `Vec` are created every frame; `opaque_regions` is the
    only one that is reused. They can live in the compositor like `opaque_regions` does.
11. **`FrameState` is cloned each frame** (a `SmallVec` of up to 10 planes; each `PlaneState::clone`
    clones its `Arc`s: buffer, plane claim, sync point).
12. **A cursor image is allocated again whenever it changes** (`:3181-3215`): one GBM buffer plus one
    framebuffer per commit of the cursor surface. An animated cursor does it every frame. A ring of a few
    cursor buffers would avoid the churn.
13. **`build_planes` calls `SyncPoint::export` for every plane on every call** while the fence is not
    set (`:767-771`), and it is called by each plane test and by commit and flip.
14. The partial update is turned off on purpose (`:782-798`): every plane in use is sent in each flip.
    Documented in the code as a workaround for driver issues.

**Read and fine**: `FrameState::test_state` and `test_state_complete`, the plane assignment order
(primary, cursor, overlay), the underlay and overlap rules, `try_assign_plane`, `handle_flip` (marks the
primary plane as failed only for `EINVAL`), `queue_frame`/`commit_frame`/`submit`, `set_format`,
`use_mode`, `apply_output_transform` (an exhaustive table), `nvidia_drm_version`.

### 9.6 The rest of `backend/drm`

Read in full: `output.rs`, `compositor/elements.rs`, `compositor/frame_result.rs`, `gbm.rs`,
`exporter/gbm.rs`, `device/fd.rs`, `device/mod.rs` (events and reset), `mod.rs`.
**Only skimmed, not read in detail:** `surface/gbm.rs` (581 lines), `dumb.rs` (203), `exporter/mod.rs`
(115) and `exporter/dumb.rs` (54). sysdeck-wm does not use any of them (see "Not used by sysdeck-wm").

**Bugs**
1. **`OverlayPlaneElement::from_render_element` starts its bounding box from `Rectangle::default()`**
   (`compositor/elements.rs`). `Rectangle::merge` is the bounding box of the corners
   (`utils/geometry.rs:1402`), so the seed at `(0, 0)` always pulls the origin of the element into the
   box. For an element whose opaque region does not touch its corner (a window with a margin or a
   rounded corner) the "opaque geometry" is bigger than its opaque region, which defeats what the
   comment says it is for (less damage when the element moves). Seed the fold with the first region.
2. **`plane_type` ends in `unreachable!()`** (`mod.rs:244`) when a plane has no `type` property. A
   driver that does not expose it takes the compositor down; it should return an error.
3. **The `IN_FORMATS` blob is parsed with `unsafe` and no bounds** (`mod.rs:349-382`). The header is
   read through a reference made from `data.as_ptr()` (no alignment guarantee for a `Vec<u8>`, although
   the comment above it says to use `read_unaligned`), and `formats_offset`, `modifiers_offset`,
   `count_modifiers` and `mod_info.offset + j` are used without being compared with `data.len()`. The
   source is the kernel, so this is a hardening point, not a remote one: a short or malformed blob is an
   out-of-bounds read.
4. **`plane_size_hints`** (`mod.rs:499-502`) builds a `&[drm_plane_size_hint]` (alignment 2) from a
   `Vec<u8>`.
5. **`Drop for DrmOutput` and `with_compositor` unwrap their locks** (`output.rs:797-798`, `:811`). A
   poisoned lock turns a drop that happens while another panic unwinds into a double panic, which aborts
   the process and skips sysdeck-wm's crash report.
6. **`DrmDevice::reset_state` stops at the first surface that fails** (`device/mod.rs:426-436`, the `?`
   inside the loop): the surfaces after it keep their old state.

**Not used by sysdeck-wm** (candidates to remove; sysdeck-wm builds one `DrmCompositor` per monitor and
never names these): `output.rs` (1,030 lines, `DrmOutputManager`), `surface/gbm.rs` (581,
`GbmBufferedSurface`), `dumb.rs` (203) with `exporter/dumb.rs` (54) and `allocator/dumb.rs`, in
`frame_result.rs` the `blit_frame_result` and `damage_from_age` methods (about 200 lines), and the
`use_system_lib` branches of `gbm.rs` and `exporter/gbm.rs`. About 2,100 lines. One caution:
`DrmOutputManager::initialize_output` and `use_mode` contain the fallbacks for the bandwidth of a new
output (turn the overlay planes off, then use implicit modifiers). sysdeck wants several monitors that
extend one desktop, and a driver can refuse the second one for that reason; that logic would have to be
rewritten in sysdeck-wm if `output.rs` goes.

**Read and fine**: `DrmDeviceFd` (master lock taken and released with the fd), the event source
(`process_events` ignores what is not a page flip), `framebuffer_from_dmabuf` (client dmabufs are
imported with `allow_legacy = false`, and a buffer with `DrmModifier::Invalid` is not scanned out, as
Weston does; `Dmabuf` has at most `MAX_PLANES = 4` planes, which bounds the `offsets` and `pitches`
arrays), `GbmFramebufferExporter`, `planes()`, `plane_zpos`, `plane_has_property`.

## 10. Checking sysdeck-wm against a local tree

`[patch]` only applies when the version of the patched package is compatible with the one in the lock
file of sysdeck-wm. After a version change in this repository, unlock it first:

```
cargo update --manifest-path crates/sysdeck-wm/Cargo.toml -p sysdeck-compositor \
  --config 'patch."https://github.com/sincorchetes/sysdeck-compositor".sysdeck-compositor.path="<path>"'
```

Then use the same `--config` on `build`, `test` and `clippy`, and `git checkout` the lock file afterwards.
Check with `cargo metadata` that the package resolves to `path+file://`, not to `git+https://`.

## 11. `backend/renderer`, read function by function (in progress)

Read so far: `renderer/mod.rs`, `renderer/utils/{mod,wayland}.rs`, `gles/{mod,texture,format,uniform,version}.rs`,
`gles/shaders/{mod,implicit/mod}.rs`, `damage/{mod,shaper}.rs`, `element/surface.rs`, the
`PrimaryScanoutOutput` code of `element/mod.rs`, and in `multigpu/mod.rs` the manager, `render`, and the
dmabuf and memory copy paths (lines 208–730, 1160–1520, 2331–2975). Not read yet: the rest of `element/`
(`mod.rs`, `utils/elements.rs`, `memory.rs`, `texture.rs`, `solid.rs`), `gles/{error,profiler}.rs`, the GLSL
files, `sync/`, `test.rs`, and in `multigpu/` the `gbm.rs` backend, `MultiFrame`, `MultiTexture` and the
texture mappings.

**Bugs confirmed by reading (none fixed yet)**

- `gles::import_shm_buffer` reuses the cached texture of the surface when the size matches, without
  looking at the format. A client that switches format with the same size (for example Argb8888 to
  Abgr16161616f) gets a `TexSubImage2D` with a format that does not match the texture, and a stale
  `has_alpha`. Client reachable, no memory error: wrong picture or a GL error. Fix: put the format in the
  cache check.
- `gles::map_texture` computes the length of the mapping as `w * h * 4`, but the buffer of
  `copy_framebuffer` / `copy_texture` was allocated with the bytes per pixel of the requested format.
  With a 64-bit format the slice is cut in half; with a smaller format the mapping fails. Screen capture
  in anything but a 32-bit format is wrong.
- `gles::update_memory` is a safe function, but it sets `UNPACK_ROW_LENGTH` to the width of the texture and
  skips to `region.loc`, so GL reads `data` as a whole texture. It only checks that `data` holds the
  region. A caller that passes just the region reads past the slice. No caller in this repository or in
  sysdeck does it; the check or the contract has to change.
- `gles::render_texture`, path without instancing: the pointer of the next batch of 10 rectangles is set
  on `solid_program.attrib_position` instead of `attrib_vert_position` of the texture program. The two
  locations are assigned by the linker and can differ. Only reached on GLES 2 without instancing with
  more than 10 damage rectangles.
- `renderer::utils::update_buffer`: the acquire and release points of explicit sync are only taken when
  the `wl_buffer` differs from the one already attached. When a client attaches the same `wl_buffer` again
  with new points, the new ones stay unused and the release point is not signalled until the buffer is
  dropped. To verify against a client that reuses buffers with explicit sync.

**Smaller findings**

- `import_egl_image` does not check the GL error of `EGLImageTargetTexture2DOES`; a client dmabuf the driver
  rejects gives an undefined texture with no error.
- `import_surface` logs `error!` on every frame for a buffer of unknown format.
- `import_surface_tree` computes a `location` it never uses; `draw_render_elements` inserts at the front of
  a `Vec` in a loop (quadratic).
- `blit` only treats `INVALID_OPERATION` as an error. `create_buffer` for textures leaves the texture
  bound and does not check allocation errors.
- `i32` products without checks in `copy_framebuffer`, `copy_texture`, `import_memory`, `blit`
  (caller-controlled sizes, not client controlled).
- `Frame::finish` returns early on a `cleanup` error without leaving the profiler spans.
- `render_texture` returns `UnknownUniform` in the middle of the draw, with the texture bound and
  attribute arrays enabled.

**Candidates to remove** (to confirm with the measurement of unreached functions): `gles/profiler.rs`
(328 lines, GPU profiling), the `with_profiled_context` / `with_gpu_span` helpers, and the `use_system_lib`
branches (`ImportEgl`, `BufferType::Egl`). (The glow and pixman renderers are already gone from the fork; the
first renderer pass read some files from the upstream checkout, which still has them.)

**Read and fine**: `buffer_type`, `buffer_dimensions`, `buffer_has_alpha` (dmabuf, shm, single pixel in a
fixed order), the shm size check against the pool (`assert!` relies on the shm module, which validates it
with checked arithmetic), `RendererSurfaceState` damage and opaque-region handling, `Bind<Dmabuf>` (the
`transmute` of the lifetime holds because the texture is cloned inside the target).

### 11.2 Second part

**Bugs confirmed by reading (none fixed yet)**

- Client damage is unbounded. `handlers.rs` pushes every `wl_surface.damage_buffer` into a `Vec` with no
  cap, `DamageBag` keeps all of it, and three consumers cost more than linear in it: `import_shm_buffer`
  does one `TexSubImage2D` per rectangle, and `multigpu::early_import` and `mem_copy` merge rectangles with
  a `partition` per rectangle (quadratic). A client that sends 100,000 disjoint rectangles in one commit
  stalls the compositor for seconds. Fix: when a commit has more than a fixed number of rectangles
  (for example 64), replace them by their bounding box in `update_buffer`.
- `gles::map_texture` (see 11.1) also breaks the cross-GPU memory copy: `mem_copy` picks the format of the
  source texture, so a 16-bit float texture gives a mapping half as long as the data and the copy fails
  with `UnexpectedSize` on the second GPU.
- `texture_program` and `link_program` leak the shader or program objects already built when a later
  variant fails to compile. Only reached with a user shader that does not compile.
- `compile_custom_texture_shader` documents the marker as `//_DEFINES`, but the code replaces
  `//_DEFINES_` (with the trailing underscore). A shader written as documented gets no `#define` at all:
  the `NO_ALPHA` and `EXTERNAL` variants compile as the plain one and external textures render black.
  Fix the documentation (sysdeck does not use custom texture shaders).
- `GlesTexProgram::variant_for_format` panics (`"Unknown texture type"`) for an internal format outside
  the five it lists, for example a texture made with `GlesTexture::from_raw` with `RGB8`.
- `multigpu::dma_shadow_copy` transmutes `&[Rectangle<i32, Buffer>]` to `&[Rectangle<i32, Physical>]`.
  Both have the same layout today, but nothing guarantees it; map the rectangles instead.
- `MultiRenderer::render` keeps a raw pointer to `self.render` while a frame borrowed from the same
  field is alive. It works, but it is not sound under the aliasing rules.

**Smaller findings**

- `WaylandSurfaceRenderElement::opaque_regions` rounds the location of each region on its own, while the
  damage and the geometry go through the surface scale. With a fractional scale an opaque region can
  reach one pixel past the drawn area and hide what is below it. To check with a fractional scale.
- `GlVersion` parsing can overflow `u32` on a very long version string (driver controlled).
- `multigpu::renderer` and `cross_renderer` repeat the device lookup and enumeration code; `DamageBag`
  and friends have three identical `Debug` implementations each (`Buffer`, `Physical`, `Logical`).
- `damage_output_internal` clones the damage vector of every frame to keep it as old damage.
- Dropping a `GlesFrame` waits on the sync point, which blocks the compositor if a frame is dropped by mistake.

**Read and fine**: `OutputDamageTracker` (element state, opaque regions, buffer age, error recovery,
backdrop effects), the damage shaper (it terminates and is bounded), `CommitCounter` wrap-around,
`DamageBag` truncation, `PrimaryScanoutOutput`, the dmabuf import and cache of `GlesRenderer`,
`import_on_src_node`, the `texture_copy` fallbacks (dma, then cpu, then 8-bit),
`create_shared_dma_framebuffer`, the format tables of `gles/format.rs` (they round-trip).

### 11.3 Fixed from sections 11.1 and 11.2

- Client damage is capped at 64 rectangles per commit (`cap_damage` in `renderer/utils/wayland.rs`); past that
  the rectangles become their bounding box. Tests: `damage_cap_tests`.
- `import_shm_buffer` only reuses the cached texture when the size, the internal format and the alpha
  match.
- `map_texture` takes the length from the format of the mapping, not a fixed 4 bytes a pixel. Test:
  `a_mapping_is_as_long_as_the_format_it_was_copied_in` (8 bit and 16 bit float).
- `update_memory` returns `UnexpectedSize` when the data does not hold the whole texture or the region
  sticks out of it. Test: `update_memory_wants_the_whole_texture_and_a_region_inside_it`.
- The documentation of `compile_custom_texture_shader` names the marker `//_DEFINES_`.

**Correction to 11.1**: the partial update branch of `multigpu::mem_copy` (the one that would have passed
region-sized data to `update_memory`) is never reached. Nothing stores the mappings back in the slot after
`mapping.take()`, so every call takes the `None` arm and copies the whole texture. `update_memory` is
therefore only called with whole-texture data today. The branch is dead code and can be removed.

Not covered by a test: the format check of the shm texture cache (it needs a client `wl_buffer`).

### 11.4 Third part

Read: `element/utils/elements.rs`, `element/memory.rs`, `element/texture.rs`, `element/solid.rs`,
`sync/mod.rs`, `multigpu/gbm.rs`, and in `multigpu/mod.rs` `MultiFrame` (lines 1502–1740). Not read yet:
the rest of `element/mod.rs`, `gles/{error,profiler}.rs`, the GLSL files, `test.rs`, `MultiTexture` and the
texture mappings of `multigpu/mod.rs` (lines 1741–2330 and 2977–3928).

**Fixed**

- `MemoryBuffer::resize` only reported a change when the number of bytes changed. A buffer turned from 4x6
  to 6x4 kept its old texture and damage, and the next `update_memory` ran with a region outside the
  texture. It now reports any change of size. Tests: three in `element/memory.rs`.

**Open**

- The opaque regions of `MemoryRenderBufferRenderElement` and `TextureRenderElement` are rounded outward
  (`to_i32_up`, `to_physical_precise_up`), those of `RescaleRenderElement` and of the surface element are
  rounded to the nearest pixel. An opaque region has to be rounded inward: one pixel too many hides what is
  below it. Only matters at fractional scales or with scaled elements (the mirror of sysdeck-wm uses
  `RescaleRenderElement`).
- `constrain_render_elements` divides by the size of `reference`; a zero size gives an infinite scale.
- `MultiFrame` pushes the damage of every draw call into one vector and, in the cpu copy, merges it with a
  `partition` per rectangle (quadratic in the number of draws times rectangles). With the cap of 64 per
  surface it stays bounded, but it is the slow path of a second GPU.
- `GbmGlesBackend::add_node` ignores a node it already has, so a device that is opened again with another
  file descriptor keeps the old one. sysdeck-wm adds the node once and never removes it, so it is not hit.
- `MemoryBuffer::new` and `from_slice` panic on a format without bits per pixel and compute
  `stride * height` in `i32`.

**Read and fine**: `SyncPoint` and the `Fence` trait, `SolidColorRenderElement`, `CropRenderElement`,
`RelocateRenderElement`, the `GbmGlesBackend` enumeration (a device that fails to start is skipped with a
warning), the gpu copy path of `MultiFrame`.

### 11.5 Fourth part, and what can go from the renderer

Read: the trait and id code of `element/mod.rs`, `gles/profiler.rs`, `MultiTexture` and the frame methods of
`multigpu/mod.rs` (lines 1760–2113), and a search for `unwrap`, `unreachable!` and `unsafe` over the
texture mappings of `multigpu/mod.rs` (2977–3928), `gles/error.rs` and `test.rs`. Not read in full: the
`ExportMem`, `Bind` and `Blit` wrappers of `MultiRenderer` (about 900 lines), the `render_elements!` macro
and the GLSL files.

**Open**

- `MultiTexture::insert_texture` drops the new texture and only logs when its format differs from the
  one already stored. The surface then fails to render on that device ("Failed to render texture") until
  the buffer size or format changes.
- The `MultiRenderer` wrappers for `Bind`, `Blit` and `BlitFrame` (lines 3083–3306) change the type of a
  framebuffer with `transmute` in six places, each justified by "target is `None` so `R == T`", and
  have `unreachable!()` for the other case. Nothing in sysdeck-wm calls them.
- `import_dma_buffer` has an `expect` on `get_dmabuf` in two places (`renderer/mod.rs`, `multigpu`); both
  are only reached after `buffer_type` said dmabuf.

**Candidates to remove** (none of them is used by sysdeck-wm; confirm each with the measurement of
unreached functions before the pull request that removes it)

| What | Where | Size | Notes |
|---|---|---|---|
| Framebuffer effects (`is_framebuffer_effect`, `capture_framebuffer`, `needs_capture`, `effects_cache`, `Id::namespaced`) | `element/mod.rs`, `element/utils/elements.rs`, `damage/mod.rs`, `drm/compositor/mod.rs` | about 150 lines | sysdeck-wm builds a `RenderElementState` with `needs_capture: false` in `screen/timings.rs`, one line to change. Removes the quadratic backdrop pass in `damage_output_internal`. |
| Tracy GPU profiling | `gles/profiler.rs`, `GpuSpan`/`scope` calls in `gles/mod.rs`, feature `tracy_gpu_profiling`, dependency `tracy_client` | about 330 lines | Without the feature it is already a no-op, so there is no speed gain, only less code. The tracy path casts GL query names to `u16`. |
| `use_system_lib` (`ImportEgl`, `BufferType::Egl`, `EGLBufferReader`) | 45 sites in 10 files | | Already planned. |
| Dead branch of `multigpu::mem_copy` | `multigpu/mod.rs` 2626–2700 | about 70 lines | See 11.3: the mappings are never stored back. |

## 12. `backend/allocator` and `backend/egl`, read function by function

Read: all of `allocator/{dmabuf,swapchain,gbm,udmabuf}.rs`; in `egl/` the display (creation, dmabuf import
and export, format query), the context constructors, `fence.rs`, `error.rs`, `mod.rs` and `sync/egl.rs`.
Not read in full: `allocator/format.rs` (format tables), `egl/{device,surface,native,ffi}.rs`.

**Open (found by reading, none fixed)**

- `EGLBuffer::image(plane)` checks `plane > num_planes()` instead of `>=`, so asking for the plane
  one past the end indexes out of bounds. Only in the `use_system_lib` path, which is going to be removed.
- `get_dmabuf_formats` adds the implicit modifier (`Invalid`) to the render formats of every format, also
  to formats whose explicit modifiers are all external-only (YUV, for example NV12). A client that sends
  an NV12 dmabuf with the implicit modifier is then imported as `GL_TEXTURE_2D` and not as an external
  texture. To check with a video client that does not send modifiers.
- `create_image_from_dmabuf` passes no `EGL_YUV_COLOR_SPACE_HINT_EXT` or `EGL_SAMPLE_RANGE_HINT_EXT`, so
  a YUV dmabuf is converted with the driver default (BT.601, limited range). HD video is shown with
  slightly wrong colors. It also drops the EGL error code when `eglCreateImageKHR` fails.
- `create_dmabuf_from_image` panics on a fourcc it does not know (`expect("Unknown format")`) and builds
  its vectors from the plane count the driver reports without checking it.
- `Dmabuf::map_plane` computes `size - offset` in `u64` without checking that the offset is inside the
  file, and moves the shared file offset of the descriptor with `seek`. Nothing calls it.
- `UdmabufAllocator::create_buffer_from_memfd` computes `height * stride` in `u32` before comparing it
  with the size. Nothing calls it.
- `Swapchain::acquire` asserts with `expect` that the slot `Arc` is unique when its flag says free; a slot
  dropped on another thread between the flag store and the `Arc` drop would panic it. sysdeck-wm is
  single-threaded, so it is not hit.
- The `EGLContext` constructors accept the configless case when only `EGL_KHR_surfaceless_context`
  is present, which does not imply configless contexts; the failure then comes from the driver.
- `Fence::wait` of an `EGLFence` turns every EGL error into `Interrupted`, which means "try again".
  A lost context would be retried by a caller that loops.

**Candidates to remove** (none used by sysdeck-wm, confirm with the unreached-functions list)

| What | Size | Notes |
|---|---|---|
| `allocator/udmabuf.rs` | 169 lines | Already listed in section 6. |
| `Dmabuf::map_plane`, `sync_plane`, `DmabufMapping`, `DmabufSyncFlags` | about 100 lines | Nothing calls them. |
| The legacy GBM branches (`not(backend_gbm_has_create_with_modifiers2)` and `not(backend_gbm_has_fd_for_plane)`) and the C probes of `build.rs` | about 90 lines | libgbm from Mesa 21 on has both functions. |
| X11 platform display in `egl/native.rs` (`X11DefaultDisplay`) | about 30 lines | winit is built with the `wayland` feature only. |
| Eight of the nine `EGLContext::new_*` constructors | about 80 lines | One internal constructor plus the ones sysdeck-wm calls. |

**Read and fine**: `Dmabuf` and its builder (at most four planes, `OwnedFd` closes the descriptors),
`DmabufSource` (one-shot, polls implicit fences per plane), `GbmAllocator` (falls back to an implicit
buffer when modifiers are refused), `Swapchain` age handling and resize, `EGLFence` import and export
(a failed import closes the descriptor), `wrap_egl_call` and friends, the display sharing in
`EGLDisplay::new`, `get_dmabuf_formats` (tolerates the `BadParameter` of NVIDIA).

## 13. `backend/{session,udev,libinput}`, `input/keyboard`, security-sensitive protocols, `desktop/wayland/layer`

Read in full: `backend/session/{mod,libseat}.rs`, `backend/udev.rs`, `backend/libinput/mod.rs`,
`input/keyboard/{mod,modifiers_state}.rs`, `wayland/security_context/{mod,listener_source}.rs`,
`desktop/wayland/layer.rs`. Read at the site: the 22 `post_error` sites of 7.2 that were still open
(color management, commit timing, wl_surface attach, dmabuf planes, drm lease submit, syncobj commit hook,
xdg positioner, xdg wm_base/surface/toplevel/popup, viewporter) and the DnD offer requests.

### 13.1 Bugs and risks

**`backend/session/libseat.rs`** (the session of sysdeck-wm: VT switch, suspend)
- The acknowledgement of a seat disable (`seat.disable()`) is sent *before* the `PauseSession` callback
  runs. The doc of `libseat::SeatRef::disable` says the devices must not be used after the call; at that
  point the compositor still holds DRM master and the input devices until its callback has run. Swap the
  order. Check on the VMs (VT switch away and back).
- `dispatch(0).unwrap()` (two sites) and `disable().unwrap()` panic when the seatd or logind connection
  drops; they should end in `Error::SessionLost` so the compositor can leave cleanly.
- `tx.send(event).unwrap()` is inside a C callback; a panic there cannot unwind and aborts.
- A device fd dropped without `Session::close` leaves its entry in `devices`; a later fd with the same number
  overwrites it and the seat device id is never released.

**`backend/udev.rs`**
- The monitor is not filtered like `all_gpus`: render nodes (`renderD*`) and devices of another seat are
  reported as `UdevEvent::Added`. sysdeck-wm only reads `Changed`, so it is not hit.

**`backend/libinput`**
- `TabletPadEvent::Key` and every unknown event kind are dropped without a log line.

**`input/keyboard/mod.rs`**
- `KeyboardInnerHandle::with_pressed_keysyms` (`:1853`) locks `inner`, then locks `self.inner` again for the
  list of keys: a self-deadlock the first time a keyboard grab calls it. Nothing calls it today.
- `KeyboardHandle::with_pressed_keysyms` (`:1424`) calls the closure with the `internal` mutex held, against the
  rule written on `KbdRc` ("internal mutex should not be held over a callback"): a closure that asks the
  keyboard for anything deadlocks. `update_xkb_state` and `inject_text_keysyms` do the same with the
  `KeyboardTarget::modifiers` and `key` callbacks.
- `set_modifier_state` (`:1481-1487`) passes `layout_effective & xkb::STATE_LAYOUT_DEPRESSED`, `& ..._LATCHED`,
  `& ..._LOCKED` as the three group arguments of `update_mask`. Those constants are selectors for
  `serialize_layout`, not masks: the layout index is split into bits and the locked layout is lost.
- `update_xkb_state` builds the new xkb state by replaying the pressed keys, so latched and locked
  modifiers (Caps Lock, Num Lock) and the locked layout are reset on every keymap or xkb config change; and
  `send_keymap` returns early when the keymap text is the same, so the focused client is not told.
- `ModifiersState::update_with` reads `iso_level5_shift` from `Mod3`; any keymap that uses Mod3 for
  something else (Hyper, Scroll Lock) reports the level-5 shift as active.
- `XkbContext::set_layout` and `set_modifier_mask` assign `*leds_changed` instead of or-ing it.
- `inject_text_keysyms` builds a new `xkb::Context` and compiles a keymap on every call, sends the injection
  keymap to every bound `wl_keyboard` and not only to the focused client, and stops silently at 247 keysyms.
- `KeyboardHandle::get_seat` unwraps; any keyboard call after the seat is removed from `SeatState` panics.
- `release_source` keeps a dead `let _ = mods;`.

**`wayland/security_context`**
- `close_fd` is registered for `READ` and any readiness removes the listener. Whether the hang-up of the
  other end is delivered as readiness is not proven (the `XXX POLLHUP` of the source is still open). If it
  is not, a sandboxed app that exits leaves its listening socket accepting connections. Needs a test with
  a pipe.
- `create_listener` errors of `SecurityContextListenerSource::new` are only logged; the client is not told.
- Three `post_error(AlreadySet, ..)` sites continue after the error (harmless, client disconnected).

**`wayland/drm_lease`**
- `Submit` with no connector posts `EmptyLease` and then goes on to call `state.lease_request` with an empty
  list (no `return`). sysdeck-wm's lease handler (`screen/tty/lease.rs`) is called with an empty request.

**`wayland/shell/xdg`**
- `xdg_surface::already_constructed` is never raised (creating a role for a `wl_surface` that already has a
  buffer attached or committed).
- `xdg_positioner.set_anchor`, `set_gravity` and `set_constraint_adjustment` ignore an unknown value
  silently.

**`wayland/commit_timing`**
- `tv_sec` is built as `u64` and cast to `i64`; a value above `i64::MAX` becomes negative and the commit
  is applied at once. No crash.

**`wayland/viewporter`**
- `ensure_viewport_valid` returns `false` for a source outside the buffer, but `SurfaceView::from_states`
  ignores the result and builds the view with the invalid source for that frame (the client is
  disconnected by the error it just got).

**`desktop/wayland/layer.rs`** (`LayerMap`, used for the bar and lock screens)
- `arrange` handles all exclusive surfaces first, in insertion order, and not by layer from the top as
  wlroots does; two bars on different layers claim the zone in the order they were mapped.
- `layer_under` tests the bounding box with popups, not the surface; a click in the transparent part of
  a layer's box is "under" it.
- `implied_exclusive_edge_for_anchor` ends in `unreachable!()` for a bit count above 4 (cannot happen
  with `from_bits_truncate`).

### 13.2 Read and fine
`LibSeatSession::open/close/change_vt` (the descriptor is owned by the caller, the `Device` stays in the map),
`UdevBackend` (snapshot plus monitor, `Changed` only for known devices), `primary_gpu` (boot_vga, then render
node, then name), the libinput event loop (`before_sleep` re-queues pending events; device add and remove
are reported), keycode offset of 8, `KeyboardHandle::input_*` (key tracking per source, a key held by two
sources is forwarded once), `ModifiersState::serialize_back` (documented as lossy), `LayerMap::arrange`
arithmetic (`Saturating` everywhere, a negative size is clamped), the zone returned to the caller, the
xdg toplevel and popup pre-commit hooks, the dmabuf plane checks (index, duplicate plane, modifier match
from version 5), `wp_drm_syncobj` commit checks (the four conflicts).

### 13.3 Not read yet
`backend/winit/`, `backend/session` other than libseat, `input/{mod,pointer,touch,tablet,dnd}`,
`wayland/{seat,selection (except DnD offer),output,foreign_toplevel_list,idle_*,text_input,input_method,
tablet_manager,xdg_foreign,image_copy_capture,pointer_gestures,relative_pointer,presentation,...}`,
`desktop/{space,wayland/window,wayland/popup/grab,wayland/utils}`.

## 14. `wayland/seat` and `input/touch`, read function by function

Read in full: `wayland/seat/{pointer,keyboard,touch}.rs`, `input/touch/{mod,grab}.rs`. Findings are in
`LISTADO-BUGS.md` (B-067 to B-070, S-015); the new ones:

- `seat/keyboard.rs`: `enter_internal`, `leave` and the destruction hook of the focus call
  `seat.get_keyboard().unwrap()`; they panic if the keyboard capability is removed from the seat while a
  surface still has focus (the hook runs when a client disconnects). A keyboard bound late (`new_kbd`) is told
  `pressed_keys` (all physical keys) and not `forwarded_pressed_keys` (the ones the compositor let through) that
  `set_focus` uses.
- `seat/touch.rs`: `new_touch` indexes `last_down[slot]` of a `HashMap`; it is only safe because every focused slot
  got its entry in `WlSurface::down`. The `TODO` of shape and orientation for a late-bound touch is still open.
- `input/touch/grab.rs`: `TouchDownGrab` sends every touch point after the first to the surface of the first.
- Read and fine: `seat/pointer.rs` (`set_cursor` checks the serial against the last enter and the focus of the same
  client, the cursor role is tolerated twice, the scroll value accumulation for `wl_pointer` older than 8), the touch
  frame and cancel markers (`TouchInternal::frame` and `cancel` skip slots already framed), `release_source`.

The full list of defects, with severity and what each fix touches, is `LISTADO-BUGS.md`.

## 15. The rest of `wayland/`, `input/`, `desktop/` and `backend/winit`, per file

Method as before: each file was read, and what was found is written per file. IDs refer to `LISTADO-BUGS.md`.
What sysdeck-wm uses was checked first (`grep` in its sources), because it sets the severity: sysdeck-wm has
its own idle handling (`screen/idle.rs`) and does not use `IdleNotifierState`, `tablet_manager`, `text_input` or
`input_method`.

### `wayland/image_copy_capture/mod.rs` (1,409 lines, read in full)
- `Capture` with no buffer sends `failed(buffer_constraints)` instead of the `no_buffer` error, a second `Capture`
  is silently ignored (`already_captured`), `damage_buffer` with bad coordinates is dropped (`invalid_buffer_damage`).
- `SessionRef::update_constraints` does not touch the active frame. A frame keeps the constraints it was created
  with, so a buffer sized for the old mode is accepted after a mode change (B-103).
- `damage` of a frame has no cap. `frame_aborted` is also called for frames that already finished.
- Lock order checked (`Session::drop`: session, then frame): no inversion found. `FrameRef::buffer` panics before
  `capture`. Already in the list: the `get_capture_session` panic (B-002).

### `wayland/image_capture_source/mod.rs`
- `CreateSource` for an invalid `wl_output` makes a source with no user data (the compositor handler has to
  reject it); `instances` is never pruned.

### `wayland/selection/*` (offer, source, seat_data, data_device mod, device, source; wlr data control device)
- `wl_data_source.offer`, the primary selection source and both data control sources push mime types into a
  `Vec` with no cap; every selection change sends all of them to the focused client and each `receive`
  scans them linearly (B-102).
- `wl_data_source.set_actions` with unknown bits logs `error!` per request; `offer` after the source was used still
  changes the list, so `contains_mime_type` accepts types that were never advertised.
- `SetSelection` from a client without keyboard focus is dropped and its source is not cancelled. `StartDrag`
  inserts the source in `used_sources` before the serial is checked.
- Data control clients get every selection regardless of focus (policy: the global is filtered by sysdeck-wm).
- Fine: `SelectionOffer::new` skips dead clients before `create_object`, the used-source check of data control, the
  `Receive` of an offer drops the fd when the mime type is wrong.

### `wayland/output/{mod,handlers,xdg}.rs`
- `zxdg_output_manager_v1.get_xdg_output` does `Output::from_resource(&wl_output).unwrap()`. The `Output` behind a
  `wl_output` that a client still holds is gone after an unplug, so a request that was already on the wire when the
  output was removed panics the compositor (B-101). Reachable by any client, on a monitor unplug.
- `Output::cleanup` is the only caller of `cleanup_surfaces`; `Space::refresh` calls it. A compositor that does not use
  `Space` has to call it.

### `wayland/idle_notify/mod.rs`
- `destroyed` of a notification does not remove its calloop timer. When the timer fires, its closure does
  `idle_notification.data::<..>().unwrap()` on a dead resource (B-100). Not used by sysdeck-wm today.
- Every input event removes and re-inserts one timer per notification (`reinsert_timer`).

### `wayland/idle_inhibit/{mod,inhibitor}.rs`
- `uninhibit` is only called by an explicit `Destroy`; an inhibitor that dies with its client is never reported.
  The doc leaves it to the compositor to ignore dead surfaces, sysdeck-wm's `idle.rs` has to do it.

### `wayland/foreign_toplevel_list/mod.rs`
- `toplevels` only shrinks at a bind or at `cleanup_closed_handles`. `new_toplevel_with_identifier` panics on a bad
  identifier. Fine otherwise (the unit test of `remove_toplevel`).

### `wayland/xdg_foreign/{mod,handlers}.rs`
- A client export (`export_toplevel`) registers no destruction hook, unlike the compositor-side `export_toplevel`: when
  the exported surface dies and the `zxdg_exported_v2` stays, the entry keeps a dead surface and an importer can still
  set it as the parent of a toplevel (B-104).

### `wayland/input_method/*`, `wayland/text_input/*`
- `GrabKeyboard` on a second call (or from an inert second instance) creates a grab object that shares the
  `InputMethodKeyboardGrab`; when any of them is destroyed, `destroyed` sets `grab = None` and unsets the seat grab,
  which breaks the one that is still alive (B-105). Not used by sysdeck-wm.
- `Seat::from_resource(&seat).unwrap()` in `get_text_input`, `get_input_method`, `get_tablet_seat`.

### `wayland/pointer_gestures.rs`
- Fine: ongoing gestures are cancelled on leave and when the surface changes.

### `wayland/color_management/surface.rs` (the code of this fork)
- Fine: the render intent and not-ready checks return, destroying the object queues the unset for the next commit.

### `wayland/session_lock/{lock,mod}.rs`
- Fine: role and buffer checks, duplicate output per lock, invalid unlock and destroy while locked. A lock whose client
  disconnects becomes `Defunct` and nobody can unlock until the compositor decides (policy).

### `wayland/presentation/mod.rs`
- Fine. Callbacks per surface are unbounded per commit (client bound).

### `wayland/tablet_manager/*`, `input/tablet/*`
- Skimmed with a search for panics only (planned feature of sysdeck, not built): `last_proximity_in.unwrap()` when a
  tool is bound while in proximity (B-110).

### `input/pointer/grab.rs`, `input/dnd/grab.rs`, `input/mod.rs`
- A `ClickGrab` ends with `restore_focus = false`, so after a drag that left the surface the old surface keeps the
  focus until the next motion. Offers of `wl_data_offer` version below 3 are validated whatever the target did
  (`WlOfferState.accepted` starts `true`).
- `Seat::add_keyboard` over an existing keyboard leaves the `wl_keyboard` of existing clients bound to the old handle
  until they recreate it (the capability is sent twice to make them do it).

### `desktop/wayland/popup/grab.rs`
- The first grab of a popup whose parent is a popup without a grab is accepted (the spec asks for an error when the
  popup is not the topmost), and `cleanup` drops dead popups before `is_dismissed` can see them.

### `desktop/space/mod.rs`
- `map_element_above` on an element that is already mapped ignores the `location` argument (`map_element` does not).
- `space_render_elements` splits the layer surfaces into upper and lower in mapping order, not by layer; an overlay
  mapped before a top surface is drawn below it (B-107). `Space::render_elements_for_output` sorts by `z_index`.
- `output_geometry` rounds the logical size up (`to_i32_ceil`), `LayerMap::arrange` and xdg_output round to nearest;
  at some fractional scales they differ by one pixel (B-108).

### `desktop/wayland/{window,utils}.rs`
- Fine: bounding box seeded with the location is harmless for a root surface; frame callbacks only for mapped
  surfaces; presentation feedback discarded on a clock mismatch.

### `backend/winit/mod.rs`
- Running on X11 panics at the surface creation instead of returning an error; the window creation loop pumps events
  with no timeout and `pump_events_ext().unwrap()` panics where it is not supported (B-113). The graphics half
  (resize before bind, damage flip, 10 bit with an 8 bit fallback) is fine. `winit/input.rs` was not read in detail.

### Rules of the specs without an error code
Sampled, not exhaustive: `wl_surface.set_buffer_scale` (`invalid_scale` present), `wl_surface.attach` offsets
(`invalid_offset` present), `wl_subsurface` placement (`bad_surface` present), `wl_shm_pool.resize` (shrinking is
refused), `xdg_toplevel.set_min_size`/`set_max_size` (negative refused). Not checked: min larger than max at commit,
event order rules, serial validity rules of `xdg_toplevel.move/resize` (done by the handler of the compositor).

## 16. Second reading pass: selection, relative pointer, EGL device and surface, formats, shaders

Read in full: `selection/primary_selection/{mod,device}.rs`, `relative_pointer.rs`, `xdg_system_bell.rs`,
`single_pixel_buffer/handlers.rs`, `backend/egl/{device,surface,native}.rs`, `backend/egl/ffi.rs` (the loader),
`backend/allocator/format.rs` (the lookup code and the set type), `renderer/gles/error.rs`,
`renderer/gles/shaders/implicit/*.{vert,frag}`, the `Blit`, `ExportMem` and `BlitFrame` wrappers of
`multigpu/mod.rs` (3060-3330). Findings are B-120 to B-126, I-001 to I-003 and R-018 of `LISTADO-BUGS.md`.

- `primary_selection` is the same code as `data_device`: `set_selection` only looks at the keyboard focus, not at the
  serial.
- `relative_pointer`, `xdg_system_bell`, `single_pixel_buffer`: no defect; the bell has no rate limit of its own.
- `egl/device.rs`: the `expect`s on the UTF-8 of EGL strings cannot be reached with a conforming driver.
- `egl/surface.rs`: `swap_buffers` builds the replacement surface inside the `compare_exchange` call; on a failed
  exchange the new surface leaks and the `expect` panics.
- `egl/native.rs`: the `winit` platform has `unreachable!` for anything but Wayland; `X11DefaultDisplay` is dead code.
  `Rectangle`, `Point` and `Size` are `#[repr(C)]`, so the damage slice passed to `eglSwapBuffersWithDamage` and the
  `Buffer`/`Physical` transmute of `multigpu` are sound; correcting the remark of 11.2 and 11.5.
- `egl/ffi.rs`: a missing `libEGL.so.1` panics (`LazyLock` + `expect`).
- `allocator/format.rs`: `Yuv420` and `Nv12` carry `bpp: 12`, an average that `bpp / 8` turns into one byte.
- `gles/error.rs`: every GL error is a "temporary failure" or "context lost" by variant; nothing maps a GPU reset
  because the context is not robust. No `glGetGraphicsResetStatus` and no `EGL_EXT_create_context_robustness`
  anywhere in the tree (I-001).
- Shaders: premultiplied alpha, `NO_ALPHA` and `EXTERNAL` variants as documented, `highp` in the fragment shader; no
  clamp of the sample coordinate to the source rectangle (I-002).
- `multigpu` `Blit`, `BlitFrame` wrappers: six `transmute`s, `unreachable!` for the other framebuffer variant; nothing
  in the fork or in sysdeck-wm calls `Blit`/`BlitFrame` (R-018).

### Still unread after this pass
`backend/winit/input.rs`, `input/tablet/*`, `wayland/tablet_manager/*` (searched for panics only),
`text_input_handle.rs`, `input_method_popup_surface.rs`, `ext_data_control` (same shape as wlr),
`color_management/{creator, description, output, mod}`, `desktop/space/element/*`, `render_elements!`, `test.rs`,
`input/{dnd/mod, keyboard/{repeat, keymap_file, xkb_config}, pointer/cursor_image}`, `backend/{input/tablet, libinput/tablet}`,
and, not mentioned in sections 1 to 15 as read in full: the core of `wayland/compositor` (`tree.rs`, `transaction.rs`,
`cache.rs`, `mod.rs`), the bulk of `wayland/shell/xdg/mod.rs`, `shell/wlr_layer`, `dmabuf/mod.rs` outside
`create`, `virtual_keyboard`, `keyboard_shortcuts_inhibit`, `socket.rs`, `utils/*` and `output.rs`.

## 17. Third reading pass: compositor core, xdg, layer shell, dmabuf, virtual keyboard, utils

Read in this pass: `wayland/compositor/{tree, transaction, cache, mod}.rs`, `wayland/socket.rs`,
`shell/xdg/{mod.rs 1480-1740 and 1880-2183, handlers/surface.rs, handlers/surface/{toplevel, popup}.rs, decoration.rs,
dialog.rs}`, `shell/wlr_layer/{mod, handlers}.rs`, `dmabuf/mod.rs` (`ImportNotifier`, `create_dmabuf`),
`virtual_keyboard/*`, `keyboard_shortcuts_inhibit/*`, `output/{mod, handlers}.rs`, `utils/{serial, hook, ids,
alive_tracker, signaling, user_data (1-215), clock, fd, sealed_file, iter, mod}.rs`, `utils/geometry.rs` 1210-1500,
`color_management/{creator, description, output}.rs`, `input/dnd/grab.rs`, `desktop/space/element/mod.rs` 1-330.
Findings are B-130 to B-143, S-017 to S-019, R-019 to R-021 and P-011 to P-012 of `LISTADO-BUGS.md`.

### 17.1 Compositor core

- `tree.rs`: locks are always taken parent then child, so the tree cannot deadlock by itself. `map_tree` holds the lock
  of each node while it calls the closures, so a closure that calls `with_states` on the surface it is visiting
  deadlocks (documented, easy to hit). `reorder` unwraps the index of the surface in the list of its parent; that
  holds as long as `set_parent`/`unset_parent` keep both sides in step, and they do.
- `transaction.rs`: `PendingTransaction::finalize` panics if the handle is not the last one. By following the calls of
  `commit` and `commit_sync_surface_tree` every child transaction is dropped before the parent is finalized, so the
  panic is an invariant, not something a client reaches. The queue of a client is unbounded and `take_ready` is
  quadratic (`Vec::remove(i)` inside a loop over the queue, a `Vec` per call, a `HashSet` lookup per surface):
  a client that attaches a buffer with a blocker that never clears (a dmabuf fence, a syncobj acquire point) and then
  commits again and again grows the queue and the cost of each commit without limit (B-143). Two `TODO`s ask if
  `is_alive` is still needed in the loops; it is cheap, keep it.
- `compositor/mod.rs`: `CompositorState.surfaces` is pushed in `get_surface` and removed (linear search) in `destroyed`,
  and read nowhere (R-019). `get_region_attributes` panics for a region of another compositor (documented).
  The three hook registrars compare `TypeId` with `assert_eq!`, so the `downcast_mut().unwrap()` of the hook cannot fail.
- `socket.rs`: `accept()?` in the loop returns any error of `accept` (`EMFILE`, `ECONNABORTED`) from `process_events`;
  in calloop that error leaves the dispatch of the whole loop (B-130).

### 17.2 xdg shell

- `get_toplevel`, `get_popup`: `give_role` accepts the same role again, so a second `get_toplevel` on an `xdg_surface`
  that already has one creates another role object and another entry in `known_toplevels`, and calls `new_toplevel`
  twice for one `wl_surface` (B-131). The wlr layer shell has the same hole (B-132); `LayerSurface::eq` compares only the
  `wl_surface`, so the two entries look equal.
- `ToplevelSurface::send_configure`, `pre_commit_hook`, `with_pending_state`: every access to the role attributes is an
  `unwrap` of the typemap and of the mutex; they hold while the `wl_surface` data lives (the data outlives the resource).
- `pre_commit_hook` of toplevel and popup: the unmap path keeps `pending_configures` and resets the rest, as intended
  (the comment about `wleird-unmap` explains why). The grab of a popup is dispatched from the pre-commit hook, so it runs
  before the commit is applied.
- `xdg_toplevel.resize` with a value that is not an edge is dropped without error (S-017); a `min_size` greater than
  `max_size` is never rejected at commit (S-018).
- `xdg_wm_base.invalid_positioner`, `not_the_topmost_popup`, `xdg_surface.invalid_serial` are already S-001, S-003, S-010.
- `xdg_toplevel_decoration`: `get_toplevel_decoration` after the toplevel has a buffer should be `unconfigured_buffer`
  (S-019). The destroy state machine (`Idle`, `DestroyWaitingForCommit`, `DestroyCommitted`) is consistent.
- `xdg_dialog`: no defect.

### 17.3 Layer shell

- `set_size` converts the `u32` of the wire with `as i32`: a client that sends 2^31 or more gets a negative size (B-133).
  `set_margin` takes any `i32`, and `arrange` in `desktop/wayland/layer.rs` adds margins to the output geometry with plain
  operators (B-134, see 17.8).
- `get_layer_surface` does not check that the surface has no buffer (S-007 is the same rule).
- `layer_surface.get_popup` overwrites the `parent` of the `xdg_popup` even if it already had one (B-135).
- The commit hook checks `invalid_size`, `invalid_exclusive_edge` and the unconfigured buffer in the right order; the
  unmap path keeps `layer`, as the spec says.

### 17.4 dmabuf

- `create_dmabuf`: after `invalid width` and `invalid height` there is no `return`, so the function goes on and builds a
  `Dmabuf` with the bad size and gives it to the handler although the client is already disconnected (B-137). With
  `stride == 0` and `height == -1` the overflow check passes (`0 * u32::MAX`).
- `plane.offset + plane.stride` is a `u32` addition done on client data: it panics in a debug build and wraps in a
  release build, which skips the bounds check (B-136).
- The size check is skipped silently if `seek` fails, so a pipe or a socket passes as a plane (B-136, same item).
- `ImportNotifier`: the `Drop` only logs; a handler that drops it for a `create` request leaves the client waiting.
  `successful` handles the dead client. No defect.

### 17.5 virtual keyboard

- `compile_keymap(fd, size)` maps `size` bytes of the client fd and gives all of them to `xkb_keymap_new_from_buffer`
  (`xkbcommon-0.9.0` `Keymap::new_from_fd`). If the file is shorter than `size` by more than a page, the parser reads
  past the end of the file and the process receives `SIGBUS` (B-138). The wl_keyboard keymap of the server
  (`SealedFile`) is not affected. sysdeck-wm lets only the clients it trusts bind this global (`client.rs:116`), which
  lowers the reach but not the defect.
- `modifiers` masks are not validated; the doc of the module says the compositor reconciles them on `DeviceRemoved`.
- Unknown keymap formats are only logged (the `TODO` waits for the protocol to define the error).

### 17.6 Output, shortcuts inhibit, tablet

- `get_xdg_output` is B-101. `keyboard_shortcuts_inhibit` and `tablet_manager` do `Seat::from_resource(..).unwrap()` the
  same way (B-139). The inhibit global has no filter.
- `OutputData` of `wp_color_management_output_v1` keeps an `Output` (strong), so a client that holds the object keeps a
  removed output alive (B-142).
- `tablet_manager` was only searched for panics: `tablet_tool.rs:223` and `:227` unwrap `guard.tablet` and
  `last_proximity_in` when a tool is created while the focus is set. R-014 keeps the tablet code; these two need a test.

### 17.7 Utils

- `serial.rs`: the comparison is correct at the wrap (test exists); `next_serial` skips zero. `ids.rs`, `hook.rs`,
  `alive_tracker.rs`, `fd.rs`: no defect. `sealed_file.rs`: the non-Linux branch pulls `rand` for nothing (R-021).
- `signaling.rs` (272 lines): nothing in the fork or in sysdeck-wm names `Signaler`, `SignalToken` or `Linkable` (R-020).
- `user_data.rs`: `get_or_insert` takes `list.iter().last()` after the insert, which is O(n) and returns another node
  if a second thread appended in between (B-140). `UserData` leaks a non-Send value dropped from another thread (documented).
- `iter.rs`: `new_locked_obj_iter` transmutes the slice iterator to `'static` and stores it next to the guard; sound
  because the field order drops the iterator first, but both fields are `pub` (B-141).
- `clock.rs`: no defect. `geometry.rs` (1210-1500): `contains`, `overlaps`, `intersection`, `subtract_rects_many_in_place`
  use saturating operations and are correct; `merge` and `from_extremities` do not (B-134), and `merge` counts an empty
  rectangle (a zero size at a far location widens the box).

### 17.8 Color management, dnd, space elements

- `color_management` `creator` and `description`: the errors `already_set`, `incomplete_set`, `invalid_tf`,
  `invalid_primaries_named`, `unsupported_feature` are all raised; the ICC creator answers `failed`; the tables of
  chromaticities of sRGB, BT.2020, Display P3, DCI-P3 and Adobe RGB are right; the identity is a SipHash of the fields and
  is never zero. `Create` with an incomplete set raises the error and also initializes the object as failed, as the
  backend requires. No defect.
- `input/dnd/grab.rs`: a pointer or touch grab drops and cancels in the right order; a dead focus is skipped in
  `update_focus` but not in `drop`/`cancel`, where `focus.leave` is called on it (depends on `DndFocus for WlSurface`,
  which was read in 15). A touch grab ignores `down` of other slots.
- `desktop/space/element/mod.rs` 1-330: z-index of layers matches the `RenderZindex` table; the rest is the
  `space_elements!` macro. Not read: 330-546. sysdeck-wm uses `Space<Window>` directly (to check whether the macros are used).

### Still unread after this pass
`backend/winit/input.rs`, `input/tablet/*`, `backend/{input, libinput}/tablet.rs`, `tablet_manager` apart from the panic
search, `text_input/*`, `input_method/*`, `ext_data_control`, `color_management/{manager, surface, mod}.rs`,
`desktop/space/element/mod.rs` 330-546, the `render_elements!` macro, `input/keyboard/{repeat, keymap_file, xkb_config}`,
`input/pointer/cursor_image.rs`, `input/dnd/mod.rs`, `utils/geometry.rs` outside 1210-1500, `utils/user_data.rs` 215-387,
`xdg/mod.rs` 1-1480 and 1740-1880 (geometry solver and positioner), `xdg/handlers/{positioner, wm_base}.rs`,
`wlr_layer/types.rs`, `dmabuf/mod.rs` outside `create`/`create_dmabuf`/`ImportNotifier`, `output/xdg.rs`.

## 18. Fourth reading pass: xdg popups and positioner, color management, text input, selections

Read: `shell/xdg/mod.rs` 540-1480 (positioner state, popup solver, state sets, shell state), `xdg/handlers/{positioner,
wm_base}.rs`, `wlr_layer/types.rs`, `output/xdg.rs`, `input/keyboard/{keymap_file, xkb_config, repeat}.rs`,
`input/pointer/cursor_image.rs`, `input/dnd/mod.rs`, `color_management/{manager, surface, mod}.rs`,
`selection/ext_data_control/{device, source}.rs`, `text_input/text_input_handle.rs`,
`input_method/input_method_popup_surface.rs`, and a search of `backend/winit/input.rs`. New items: B-144 to B-148,
R-022, R-023, and the correction below.

### 18.1 Correction: what sysdeck-wm uses

Sections 15 and 16 and the first version of `R-017` said that `text_input`, `input_method` and `tablet_manager` are not
used by sysdeck-wm. That is wrong. `crates/sysdeck-wm/src/typing.rs` creates `TextInputManagerState`,
`InputMethodManagerState` (gated by `may_type`) and `VirtualKeyboardManagerState` (same gate); `pointer.rs` creates
`TabletManagerState`. Clipboard control uses `ext` and `wlr` `DataControlState` (`clipboard.rs`). So B-105, B-147, the
virtual keyboard item B-138 and the tablet code are live, and `R-017` is withdrawn. `IdleNotifierState`, `KeyRepeat` and
`Signaler` are still not named anywhere in `crates/`; `render_elements!` is used (`screen/elements.rs`,
`screen/tty/mirror.rs`), `space_elements!` is not.

### 18.2 Popup positioner and solver

- `xdg_positioner` requests: `set_size`, `set_anchor_rect` and `set_parent_size` raise `invalid_input`; `set_anchor`,
  `set_gravity` and `set_constraint_adjustment` ignore a value they do not know (S-014). `set_offset` is stored as it
  comes.
- `get_geometry`: the anchor point, the gravity and the offset follow the text of the protocol, with integer halving for the
  centered cases (an odd size is placed one pixel to the right or below the exact center).
- `get_unconstrained_geometry`: flip, slide and resize are applied in that order, a flip is kept only if it removes the
  constraint on that axis, slide keeps the near edge visible and the resize clamps what is left. I could not find a
  case that differs from the order in the protocol text. `compute_offsets` adds `loc + size` without saturating
  (B-134).
- `ToplevelStateSet::into_filtered_states` returns the whole list when the client is at version 4 or later, so `Suspended`
  (version 6) reaches clients of version 4 and 5 (B-145).
- `WmCapabilitySet` is a `HashSet`: the capabilities are sent in an order that changes from run to run; harmless.
- `xdg_wm_base`: `pong` compares with the single pending ping; `destroy` with surfaces alive is `defunct_surfaces`.
  `get_xdg_surface` does not check whether the `wl_surface` already has an `xdg_surface` (see B-131).

### 18.3 Color management (the part written for the fork)

- `manager.rs`: `get_surface` uses a per-surface mark to raise `surface_exists`, released when the object is destroyed;
  `get_information` raises `not_ready` or `no_information` as the protocol says and queues the answer for
  `flush_information` because the last event destroys the object. The queue cap is global, not per client (B-144).
- `surface.rs`: the description is double buffered through `ColorSurfaceCachedState`, `unset` on destroy; `inert` is
  raised when the surface is gone; a render intent other than perceptual is `render_intent`.
- `mod.rs`: `output_changed` and `preferred_changed` prune dead watchers on each call.
  `OutputData` holds an `Output` strongly (B-142). No other defect.

### 18.4 Text input and selections

- `text_input_handle.rs`: requests before an input method exists are dropped, as the protocol allows, and the compositor
  hatch `set_compositor_input_method` lets `commit` through. Not handled: a destroyed text input that is the active one
  (B-147); negative `cursor`/`anchor` of `set_surrounding_text` (B-146).
- `ext_data_control`: same shape as the wlr one; `used_sources` makes a source usable once, `destroyed` clears the
  selection if the source was the selection. The mime list of `offer` is not capped (B-102 covers all selection sources).
- `input/keyboard/keymap_file.rs`: the keymap is a sealed memfd; for a `wl_keyboard` older than version 7 a fresh
  `tempfile` is written for each send, in `XDG_RUNTIME_DIR`. Fine. `repeat.rs`: the timer is removed on drop and on
  every new key; it keeps running if the keyboard loses focus (the caller has to call `stop`); unused by sysdeck-wm (R-022).
- `dnd/mod.rs`: traits only.
- `winit/input.rs`: `button_code` for buttons other than the five named ones (B-148); `amount_v120` only for line
  deltas, pixel deltas go through `amount`.

### Still unread after this pass
`input_method/{input_method_handle, input_method_keyboard_grab, mod}.rs` (read in 15; B-105), `text_input/mod.rs`,
`tablet_manager/*` apart from the panic search, `input/tablet/*`, `backend/{input, libinput}/tablet.rs`,
`wlr` data control (same shape as ext), `desktop/space/element/mod.rs` 330-546 (macro), `utils/geometry.rs` outside
1210-1500, `utils/user_data.rs` 215-387 (the `AppendList`), the rest of `dmabuf/mod.rs` (`DmabufFeedbackBuilder`,
`DmabufState` globals), `xdg/mod.rs` 1-540 (types of the positioner) and 1740-1880, `winit/input.rs` apart from the
search, the rest of `backend/winit/mod.rs` if any.

## 19. Fifth reading pass: input method, text input manager, tablet

Read in full: `input_method/{input_method_handle, input_method_keyboard_grab, mod}.rs`, `text_input/mod.rs`,
`tablet_manager/tablet_tool.rs` (148-209, 240-668), `input/tablet/mod.rs` 150-533. New items: B-149 to B-156.
All of it is reached by sysdeck-wm (section 18.1); the input method and the virtual keyboard only by the clients
`may_type` lets through, text input and tablet by any client.

- `input_method`: one instance per seat; a second one is told `unavailable` and made inert, and still has to init the
  child objects of `get_input_popup_surface` and `grab_keyboard` (it does). The inert grab shares the state of the
  active one, so destroying it clears `grab` and unsets the seat grab (B-105, B-149). `popup_handle.surface` is never
  cleared (B-151). `commit` compares the serial with the number of `done` events sent, as the protocol says.
  `grab_keyboard` takes the input-method lock, then the grab lock, then the keyboard lock; the key path takes the
  keyboard lock first. In the single thread of calloop this cannot deadlock; it would with a second thread.
- `text_input/mod.rs`: `get_text_input` has no client filter, as the protocol allows. Duplicate `enter` (B-153).
- `tablet_tool.rs`: `set_cursor` checks the serial against `last_proximity_in` and the focus, and lets a client with a
  tool grab through; the role check uses the shared cursor role. Axis values are normalized with a saturating cast.
  Events go to every instance of the client (B-154). `Drop for WpTabletToolHandle` sends `removed`.
- `input/tablet/mod.rs`: `add_tablet` and `add_tool` replace an existing entry, so clients see a removal and a new
  device; the doc says so. Key collisions in B-156.

### Still unread after this pass
`tablet_manager/{mod, tablet, tablet_seat}.rs` apart from the panic search, `input/tablet/tool.rs`,
`backend/{input, libinput}/tablet.rs`, `wlr` data control, the `space_elements!` macro body, `utils/geometry.rs` outside
1210-1500, `AppendList` in `user_data.rs`, `DmabufFeedbackBuilder` and the globals of `DmabufState`, `xdg/mod.rs` 1-540 and
1740-1880, the rest of `winit/input.rs`.

## 20. Sixth reading pass: dmabuf feedback, xdg role macro, geometry, user data

Read: `dmabuf/mod.rs` 226-850 (feedback builder, feedback state, `DmabufState` and its globals), `shell/xdg/mod.rs`
140-540 (the `xdg_role!` macro, `PopupState`, `PositionerState`) and 1740-1880, `utils/geometry.rs` 28-260 (the
`Coordinate` impls) and 1840-2090 (`Transform`), `utils/user_data.rs` 215-387 (`AppendList`). New items: B-157 to
B-159, R-024. **B-145 is withdrawn**: I took `XDG_TOPLEVEL_STATE_CONSTRAINED_SINCE` for version 4; it is 7
(`xdg/mod.rs:169`), so `into_filtered_states` is correct.

- `dmabuf` feedback: the main tranche is added last and loses the formats a preference tranche of the same device and
  flags already carries; duplicate format and modifier pairs are skipped as the protocol demands; the format table is a
  sealed memfd with 16-byte entries. `main_formats` counts only tranches whose flags are exactly `Sampling`, so a format
  that appears only in a `Sampling | Scanout` tranche is not importable by version 3 clients; that is a choice, noted.
  Format and modifier of an import are checked by format only in `create_dmabuf`; the modifier is left to the importer.
- `xdg_role!`: `ack_configure` keeps the configure, drops the older ones; `current_server_state` takes the last pending
  configure, else the last acked, else the default, as documented. No defect.
- `Transform`: B-158 and B-157. The eight tests of `transform_rect_in` pass against the rect table only.
- `AppendList`: B-159.

### Still unread after this pass
`tablet_manager/{mod, tablet, tablet_seat}.rs` apart from the panic search, `input/tablet/tool.rs`,
`backend/{input, libinput}/tablet.rs`, `wlr` data control, the body of `space_elements!`, `geometry.rs` 260-1210 and
1500-1840 (`Point`, `Size`, the rounding and scaling conversions, the rest of `Rectangle`), the rest of `winit/input.rs`.

## 21. Seventh reading pass: geometry conversions, tablet grabs and seat objects

Read: `utils/geometry.rs` 300-860 (`Scale`, `Point`, `Size`), 1500-1840 (rectangle conversions, `FrameExtents`),
`input/tablet/tool/mod.rs` 120-345, 600-620, 738-1000, `wayland/tablet_manager/{tablet, tablet_seat}.rs`, a search of
`backend/{input, libinput}/tablet.rs`, and the three `opaque_regions` of `element/{texture, memory, surface}.rs`.
New items: B-160, B-161.

- `geometry`: conversions between spaces use `upscale`/`downscale` and the rounding family; `to_buffer` and the inverse
  agree because the transform is linear in the area. The integer `downscale` truncates the location and the size
  separately, so an integer buffer rectangle converted to logical may not cover what the exact conversion covers
  (only integer rectangles; the renderer uses `f64`).
- `opaque_regions`: B-160. `surface.rs` rounds to the nearest; the other two outward.
- tablet tool: the grab lock is held across `post_unset_grab`, which calls targets; nothing in those calls takes the
  grab lock again, so there is no deadlock today. Unwraps of `location` and `tablet` outside proximity (B-161).
  `proximity_out` releases pressed buttons, sends `pressure 0` and `up` for a tip that is down (a documented
  compatibility choice), then `proximity_out` and a `frame` for an old focus that did not get one.
- `tablet_manager`: `add_wp_tablet` replaces a tablet with the same descriptor, which sends `removed` to the old
  instances and a new `tablet_added`; `TabletSeat::add_instance` sends the existing tablets and tools to a client that
  binds late, in that order. No defect beyond B-154 to B-156.

### Still unread after this pass
`tablet_manager/mod.rs` apart from the panic search, `input/tablet/tool/grab.rs`, the second half of `input/tablet/tool/mod.rs`
(1000-1276), `backend/input/tablet.rs`, `wlr` data control (same shape as ext), the body of `space_elements!`,
`geometry.rs` 860-1210 (`Size` rounding, `Rectangle` scaling) and 1210-1500 apart from what section 17 covered, the rest of
`winit/input.rs`.

## 22. Eighth reading pass: tablet grabs, seat objects, `Size`

Read: `input/tablet/tool/grab.rs` in full, `input/tablet/tool/mod.rs` 1000-1276, `wayland/tablet_manager/mod.rs` 100-201,
`utils/geometry.rs` 880-1130 (`Size`), and a diff of `wlr_data_control/device.rs` against `ext_data_control/device.rs`.
No new item; two existing ones got more detail: B-133 (a negative layer size also trips the `debug_assert!` of
`Size::new` through `.into()`) and B-161 (`Size * N`, `Size / N`, `Size / Size` are plain operators).

- `DefaultGrab` installs a `DownGrab` on tip down; `DownGrab` keeps the focus until `up` or `proximity_out` and
  follows the focused target's location while the tool moves. `DefaultGrab::start_data` is `unreachable!()`; it is only
  reachable through `with_grab`, which looks at the stored grab, never at the default one.
- `TabletToolInternal::motion`: on a focus change it sends `proximity_out`, the `frame` of the old target, then
  `proximity_in` (with `down` and the pressed buttons if the tip is down), as the comments about issue 2259 describe.
- `wlr_data_control`: the same code as `ext_data_control` with a client filter in place of the `primary` flag; the diff shows
  nothing else.
- `Size`: `Sub` clamps at zero, `Add` saturates, `From<(N, N)>` asserts non-negative in debug builds.

### Not read, and why
`space_elements!` body (`desktop/space/element/mod.rs` 330-546, not used by sysdeck-wm, R-023), the event wrappers of
`backend/winit/input.rs` 230-555 (searched for casts and unwraps, none but B-148) and the types of
`backend/input/tablet.rs` (searched, no panic or cast). `geometry.rs` 1210-1500 was read in section 17 and 860-1210,
1500-1840 here; 1130-1210 (`Rectangle` constructors) was read with them.

With this pass every file in `src/` has been read in full or searched for the patterns that matter (panics, casts,
unsafe, overflow), apart from the three items above.

## 23. Protocol pass: the code against the XML, rule by rule, with agents

Answer to "have you compared everything with the specifications?": until section 22 the comparison was from what I
knew of each protocol, not from the XML (see the correction in the conversation that led to this section). This pass
does it from the XML.

**Method.** Five agents each took a group of protocols, read every request, event, enum, error and every
"must/should/error" sentence in the XML files of `wayland-server 0.31.14`, `wayland-protocols 0.32.13`,
`wayland-protocols-wlr 0.3.12` and `wayland-protocols-misc 0.3.12`, and checked the code of the fork against each
(reports `proto-A` to `proto-E`: A core surfaces and buffers of shm, B seat and input, C shells and session lock,
D data, output, text, tablet, E dmabuf, syncobj, lease, color, capture). Five other agents then took one report each and
re-checked every finding independently (`verify-A` to `verify-E`), with a list of traps from my own earlier mistakes.
I re-read the S1 and S2 findings myself. All of it is in `docs/audit/protocols/`. Nothing was run; there is no test of any
of it yet, so every item says "from reading".

**Results.** About 130 new findings; after verification:

- 4 hangs or aborts a client can cause (S1): PC-C001, PC-C002, PA-N04, and PC-C007 for trusted clients.
- 4 S2: PE-E07, PD-Tb20, PA-N01, PA-N05.
- About 30 S3, listed in `LISTADO-BUGS.md` 1.5.
- About 90 S4 (missing errors, wrong error object, events above the bound version, small leaks), in the reports only.
- No S1 in report B (seat and input) and none in D and E apart from what is listed.

**Refuted or lowered by the verifiers** (so nobody chases them): the panic of B-100 (`data()` works on dead objects);
PA-N06 (a failed shm `resize` empties the pool, but the error kills the client first; S4); PA-N18 (presentation feedback
discards on drop); PA-N11 (nothing reads `buffer_delta`, and the fix proposed was wrong); the claimed `loc * scale`
overflow in `wl_surface` (`upscale` saturates); a blocking wait on client acquire points (sysdeck-wm uses
`generate_blocker`); capture of a dead buffer (`data()` on a dead resource); the `flush_information` question
(`app.rs:121` calls it); `xdg_surface` requests after the `wl_surface` is destroyed (no panic); `wl_fixes.destroy_registry`
with a dead registry (the backend handles it); PD-I6 and PD-I12; the by-design `Defunct` state of a session lock
(PC-C011, PC-C031, S4). Findings that only matter if the WM changes (primary-selection filter `|_| true`, client
scale never set, seats never removed) are S4 here and S3 for the library.

**What this pass did not cover**, from the reports: the policy that lives in the handlers of sysdeck-wm (read only where
the verifiers needed it), `popup/grab.rs` 200-732 line by line, the rendering and input duties of a session lock,
`desktop/wayland/utils.rs`, the import path of dmabufs in GLES, `budget.rs` and `limits.rs` of sysdeck-wm, shm pool
creation arithmetic beyond what A read, ICC and parametric luminance errors (not advertised), gtk-primary-selection and
the tablet pad (not implemented), and any behavior that only a real client shows (event ordering was checked on the
code, not with `wayland-info` or a test client).

**Next.** One pull request per finding family with a test that fails before the fix. Order: PC-C001, PC-C002,
PA-N04 (and its sibling PA-N09 and B-143, the unbounded queues), PD-Tb20, PC-C007 with B-130, then PE-E07 to PE-E10, the
syncobj pair, and PA-N01 with PA-N05 (R-019).
