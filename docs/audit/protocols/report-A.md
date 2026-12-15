# proto-A: core surface protocols audit (sysdeck-compositor, src/wayland/...)

Scope: wl_compositor, wl_surface, wl_region, wl_callback, wl_subcompositor, wl_subsurface, wl_buffer, wl_shm, wl_shm_pool,
wp_viewporter, fractional-scale-v1, single-pixel-buffer-v1, alpha-modifier-v1, content-type-v1, commit-timing-v1, fifo-v1,
presentation-time. Read-only. Known IDs checked against LISTADO-BUGS.md (B-001..B-161, S-001..S-019).

Conventions: severity S1..S4 as in LISTADO-BUGS. "reach" = client-reachable. Line numbers are in the fork
(`src/wayland/...`). Lines marked `~` were taken from a read without a line gutter, give or take 3.
Verified facts used below: wayland-backend rejects a request whose `since` is above the object version
(wayland-backend-0.3.17 server_impl/mod.rs:580); a `Resource` keeps its user-data Arc after the object is destroyed
(wayland-scanner server_gen.rs:139-146), so `data::<T>().unwrap()` on a dead surface does not panic; a handler that returns
without `data_init.init` after `post_error` is safe because the client is killed and later messages are not dispatched.

Short key of NEW findings (N-xx) is at the end (section "New findings, ranked").

---------------------------------------------------------------------------------------------------------------------

## wl_compositor (global advertised v5, or v6 with new_v6; compositor/mod.rs:694-727; XML says v7)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| 1 | `create_surface` / `create_region`: "Ask the compositor to create a new surface/region" (wayland.xml:204-216) | compositor/handlers.rs:75-93: both call `data_init.init` | OK | - | - | - |
| 2 | `release` (destructor, since 7) (wayland.xml:220) | Not implemented; `_ => unreachable!()` at handlers.rs:95. Global is at most v6 so wayland-backend rejects it first | OK today; latent S4 if the version is ever raised to 7 | S4 | no | Handle `Release` before raising the version (same for wl_surface.get_release, see wl_surface row 28) |
| 3 | Global version matches what is implemented | v5 default, v6 via `new_v6` (preferred_buffer_* sent only through `send_surface_state`, mod.rs:411-432, gated on `version() >= 6`) | OK | - | - | - |
| 4 | Surface bookkeeping: none in XML | handlers.rs:80 pushes every surface into `CompositorState.surfaces` (never read), handlers.rs:371 `retain` per destroy | VIOLATED (not a spec rule; resource): quadratic cost, see N-05 | S3 | yes | Remove the Vec (nothing reads it) |

## wl_surface (v6 implemented)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| 1 | attach: "at commit time the supplied buffer size must be an integer multiple of the buffer_scale. If that's not the case, an invalid_size error is sent." (wayland.xml:1529-1530) | `wl_surface::Error::InvalidSize` is never raised anywhere in `src` (search of `wl_surface::Error` finds only InvalidOffset handlers.rs:201 and InvalidScale handlers.rs:320). Renderer divides: `buffer_dimensions.to_logical(scale, transform)` backend/renderer/utils/wayland.rs:194 (integer division). A 1x1 single-pixel buffer with scale 2 gives a 0x0 surface | MISSING | S3 | yes | In a pre-commit hook (or `update_buffer`) post `InvalidSize` when `buffer_w % scale != 0` (after transform swap); skip the check if a viewport destination is set (N-02) |
| 2 | attach: "When the bound wl_surface version is 5 or higher, passing any non-zero x or y is a protocol violation ... 'invalid_offset' ... The x and y arguments are ignored and do not change the pending state." (1540-1544) | handlers.rs:190-225: posts `InvalidOffset` for v>=5 and uses `offset = None`, so pending is untouched; for v<5 the offset is stored in `buffer_delta` | OK (the error is not followed by `return`, so the pending buffer is still set; harmless because the client dies: B-010) | - | - | - |
| 3 | attach: "Surface contents are double-buffered ... After commit, there is no pending buffer until the next attach." (1546-1553) | `SurfaceAttributes::commit` does `buffer.take()` (handlers.rs:105-117) | OK | - | - | - |
| 4 | attach: replaced-before-commit buffers get no release; committed-then-superseded buffers get release (1560-1563) | `merge_into` releases the superseded committed buffer when it differs from the new one (handlers.rs:118-133); `cleanup` releases current and pending (tree.rs:149-155) but NOT buffers sitting in the cached queue (cache.rs `cache` VecDeque) | VIOLATED (minor): buffers in cached, never-applied states are not released at surface destroy. Spec only requires release when the compositor is done; a client that destroys the surface and waits for release will wait | S4 | yes | In `cleanup` also drain `CachedState.cache` of `SurfaceAttributes` and release |
| 5 | attach: "If a pending wl_buffer has been destroyed, the result is not specified." (1585) | Commit goes on with a dead `WlBuffer`; shm data is kept alive by the Arc in `ShmBufferUserData`, so the old content is shown; `buffer.release()` on a dead object is ignored | OK (unspecified) | - | - | - |
| 6 | attach NULL: "the following wl_surface.commit will remove the surface content" (1582) | `BufferAssignment::Removed` handlers.rs:~215-222; renderer `reset()` (utils/wayland.rs:182-185) | OK | - | - | - |
| 7 | damage: damage is pending state, union with old, commit assigns and clears (1610-1616) | handlers.rs:227-246 pushes `Damage::Surface`; `commit` takes (`mem::take`); `merge_into` extends | OK. Non-positive width/height are dropped silently (spec silent) | - | - | - |
| 8 | damage / damage_buffer: arithmetic on client ints (rect `loc+size`, `to_buffer(scale)`) | handlers.rs:227-246, 323-338 store the raw ints; utils/wayland.rs:203-209 does `rect_to_local(..).to_i32_up().to_buffer(self.buffer_scale, ..)`; `buffer_scale` may be up to i32::MAX (handlers.rs:310 only checks `>= 1`) so `loc * scale` overflows (debug panic, release wrap) | KNOWN: B-134 (same class, extra trigger: scale = 0x7fffffff plus damage at x>=2) | S4 | yes | Saturate in `to_buffer`/`Rectangle` ops, or cap `buffer_scale` (e.g. 1..=64) |
| 9 | damage_buffer: damage count | Capped at 64 per commit in renderer | KNOWN: B-004 (fixed #17). The pending Vec itself is unbounded before commit (memory only) | - | - | - |
| 10 | frame: "The frame request will take effect on the next wl_surface.commit"; "notifications are posted in the order the frame requests were committed" (1640-1643) | handlers.rs:247-258 pushes to pending; commit takes; merge `extend`s in order; `send_frames_surface_tree` (desktop/wayland/utils.rs:271-279) drains `current` in order | OK | - | - | - |
| 11 | frame: "The object returned by this request will be destroyed by the compositor after the callback is fired" (1656) | `callback.done(..)` is a destructor event (wayland.xml:189), utils.rs:278 | OK | - | - | - |
| 12 | frame: "A server should avoid signaling the frame callbacks if the surface is not visible" (1652) | utils.rs:237,245 skips surfaces with no buffer: callbacks of a NULL-buffer surface are never fired and `current.frame_callbacks` grows by `extend` on each commit (handlers.rs:139) | VERIFY: unbounded growth for a client that loops `frame; commit(NULL)`. Test: 1M iterations, watch RSS | S4 | yes | Cap queued callbacks per surface (fire the oldest after N) or fire them with throttle even for unmapped surfaces |
| 13 | set_opaque_region / set_input_region: copy semantics, region may be destroyed at once, NULL = empty (opaque) / infinite (input) (1688-1691, 1716-1720) | handlers.rs:259-283: `r.data::<RegionUserData>().unwrap().inner.lock().clone()`; None stays None; initial None | OK. The `unwrap` cannot fail (typed object). The clone is O(rects): see wl_region row 2 | - | - | - |
| 14 | commit: "A commit request atomically creates a Content Update from the pending state, even if the pending state has not been touched." (1737-1739) | handlers.rs:285-297 always runs `PrivateSurfaceData::commit` | OK | - | - | - |
| 15 | commit: SCU/DCU, "effectively synchronized" (1743-1753) | tree.rs:281-335, handlers.rs:564-580 (recursive `is_effectively_sync`) | OK for the basic cases. See wl_subsurface rows 6-8 for the transition rule and the pending-state rule | - | - | - |
| 16 | commit: "When a surface transitions from effectively synchronized to effectively desynchronized, all SCUs in its queue which are not reachable by any DCU become DCUs" (1747-1750) | handlers.rs:634-641 `SetDesync` only flips the atomic | MISSING (N-09) | S3 | yes | On set_desync (and on a parent becoming desync) take the child's `pending_transaction`, finalize and queue it |
| 17 | commit: "When a CU is applied, the wl_buffer is applied before all other state" (1769) | `Cacheable::merge_into` handlers.rs:118-139 applies fields together | OK | - | - | - |
| 18 | commit: merging two cached states (sync subsurface, blockers) | handlers.rs:~126: `into.buffer_delta = self.buffer_delta;` always overwrites. If an earlier merged state carried a buffer plus an offset that the compositor has not consumed yet, and the later state has no offset, the delta is lost while the buffer from the earlier state is kept | VERIFY (N-11). Test: sync subsurface, `attach+offset+commit`, then `commit` with nothing, then parent commit: check `buffer_delta` | S4 | yes | `if self.buffer_delta.is_some() { into.buffer_delta = self.buffer_delta }` (reset it when a new buffer replaces the old one) |
| 19 | enter / leave: "emitted whenever a surface's creation, movement, or resizing results in some part of it being within the scanout region of an output" (1778-1780) | wayland/output/mod.rs:335-372 (one event per client-bound wl_output instance), handlers.rs:87-96 (bind sends enter for surfaces already on that output) | OK. Callers are in desktop/space/wayland/mod.rs:22-74 and desktop/wayland/layer.rs (sysdeck-wm dependent) | - | - | - |
| 20 | set_buffer_transform: "If transform is not one of the values from the wl_output.transform enum the invalid_transform protocol error is raised." (1835-1837) | handlers.rs:299-309: unknown value ignored silently | KNOWN: S-006 | S3 | yes | `WEnum::Unknown(_) => post_error(InvalidTransform)` |
| 21 | set_buffer_scale: "If scale is not greater than 0 the invalid_scale protocol error is raised." (1868-1869) | handlers.rs:310-322 | OK | - | - | - |
| 22 | set_buffer_scale: "if the scale is larger than 1, then you have to attach a buffer that is larger (by a factor of scale)" | Not checked (row 1). No upper bound on `scale` | MISSING (see row 1, row 8) | S3 | yes | as row 1 |
| 23 | offset (v5): double-buffered, role specific; "The wl_surface.offset request is ignored" for sub-surfaces (wayland.xml:3293) | handlers.rs:340-354 stores into pending `buffer_delta`; whether consumers ignore it on sub-surfaces was not read | VERIFY: consumers of `buffer_delta` (desktop/space, xdg popups, cursor) | S4 | yes | Test: sub-surface sends `offset(50,50)` and commit, check it does not move |
| 24 | preferred_buffer_scale: "The compositor shall emit a scale value greater than 0." (1956); "Before receiving this event the preferred buffer scale ... is 1" (1948) | mod.rs:411-432: default 1 so a first send of 1 is suppressed (OK); `scale` argument not validated | OK / S4 latent (compositor caller could pass 0) | S4 | no | `debug_assert!(scale > 0)` / clamp |
| 25 | preferred_buffer_transform: version gating (v6) | mod.rs:412 `if surface.version() < 6 { return }` | OK | - | - | - |
| 26 | Errors defined: invalid_scale, invalid_transform, invalid_size, invalid_offset, defunct_role_object, no_buffer | Raised: invalid_scale (OK), invalid_offset (OK). Not raised: invalid_transform (S-006), invalid_size (row 1), defunct_role_object (row 27), no_buffer (v7 only). Nothing is raised that the XML does not define | see rows | - | - | - |
| 27 | role text: "When a client wants to destroy a wl_surface, they must destroy this role object before the wl_surface, otherwise a defunct_role_object error is sent." (1489-1491) | Not raised anywhere (grep "defunct" finds only unrelated hits). `Request::Destroy` handlers.rs:355-357 does nothing, `destroyed` handlers.rs:362-375 runs for any state | MISSING (N-03) | S3 | yes | In `Request::Destroy` (before the object goes) check whether the surface has a live role object (subsurface: `parent.is_some()` + SubsurfaceUserData alive; xdg/layer/cursor via a registry bit set by the role handlers) and post `DefunctRoleObject` |
| 28 | get_release (since 7): new_id callback, `no_buffer` error (1979-2001) | Not implemented, global <= v6 so unreachable by clients; handlers.rs:358 `_ => unreachable!()` would panic if v7 were advertised | OK today, latent S4 | S4 | no | Do not raise the version without handling it |
| 29 | Role: "Giving the current role again is allowed" (1480) | tree.rs:170-177 `set_role` accepts the same role | OK | - | - | - |
| 30 | destroy: "Deletes the surface and invalidates its object ID." State on destroy | handlers.rs:362-375 + tree.rs:126-164: alive tracker set, children orphaned, parent list cleaned, buffers released, hooks run. Comment at handlers.rs:363 says hooks run before `state.destroyed`, code runs `state.destroyed` first (cleanup runs hooks after) | OK (doc mismatch only) | S4 | no | Fix the comment |
| 31 | Requests on dead objects / panics: `unreachable!`, `unwrap` | `region.data::<RegionUserData>().unwrap()` typed (cannot fail); `client_compositor_state(client)` is user code | OK | - | - | - |
| 32 | Deep sub-surface chains: recursion over client-built depth | `is_ancestor` (tree.rs:338-351, called from `set_parent` at get_subsurface), `is_effectively_sync` (handlers.rs:564-580, called on every commit), `commit_sync_surface_tree` (tree.rs:258-279), `map` (tree.rs:493-537) are all recursive with no depth limit | VERIFY (N-04, S1). Test: chain of 100k..200k `get_subsurface` (each parent = previous child) then one more get_subsurface / commit; expect stack overflow | S1 | yes | Cap the depth in `set_parent` (e.g. 256, protocol error `bad_parent`) or make the walks iterative |

## wl_region (v1 semantics; XML lists v7)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| 1 | add / subtract: "Add the specified rectangle to the region" (wayland.xml:3156-3174); no size rule | handlers.rs:412-432 pushes only if `width > 0 && height > 0`, converting with `to_logical(client_scale).to_i32_round()` | OK semantically | - | - | - |
| 2 | (resource) number of rectangles | `RegionAttributes.rects` is unbounded; every `set_input_region` clones it (handlers.rs:259-283), every commit clones it again (handlers.rs:~113), renderer rebuilds opaque regions on every new buffer with an O(n^2) fold (`subtract_rects` / `subtract_rects_many_in_place`, utils/wayland.rs:219-258), and `RegionAttributes::contains` is O(n) per hit-test (mod.rs:296-308) | MISSING cap (N-01) | S2 | yes | Cap rects per region (e.g. 1024, then keep the bounding box or post an error) and keep `contains` bounded |
| 3 | destroy: "Destroy the region. This will invalidate the object ID." Copy semantics for surfaces | handlers.rs:434-436 nothing; data dropped with the object; surfaces hold clones | OK | - | - | - |
| 4 | `_ => unreachable!()` handlers.rs:~438 | No other requests in XML (v7 has none either) | OK | - | - | - |

## wl_callback

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| 1 | "done" is a destructor event; interface frozen at v1 (wayland.xml:180-195) | handlers.rs:671-686 no requests; `done` sent from desktop/wayland/utils.rs:278 and presentation | OK | - | - | - |

## wl_subcompositor (v1)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| 1 | get_subsurface: "The to-be sub-surface must not already have another role, and it must not have an existing wl_subsurface object. Otherwise the bad_surface protocol error is raised." (3221-3223) | handlers.rs:481-486 (tree.rs:357-386): `Err` if role is other than subsurface, if `parent.is_some()`; error posted on the subcompositor as `BadSurface`; no `init` follows (client is killed) | OK | - | - | - |
| 2 | get_subsurface: "The parent surface must not be one of the child surface's descendants, and the parent must be different from the child surface, otherwise the bad_parent protocol error is raised." (3230-3232) | tree.rs:362 returns the same `AlreadyHasRole` error; handlers.rs:483 posts `BadSurface` | KNOWN: S-012 | S4 | yes | Return a separate error for the parent cases |
| 3 | get_subsurface: "Adding sub-surfaces to a parent is a double-buffered operation on the parent" (3225-3228) | tree.rs:383 pushes into the parent's `children` immediately (and the stacking is read directly by `map`) | VIOLATED (N-08) | S4 | yes | Hold new children in a pending list on the parent until the parent's CU is applied (large change; accept as design deviation) |
| 4 | role: "creating a role for a wl_surface with a buffer" belongs to other protocols | Not checked for subsurface either | KNOWN: S-013 (generalised) | S4 | yes | - |
| 5 | new_id `id` must be initialised or the client killed | handlers.rs:488-493 inits after `set_parent`; error path returns after `post_error` | OK | - | - | - |
| 6 | destroy: "does not affect ... wl_subsurface objects" (3203-3204) | handlers.rs:501 | OK | - | - | - |

## wl_subsurface (v1)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| 1 | "A sub-surface is initially in the synchronized mode." (3277) | handlers.rs:555-560 `sync: true` | OK | - | - | - |
| 2 | "Destroying a sub-surface takes effect immediately." / destroy: "the wl_surface's association to the parent is deleted. The wl_surface is unmapped immediately." (3283, 3300-3302) | handlers.rs:649-668: `unset_parent`, sync reset to true, pending and current `SubsurfaceCachedState` reset. `SurfaceAttributes` current buffer stays but the surface is no longer in any tree | OK | - | - | - |
| 3 | "It is allowed to create a wl_subsurface for the same wl_surface again" (wayland.xml:1497) | `set_parent` accepts role == SUBSURFACE_ROLE when `parent.is_none()` (tree.rs:370-378) | OK | - | - | - |
| 4 | "If the parent wl_surface object is destroyed, the sub-surface is unmapped." (3288-3289) | tree.rs:138-148: children orphaned (`parent = None`). The subsurface object survives | OK for unmapping. Requests that follow are wrong: place_above / place_below call `reorder`, which does `get_parent(surface).ok_or(())?` (tree.rs:425) and the handler posts `BadSurface` (handlers.rs:610-625). A client that destroyed the parent first and then restacks the child is killed | VIOLATED (N-07) | S3 | yes | Treat a parentless subsurface as inert: `if get_parent(..).is_none() { return }` in place_above/below (as wlroots/weston do) |
| 5 | set_position: "Position is double-buffered state on the parent surface" (3323-3324); coordinates may be negative | handlers.rs:597-609 stores in the CHILD's `SubsurfaceCachedState.pending`, applied when the child's state is applied. For an effectively-sync child this happens at the parent commit (tree.rs:301-303 commits the child's pending state), but for a desync child only at the child's own commit; a parent commit alone does not move it | VIOLATED (N-08) for desync children | S3 | yes | Test: desync child, `set_position`, commit parent only; expect the move. Fix: also commit/apply the child's `SubsurfaceCachedState` in the parent's commit |
| 6 | place_above/below: "The reference surface must be one of the sibling surfaces, or the parent surface. Using any other surface, including this sub-surface, will cause a protocol error." (3332-3336) | tree.rs:419-453: self -> Err, not in `children` -> Err; `index_of(surface).unwrap()` (tree.rs:437) safe because parent/child lists are kept consistent (set_parent, unset_parent, cleanup all update both) | OK | - | - | - |
| 7 | place_above/below: "Z-order is double-buffered state on the parent surface" (3341-3342) | `reorder` mutates `children` at once (tree.rs:442-450) | VIOLATED (N-08) | S4 | yes | Apply stack changes at the parent's commit |
| 8 | set_desync/set_sync: effective sync, "If a surface behaves as in synchronized mode, it is effectively synchronized" (3267-3275) | handlers.rs:564-580 recursion up the parent chain | OK. Transition rule: see wl_surface row 16 (MISSING) | - | - | - |
| 9 | commit of a sync child's cached state with uncommitted pending state | tree.rs:301-303 -> `commit_sync_surface_tree` calls `cached_state.commit(..)` on the child, so state the client attached but did not commit on the child is committed and applied by the PARENT's commit (parent desync, child sync) | VERIFY (N-10). Test: desync parent, sync child; child.attach(B2) without commit; parent.commit; check B2 is visible | S4 | yes | Commit only the child's SubsurfaceCachedState (position), not its SurfaceAttributes |
| 10 | (resource) cached states of a sync child pile up while the parent never commits | `cache.rs:103-118` pushes one entry per child commit (txid increments in tree.rs:313) | VERIFY, related to B-143 (queue) | S4 | yes | Cap queued CUs per surface |
| 11 | Error `bad_surface` is the only subsurface error | handlers.rs:612-624 | OK | - | - | - |
| 12 | Panics: `SubsurfaceState` unwraps (handlers.rs:630,638,657) | State is inserted in get_subsurface (handlers.rs:495-497) right after init and before any request can arrive | OK | - | - | - |
| 13 | Stack depth | see wl_surface row 32 | VERIFY S1 | S1 | yes | - |

## wl_buffer (shm, single-pixel; dmabuf out of scope)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| 1 | destroy (wayland.xml:523+): "Destroy a buffer. If and how you need to release the backing storage is defined by the buffer factory interface." | shm: handlers.rs:235-238 destroy is a no-op, `destroyed` calls `buffer_destroyed` (handlers.rs:~242). SPB: handlers.rs:74 calls `buffer_destroyed` from the REQUEST and has no `destroyed` | VIOLATED/INCONSISTENT (N-12): a single-pixel buffer destroyed by client disconnect never reaches `BufferHandler::buffer_destroyed`, unlike shm | S4 | yes | Move the call to `destroyed` for SPB (guarded so it runs once) |
| 2 | release event (wl_buffer.release): sent when the compositor no longer uses the content | Sent from `merge_into` (handlers.rs:~128), `cleanup` (tree.rs:149-155), renderer. Not audited for shm copy-on-import timing | VERIFY (not read: backend/renderer release paths) | - | - | - |
| 3 | `_ => unreachable!()` for other requests (shm handlers.rs:240) | wl_buffer has only `destroy` | OK | - | - | - |

## wl_shm (global v2; XML v3)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| 1 | "On binding the wl_shm object one or more format events are emitted" (wayland.xml:303-305); argb8888/xrgb8888 must be supported (321) | handlers.rs:~38-45 sends all `formats`; `ShmState::new` always inserts the two (shm/mod.rs:150-152) and `update_formats` re-inserts them (172-177) | OK | - | - | - |
| 2 | create_pool error invalid_stride: "invalid size or stride during pool creation" (313) | handlers.rs:71-75: `size <= 0` -> `shm.post_error(InvalidStride)` | OK | - | - | - |
| 3 | invalid_fd: "mmapping the file descriptor failed" (314) | handlers.rs:77-86: `Pool::new` Err -> `InvalidFd` on `shm` | OK | - | - | - |
| 4 | new_id pool: created or client killed | handlers.rs:88-96 init after success; both error branches `return` after `post_error` | OK | - | - | - |
| 5 | release (since 2, destructor) | handlers.rs:68 `Request::Release => return` | OK | - | - | - |
| 6 | Version: v3 adds `wl_shm_pool.error` for pool errors; implemented global is v2 | shm/mod.rs:154 `create_global(2, ..)` | OK (v3 not claimed) | - | - | - |
| 7 | `size as usize` on i32 then `NonZeroUsize::try_from(..).unwrap()` | handlers.rs:77: guarded by `size <= 0` check | OK | - | - | - |
| 8 | Pool count per client | `pool_created`/`pool_destroyed` hooks (e94bb859), fd kept open per pool (pool.rs:54) | OK as an API; sysdeck-wm must implement the counting | - | - | - |
| 9 | SIGBUS on a truncated file: pool.rs:42-44, 293-344; `with_data(_mut)` pool.rs:103-170; `with_buffer_contents` posts `InvalidFd` on the buffer (shm/mod.rs:253-269) | Guard is per thread, handler nullifies the pool with an anonymous page, access returns `Err`, client is killed. Same approach as libwayland. Reading outside `with_data` is not possible through the public API | OK. Residual: SIGBUS inside the closure but outside the pool mapping (another mmap) re-raises and kills the compositor | - | - | - |

## wl_shm_pool (v2 implemented)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| 1 | create_buffer: "The buffer is created offset bytes into the pool and has width and height as specified. The stride argument specifies the number of bytes from the beginning of one row to the beginning of the next." (250-253) | handlers.rs:121-150: rejects offset<0, width/height<=0, `stride/bpp < width`, `i32::MAX/stride < height`, `offset > pool_size - stride*height`. Arithmetic: `stride > 0` is guaranteed by the earlier check, `stride*height <= i32::MAX`, so `pool_size as i32 - stride*height` cannot overflow; pool size is <= i32::MAX | OK (no overflow, no divide by zero: `bpp == 0` gives `checked_div` None -> 0 < width -> error) | - | - | - |
| 2 | "The format ... must be one of those advertised through the wl_shm.format event" / invalid_format "buffer format is not known" (253-254, 242) | handlers.rs:153-190: checked after the stride test. For an unknown enum value or a format with no fourcc/bpp mapping `wl_bytes_per_pixel` returns 0 (shm/mod.rs:312-321), so the client gets `InvalidStride` from the first check, never `InvalidFormat` | VIOLATED (wrong code) | S4 | yes | Check the format first |
| 3 | invalid_stride "invalid size or stride during buffer creation" (243) | handlers.rs:151 posts `wl_shm::Error::InvalidStride` on the pool (numeric value 1 equals `wl_shm_pool::Error::invalid_stride`, 0 equals invalid_format) | OK (value-compatible) | - | - | - |
| 4 | create_buffer: "A buffer will keep a reference to the pool ... so it is valid to destroy the pool immediately" (256-258) | `ShmBufferUserData.pool: Arc<Pool>` (shm/mod.rs:487-490); destroy of pool handlers.rs:209 no-op | OK | - | - | - |
| 5 | resize: "This request can only be used to make the pool bigger." (282-283); "does not touch the file ... client's responsibility to ensure the file is at least as big" (285-289) | handlers.rs:190-207: size<=0, shrink (pool.rs:87-89) and mremap failure post `wl_shm::Error::InvalidFd` (value 2) on the POOL; wl_shm_pool defines only 0 and 1 | OK-ish: same as libwayland (`WL_SHM_ERROR_INVALID_FD` on the pool). XML defines no error for resize; noted for completeness | S4 | yes | - |
| 6 | resize: state after a failed remap | pool.rs:215-236: old mapping is unmapped BEFORE the new `mmap`; on failure `ptr = null`, `size = 0`. A client can force the failure with `fcntl(fd, F_ADD_SEALS, F_SEAL_FUTURE_WRITE)` after `create_pool`: a new `PROT_WRITE | MAP_SHARED` mapping then fails with EPERM while the existing one keeps working. Buffers already created and committed stay referenced by the surface; the next import runs `assert!((offset + (height - 1) * stride + width * pixelsize) as usize <= len)` with `len == 0` (backend/renderer/gles/mod.rs:927) and panics the compositor if it runs before the client's objects are torn down | VERIFY (N-06, S3). Test: memfd pool, buffer, attach, commit, seal, resize(+4096), all in one send; run the compositor with a render between dispatch and teardown | S3 | yes | Keep the old mapping when `mmap` fails (map first, then unmap) or mark the pool failed and make `with_data` return `Err`; replace the `assert!` by an error |
| 7 | resize: `oldsize > newsize` | pool.rs:87 | OK | - | - | - |
| 8 | UNPACK_ROW_LENGTH = `stride / pixelsize` truncates when stride is not a multiple of the pixel size | gles/mod.rs:979. The create_buffer check allows any stride >= width*bpp | VERIFY (N-14): garbled rows for odd strides (no memory error: GL reads within `stride*(h-1)+w*px`) | S4 | yes | Reject strides that are not a multiple of bpp in create_buffer, or upload row by row |
| 9 | destroy: "The mmapped memory will be released when all buffers that have been created from this pool are gone." (272-274) | Arc<Pool>; the drop thread unmaps (pool.rs:28-40) | OK | - | - | - |
| 10 | `Pool::new` `fd` of a non-mmappable file / sealed fd | mmap error -> `InvalidFd` | OK | - | - | - |
| 11 | Multi-plane shm formats (Nv12 etc.) | bpp 12/8 = 1 so the size check covers only the Y plane (B-122 notes `bpp: 12`); GLES import rejects these formats (`SUPPORTED_MEM_FORMATS_*`, gles/mod.rs:900-909) with an error, not a kill | OK today; latent if a YUV shm format is advertised | S4 | no | Do not advertise planar formats |

## wp_viewporter / wp_viewport (v1)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| 1 | get_viewport: "If the given wl_surface already has a wp_viewport object associated, the viewport_exists protocol error is raised." (53-55); enum `wp_viewporter.error` | viewporter/mod.rs:138-144 raises it on the WL_SURFACE (`surface.post_error(wp_viewporter::Error::ViewportExists, ..)`), not on the wp_viewporter. Code 0 on wl_surface is `invalid_scale` | VIOLATED (N-13) | S4 | yes | `_resource.post_error(..)` |
| 2 | set_source: all four -1.0 unsets; "Any other set of values where width or height are zero or negative, or x or y are negative, raise the bad_value" (146-149) | mod.rs:216-249 | OK | - | - | - |
| 3 | set_destination: -1,-1 unsets; zero/negative otherwise bad_value (165-168) | mod.rs:251-289. `to_logical(client_scale).to_i32_round()` can make the destination 0 when `client_scale > 1` and dst is 1 (sysdeck extension) | OK; S4 latent for the sysdeck client_scale (spec: "size is always at least 1x1") | S4 | yes | `.max(1)` after the conversion |
| 4 | "If src_width or src_height are not integers and destination size is not set, the bad_size protocol error is raised when the surface state is applied." (93-95) | pre-commit hook mod.rs:303-334 checks the pending state at commit time (earlier than "applied", but conservative) | OK | - | - | - |
| 5 | "If src_x or src_y are negative, the bad_value ...; if the source rectangle is partially or completely outside of the non-NULL wl_buffer, then the out_of_buffer ... when the surface state is applied. A NULL wl_buffer does not raise." (107-111) | `ensure_viewport_valid` mod.rs:340-373 is called only from `SurfaceView::from_states` (utils/wayland.rs:487), i.e. when a buffer exists, with the size after transform and scale; error is posted but the return value is ignored | KNOWN: B-012 (view uses the invalid source for that frame). Note the check only runs if the compositor calls `on_commit_buffer_handler` | S4 | yes | Use the result: skip the surface or clamp |
| 6 | "If the wl_surface associated with the wp_viewport is destroyed, all wp_viewport requests except 'destroy' raise the protocol error no_surface." (113-115) | mod.rs:233-236, 268-271 (via `Weak::upgrade`); destroy silently OK mod.rs:202 | OK | - | - | - |
| 7 | "If the wp_viewport object is destroyed, the crop and scale state is removed from the wl_surface. The change will be applied on the next wl_surface.commit." (117-119) | mod.rs:201-215 clears the marker and resets pending | OK | - | - | - |
| 8 | Destination size up to i32::MAX | `ViewportCachedState.dst` goes into `SurfaceView.dst` and rectangle math in render/damage | KNOWN-class B-134 (overflow of `loc + size`); VERIFY with dst = (i32::MAX, i32::MAX) | S4 | yes | Clamp dst to a sane maximum (e.g. 2^20) |
| 9 | Panics: `.unwrap()` on marker (mod.rs:206-209, 164-167) | marker is inserted in get_viewport | OK | - | - | - |
| 10 | Version gating | `create_global(1, ..)` | OK | - | - | - |

## wp_fractional_scale_v1 (v1)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| 1 | get_fractional_scale: "If the given wl_surface already has a wp_fractional_scale_v1 object associated, the fractional_scale_exists protocol error is raised." | fractional_scale/mod.rs:151-157 posts it on the WL_SURFACE (`surface.post_error`), not on the manager. Code 0 collides with wl_surface.invalid_scale | VIOLATED (N-13) | S4 | yes | `_resource.post_error(..)` |
| 2 | "The sent scale is the numerator of a fraction with a denominator of 120." | mod.rs:166, 240: `round(scale * 120.0) as u32` (saturating cast; 0/NaN/negative give 0) | OK; no check that scale > 0 and finite | S4 | no (compositor caller) | `debug_assert!(scale.is_finite() && scale > 0.0)` |
| 3 | destroy: "preferred_scale events will no longer be sent" | mod.rs:196-205 takes the object out of the surface state | OK | - | - | - |
| 4 | Destroy after the surface is gone | `Weak::upgrade` fails -> nothing | OK | - | - | - |
| 5 | Initial preferred_scale on creation | mod.rs:164-168 sends the pre-set scale if any; otherwise the compositor must call `set_preferred_scale` from `new_fractional_scale` | VERIFY in sysdeck-wm (client gets no scale until then) | - | - | - |
| 6 | Version gating, `_ => unreachable!()` | `create_global(1, ..)`; interface has only `destroy` / `get_fractional_scale` | OK | - | - | - |
| 7 | Doc: "wl_surface buffer scale should remain set to 1" with wp_viewport | Not enforced; no rule says it must error | OK | - | - | - |

## wp_single_pixel_buffer_manager_v1 (v1)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| 1 | create_u32_rgba_buffer: 1x1 buffer, values 0..UINT32_MAX, pre-multiplied (single-pixel-buffer-v1.xml create_u32_rgba_buffer) | single_pixel_buffer/handlers.rs:44-52 inits with the four u32; `rgba8888()` divides by `u32::MAX / 255` (no overflow, max 255) (mod.rs:105-114) | OK. No rule exists for r,g,b > a (not premultiplied-valid); renderer clamps? not read | - | - | - |
| 2 | Unknown request opcode | handlers.rs:54 `_ => todo!()` | KNOWN: B-126 (cannot happen, opcodes validated) | S4 | no | - |
| 3 | wl_buffer destroy semantics | handlers.rs:74 calls `buffer_destroyed` from the request only | see wl_buffer row 1 (N-12) | S4 | yes | - |
| 4 | "Compositors supporting this protocol extension should also support the viewporter" | Both in the lib; whether sysdeck-wm creates both not checked | VERIFY in sysdeck-wm | - | - | - |
| 5 | Buffer size 1x1 with buffer_scale 2 | surface 0x0 (wl_surface row 1) | MISSING invalid_size | S3 | yes | - |

## wp_alpha_modifier_v1 (v1)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| 1 | get_surface: "If there is already such an object associated with the wl_surface, the already_constructed error will be raised." | alpha_modifier/dispatch.rs ~46-76: error posted on the MANAGER (correct object); `already_taken` flag per surface | OK | - | - | - |
| 2 | set_multiplier: double-buffered; default factor UINT32_MAX | dispatch.rs ~98-112 writes pending; `Option<u32>`, None = default; cached state persistent across commits | OK | - | - | - |
| 3 | surface object: "Once the wl_surface is destroyed, all request on this object will raise the no_surface error." | dispatch.rs ~100-107 (`set_multiplier`) and ~116-124 (`destroy`) post `NoSurface` | OK (destroy also raises: follows "all request") | - | - | - |
| 4 | destroy: "equivalent to set_multiplier with a value of UINT32_MAX, with the same double-buffered semantics" | dispatch.rs ~125-140: pending = None, flag `is_resource_attached = false` immediately | OK | - | - | - |
| 5 | Version gating `create_global(1, ..)`; `unreachable!` only for absent requests | mod.rs:169 | OK | - | - | - |

## wp_content_type_v1 (v1)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| 1 | get_surface_content_type: "already_constructed" for a second object | content_type/dispatch.rs ~45-70 posts on the manager | OK | - | - | - |
| 2 | set_content_type: double-buffered; unknown enum | dispatch.rs ~88-102: unknown value ignored (XML defines no error) | OK | - | - | - |
| 3 | "When the associated surface gets destroyed, this object becomes inert and the client should destroy it." | `wl_surface()` None -> silently return (set and destroy) | OK | - | - | - |
| 4 | destroy: "Switch back to ... none ... including double buffering semantics" | pending = None-type | OK | - | - | - |
| 5 | Version | `create_global(1, ..)` mod.rs:161 | OK | - | - | - |

## wp_commit_timing_manager_v1 / wp_commit_timer_v1 (v1)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| 1 | get_timer: "Only one commit timer can be created for a surface, or a commit_timer_exists protocol error will be generated." | commit_timing/mod.rs:205-211 posts it on the WL_SURFACE, not on the manager; code 0 = wl_surface.invalid_scale | VIOLATED (N-13) | S4 | yes | `_resource.post_error(..)` |
| 2 | set_timestamp: "An invalid_timestamp error will be generated for invalid tv_nsec." | mod.rs:287-292 never checks `tv_nsec` (>= 1_000_000_000); `tv_sec` is built as `u64`, cast to `i64` | KNOWN: B-011, S-009 (note: the value reaches `utils/clock.rs` `debug_assert!(tv_nsec < NANOS_PER_SEC)` / `!tv_sec.is_negative()` at clock.rs:183-188, so debug builds can panic when the compositor subtracts it from now) | S4 | yes | Post `InvalidTimestamp` for `tv_nsec >= 1e9`; reject `tv_sec > i64::MAX` |
| 3 | set_timestamp: "If a timestamp already exists on the surface, a timestamp_exists error is generated." | mod.rs:294-313: checks `timestamp.is_some()` (pending; consumed by the pre-commit hook in managed mode) | OK (unmanaged mode: the compositor must `take()` it, documented at mod.rs:60-80) | - | - | - |
| 4 | "Requesting set_timestamp after the commit_timer object's surface is destroyed will generate a surface_destroyed error." | mod.rs:279-285 | OK | - | - | - |
| 5 | destroy: "Existing timing constraints are not affected by the destruction." | mod.rs:315-326 clears only the marker; timestamp stays | OK | - | - | - |
| 6 | "a content update should be presented as closely as possible to, but not before, a specified time"; "content updates are applied in the order they are received" | Managed mode registers a `Barrier` blocker at pre-commit (mod.rs:215-233); queue per client keeps order (transaction.rs) | OK | - | - | - |
| 7 | (resource) far-future timestamps | Blocker waits until the compositor calls `signal_until`; later commits on the same surface queue behind it (B-143: unbounded queue, quadratic `take_ready`) | KNOWN: B-143. VERIFY that sysdeck-wm calls `signal_until` for every surface including hidden ones and drops the barrier on surface destroy | S3 | yes | - |
| 8 | Version / `unreachable!` | `create_global(1, ..)` mod.rs:141 | OK | - | - | - |

## wp_fifo_manager_v1 / wp_fifo_v1 (v1)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| 1 | get_fifo: "Only one such object may exist for a surface and attempting to create more than one will result in an already_exists protocol error." | fifo/mod.rs:202-208 posts it on the WL_SURFACE (code 0 = wl_surface.invalid_scale) instead of the manager | VIOLATED (N-13) | S4 | yes | `_resource.post_error(..)` |
| 2 | set_barrier / wait_barrier: double-buffered; surface_destroyed after the surface is gone | mod.rs:303-330 `FifoCachedState` (taken at commit via `mem::take`), errors on the fifo object | OK | - | - | - |
| 3 | "The constraint must be ignored if the surface is a subsurface in synchronized mode." (wait_barrier) | mod.rs:257 `is_sync_subsurface(surface)` skips the blocker | OK | - | - | - |
| 4 | "The condition is cleared immediately after the following latching deadline ... The compositor may clear the condition early" (set_barrier); "If the surface is not being updated by the compositor (off-screen, occluded) the compositor may ignore the constraint" | Barrier is cleared only by the compositor (`FifoBarrierCachedState.current().barrier.take().signal()`, documented mod.rs:48-60) | VERIFY in sysdeck-wm: a hidden, minimised or other-workspace surface that never gets presented never signals, so its next commit stays blocked and its transaction queue grows (B-143). Test: client with set_barrier+wait_barrier loop on an unmapped window | S2 | yes | Signal barriers of non-rendered surfaces on every frame tick |
| 5 | destroy: "Surface state changes previously made by this protocol are unaffected by this object's destruction." | mod.rs:331-341 clears the marker only | OK | - | - | - |
| 6 | Barrier merging | `FifoBarrierCachedState::merge_into` (mod.rs:383-395) signals the replaced barrier | OK | - | - | - |
| 7 | Version | `create_global(1, ..)` mod.rs:138 | OK | - | - | - |

## wp_presentation / wp_presentation_feedback (global v2)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| 1 | clock_id: "The compositor sends this event when the client binds"; "The presentation clock does not change" (96-98) | presentation/mod.rs:137-138 sends it at bind; id fixed in `PresentationData` | OK | - | - | - |
| 2 | feedback: "Request presentation feedback for the current content submission on the given surface" | mod.rs:156-167 adds to the pending cached state; commit takes it | OK | - | - | - |
| 3 | "the user did not see the content update because it was superseded or its surface destroyed, and the content update is discarded" (132-135) | `merge_into` discards replaced callbacks (mod.rs:323-338), `Drop` of the cached state discards (340-348), `presented` on a dead surface discards (245-251) | OK | - | - | - |
| 4 | "Once a presentation_feedback object has delivered a 'presented' or 'discarded' event it is automatically destroyed." Every object must end in one of the two | A `PresentationFeedbackCallback` that is taken out of the state (`current().callbacks`) and then dropped without `presented`/`discarded` gets no event ever (the type has no `Drop`) | VERIFY in sysdeck-wm: every caller that takes the Vec must present or discard. Hazard in the API | S4 | yes | `impl Drop for PresentationFeedbackCallback` sending `discarded` unless consumed |
| 5 | sync_output: "sent for each bound instance that matches the synchronized output ... only sent prior to the presented event" (147-150) | mod.rs:260-262 loops `client_outputs` then `presented` | OK | - | - | - |
| 6 | presented: tv_nsec in [0, 999999999]; 64-bit sec split; seq split; refresh v2 rules "For version 2 and later ... fastest rate ... For version 1 ... zero" (227-232) | mod.rs:267-282: `Refresh::Variable` honoured only if feedback version >= 2; `subsec_nanos` <= 999999999; `refresh.as_nanos() as u32` truncates above 4.29 s | OK | - | - | - |
| 7 | flags: kind bitfield, invalid_flag error exists in wp_presentation.error | `flags` is a typed enum from the compositor; the XML error codes (invalid_timestamp, invalid_flag) are never raised | OK (no request carries these) | - | - | - |
| 8 | (resource) number of pending feedback objects per surface | Unbounded `Vec` before commit; superseded ones are discarded at merge | S4 | S4 | yes | Cap per commit |
| 9 | Version gating | `create_global(2, ..)` mod.rs:108 | OK | - | - | - |

---------------------------------------------------------------------------------------------------------------------

## New findings, ranked (not in LISTADO-BUGS)

| ID | Sev | Where | What | Status |
|---|---|---|---|---|
| N-01 | S2 | compositor/handlers.rs:412-432, utils/wayland.rs:219-258, mod.rs:296-308 | `wl_region` has no rectangle cap. Each `set_*_region` and each commit clones the whole list; each new buffer commit rebuilds the opaque regions with an O(n^2) fold; `contains` is O(n) per hit-test. A client with ~100k `add` rects stalls the compositor (same class as B-004, which was fixed only for damage) | Open |
| N-02 | S3 | wl_surface.attach / set_buffer_scale | `invalid_size` (buffer size not a multiple of the scale) is never raised; result is a 0-sized or truncated surface (single-pixel buffer 1x1 with scale 2 gives 0x0). Do not apply the check when a viewport destination is set | Open |
| N-03 | S3 | wl_surface.destroy | `defunct_role_object` never raised for any role (subsurface, xdg, layer, cursor, drag icon) | Open |
| N-04 | S1 (Verify) | tree.rs:338-351 `is_ancestor`; handlers.rs:564-580 `is_effectively_sync`; tree.rs:258-279; tree.rs:493-537 | Client-built subsurface chains of tens of thousands recurse without a bound: stack overflow in the main thread. Test: 200k-deep chain, then one more `get_subsurface` | Verify |
| N-05 | S3 | handlers.rs:80, 371 | `CompositorState.surfaces` is write-only and `retain` per destroy is O(n): a client that creates and destroys 100k surfaces costs about 5e9 comparisons | Open |
| N-06 | S3 (Verify) | shm/pool.rs:215-236, backend/renderer/gles/mod.rs:927 | After a failed `resize` remap (client can force it with `F_SEAL_FUTURE_WRITE`) the pool has `ptr = null, size = 0` and an in-flight buffer import hits `assert!(.. <= len)`: compositor panic if a render runs before the client is torn down | Verify |
| N-07 | S3 | handlers.rs:610-625, tree.rs:425 | `place_above` / `place_below` on a subsurface whose parent was destroyed posts `bad_surface`; spec says the sub-surface is merely unmapped | Open |
| N-08 | S3/S4 | handlers.rs:597-609, tree.rs:419-453, 383 | Subsurface position, stacking and creation are double-buffered "on the parent" in the spec; here position follows the child's commit (desync child ignores a parent-only commit), stacking and adding are immediate | Open (design deviation) |
| N-09 | S3 | handlers.rs:634-641 | `set_desync` does not release the child's queued sync CUs (spec text in `wl_surface.commit`: they become DCUs). The child's cached states stay until its next commit | Open |
| N-10 | S4 (Verify) | tree.rs:301-303 | A desync parent's commit commits and applies the pending (uncommitted) attach state of a sync child | Verify |
| N-11 | S4 (Verify) | handlers.rs:~126 | `buffer_delta` overwritten with `None` when a later cached state without offset is merged over an earlier state with buffer+offset | Verify |
| N-12 | S4 | single_pixel_buffer/handlers.rs:74 | `buffer_destroyed` only on the destroy request; never on client disconnect (shm calls it from `destroyed`) | Open |
| N-13 | S4 | viewporter/mod.rs:139, fractional_scale/mod.rs:152, commit_timing/mod.rs:206, fifo/mod.rs:203 | The "already exists" protocol error is posted on the `wl_surface` instead of the manager; code 0 reads as `wl_surface.invalid_scale`. (alpha_modifier and content_type post on the manager, correctly) | Open |
| N-14 | S4 (Verify) | shm/handlers.rs:121-150, gles/mod.rs:979 | Stride that is not a multiple of the pixel size is accepted and uploaded with a truncated row length | Verify |
| N-15 | S4 | shm/handlers.rs:121-190 | Unknown / unmapped format returns `invalid_stride` instead of `invalid_format` | Open |
| N-16 | S4 | tree.rs:149-155 | Buffers in cached (committed, unapplied) states are not released when the surface is destroyed | Open |
| N-17 | S4 (Verify) | desktop/wayland/utils.rs:237-279, handlers.rs:139 | Frame callbacks of surfaces with no buffer accumulate without bound | Verify |
| N-18 | S4 | presentation/mod.rs:195 | `PresentationFeedbackCallback` has no `Drop`: a taken-and-dropped callback never gets `presented` or `discarded` | Verify callers |

KNOWN items touched: B-004, B-010, B-011, B-012, B-122, B-126, B-134, B-143, S-006, S-009, S-012, S-013.

## Counts (rows by verdict, my own tables)

- wl_compositor 4: OK 3, VIOLATED 1 (resource).
- wl_surface 32: OK 18, MISSING 4 (rows 1/16/22/27), VIOLATED 1 (row 4), VERIFY 5 (12, 18, 23, 24 latent, 32), KNOWN 3 (8, 9, 20), plus 1 latent.
- wl_region 4: OK 3, MISSING 1.
- wl_callback 1: OK.
- wl_subcompositor 6: OK 3, KNOWN 2, VIOLATED 1.
- wl_subsurface 13: OK 7, VIOLATED 3 (4, 5, 7), VERIFY 3 (9, 10, 13).
- wl_buffer 3: OK 1, VIOLATED 1, VERIFY 1.
- wl_shm 9: all OK.
- wl_shm_pool 11: OK 6, VIOLATED 1 (row 2), VERIFY 2 (6, 8), OK-ish 1, latent 1.
- viewporter 10: OK 6, VIOLATED 1, KNOWN 2, VERIFY 1.
- fractional_scale 7: OK 5, VIOLATED 1, VERIFY 1.
- single_pixel 5: OK 1, KNOWN 1, VERIFY 1, MISSING 1, N-12 1.
- alpha_modifier 5: all OK.
- content_type 5: all OK.
- commit_timing 8: OK 5, VIOLATED 1, KNOWN 2.
- fifo 7: OK 5, VIOLATED 1, VERIFY 1.
- presentation 9: OK 7, VERIFY 1, S4 1.

Totals: 18 new findings (N-01..N-18): 1 S1-Verify, 1 S2 (+1 S2 Verify in fifo row 4), 7 S3, 9 S4.

## Rules not checked, and why

1. Where `wl_buffer.release` is sent for shm and dmabuf after render (backend/renderer paths): outside the assigned folders; only `merge_into` and `cleanup` were read.
2. Consumers of `buffer_delta` (wl_surface.offset semantics per role, sub-surface ignoring offset): spread over desktop/, shell/xdg, cursor handling; not read.
3. Sysdeck-wm usage: whether it calls `signal_until`, signals fifo barriers for hidden surfaces, presents/discards every taken presentation callback, calls `send_surface_state`, creates a viewporter next to single-pixel-buffer, counts shm pools/buffers. The library does not decide these; they need a read of sysdeck-wm.
4. wl_surface.enter/leave call sites (desktop/space/wayland/mod.rs, desktop/wayland/layer.rs) only skimmed through the `Output::enter/leave` implementation; ordering against `wl_output` bind is OK in the library.
5. dmabuf wl_buffer creation and `linux-explicit-sync` (outside the assignment).
6. Real SIGBUS behaviour (N-06, truncated file during an import) needs a runtime test: cannot be decided by reading.
7. The exact stack depth at which N-04 overflows needs a test (main-thread stack size of sysdeck-wm is not known here).
8. Whether `wayland-server` rejects a request on a destroyed-but-not-yet-deleted object id before dispatch (assumed yes: wayland-backend answers with a protocol error), so no handler sees dead objects.
9. wl_data/xdg roles that must raise `defunct_role_object` themselves (N-03): only the central place was checked.
