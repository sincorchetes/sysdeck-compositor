# LISTADO-BUGS: every defect found in sysdeck-compositor, at any level

This is the work list that comes out of `AUDITORIA.md`. `AUDITORIA.md` says *how* each thing was found and
what is still unread; this file says *what to fix, in which order, and what else a fix touches*.

**State of the list: partial.** The audit has not read everything (section 9 here lists what is unread).
Items are added as reading goes on. An absence of an item outside the read areas is not a clean bill of health.

## How to read it

Severity:

| Level | Meaning |
| --- | --- |
| **S1 Critical** | A client (or the hardware, without the user doing anything odd) can crash the compositor or write to its memory. |
| **S2 High** | Wrong or broken behavior that real use reaches (a missing frame, a stall, a session that cannot be left), or a client-reachable stall or deadlock. |
| **S3 Medium** | A real defect that needs a specific sequence, a rare device, or an unlikely client; or a spec rule that is not enforced. |
| **S4 Low** | Latent (nothing calls it today), cosmetic, a doc that lies, a leak on an error path. |
| **S5 Improvement** | Not a defect: performance, duplicated code, code sysdeck-wm does not use. |

Status: **Fixed (#N)** = merged in that pull request; **Open** = not fixed; **Verify** = suspected, needs a
test or a run before the fix.

"sysdeck" column: whether `sysdeck-wm` reaches it today (**yes**), could (**latent**: nothing calls it, or
sysdeck-wm avoids the trigger), or never does (**no**: code sysdeck-wm does not use).

---

## 1. Client-reachable crashes, stalls and memory errors

| ID | Sev | Where | What | sysdeck | Status |
| --- | --- | --- | --- | --- | --- |
| B-001 | S1 | `drm/compositor/mod.rs` `copy_element_to_cursor_bo` | A client cursor surface with a large stride or a viewport crop made the copy slice out of range (panic) or pass `gbm_bo_write` a length from the client. | yes | **Fixed (#11)**. Whether Mesa bounds `gbm_bo_write` stays unverified; the call is gone. |
| B-002 | S1 | `wayland/image_copy_capture/mod.rs:1205` | `ext_image_copy_capture_cursor_session_v1.get_capture_session` sent twice returns before `data_init.init` and without the `duplicate_session` error: `wayland-backend` panics. | yes (portal, session programs) | **Fixed (#40)** |
| B-003 | S3 | `wayland/cursor_shape.rs:195-212` | `get_pointer` returns before `init` when the `wl_pointer` has no live handle or the seat lost its pointer; the spec says the object becomes inert. | latent (sysdeck-wm never removes the pointer) | **Fixed (#40)** |
| B-004 | S2 | `wayland/compositor/handlers.rs` + `renderer/utils/wayland.rs` + `multigpu` | `wl_surface.damage_buffer` was unbounded: 100,000 rectangles made one texture upload each and a quadratic merge in the multi-GPU copy. | yes | **Fixed (#17)**: 64 rectangles per commit, the bounding box past that. |
| B-005 | S3 | `wayland/dmabuf/mod.rs:1090-1103` | After `InvalidDimensions` for width or height below 1 there is no `return None`; a `Dmabuf` of invalid size is built. | yes | **Fixed (#39)**, see B-136 and B-137 |
| B-006 | S3 | `wayland/dmabuf/mod.rs:1140` | `(plane.offset + plane.stride) as u64` adds two `u32` first; wraps in release (skips the check for planes above 0), panics with overflow checks. | yes | **Fixed (#39)**, see B-136 and B-137 |
| B-007 | S3 | `wayland/drm_lease/mod.rs:842` | `Submit` with no connector posts `EmptyLease` and then calls `state.lease_request` with an empty list (no `return`). | yes (`screen/tty/lease.rs` receives it) | **Fixed (#40)** |
| B-008 | S3 | `wayland/security_context/listener_source.rs` | `close_fd` hang-up delivery is not proven (`XXX POLLHUP`); if it is not delivered, the listening socket of a sandboxed app outlives it. | latent | **Verified (#49)**: two tests with a `socketpair` show that the hang-up closes the listener |
| B-009 | S4 | `wayland/shell/xdg/handlers/surface.rs:247-252` | `xdg_surface.set_window_geometry` on a surface with another role posts the error and goes on. | yes | **Fixed (#40)** |
| B-010 | S4 | 38 `post_error` sites (`AUDITORIA` 7.2) | The error is the last statement of an `if`; the handler keeps running with the refused request. 34 read: harmless except B-007 and B-009. | yes | Open (four to fix: B-007, B-009, dmabuf, `data_device`) |
| B-011 | S4 | `wayland/commit_timing/mod.rs` | `tv_sec` built as `u64`, cast to `i64`; above `i64::MAX` it is negative and the commit is applied at once. `tv_nsec` is not checked (`invalid_timestamp`). | yes | **Fixed (#49)** |
| B-012 | S4 | `wayland/viewporter/mod.rs` `ensure_viewport_valid` | Its result is ignored by `SurfaceView::from_states`; the view of that frame uses the invalid source. | yes | **Fixed (#53)** |
| B-013 | S2 | `renderer/gles/mod.rs` `import_shm_buffer` | The cached texture was reused when the size matched, whatever the format: a format change with the same size uploaded with the wrong format and kept a stale `has_alpha`. | yes | **Fixed (#17)** (no test: needs a client buffer) |

### 1.1 Found in the last reading pass (`AUDITORIA.md` section 15)

| ID | Sev | Where | What | sysdeck | Status |
| --- | --- | --- | --- | --- | --- |
| B-100 | S4 | `wayland/idle_notify/mod.rs:216-218` | The timer of an idle notification is not removed when the notification is destroyed. **The panic claimed here does not exist**: `Resource::data()` returns the `Arc` stored in the handle and works on a dead object (wayland-scanner `server_gen.rs:139-141`; the verifier of report B agreed). What is left is the leak of the timer and the resource (PB-N012). | no (sysdeck-wm has its own `idle.rs` and removes its timer) | Downgraded, see PB-N012 |
| B-101 (**fixed**) | S2 | `wayland/output/handlers.rs` `get_xdg_output` | `Output::from_resource(&wl_output).unwrap()`: panics when the `Output` behind a wl_output the client still holds was dropped, which a request already on the wire at an unplug does. | yes (monitor hotplug, any client with xdg-output) | Open |
| B-102 | S3 | `selection/{data_device,primary_selection,wlr_data_control,ext_data_control}/source.rs` | Mime types of a source are pushed with no cap and no dedupe; each selection change sends all of them to the focused client, and `receive` scans them linearly. Memory and CPU amplification by one client. | yes | **Fixed (#55)**: primary selection and the two data controls; `data_device` is open |
| B-103 | S3 | `wayland/image_copy_capture/mod.rs` | `update_constraints` does not fail the active frame: a buffer sized for the old mode is accepted after a mode change. | yes (capture) | **Fixed (#41)** |
| B-104 | S3 | `wayland/xdg_foreign/handlers.rs` `ExportToplevel` | No destruction hook on the exported surface (the compositor-side export has one): a stale entry with a dead surface can still be imported as a parent. | latent (portals) | Open |
| B-105 | S3 | `wayland/input_method/*` | Two keyboard grabs of one input method (or one from an inert instance) share state; destroying either clears `grab` and unsets the seat grab while the other lives. | yes (trusted clients: `typing.rs` gates the global with `may_type`) | Open |
| B-106 | S3 | `desktop/space/mod.rs` `map_element_above` | For an element that is already mapped the `location` argument is ignored. | yes (if used) | **Fixed (#46)** |
| B-107 | S3 | `desktop/space/mod.rs` `space_render_elements` | Layer surfaces are split into upper and lower in mapping order, not by layer: an Overlay mapped before a Top surface is drawn below it. | latent (sysdeck-wm builds its own list) | **Fixed (#46)** |
| B-108 | S4 | `desktop/space/mod.rs`, `desktop/wayland/layer.rs`, `output/xdg.rs` | The logical size of an output is rounded up in `Space::output_geometry`, to nearest in `LayerMap::arrange` and in xdg_output: one pixel apart at some fractional scales. | yes | Verify |
| B-109 | S4 | `desktop/wayland/popup/grab.rs` | The first grab of a popup whose parent is a popup without a grab is accepted; `cleanup` drops dead popups before `is_dismissed` can see them. | yes | **Partly fixed (#48)**: the first grab; `cleanup` dropping dead popups before `is_dismissed` is open |
| B-110 | S4 | `wayland/tablet_manager/tablet_tool.rs:227` | `last_proximity_in.unwrap()` when a tool is bound while in proximity with a focused surface of that client. | no | **Fixed (#40)** |
| B-111 | S4 | `wayland/{text_input,input_method,tablet_manager}/mod.rs` | `Seat::from_resource(&seat).unwrap()` panics on a stale `wl_seat`. | latent (seats are not removed) | **Fixed (#41)** |
| B-112 | S4 | `wayland/selection/data_device/mod.rs` | A `wl_data_offer` below version 3 is validated whatever the target did (`accepted` starts true). `set_actions` with unknown bits logs `error!` per request. | yes | **Partly fixed (#56)**: an unknown dnd action is logged at debug; the version below 3 behavior is open |
| B-113 | S4 | `backend/winit/mod.rs` | On X11 the surface creation panics instead of returning an error; the window creation loop pumps with no timeout; `pump_events_ext().unwrap()`. | yes (nested mode) | **Fixed (#42)** |
| B-114 | S4 | `wayland/foreign_toplevel_list/mod.rs` | `toplevels` only shrinks at a bind or `cleanup_closed_handles`; `new_toplevel_with_identifier` panics on a bad identifier. | yes | Open |
| B-115 | S4 | `wayland/idle_inhibit/inhibitor.rs` | `uninhibit` is only called by an explicit `Destroy`; one that dies with its client is never reported (the compositor has to ignore dead surfaces, as the doc says). | yes (`screen/idle.rs` must do it) | Verify in sysdeck-wm |
| B-116 | S4 | `input/pointer/grab.rs` `ClickGrab` | Ends with `restore_focus = false`: after a drag that left the surface, the old surface keeps the focus until the next motion. | yes | Verify |
| B-117 | S4 | `input/mod.rs` `add_keyboard` over an existing keyboard | `wl_keyboard`s of existing clients stay bound to the old handle until they recreate it. | latent | Open |
| B-118 | S4 | `wayland/session_lock/lock.rs` | A lock whose client disconnects becomes `Defunct`; nobody can unlock until the compositor decides. | yes (lock screen) | Verify in sysdeck-wm |

### 1.2 Found in the second reading pass (`AUDITORIA.md` section 16)

| ID | Sev | Where | What | sysdeck | Status |
| --- | --- | --- | --- | --- | --- |
| B-120 | S4 | `backend/egl/surface.rs` `swap_buffers` | The new surface is created as an argument of `compare_exchange`; if the exchange fails it leaks the new surface and the `expect` panics. | yes (nested mode) | **Fixed (#42)** |
| B-121 | S4 | `backend/egl/native.rs:195` | An X11 `winit` window reaches `unreachable!("No backends for winit other then Wayland and X11")` in `supported_platforms` (part of B-113; the message says X11 is supported, it is not). | yes (nested mode) | **Fixed**: `supported_platforms` returns an empty list for a window that is not Wayland (verified on 2026-12-15) |
| B-122 | S4 | `backend/allocator/format.rs` | `Yuv420` and `Nv12` have `bpp: 12`; callers that do `bpp / 8` (`MemoryBuffer`, `udmabuf`, `multigpu` format search) get 1 byte per pixel. `FormatSet::into_iter` clones the whole set. | no | **Documented (#47)**: `bpp` is the average over the image and is right; `get_bpp` now says not to divide it by 8 for planar formats. `FormatSet::into_iter` still clones |
| B-123 | S4 | `backend/egl/ffi.rs` | `LIB` is a `LazyLock` with `expect("Failed to load LibEGL")`: a missing `libEGL.so.1` panics at first use instead of returning an error. | yes | **Fixed (#42)** |
| B-124 | S4 | `wayland/selection/{data_device,primary_selection}/device.rs` | `set_selection` checks the keyboard focus but not the serial: a focused client can replace the clipboard at any time without user input. | yes | Verify (design decision) |
| B-125 | S4 | `wayland/xdg_system_bell.rs` | `ring` is forwarded with no rate limit; the handler of the compositor has to throttle it. | yes | Verify in sysdeck-wm |
| B-126 | S4 | `wayland/relative_pointer.rs`, `single_pixel_buffer/handlers.rs` | `known_relative_pointers` holds strong handles (pruned on destroy); `_ => todo!()` in the single pixel buffer manager (opcodes are validated, cannot happen). | yes | Info |

### 1.4 Found in the third reading pass (`AUDITORIA.md` section 17)

| ID | Sev | Where | What | sysdeck | Status |
| --- | --- | --- | --- | --- | --- |
| B-138 (**fixed**: the keymap is read, not mapped) | S2 | `wayland/virtual_keyboard/mod.rs` `compile_keymap` | `Keymap::new_from_fd(fd, size)` maps `size` bytes of the client file and parses all of them; a file shorter than `size` by more than a page makes the parser read past EOF and the compositor dies of `SIGBUS`. Fix: `fstat` the fd, reject `size` greater than the file size (and cap it, e.g. 1 MiB), or copy the bytes with `read`. | yes (the global is bound only by trusted clients, `client.rs:116`) | Open |
| B-143 | S3 | `wayland/compositor/transaction.rs` `TransactionQueue` | The queue of a client has no limit and `take_ready` is quadratic (`Vec::remove`, a loop over all transactions, a `HashSet` per call). A client with a blocker that never clears (dmabuf fence, syncobj acquire point) and a loop of commits grows memory and the cost of every commit. Fix: cap the queue; past the cap cancel the blockers or disconnect with a protocol error. | yes | **Fixed (#63)**: the queue is capped at 256; past it the oldest transaction is cancelled, as if its blocker had been |
| B-131 | S3 | `shell/xdg/handlers/surface.rs` `get_toplevel`, `get_popup` | `give_role` accepts the same role twice: a second `get_toplevel` on the same `xdg_surface` creates a second role object, a second `known_toplevels` entry and a second `new_toplevel` for one `wl_surface`. Fix: `already_constructed` if `has_active_role`. `xdg_wm_base.get_xdg_surface` also accepts a second `xdg_surface` for the same `wl_surface`, which gives the same result through two `xdg_surface`s. | yes | **Fixed (#55)** |
| B-132 | S3 | `shell/wlr_layer/handlers.rs` `get_layer_surface` | Same as B-131: a second layer surface for the same `wl_surface` is accepted; `LayerSurface::eq` compares only the `wl_surface`. | yes | **Fixed (#55)** |
| B-136 (**fixed**) | S3 | `wayland/dmabuf/mod.rs:1140` `create_dmabuf` | `plane.offset + plane.stride` is a `u32` addition on client data: debug builds panic, release builds wrap and skip the bounds check. Planes whose `seek` fails (pipes, sockets) skip the size check silently. | yes | Open |
| B-137 (**fixed**) | S3 | `wayland/dmabuf/mod.rs:1091-1103` | After `invalid width` / `invalid height` there is no `return`: the function builds the `Dmabuf` with the bad size and gives it to the handler although the client was killed. With `stride == 0` and `height == -1` the overflow check passes. | yes | Open |
| B-139 | S4 | `keyboard_shortcuts_inhibit/dispatch.rs:77`, `tablet_manager/mod.rs:173` | `Seat::from_resource(..).unwrap()`, the same pattern as B-101. | latent (seats are not removed) | **Fixed (#41)** |
| B-130 | S4 | `wayland/socket.rs` | `socket.accept()?` returns any accept error (`EMFILE`, `ECONNABORTED`) from `process_events`; calloop then leaves the dispatch of the whole loop. Log it and return `PostAction::Continue`. | yes | Open |
| B-133 | S4 | `wlr_layer/handlers.rs` `set_size` | `width as i32` on the `u32` of the wire: 2^31 or more becomes a negative size; `.into()` then goes through `Size::new`, whose `debug_assert!` panics in a debug build (release keeps the negative size). | yes | **Fixed (#40)** |
| B-134 | S4 | `utils/geometry.rs` `merge`, `from_extremities`; `desktop/wayland/layer.rs` `arrange` | `loc + size` and `bottomright - topleft` are plain operations on values a client controls (damage, margins, window geometry): panic in debug, wrap in release. `merge` also counts an empty rectangle. The popup solver does the same with `xdg_positioner.set_offset` (`get_geometry`, `compute_offsets`): offset `i32::MAX` plus the anchor overflows. | yes (release wraps) | **Partly fixed (#48)**: `desktop/wayland/layer.rs`; `utils/geometry.rs` is open |
| B-135 | S4 | `wlr_layer/handlers.rs` `get_popup` | Overwrites the `parent` of an `xdg_popup` that already had one. | yes | **Fixed (#40)** |
| B-140 | S4 | `utils/user_data.rs` `get_or_insert*` | Takes `list.iter().last()` after the insert: O(n), and another node if a second thread appended in between (then the `unwrap` panics). | latent (one thread) | **Fixed (#50)** |
| B-141 | S4 | `utils/iter.rs` | `LockedClientObjsIter` has `pub` fields over a lifetime-transmuted iterator; swapping the fields would drop the guard first. The type is `pub(crate)` use only; make the fields private. | no | **Fixed (#50)** |
| B-144 | S4 | `color_management/mod.rs` `queue_information` | The cap `MOST_WAITING` (1024) is global to the state, but the error text says "this client": one client can fill the queue between two `flush_information` calls and make `get_information` of every other client a protocol error. Keep a counter per client. | yes | **Fixed (#49)** |
| B-145 | - | ~~`ToplevelStateSet::into_filtered_states`~~ | **Withdrawn.** I read `CONSTRAINED_SINCE` as version 4; it is 7 (`xdg/mod.rs:169`), so the early return applies only when every state is valid, and below 7 each state is checked against its own version. No defect. | - | Withdrawn |
| B-146 | S4 | `text_input/text_input_handle.rs:277` | `set_surrounding_text` stores `cursor as u32`, `anchor as u32`: a negative value becomes about 4 billion and is forwarded to the input method. The offsets are not checked against the text length. | yes (the global has no filter) | **Fixed (#56)** |
| B-147 | S3 | `text_input/text_input_handle.rs` `destroyed` | If the destroyed text input is the `active_text_input_id` and the client keeps another instance, the id is not cleared; every later `commit` of the other instance is dropped ("already have an active one") until the focus leaves. | yes | Open |
| B-148 | S4 | `backend/winit/input.rs:199` | `WinitMouseButton` other than left, right, middle, forward, back is sent as `button as u32 + 1`, a number that is no evdev code. | yes (nested mode) | **Fixed (#51)** |
| B-151 | S3 | `input_method/input_method_handle.rs` `GetInputPopupSurface`, `activate_input_method` | `popup_handle.surface` is set on `get_input_popup_surface` and never cleared when the popup object (`InputMethodPopupSurfaceUserData::destroyed` only flips `alive_tracker`) or the input method is destroyed. The next `activate_input_method` calls `dismiss_popup` and `new_popup` of the handler with the dead popup, so the compositor maps a surface that is gone. A second `get_input_popup_surface` also replaces the first without dismissing it. | yes (trusted clients) | Open |
| B-152 | S3 | `input_method/mod.rs:210` | `seat.get_keyboard().unwrap()` in `get_input_method` panics if the seat has no keyboard (never added, or removed). | latent (sysdeck-wm adds one at start) | **Fixed (#41)** |
| B-149 | S4 | `input_method/input_method_keyboard_grab.rs` `input` | `inner.grab.as_ref().unwrap()` relies on `destroyed` clearing `grab` and removing the seat grab in that order; with B-105 (shared state of an inert instance) the grab can be `None` while the seat grab is still installed. Return early instead of unwrapping. | yes (trusted clients) | **Fixed (#56)** |
| B-150 | S4 | same file, `keycode.raw() - 8` | `u32` subtraction underflows (debug panic, release wrap) for a keycode below 8, which a virtual keyboard cannot produce (`saturating_add(8)`) but `inject_text_keysyms` or a compositor binding can. | latent | **Fixed (#49)** |
| B-153 | S4 | `text_input/mod.rs:171`, `input_method/mod.rs:207` | Every new text input (with an input method present) and every `get_input_method` calls `enter` on all text inputs of the focused client: they get `enter` again without a `leave`. | yes | **Fixed (#56)** |
| B-154 | S4 | `tablet_manager/tablet_tool.rs` `proximity_in` and the others | `proximity_in` skips a tool instance when there is no matching `wp_tablet` for its seat, but `motion`, `down`, `button` and `frame` go to every instance of the client: events with no `proximity_in` before them. | yes (tablets) | **Fixed (#56)** |
| B-155 | S4 | `tablet_manager/tablet_tool.rs:178,227,223` | `create_resource(..).unwrap()` and two `unwrap`s of `last_proximity_in` and `guard.tablet` that hold only if the focus was always set through `proximity_in`. | latent | **Fixed (#56)** |
| B-156 | S4 | `input/tablet/mod.rs` | `TabletDescriptor` (name, usb id, syspath) is the key of the map: two identical tablets with no `syspath` replace each other. | latent | Open |
| B-158 | S3 | `utils/geometry.rs:1873-1945` `Transform::invert`, `transform_point_in`, `transform_rect_in` | The three tables disagree for `Flipped90` and `Flipped270`: the point table sends `Flipped90` to `(y, x)` (the main diagonal), the rect table to `(h - y - h', w - x - w')` (the other diagonal), and `invert` swaps the two although each is a reflection and so its own inverse. The tests encode the rect table. The same lines are in upstream Smithay. Only a flipped output or buffer that is also rotated 90 or 270 degrees reaches it. Needs a render test on each of the eight transforms before choosing which table is right. | latent (flipped and rotated only) | Verify |
| B-157 | S4 | `utils/geometry.rs` `Coordinate::downscale`, `impl Add for Transform` | Integer `downscale` divides by `scale`: a zero scale panics, `i32::MIN / -1` overflows. `Add for Transform` adds the degrees and xors the flips, which is not the composition of transforms when a flip is involved (a flip reverses the rotation after it); nothing in the fork or in sysdeck-wm calls it. | latent | **Partly fixed (#50)**: `downscale`; `Add for Transform` is open |
| B-159 | S5 | `utils/user_data.rs` `AppendList` | `Drop` is recursive (one stack frame per node), and `AtomicPtr<Node<T>>` makes the list `Send + Sync` whatever `T` is; `UserData` guards that itself. Lists are a handful of nodes long. | no | Info |
| B-160 | S4 | `renderer/element/{texture.rs:664-668, memory.rs:619}` `opaque_regions` | The opaque region is rounded outward (`to_i32_up`, `to_physical_precise_up`), so at a fractional scale it claims up to one more pixel on each side than the client declared opaque; the pixels below that edge are skipped. Damage wants `up`, opaque wants `down` (`surface.rs:414` rounds to the nearest). The same lines are in upstream Smithay. | yes (only for texture and memory elements with an opaque region; the cursor has none) | **Fixed (#47)**: both round inward and drop an empty result |
| B-161 | S4 | `input/tablet/tool/mod.rs:608,613,814` | `current_location()`, `current_tablet()` and `post_set_grab` with `Focus::Clear` unwrap `location` and `tablet`, which are `None` out of proximity: calling `set_grab` or those getters on a tool that left proximity panics. `Point::constrain` (`geometry.rs:471`) adds `loc + size` without saturating although the type says its operations saturate, and `Rectangle::to_i32_down` panics in debug (`to_size` asserts) for a float rectangle smaller than one pixel; nothing calls the latter. `Size * N`, `Size / N` and `Size / Size` are also plain operators (an integer division by a zero size panics). | latent | **Partly fixed (#38)**: `post_set_grab`; the getters `current_location` and `current_tablet` still unwrap (an API change) |
| B-142 | S4 | `color_management/output.rs` | `OutputData` holds an `Output` (strong), so a client that keeps the `wp_color_management_output_v1` keeps a removed output alive; `Cause::NoOutput` can never happen. Hold a `WeakOutput`. | yes | **Fixed (#56)** |

### 1.5 Found by the protocol pass against the XML (`AUDITORIA.md` section 23)

Five agents read the protocol XML rule by rule against the code; five other agents then re-checked every finding, and
the lead re-read the S1 and S2 ones. IDs are `P` + report letter + the id of the report (A core surfaces, B seat and
input, C shells and lock, D data and text input, E buffers and capture); the reports with every row are in
`docs/audit/protocols/`. Only findings that were **confirmed** are here; refuted ones are listed in section 23.
Nothing was run: all of it is from reading.

| ID | Sev | Where | What | sysdeck | Status |
| --- | --- | --- | --- | --- | --- |
| PC-C001 (**fixed**, PC-C002 too: see the fix PR) | S1 | `xdg_foreign/handlers.rs:200-202` | `set_parent_of` calls `is_valid_parent(&child, parent)` inside `with_states(&child)`; `is_valid_parent` locks the same surface again when `parent == child` (a client exports its own toplevel and imports it). The compositor hangs. Fix: compare `child == parent` first and call `is_valid_parent` outside the closure. | yes (global created in `compat.rs:56`) | Open |
| PC-C002 | S1 | `shell/xdg/handlers/surface.rs:153-230`, `desktop/wayland/popup/manager.rs:219-236` | `get_popup` accepts the popup's own surface (or a 2-cycle of popups) as parent; `find_popup_root_surface` loops for ever. sysdeck-wm calls it from `new_popup` while the request is being dispatched. Any xdg client reaches it. Fix: in `get_popup`, before `give_role`, require parent different from the popup's surface and with a role (`invalid_popup_parent`); bound the loop. | yes | Open |
| PA-N04 (**fixed**: depth limit of 64 levels) | S1 | `compositor/tree.rs`, `handlers.rs` | No depth limit on subsurface chains: `commit_sync_surface_tree`, `is_ancestor`, `is_effectively_sync` and `map` recurse over a tree the client builds; about 200 000 chained surfaces (estimate, not measured) overflow the stack. Fix: refuse a `get_subsurface` that would exceed a depth (say 64) with `bad_parent`, or make the walks iterative. | yes | Open |
| PC-C007 (**fixed**, with B-130) | S1 | `security_context` | A listening socket that is not `AF_UNIX` passes the `SO_ACCEPTCONN` check, `accept` fails, the error leaves `process_events` and the compositor exits (`app.rs:152-166`). Only unsandboxed clients can send it. Same family as B-130. | yes (trusted clients) | Open |
| PE-E07 | S2 | `drm_lease/mod.rs:445-471` | `add_connector` never sends `wp_drm_lease_connector_v1.done` for a connector that appears at run time. | yes (hotplug) | **Fixed (#44)** |
| PD-Tb20 (**fixed**) | S2 | `input/tablet/tool/mod.rs:252-266` | A second `proximity_in` with no `proximity_out` holds `inner` while `proximity_out_impl` locks it again: the thread hangs. No client reaches it; sysdeck-wm would if it dropped a proximity-out. Fix: drop the guard before the synthetic proximity out. | latent | Open |
| PA-N01 | S2 | `compositor/handlers.rs`, `renderer/utils/wayland.rs:219-258` | `wl_region` has no rectangle cap; each `set_*_region` and commit clones the list and the opaque-region fold is O(n²) (about 10 s at 100 000 rectangles, estimate). The cap B-004 added covers damage only. | yes | **Fixed (#44)** |
| PA-N05 | S2 | `compositor/mod.rs`, `handlers.rs:371` | `CompositorState.surfaces` is written, never read, and each destroy is an O(n) `retain`: quadratic for a client that creates many surfaces. Remove it (R-019). | yes | **Gone**: `CompositorState` no longer has `surfaces` |
| PE-E08 | S3 | `drm_lease/mod.rs:817-838` | A lease request that names a withdrawn or suspended connector kills the client with `wrong_device`; the XML says the client may ask and the compositor answers `finished`. | yes | **Fixed (#55)** |
| PE-E09 | S3 | same | Destroying a connector object before `submit` kills the client the same way. Fix of E08 and E09: remember the connector handle at `request_connector`. | yes | **Fixed (#55)** |
| PE-E10 | S3 | `drm_lease/mod.rs:506-507` | `withdraw_connector` drops active leases without revoking them, so the compositor's `lease_destroyed` is never called; four unplugs with a lease held exhaust `MOST_LEASES` (estimate). | yes | Open |
| PE-E04 | S3 | `drm_syncobj/mod.rs:357` | After a syncobj surface object is destroyed and recreated, `insert_if_missing` leaves the record out and every commit check and `surface_exists` is skipped. | yes | **Fixed (#55)** |
| PE-E06 | S3 | `renderer/utils/wayland.rs:168-178` | Re-attaching the same `wl_buffer` leaves the new release point unsignalled for ever: the client stalls. | yes | **Fixed (#51)** |
| PE-E01 | S3 | `dmabuf/mod.rs:1082` | Only the format is checked against the global, not the modifier; plane count is not checked against the fourcc (PE-E03). Importer decides; mild. | yes | Open |
| PE-X1 | S3 | `image_copy_capture` | `ImageCopyCaptureState.sessions` is never pruned (`cleanup()` is never called): each session leaks and each capture and frame destroy loops over all of them. sysdeck-wm's `budget.rs` may bound the rate (not read). | yes | **Fixed (#55)** |
| PE-E14 | S3 | sysdeck-wm capture | The WM always passes `None` as damage, so no frame has a damage event, but the first frame must carry full damage. | yes | Open |
| PA-N02 | S3 | `wl_surface` | `invalid_size` (a 1x1 single-pixel buffer with scale 2 gives a 0x0 surface) and `defunct_role_object` (PA-N03) are never raised. | yes | **Left open on purpose**: enforcing `invalid_size` would kill clients that work today with a buffer that is not a multiple of the scale; do it when a real client needs it |
| PA-N09 | S3 | subsurface | `set_desync` does not release the queued synchronized content; commits of a sync child pile up in the cache without bound when the parent never commits (same class as B-143). | yes | **Fixed (#58)**: the cache of commits of a surface is bounded; the queue of transactions (B-143) is open |
| PA-N07 | S3 | subsurface | `place_above` / `place_below` after the parent is gone post `bad_surface`; the spec says the subsurface is unmapped. | yes | **Fixed (#57)** |
| PA-N08 | S3 | subsurface | The position of a desync child ignores a parent-only commit; a desync parent's commit also commits a sync child's uncommitted state (PA-N10). | yes | **Left open**: semantics of desync subsurfaces (PA-N10), no crash; needs a test client |
| PB-N003 | S3 | `cursor_shape.rs:314-316` | An unknown shape is ignored; the XML defines `invalid_shape`. | yes | **Fixed (#55)** |
| PB-N005 | S3 | `keyboard_shortcuts_inhibit/dispatch.rs:67-76` | `already_inhibited` is keyed on the `wl_seat` resource id, so a client that binds `wl_seat` twice bypasses it. | yes | **Fixed (#55)** |
| PB-N021 | S3 | `pointer_constraints`, sysdeck-wm `pointer.rs:123-129` | Activating a lock or confine does not test that the pointer is inside the requested region; the WM's confinement ignores the region. | yes | Open |
| PC-C003 | S3 | `shell/xdg/mod.rs:2039` | An xdg_popup unmap resets the role to its default, dropping parent and positioner; the next initial commit kills the client with `not_constructed`. | yes | **Fixed (#59)** |
| PC-C004 | S3 | `xdg_foreign` | `zxdg_imported_v2.destroyed` is never sent on revocation (C-004); `set_parent_of` with a non-toplevel child raises no `invalid_surface` (C-005); only the last child is tracked, earlier ones keep a stale parent (C-006). | yes | **Fixed (#61)**: C-004 and C-006; C-005 (`invalid_surface`) was already in #36 |
| PC-C008 | S3 | `xdg_dialog` | The dialog is not inert once its `xdg_toplevel` is destroyed. | yes | **Fixed (#57)** |
| PC-C009 | S3 | `session_lock` | No initial configure is sent when `server_pending` is `None` (the output went away); the client is killed at its first commit. | yes | **Fixed (#49)** |
| PC-C012 | S3 | `xdg_toplevel.set_parent` | Children are not re-parented on unmap, and an unmapped parent is not treated as null; it can kill a client with a spurious `invalid_parent`. | yes | **Fixed (#60)**: the children are re-parented on unmap; an unmapped parent given to `set_parent` is still taken as a toplevel |
| PC-C022 | S3 | popup grab | A second grabbing popup whose parent is the toplevel (same client, first still alive) gets `not_the_topmost_popup`; the cross-client case reported is rarer. | yes | **Not a bug**: the spec asks that the parent of a grabbing popup be the topmost grab, so `not_the_topmost_popup` is right for the same client (checked on 2026-12-15) |
| PC-C016 | S3 | `xdg_positioner` | A zero-size anchor rectangle is accepted at `get_popup` (S-001 is the same rule); the negative `parent_size` error is S4. | yes | **Fixed (#55)** |
| PD-D1 | S3 | `selection/data_device/device.rs:81,114` | `start_drag` compares only the serial: neither `origin` nor the requesting client is checked against the grab owner; serials are sequential. | yes | **Fixed (#56)** |
| PD-S9 | S3 | `data_device/source.rs`, `input/dnd/grab.rs` | A source destroyed in mid drag does not cancel the `DnDGrab`. | yes | Open |
| PD-O6 | S3 | `data_device/mod.rs:294-299` | Destroying a v1 or v2 offer after the drop sends `cancelled` to the source; those clients never call `finish`, so a good drop looks failed. PD-O8: `finish` before `drop` sends `dnd_finished` mid drag. | yes | **Fixed (#56)** |
| PD-S4 | S3 | `data_device` | `wl_data_source.target` is never sent (`Source::accepted` is a no-op). | yes | **Fixed (#56)** |
| PD-I10 | S3 | `input_method` | `get_input_popup_surface` calls `new_popup` whenever the text input has a focus, even with the input method inactive; the XML says visible only when active. | yes (trusted clients) | **Fixed (#56)** |
| PB-N012 | S3 | `idle_notify/mod.rs:356-365` | `destroyed` does not remove the calloop timer (it keeps the resource for up to about 49 days): a create/destroy loop leaks. The panic claimed in B-100 does not exist (`data()` works on a dead object). Not used by sysdeck-wm. | no | **Gone**: the `idle_notify` module no longer exists |

The S4 findings of the five reports (about 90, mostly missing errors that kill no one, wrong error object, events above
the bound version, and leaks that the WM's own limits bound) are in the reports and are not repeated here.

### 1.3 Improvements for graphics (not defects)

| ID | Sev | Where | What |
| --- | --- | --- | --- |
| I-001 | S3 | `backend/egl/context.rs`, `renderer/gles` | The context is not created with `EGL_EXT_create_context_robustness` and the renderer never calls `glGetGraphicsResetStatus` (nothing in the tree mentions it). After a GPU hang the compositor keeps drawing with a broken context and no error. Request a robust context, poll the reset status after each frame, and rebuild the renderer on a reset. |
| I-002 | S4 | `gles/shaders/implicit/texture.frag` | The sample coordinate is not clamped to the source rectangle: with linear filtering a cropped or scaled source (viewporter, fractional scale) bleeds the neighbor texels at its edge. Clamp to half a texel inside the source. |
| I-003 | S4 | `gles/shaders/implicit/texture.frag` | Blending is done in the encoded values with no color management; HDR (`RGBA16F`) textures are drawn as they are. sysdeck-wm has its own gamut code; check that it does not depend on this. |

## 2. Hardware, session and rendering defects

| ID | Sev | Where | What | sysdeck | Status |
| --- | --- | --- | --- | --- | --- |
| B-020 | S2 | `backend/session/libseat.rs` `process_events` | The seat disable is acknowledged (`seat.disable()`) **before** the `PauseSession` callback runs; libseat says the devices must not be used after the ack, and the compositor still holds DRM master and input until its callback. | yes (VT switch, suspend) | **Fixed (#50)**: the pause callback runs before the ack; needs a VT switch and a suspend on hardware |
| B-021 | S3 | `backend/session/libseat.rs` | `dispatch(0).unwrap()` (two sites) and `disable().unwrap()` panic when the seatd or logind connection drops; should end in `Error::SessionLost`. | yes | **Fixed (#50)** |
| B-022 | S4 | `backend/session/libseat.rs` | `tx.send(event).unwrap()` inside a C callback (a panic there aborts); a device fd dropped without `close` leaves its map entry, a reused fd number overwrites it and the seat device id is never released. | yes | **Fixed (#50)** |
| B-023 | S2 | `renderer/gles/mod.rs` `map_texture` | Mapping length was `w * h * 4` whatever the format: 16-bit float captures were cut in half and cross-GPU copies of such textures failed. | yes (capture, second GPU) | **Fixed (#17)** |
| B-024 | S3 | `renderer/gles/mod.rs` `update_memory` | A safe function that let GL read the data as a whole texture while checking only the region size. | latent (no caller does it) | **Fixed (#17)** |
| B-025 | S3 | `renderer/element/memory.rs` `MemoryBuffer::resize` | Reported a change only when the byte count changed; 4x6 to 6x4 kept the old texture and damage. | yes (cursor, panel buffers) | **Fixed (#18)** |
| B-026 | S3 | `drm/compositor/mod.rs:1257` | `DrmCompositor::new` panicked with an empty `color_formats`. | latent | **Fixed (#14)** (`FrameError::NoColorFormat`) |
| B-027 | S3 | `drm/mod.rs:244` | `plane_type` ended in `unreachable!()` for a plane without `type`. | latent | **Fixed (#14)** |
| B-028 | S3 | `drm/device/atomic.rs:186-223` | `reset_state` panicked (`expect`) on a property `map_props` did not read after a failed ioctl (resume, VT switch). | yes | **Fixed (#14)** |
| B-029 | S3 | `drm/surface/atomic.rs` | Lock order inversion between `commit` and `page_flip`; `vrr_supported` took the same `RwLock` twice. | latent (one thread per monitor is planned) | **Fixed (#14)** |
| B-030 | S3 | `drm/output.rs` | Poisoned locks panicked; `initialize_output` could leave outputs degraded after a `?`. | yes | **Fixed (#14)** |
| B-031 | S3 | `drm/device/mod.rs` | `reset_state` stopped at the first surface that failed. | yes | **Fixed (#14)** |
| B-032 | S3 | `drm/surface/atomic.rs:573,835` | Mode blobs: `use_mode` overwrites `pending.blob` without destroying it (a kernel blob leaks per repeated mode change); `commit` destroys `current.blob` before the real commit, so a failed commit leaves a dangling id. | yes | **Fixed (#45)** |
| B-033 | S3 | `drm/compositor/mod.rs:2150-2201` | `render_frame` leaves the shared renderer's debug flags replaced when `bind` fails. | yes | **Fixed (#45)** |
| B-034 | S3 | `drm/compositor/mod.rs:2576-2582` | `frame_submitted` drops the `user_data` of the frame that finished when `submit()?` of the queued frame fails (no presentation feedback). | yes | Open |
| B-035 | S4 | `drm/compositor/mod.rs:3452-3473` | `1 << index` on a `u32` for plane bitmasks: 32 or more planes of a kind panic (debug) or wrap. | no (real hardware has under 10) | **Fixed (#43)** |
| B-036 | S3 | `drm/compositor/elements.rs` | `OverlayPlaneElement::from_render_element` seeds its bounding box at the origin, so the opaque geometry is bigger than the opaque region. | yes | **Fixed (#51)** |
| B-037 | S3 | `drm/mod.rs:349-382, 499-502` | `IN_FORMATS` blob parsed with `unsafe` and no bounds, an unaligned reference, and `plane_size_hints` builds a slice of alignment 2 from a `Vec<u8>`. | yes (kernel data, not remote) | **Fixed (#51)** |
| B-038 | S3 | `drm/output.rs:797-811` | `Drop for DrmOutput` and `with_compositor` unwrap locks: a drop during unwinding can double panic and skip `crash.rs`. | yes | **Fixed (#14, #51)** |
| B-039 | S4 | `drm/compositor/mod.rs:1726-1770` | `render_frame` takes `opaque_regions` and `element_states` out of `self` and loses them if `claim_plane` fails (the framebuffer cache is rebuilt). | yes | Open |
| B-040 | S3 | `backend/egl/display.rs` `get_dmabuf_formats` | The implicit modifier is added to the render formats of every format, also those whose explicit modifiers are all external-only (NV12): such a client dmabuf is imported as `GL_TEXTURE_2D`, not as an external texture. | yes (video clients without modifiers) | Verify |
| B-041 | S3 | `backend/egl/display.rs` `create_image_from_dmabuf` | No `EGL_YUV_COLOR_SPACE_HINT_EXT` / `EGL_SAMPLE_RANGE_HINT_EXT`: YUV dmabufs use the driver default (BT.601, limited range); HD video has wrong colors. Also drops the EGL error code on failure. | yes | Open |
| B-042 | S4 | `renderer/gles/mod.rs` `render_texture` | Without instancing, the pointer of the next batch of 10 rectangles is set on `solid_program.attrib_position`, not the texture program's attribute (locations are linker assigned). | latent (instancing is almost always present) | **Fixed (#51)** |
| B-043 | S4 | `renderer/gles/mod.rs` | `import_egl_image` ignores the GL error of `EGLImageTargetTexture2DOES`; `blit` only treats `INVALID_OPERATION`; `create_buffer` leaves the texture bound and does not check allocation errors; `render_texture`/`render_pixel_shader_to` return `UnknownUniform` mid-draw with state left set. | yes | **Fixed (#45, #51)** |
| B-044 | S4 | `renderer/gles/shaders/mod.rs` | `link_program` / `texture_program` leak the shader or program objects already built when a later one fails. | no (only with a user shader) | **Fixed (#45)** |
| B-045 | S4 | `renderer/gles/shaders/implicit/mod.rs` | `variant_for_format` panics (`"Unknown texture type"`) for an internal format outside five (for example a `from_raw` texture with `RGB8`). | latent | **Fixed (#43)** |
| B-046 | S4 | `renderer/element/{memory,texture}.rs`, `utils/elements.rs`, `surface.rs` | Opaque regions are rounded outward (`to_i32_up`) or to nearest, never inward: one pixel too many hides what is below. Only at fractional scale or with `RescaleRenderElement` (the sysdeck-wm mirror). | latent | Verify at fractional scale |
| B-047 | S4 | `renderer/element/utils/elements.rs` | `constrain_render_elements` divides by the size of `reference`; zero size gives an infinite scale. | latent | **Fixed (#51)** |
| B-048 | S4 | `renderer/multigpu/mod.rs` | `MultiTexture::insert_texture` drops the new texture and only logs when its format differs; the surface stops rendering on that device. `dma_shadow_copy` transmutes `&[Rectangle<_, Buffer>]` to `Physical` (fine in practice: `Rectangle`, `Point` and `Size` are `#[repr(C)]`, but a `map` would not need `unsafe`); `MultiRenderer::render` keeps a raw pointer to `self.render` while a frame borrows the same field; six `transmute`s in the `Bind`/`Blit` wrappers. | latent (second GPU) | Open |
| B-049 | S4 | `backend/egl/mod.rs:254` | `EGLBuffer::image(plane)` checks `plane > num_planes()` instead of `>=`. | no (`use_system_lib`) | **Gone**: that code no longer exists |
| B-050 | S4 | `backend/egl/display.rs:714` | `create_dmabuf_from_image` panics on a fourcc it does not know and sizes its vectors from the driver's plane count. | latent | **Fixed (#43)** |
| B-051 | S4 | `backend/egl/context.rs:227-246` | The configless check accepts `EGL_KHR_surfaceless_context` alone, which does not imply configless contexts. | latent | Open |
| B-052 | S4 | `backend/egl/fence.rs`, `sync/egl.rs` | `Fence::wait` turns every EGL error into `Interrupted` ("try again"); a lost context is retried by a looping caller. | yes | Open |
| B-053 | S4 | `backend/allocator/dmabuf.rs`, `udmabuf.rs` | `map_plane` computes `size - offset` unchecked and moves the shared file offset; `create_buffer_from_memfd` computes `height * stride` in `u32`. Nothing calls them. | no | **Gone**: that code no longer exists |
| B-054 | S4 | `backend/allocator/swapchain.rs` | `acquire` asserts with `expect` that a free slot's `Arc` is unique; a slot dropped on another thread between the flag store and the `Arc` drop panics. | latent (single thread) | **Fixed (#43)** |
| B-055 | S4 | `backend/udev.rs` | The monitor is not filtered like `all_gpus`: render nodes and devices of other seats arrive as `Added`. | latent (only `Changed` is read) | **Fixed (#50)** |
| B-056 | S4 | `renderer/mod.rs`, `multigpu` | Two `expect`s on `get_dmabuf` in `import_dma_buffer`, reached only after `buffer_type` said dmabuf. | latent | **Fixed (#43)** |

## 3. Keyboard, pointer, touch and seat

| ID | Sev | Where | What | sysdeck | Status |
| --- | --- | --- | --- | --- | --- |
| B-060 | S3 | `input/keyboard/mod.rs:1853` | `KeyboardInnerHandle::with_pressed_keysyms` locks `inner` and then locks `self.inner` again: a self-deadlock the first time a keyboard grab calls it. | latent (nobody calls it) | **Fixed (#54)** |
| B-061 | S3 | `input/keyboard/mod.rs:1424, 911, 1633` | `KeyboardHandle::with_pressed_keysyms`, `update_xkb_state` and `inject_text_keysyms` call user code (a closure, `KeyboardTarget::modifiers`, `key`) with the `internal` mutex held, against the rule written on `KbdRc`. A callback that asks the keyboard for anything deadlocks. | latent | **Partly fixed (#54)**: `KeyboardHandle::with_pressed_keysyms`; `update_xkb_state` and `inject_text_keysyms` still call the target with the lock |
| B-062 | S3 | `input/keyboard/mod.rs:1481-1487` | `set_modifier_state` passes `layout_effective & STATE_LAYOUT_DEPRESSED` / `_LATCHED` / `_LOCKED` as the group arguments of `update_mask`; those constants are selectors, so the locked layout is lost. | latent (check callers in sysdeck-wm) | **Fixed (#54)** |
| B-063 | S3 | `input/keyboard/mod.rs:911-954` | A keymap or xkb config change rebuilds the state by replaying pressed keys: Caps Lock, Num Lock and the locked layout are reset; and `send_keymap` returns early when the text is the same, so the focused client is not told. | yes (live layout or config change) | **Fixed (#54)** |
| B-064 | S4 | `input/keyboard/modifiers_state.rs` | `iso_level5_shift` is read from `Mod3`; a keymap using Mod3 for Hyper or Scroll Lock reports the level-5 shift as active. | yes | Open |
| B-065 | S4 | `input/keyboard/mod.rs:589-633` | `set_layout` and `set_modifier_mask` assign `*leds_changed` instead of or-ing it. | yes | Open |
| B-066 | S4 | `input/keyboard/mod.rs:1633-1712` | `inject_text_keysyms` creates an `xkb::Context` and compiles a keymap per call, sends the injection keymap to every bound `wl_keyboard`, and stops silently at 247 keysyms. | latent | Open |
| B-067 | S4 | `input/{keyboard,pointer,touch}/mod.rs` `get_seat`; `wayland/seat/keyboard.rs` | `seat.get_keyboard().unwrap()` in `enter_internal`, `leave` and the destruction hook; `get_seat` unwraps. Any of them panics if the capability or the seat is removed first (the hook runs on client disconnect). | latent (the seat is never removed) | **Partly fixed (#41)**: `wayland/seat/keyboard.rs`; `with_keymap_file` and `get_seat` still unwrap |
| B-068 | S4 | `wayland/seat/keyboard.rs:new_kbd` | A keyboard bound late is told the physical pressed keys (`pressed_keys`), not the forwarded ones (`forwarded_pressed_keys`) that `set_focus` uses; keys the compositor intercepted show as held. | yes | Open |
| B-069 | S4 | `wayland/seat/touch.rs:new_touch` | `last_down[slot]` indexes a `HashMap`; panics for a focused slot whose `TouchTarget::down` did not insert it (a custom focus type that does not delegate to `WlSurface`). Also `TODO` shape and orientation are not sent to a late-bound touch. | latent | Open |
| B-070 | S4 | `input/touch/grab.rs` `TouchDownGrab` | All touch points after the first are delivered to the first point's surface (the grab forces `start_data.focus`); two fingers on two windows are not possible unless the handler overrides `touch_down_grab`. | yes (touch screens) | Verify (design decision) |
| B-071 | S4 | `input/keyboard/mod.rs` `release_source` | Dead `let _ = mods;`. | yes | Open |
| B-072 | S4 | `backend/libinput/mod.rs` | `TabletPadEvent::Key` and unknown event kinds are dropped without a log line. | yes | **Fixed (#50)** |

## 4. Shell, popups, layers, desktop

| ID | Sev | Where | What | sysdeck | Status |
| --- | --- | --- | --- | --- | --- |
| B-080 | S4 | `desktop/wayland/popup/manager.rs:242-275` | `get_popup_toplevel_coords` ends in `.parent.as_ref().cloned().unwrap()`; a popup A with no parent used as the parent of popup B panics. | latent (sysdeck-wm calls `find_popup_root_surface` first) | **Fixed**: no `unwrap` is left in `get_popup_toplevel_coords` (verified on 2026-12-15) |
| B-081 | S4 | `desktop/wayland/popup/manager.rs` | `PopupManager::grab_popup` has an `assert_eq!` and `root.wl_surface().unwrap()` on what the caller computed; `commit` drops a popup with no parent at its first commit (no error is raised). | latent | **Fixed (#48)** |
| B-082 | S4 | `wayland/selection/data_device/mod.rs:367` | `.expect("We have selected a single value at this point.")` depends on `DataDeviceHandler::action_choice` returning one action. | latent (default chooser does) | **Fixed (#41)** |
| B-083 | S4 | `desktop/wayland/layer.rs` `arrange` | All exclusive surfaces are handled first in insertion order, not by layer from the top as wlroots does; two bars on different layers claim the zone in the order they were mapped. `layer_under` tests the bounding box with popups, not the surface. | yes (bar) | **Partly fixed (#46)**: exclusive surfaces now claim the zone from the topmost layer; the `layer_under` bounding box is open |
| B-084 | S4 | `renderer/element/mod.rs:607` | `RenderElement::capture_framebuffer` ends in `unimplemented!()` by default. | no (framebuffer effects unused) | **Fixed (#43)** |

## 5. Spec deviations (the code does what the spec forbids or skips what it demands)

From `AUDITORIA.md` 2.1 and 2.2. A client is disconnected by any error, so the wrong code matters only to a client
that inspects it; the missing errors let a bad client carry on.

| ID | Sev | Where | Spec | Code |
| --- | --- | --- | --- | --- |
| S-001 | S3 | `xdg_surface.get_popup` | `invalid_positioner` | accepts a positioner with no size or anchor rectangle |
| S-002 | S3 | `xdg_surface.get_popup` | `invalid_popup_parent` | accepts a parent without a role |
| S-003 | S4 | `xdg_popup.destroy`, `grab` | `not_the_topmost_popup` | partly |
| S-004 | S3 | `image_copy_capture` frame | `already_captured`, `no_buffer`, `invalid_buffer_damage` | ignored, or sends `failed` |
| S-005 | S4 | `image_copy_capture` manager | `invalid_option` | not checked |
| S-006 | S3 | `wl_surface.set_buffer_transform` | `invalid_transform` | ignores the request |
| S-007 | S4 | `wlr_layer.get_layer_surface` | `already_constructed` | only the first commit is checked |
| S-008 | S4 | `wl_data_offer.set_actions` | `invalid_action_mask`, `invalid_action` | unknown bits become `None` |
| S-009 | S4 | `wp_commit_timer_v1.set_timestamp` | `invalid_timestamp` | `tv_nsec` not checked (see B-011) |
| S-010 | S4 | `xdg_surface.ack_configure` | `xdg_surface::invalid_serial` | posts `xdg_wm_base::invalid_surface_state` |
| S-011 | S4 | `xdg_surface.destroy` before its role | `xdg_surface::defunct_role_object` | posts `xdg_wm_base::role` |
| S-012 | S4 | `wl_subcompositor.get_subsurface` | `bad_parent` | posts `bad_surface` |
| S-013 | S3 | creating a role for a `wl_surface` with a buffer | `xdg_surface::already_constructed` | never raised |
| S-014 | S4 | `xdg_positioner.set_anchor` / `set_gravity` / `set_constraint_adjustment` | invalid value is an error | ignored silently |
| S-015 | S4 | `wl_touch` late bind, tablet tool re-enter | send shape, orientation, axis, motion, button | `TODO` in `seat/touch.rs:60`, `tablet_manager/tablet_tool.rs:234` |
| S-017 | S4 | `xdg_toplevel.resize` | `invalid_resize_edge` | a value that is not an edge is dropped without error |
| S-018 | S4 | `xdg_toplevel.set_min_size` / `set_max_size` | `invalid_size` when min is greater than max at commit | never checked |
| S-019 | S4 | `zxdg_decoration_manager_v1.get_toplevel_decoration` | `unconfigured_buffer` | never raised |
| S-016 | S4 | 19 of the 37 error entries never emitted | `text_input`, ICC creator of `color_management`, `data_control` (`invalid_offer`), `security_context.invalid_metadata`, `wl_fixes` | not read yet |

## 6. Performance (read, not measured)

| ID | Where | What |
| --- | --- | --- |
| P-001 | `drm/surface/atomic.rs` `PropMapping` | `HashMap<handle, HashMap<String, handle>>`: 15-20 string-keyed lookups per plane per frame per output. Resolve the handles once. |
| P-002 | `drm/surface/atomic.rs:737-742, 1623` | `test_state_internal` clones two `HashSet`s and collects planes on each call (several per frame); release `AtomicRequest::build` clones the request. |
| P-003 | `drm/compositor/mod.rs` `render_frame` | Seven collections are allocated per frame (`output_elements`, `primary_plane_elements`, `overlay_plane_elements`, `render_element_states`, ...); only `opaque_regions` is reused. `FrameState` is cloned per frame. |
| P-004 | `drm/compositor/mod.rs:3181-3215` | A cursor image allocates a GBM buffer and a framebuffer per change; an animated cursor does it every frame. |
| P-005 | `drm/compositor/mod.rs:767-771` | `build_planes` calls `SyncPoint::export` for every plane on every call. |
| P-006 | `desktop/wayland/popup/manager.rs` | `PopupTree::iter_popups` allocates a `Vec` per call and a `Box<dyn Iterator>` per node; runs every frame for every window with a popup. |
| P-007 | `renderer/damage/mod.rs` | `damage_output_internal` clones the damage vector every frame to keep it as old damage; element geometry is computed two or three times per element. |
| P-008 | `renderer/multigpu/mod.rs` | `MultiFrame` pushes the damage of every draw call into one vector and merges it with a `partition` per rectangle in the cpu copy (quadratic, now bounded by B-004's cap). |
| P-009 | `input/keyboard/mod.rs` | `inject_text_keysyms` creates a context and compiles a keymap per call (see B-066). |
| P-010 | `renderer/gles/mod.rs` `Bind<Dmabuf>` | Linear search of `self.buffers` by `Dmabuf` equality on every bind. |
| P-011 | `wayland/compositor/transaction.rs` `take_ready` | A `Vec` per call (FIXME in the code), `Vec::remove(i)` in a loop and a `HashSet` lookup per surface: quadratic in the queue (see B-143). `WlrLayerShellState::layer_surfaces` clones the whole `Vec` per call. |
| P-012 | `compositor/handlers.rs:371`, `xdg/handlers/*` `destroyed` | `CompositorState.surfaces` (R-019), `known_toplevels` and `known_popups` are `Vec`s searched linearly on every destroy; `UserDataMap::get_or_insert` is O(n). Irrelevant at the size sysdeck-wm runs. |

## 7. Removable code (nothing in sysdeck-wm reaches it)

Method: section 6 of `AUDITORIA.md` (symbols in the rlib missing from the linked binary). Confirm each item with
that list before the pull request that removes it. "Touches" is what else the removal changes.

**Removal series (done in order, each checked with the tests of the fork and the 310 tests of sysdeck-wm built against it):**
step 1 removed R-015, R-016, R-019, R-020, R-023 and R-024; step 2 removed R-006, R-007 and R-021 (the GBM probes of `build.rs`
failed in the dev shell, so the fork's tests ran the old GBM branch while production ran the new one; now there is one).
Step 3 removed R-002 (Tracy), R-005 (`use_system_lib`, with B-049 and B-053), R-008 (X11 platform), R-018 (Blit), and five of the
eight constructors of R-009 (`new_shared*` and `new_with_config_and_priority`; `new`, `new_with_priority` and `new_with_config`
stay because winit, gles and multigpu call them); it also fixes B-121 (a winit window that is not Wayland now gives an EGL
error instead of `unreachable!`). **R-004 is deferred**: the dead branch is tied to the fields of `GpuSingleTexture::Mem` and the
multi-GPU path is not tested here. Step 4 removed R-022 (`KeyRepeat` and the compositor-side key repeat: `KeyboardTarget::key_repeat`,
`KeyboardGrab::input_repeat`, `set_compositor_side_repeat` and friends). **R-013 is kept**: the nested mode (`winit`) is a
way to try sysdeck-wm in a window, and its touch and gesture events cost about 300 lines but break nothing.
Step 5 removed R-010 (one `AtomicRequest`: the debug-build copy kept per-name maps and the release copy built the request
directly, so tests and dev builds ran different code from the shipped one), R-011 (`mem::zeroed` for `Mode`, now
`Mode::from(drm_mode_modeinfo::default())`) and the unused half of R-012 (`DrmCompositor::with_format`, 150 lines duplicated
from `new`; the `multigpu` constructors and the `Debug` impls of the damage bags stay, they are used).
**What stays, and why** (decided after looking at each):
- **R-001** (framebuffer effects) stays for now. It is about 150 lines, but the code is woven into `OutputDamageTracker`
  (`damage/mod.rs` 542-722, 795-830, 934-950) and the `cache` argument of every `RenderElement::draw`; removing it changes the
  heart of the renderer and the only check that would show a regression is a picture, so it needs a run of the VM tests of
  sysdeck-wm. Nothing reaches it (`is_framebuffer_effect` is always `false`), so B-084 cannot fire. It goes together with
  the sysdeck-wm change `needs_capture: false` of `screen/timings.rs:180`, when someone can run those VM tests.
- **R-004** (dead branch of `multigpu::mem_copy`): tied to `GpuSingleTexture::Mem`; no multi-GPU machine to test on.
- **R-012**, the rest: `multigpu` `renderer`/`cross_renderer` and the `Debug` impls of the damage bags are used.
- **R-013** (winit touch and gestures), **R-014** (tablet), **R-017** (text input, input method): used or kept on purpose.

| ID | What | Size | Touches |
| --- | --- | --- | --- |
| R-001 | Framebuffer effects: `is_framebuffer_effect`, `capture_framebuffer`, `needs_capture`, `effects_cache`, `Id::namespaced` | about 150 lines | `element/mod.rs`, `element/utils/elements.rs`, `damage/mod.rs` (backdrop pass), `drm/compositor/mod.rs`; **sysdeck-wm `screen/timings.rs:180` builds a `RenderElementState` with `needs_capture: false`** (one line to change in the same step). Removes B-084. |
| R-002 | Tracy GPU profiling: `gles/profiler.rs`, `GpuSpan`/`scope` calls, feature `tracy_gpu_profiling`, dependency `tracy_client` | about 330 lines | `gles/mod.rs` call sites; `Cargo.toml`. No speed gain (a no-op without the feature). |
| R-004 | Dead branch of `multigpu::mem_copy` (partial updates, never reached) | about 70 lines | `multigpu/mod.rs` 2626-2700; `texture_copy` keeps working (it only ever uses the full copy). |
| R-005 | `use_system_lib` (`ImportEgl`, `BufferType::Egl`, `EGLBufferReader`, `EGLBuffer`) | 44 sites in 10 files | `backend/egl`, `renderer/{mod,gles,multigpu}`, `drm/exporter`, `element/surface`. Removes B-049. |
| R-006 | `allocator/udmabuf.rs`; `Dmabuf::map_plane`, `sync_plane`, `DmabufMapping`, `DmabufSyncFlags` | about 270 lines | `allocator/mod.rs`. Removes B-053. |
| R-007 | Legacy GBM branches (`not(backend_gbm_has_create_with_modifiers2)`, `not(backend_gbm_has_fd_for_plane)`) and the C probes of `build.rs` | about 90 lines | `allocator/gbm.rs`, `build.rs`, the two `test_gbm_*.c`. Needs libgbm from Mesa 21. |
| R-008 | X11 platform display in `egl/native.rs` (`X11DefaultDisplay`) | about 30 lines | `egl/native.rs`. winit is built with `wayland` only. |
| R-009 | Eight of the nine `EGLContext::new_*` constructors | about 80 lines | `egl/context.rs`; check the one sysdeck-wm calls. |
| R-010 | `AtomicRequest` duplicate implementation (debug and release) | about 400 lines | `drm/surface/atomic.rs`. One implementation; debug builds and tests then run the release path (fixes the divergence of AUDITORIA 9.2.6). |
| R-011 | `unsafe { std::mem::zeroed() }` for a `Mode` | 2 sites | `drm/surface/atomic.rs:81,161`; a safe default constructor. |
| R-012 | Duplicated constructors and `Debug` impls | about 200 lines | `DrmCompositor::new` / `with_format` (80 lines repeated), `multigpu` `renderer`/`cross_renderer`, `DamageBag` family (3 `Debug` impls each). |
| R-013 | `winit::input` unused events (touch, tablet, gestures) | 38 functions | `backend/winit/input.rs`; check sysdeck's plans first. |
| R-014 | Tablet protocol (`backend::input::tablet`, `wayland::tablet_manager`) | about 4,000 lines | **Keep**: planned in `docs/design/compositor-protocols.md` of sysdeck. |
| R-015 | `#[deprecated] Window::new` | small | `desktop/wayland/window.rs`. |
| R-016 | `wayland/idle_notify` (`ext-idle-notify`) | 366 lines | sysdeck-wm has its own `screen/idle.rs` and never names `IdleNotifierState`. Removes B-100. **Check `docs/design/compositor-protocols.md` first**: keep it if the protocol is planned. |
| R-018 | `Blit`, `BlitFrame`, `GlesRenderer::blit` and the `blit_to` / `blit_from` of the frame, and the `Blit`, `BlitFrame` wrappers of `MultiRenderer` | about 250 lines | Nothing in the fork or in sysdeck-wm uses them. Removes six `transmute`s of framebuffer types in `multigpu/mod.rs` (3090-3310). |
| R-019 | `CompositorState.surfaces` | 3 lines | Pushed in `handlers.rs:80`, removed in `handlers.rs:371`, read nowhere. Also removes one `WlSurface` clone per surface. |
| R-020 | `utils/signaling.rs` (`Signaler`, `SignalToken`, `Linkable`) | 272 lines | Nothing in the fork or in sysdeck-wm names it. It is `pub mod`, so check the downstream pin before removing. |
| R-022 | `input/keyboard/repeat.rs` (`KeyRepeat`) and the compositor-side repeat of `KeyboardHandle` (`set_compositor_side_repeat`, `is_compositor_side_repeat_on`, `key_repeats`, `input_repeat`) | about 200 lines | Nothing in sysdeck-wm names them (grep of `crates/`). Check the other session's `input.rs` first. |
| R-023 | `space_elements!` macro (`desktop/space/element/mod.rs` 212-546) | about 300 lines | sysdeck-wm uses `render_elements!` (keep) and `Space<Window>`, not `space_elements!`. |
| R-024 | `impl Add for Transform` | 20 lines | Unused and wrong (B-157). |
| R-021 | Non-Linux branch of `SealedFile::with_data` and the `rand` dependency | about 40 lines | `utils/sealed_file.rs`, `Cargo.toml`. sysdeck-wm is Linux only. |
| R-017 | ~~`wayland/input_method`, `wayland/text_input`~~ | **withdrawn** | **Wrong: sysdeck-wm `typing.rs` creates `TextInputManagerState`, `InputMethodManagerState` and `VirtualKeyboardManagerState`; `pointer.rs` creates `TabletManagerState`.** Keep them; B-105, B-111 and B-146 to B-148 are live (see section 1.4). |

## 8. Dependency map: what a fix touches

Order proposed, so that a removal never invalidates a fix that was just made.

1. **Fix the client-reachable crashes first, they touch nothing else**: B-101, B-138, B-002, B-003, B-005, B-006, B-007,
   B-009, B-011, then B-136, B-137, B-131, B-132, B-143 (the last four are one or two lines each plus a test).
   Each is local to one protocol file. After B-005/B-006 run the dmabuf tests; B-002 needs a test with a
   second `get_capture_session`.
2. **Session** B-020, B-021, B-022: only `backend/session/libseat.rs`, but B-020 changes the order in which
   sysdeck-wm's `pause` runs against the seat acknowledgement: run `wm-monitors` and a VT-switch VM test.
   The other session that works on `screen/tty/events.rs` must know.
3. **DRM leftovers** B-032, B-033, B-034, B-036, B-037, B-039: all inside `backend/drm`; B-032 and R-010 are in the
   same file (`surface/atomic.rs`): do R-010 first (one `AtomicRequest`), then B-032, so the fix is tested on the
   code that remains.
4. **Removals R-005, R-006, R-007, R-008 before the renderer and EGL bugs they contain**: B-049, B-053 vanish with
   them; B-040, B-041, B-050, B-051 are in `egl/display.rs` and `egl/context.rs`, which R-005, R-008 and R-009 edit.
   Do the removals, then fix what is left.
5. **R-001 needs a sysdeck-wm change** (`screen/timings.rs`): make it with the sysdeck-wm pin update, in the same step
   as the fork pull request, as was done for the output manager. `damage/mod.rs` has the most logic that moves:
   B-084 and P-007 are there too.
6. **Keyboard** B-060, B-061, B-062, B-063: all in `input/keyboard/mod.rs`; B-061 changes when the callbacks run
   (outside the mutex), which B-063 also needs for its modifier broadcast: do B-061 first.
   sysdeck-wm's `input.rs` is edited by the other session: check its calls of `set_modifier_state`,
   `set_xkb_config` and `with_pressed_keysyms` before B-062 and B-063.
7. **Renderer smalls** B-042 to B-048 are independent of each other; B-046 needs a fractional-scale check first.
8. **Spec deviations S-0xx**: one pull request per protocol; none of them changes an interface.
9. **Performance P-xxx last, measured**: P-001 and P-003 change structures that B-032 and R-010 also touch.

## 9. Not read yet (so no item above says anything about it)

After the fourth pass (`AUDITORIA.md` section 18) the list of unread files is the last one of that section; the
paragraph below is the state after the second pass and is kept for history.

After the last pass (`AUDITORIA.md` section 15) what is still unread or only skimmed: `backend/winit/input.rs`;
`input/tablet/*` and `wayland/tablet_manager/*` (searched for panics only); `wayland/text_input/text_input_handle.rs`
and `input_method/input_method_popup_surface.rs`; `primary_selection` and `ext_data_control` (same code shape as the
ones read); `relative_pointer`, `pointer_constraints` details, `xdg_system_bell`, `single_pixel_buffer`,
`color_management` creator, description and output; `allocator/format.rs`; `egl/{device, surface, native, ffi}.rs`;
the GLSL files and the `render_elements!` macro; `gles/error.rs`; `test.rs`; `multigpu` wrappers for `Bind`, `Blit`;
the "must" rules of the specs that carry no error code (only a sample was checked) and the order of events.
