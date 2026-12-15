# AUDITORIA: audit of sysdeck-compositor

Started 2026-12-15 on `main` at `14517cf1` (94,000 lines of Rust). This file is the record of the audit:
what was found, how, and what is still to read. **The audit is not finished.** Section 8 says what is
covered and what is not; do not read an absence of findings as a clean bill of health outside it.

Findings are marked **confirmed** (the code was read and the trigger is written down) or **not traced**
(suspected, not followed to the end). The consumer is `sysdeck-wm`; "reachable" says whether a client of
the compositor, or the hardware, can get there.

## 1. Bugs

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
- `backend/drm` (12,000 lines), `backend/renderer` (gles 5,700, multigpu 4,300, element 4,900, damage
  1,400), `backend/egl`, `backend/allocator`, `input/` (9,000) and `desktop/` (5,000) function by
  function, for errors, performance and security.
- Both heuristics (new_id arms and `post_error` blocks) read text, not the syntax tree: a form they do
  not recognize is missed.

## 9. Checking sysdeck-wm against a local tree

`[patch]` only applies when the version of the patched package is compatible with the one in the lock
file of sysdeck-wm. After a version change in this repository, unlock it first:

```
cargo update --manifest-path crates/sysdeck-wm/Cargo.toml -p sysdeck-compositor \
  --config 'patch."https://github.com/sincorchetes/sysdeck-compositor".sysdeck-compositor.path="<path>"'
```

Then use the same `--config` on `build`, `test` and `clippy`, and `git checkout` the lock file afterwards.
Check with `cargo metadata` that the package resolves to `path+file://`, not to `git+https://`.
