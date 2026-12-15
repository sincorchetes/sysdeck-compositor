# proto-B: seat and input protocols audit (sysdeck-compositor)

Scope: wl_seat, wl_pointer, wl_keyboard, wl_touch, relative-pointer-v1, pointer-constraints-v1, pointer-gestures-v1 (v3), cursor-shape-v1 (v2), keyboard-shortcuts-inhibit-v1, idle-inhibit-v1, ext-idle-notify-v1 (v2).
Core XML: wayland-server-0.31.14/wayland.xml (wl_seat 2004, wl_pointer 2138, wl_keyboard 2573, wl_touch 2754; all are version 11 in the XML, the global is advertised at 10: seat/mod.rs:188).
Paths below are relative to src/ (`ws` = wayland/seat). New findings carry IDs N-001..N-021 (listed at the end). "known: ID" = already in LISTADO-BUGS.md.

Facts about the backend used in several verdicts (checked in the cargo registry):
- Events are sent with `let _ = self.send_event(..)` (wayland-scanner server_gen.rs:267) and `send_event` does NOT compare the event `since` with the object version (wayland-backend rs/server_impl/client.rs:121-160). So a handler that forgets `version() >= N` really puts a too-new event on the wire.
- `Resource::data()` reads the Arc stored in the resource handle (server_gen.rs:139-141), so it does not return None for a dead resource.

Severity: S1 client crash, S2 broken real use, S3 needs specific sequence or unenforced spec rule, S4 latent. "Client" = reachable by a client request sequence.

---------------------------------------------------------------------------------------------------

## wl_seat (wayland.xml 2004-2136)

| # | XML rule | code | verdict | sev | client | fix |
|---|---|---|---|---|---|---|
| 1 | `missing_capability` "get_pointer ... on a seat that has never had the pointer capability" (2066-2070), same for keyboard 2080-2084, touch 2094-2098 | ws/mod.rs:271-274, 300-303, 332-335 test `sent_capabilities` (initialised from caps at bind, OR-ed in `send_all_caps` mod.rs:151) | OK | - | yes | - |
| 2 | "only takes effect if the seat has the capability, or has had it in the past" | ws/mod.rs:276-296 inert objects when handle gone (pointer, touch: no events; keyboard: only `repeat_info(0,0)` at 327, no keymap) | OK | - | yes | - |
| 3 | Error codes: only `missing_capability` defined | only that code is raised | OK | - | - | - |
| 4 | `capabilities` "sent on binding ... or whenever a seat gains or loses" (2031-2034) | bind ws/mod.rs:409; `send_all_caps` from `add_*`/`remove_*` input/mod.rs:466-498, 600-658, 695-740. Replacing a device sends caps twice (without, then with), so v5+ objects created before the add are not revived | OK | - | - | - |
| 5 | "wl_pointer objects of version 5 or later must not send events if created before the most recent event notifying ... added pointer capability" (2051-2053) | old objects keep `Weak<PointerRc>` of the old handle (ws/mod.rs:282-290); events go through the new handle's `known_pointers` only. If the compositor still holds a clone of the OLD handle and keeps feeding it, the old objects do get events | OK (library) / VERIFY (compositor keeps old handle) | S4 | no | test: add_pointer twice, send motion through the old handle |
| 6 | `name` "sent after binding ... should be sent before announcing capabilities", only once, v>=2 (2117-2119) | ws/mod.rs:405-409 name (version>=2) then capabilities | OK | - | - | - |
| 7 | `release` destructor since 5 | ws/mod.rs:359 (empty arm, destructor handled by backend), `destroyed` removes from `known_seats` ws/mod.rs:366-372 | OK | - | yes | - |
| 8 | Version: XML says 11 (adds `wl_pointer.warp`) | global created at 10 (ws/mod.rs:188); no v11 event is ever sent | OK (note: `warp` not implemented, N-020) | S4 | - | - |
| 9 | new_id in get_pointer/get_keyboard/get_touch | each path either `data_init.init` or `post_error` before return (ws/mod.rs:271-274 etc.) | OK | - | yes | - |
| 10 | `Seat::from_resource(..).unwrap()` on a stale wl_seat in other modules | keyboard_shortcuts_inhibit/dispatch.rs:77 | known: B-139, B-111 | S4 | latent | - |

## wl_pointer (wayland.xml 2138-2571)

| # | XML rule | code | verdict | sev | client | fix |
|---|---|---|---|---|---|---|
| 1 | `error.role` "given wl_surface has another role" (2151); set_cursor "If the surface already has another role, it raises a protocol error" (2158-2159) | ws/pointer.rs:449-453 `give_role` fails and role != cursor_image -> `post_error(Role)`; only that code | OK | - | yes | - |
| 2 | set_cursor "The serial parameter must match the latest wl_pointer.enter serial number sent to the client. Otherwise the request will be ignored." (2186-2188) | `allow_setting_cursor` ws/pointer.rs:578-614: `last_enter == serial` and focus same client. Extra: any serial accepted while a pointer grab whose start focus is the same client is active (578-590) | OK for the serial rule; the grab path is a deliberate relaxation | S4 | yes | - |
| 3 | "The cursor actually changes only if the pointer focus ... is one of the requesting client's surfaces or the surface parameter is the current pointer surface" (2161-2163) | first clause enforced (ws/pointer.rs:604-613). Second clause (non-focused client updating the hotspot of the surface that is already the cursor) is refused. Stricter than the spec, which says "only if" | OK | - | - | - |
| 4 | Role is given only to a request that is honoured; role error vs serial check order | ws/pointer.rs:442 serial check returns BEFORE the role check at 449. A stale-serial request with a surface of another role raises no error | VERIFY (spec text gives no order; weston checks serial first) | S4 | yes | - |
| 5 | set_cursor `surface == NULL` hides (2165) | ws/pointer.rs:480-484 `Hidden` | OK | - | - | - |
| 6 | "On wl_surface.offset requests to the pointer surface, hotspot_x and hotspot_y are decremented by the x and y ... applied by wl_surface.commit" (2173-2176) | hotspot stored once at set_cursor (ws/pointer.rs:466-477). wl_surface.offset only records `buffer_delta` (compositor/handlers.rs:340-347); nothing in the library or in sysdeck-wm (no `buffer_delta` use) adjusts `CursorImageAttributes.hotspot` | MISSING (N-009) | S4 | yes | in a post-commit hook of cursor-role surfaces: `hotspot -= buffer_delta` |
| 7 | "The hotspot can also be updated by passing the currently set pointer surface to this request" (2178-2180) | role re-use tolerated ws/pointer.rs:449-450; hotspot overwritten 471-477 | OK | - | yes | - |
| 8 | "input region is ignored for ... cursor. When the use as a cursor ends, the wl_surface is unmapped" (2182-2184) | no unmap when replaced; left to the compositor render path | VERIFY (compositor side) | S4 | no | check wm stops drawing a surface replaced by set_cursor(NULL)/other |
| 9 | `enter`: "serial" is later compared by set_cursor | `last_enter` set in `WlPointerHandle::enter` ws/pointer.rs:96-107 | OK | - | - | - |
| 10 | `leave`: "sent before the enter notification for the new focus" (2217-2218) | `PointerTarget::replace` default input/pointer/mod.rs:135-145 leave -> cursor reset -> enter; focus None path input/pointer/mod.rs:844-847 | OK | - | - | - |
| 11 | late-created wl_pointer gets `enter` at once, then frame | ws/pointer.rs:71-93 (enter + frame when v>=5). `self.last_enter.lock().unwrap().unwrap()` at :83 panics if the stored focus never went through `WlSurface::enter` (custom PointerFocus that does not delegate, or focus set by a future code path) | VERIFY, latent (N-014) | S4 | no | `let Some(serial) = ..else{return}` |
| 12 | `motion` only for the focused surface, after `enter` | ws/pointer.rs:118-129; DefaultGrab/ClickGrab input/pointer/grab.rs:213-221, 360-375 | OK | - | - | - |
| 13 | `button` "location of the click is given by the last motion, warp or enter" (2248-2249); serial/time passthrough | ws/pointer.rs:131-141 | OK | - | - | - |
| 14 | `frame` (v5) "sent for every logical event group"; "enter and leave ... are also grouped by a frame" (2334-2343) | `leave` sends its own frame (ws/pointer.rs:110-117); `enter` sends none, `motion`/`button`/`axis` send none: the compositor must call `PointerHandle::frame`. sysdeck-wm does (input.rs:213,244,311, pointer.rs:81,91, gestures.rs:133, lock.rs:149). Because leave is framed alone, the leave+enter pair is split over two frames (allowed: "a client must not rely on ...") | OK (compositor duty documented nowhere in the library) | S4 | no | doc the contract on `PointerTarget::enter` |
| 15 | frame/axis_source/axis_stop/discrete/value120/relative_direction events exist only since 5/5/5/5(dep 8)/8/9 | every one is under `ptr.version() >= N` (ws/pointer.rs:147-207, 217-236, 245-249). WheelTilt (since 6) mapped to Wheel below v6 (155-158) | OK | - | - | - |
| 16 | axis_source "Only one wl_pointer.axis_source event is permitted per frame" (2400) | one `AxisFrame` -> one `axis_source` (ws/pointer.rs:150-161). If the compositor calls `axis()` twice without `frame()` there are two. Library cannot know | OK (library) | S4 | no | - |
| 17 | axis_discrete "each axis_discrete event is always followed by exactly one axis event with the same axis number within the same frame" (2441-2443); "must not contain more than one axis_discrete per axis" (2446) | axis event is sent when `axis.0/1 != 0.0` (ws/pointer.rs:215-241), discrete when accumulator crosses 120 (172-188). A frame with v120 != 0 but `axis == 0.0` would send discrete with no axis | VERIFY (needs backend that emits v120 without a value; libinput always gives both) | S4 | no | send axis whenever a discrete is sent |
| 18 | axis_discrete accumulation for v5..v7 | accumulator `V120UserData` is stored per SURFACE (ws/pointer.rs:172-188) but updated inside `for_each_focused_pointer`, i.e. once per `wl_pointer` object of the client: a client with two wl_pointer objects of v<8 accumulates every wheel event twice and the second object sees a different remainder (N-002) | VIOLATED | S4 | yes (second get_pointer) | accumulate once per event before the pointer loop, or store the accumulator per wl_pointer |
| 19 | axis_value120 "must not be zero" (2479) | guarded `x != 0`, `y != 0` (ws/pointer.rs:165-170) | OK | - | - | - |
| 20 | axis_stop v5: only meaningful for finger source; "Any axis events ... after this event ... new axis motion" | `details.stop` sent for either axis (ws/pointer.rs:193-206), accumulator reset | OK | - | - | - |
| 21 | axis_relative_direction "each ... always followed by exactly one axis event with the same axis number" (2532-2534) | sent only immediately before a non-zero `axis` of that axis (ws/pointer.rs:217-241), v>=9 | OK | - | - | - |
| 22 | axis `value` "in a coordinate space identical to those of motion events" (2280-2282) | scaled by client_scale (ws/pointer.rs:226, 238), same as motion | OK | - | - | - |
| 23 | `release` destructor v3; `destroyed` hook | ws/pointer.rs:494-511 | OK | - | yes | - |
| 24 | `warp` (v11) | not implemented, global is v10 | OK (N-020 info) | S4 | - | - |
| 25 | Pointer focus on a destroyed surface | `leave` for a dead surface goes through `send_event`, which returns InvalidId and is ignored (server_gen.rs:267); no unwrap | OK | - | yes | - |
| 26 | Internal lock: pointer `inner` mutex held while user callbacks run | `PointerHandle::motion` -> `inner.lock().motion()` (input/pointer/mod.rs:597) -> `focus.leave` -> `data.remove_constraint(PointerLeave)` and `data.cursor_image(..)` (ws/pointer.rs:279-300; mod.rs:843-846, 143) all run with `PointerRc.inner` locked; a handler that calls `PointerHandle::current_location/current_focus/set_location` deadlocks. sysdeck-wm's `remove_constraint` is the default no-op, `cursor_image` does not touch the handle, so no deadlock today (N-015; same family as B-061 for the keyboard) | VERIFY, latent | S3 | no | test: handler of `remove_constraint` calling `pointer.current_location()` |

## wl_keyboard (wayland.xml 2573-2752)

| # | XML rule | code | verdict | sev | client | fix |
|---|---|---|---|---|---|---|
| 1 | keymap "fd ... memory-mapped read-only"; v>=7 "must be mapped MAP_PRIVATE" (2602-2607); `size` includes the NUL ("null-terminated string", 2597) | `KeymapFile::with_fd` input/keyboard/keymap_file.rs:50-71: sealed memfd only for version>=7, otherwise a tempfile in XDG_RUNTIME_DIR with a trailing NUL, size `len+1` | OK | - | yes | - |
| 2 | keymap must arrive before the first key | `new_kbd` ws/keyboard.rs:63-64 sends it first; when the send fails the function returns at :71 without registering the keyboard and without `repeat_info` (the client object stays alive but deaf) (N-017) | VIOLATED only under fd/tempfile failure | S4 | no | on error still register, or post `implementation` error |
| 3 | `repeat_info` "sent as soon as the wl_keyboard object has been created, and is guaranteed to be received before any key press" (2736-2738); v>=4 | ws/keyboard.rs:75-77 and inert path ws/mod.rs:326-328, both `version() >= 4` | OK | - | - | - |
| 4 | repeat_info "Negative values for either rate or delay are illegal" (2740) | `add_keyboard` input/mod.rs:600-640 and `change_repeat_info` input/keyboard/mod.rs:1550-1555 store the i32 as given and send it (N-008) | MISSING (compositor API) | S4 | no | clamp to >= 0 |
| 5 | repeat_info "rate of zero disables repeating"; key `repeated` state (v10) "may be sent when a repeat_info with rate 0 has been received" (2690-2693) | `advertised_repeat_rate` input/keyboard/mod.rs:327-333 gives 0 only to v>=10 when `compositor_side_repeat`; `key_repeat` only for `kbd.version() >= 10` (ws/keyboard.rs:318-328); `set_compositor_side_repeat` re-sends `repeat_info` to all (1564-1571) | OK | - | - | - |
| 6 | enter "must send wl_keyboard.modifiers after this event" (2619-2620) | `KeyboardTarget::replace` default (input/keyboard/mod.rs:68-80) and `set_focus` None->Some (1909-1916) send modifiers after enter; late `new_kbd` ws/keyboard.rs:78-91 also | OK | - | - | - |
| 7 | enter "must not be sent if the wl_keyboard already had an active surface" (2624-2625); leave "must not be sent if the active surface was not equal to the surface argument" (2644-2646) | replace = leave(old) then enter(new) (mod.rs:77-78). Focus destroyed: destruction hook sends `leave` (ws/keyboard.rs:218-232) and removes itself on a normal leave (268-275); a second leave on the dead surface is dropped by the backend | OK | - | yes | - |
| 8 | Same-focus re-set | `set_focus` replaces the stored `(focus, serial)` with the new serial even when focus is unchanged (input/keyboard/mod.rs:1896-1899): a wl_keyboard bound afterwards receives `enter` with a serial that no existing keyboard got (ws/keyboard.rs:78-83) (N-016) | VIOLATED (minor) | S4 | yes | do not touch the stored serial in the "unchanged" arm |
| 9 | enter `keys` = "keys currently logically down" (2622-2626) | live path uses `forwarded_pressed_keys` (input/keyboard/mod.rs:408-419); late-bound keyboard uses physical `pressed_keys` (ws/keyboard.rs:81) | known: B-068 | S4 | yes | use forwarded keys |
| 10 | key "must not be sent if state is pressed (resp. released) and the key was already logically down (resp. was not)" (2684-2688) | press de-duplication per source `key_input` input/keyboard/mod.rs:340-370. Release: `forward` removes from the sets but `KeyboardInnerHandle::input` (1846-1850, 1841) sends the release to the focus whatever the sets say. `release_source` (1202-1216) forwards a release for EVERY key a departing virtual keyboard held, including keys whose press was swallowed by a compositor shortcut filter (N-006). Normal path relies on the compositor filter intercepting the matching release (N-007) | MISSING (not enforced by the library) | S3 | yes via virtual-keyboard destroy (trusted clients only), otherwise compositor discipline | in `forward`: only send a release if the key is in `forwarded_pressed_keys` before removal |
| 11 | key "must not be sent if the wl_keyboard did not have an active surface" (2683-2684) | `KeyboardInnerHandle::input` returns when `inner.focus` is None (1824-1827) | OK | - | - | - |
| 12 | key "If this event produces a change in modifiers, the resulting modifiers event must be sent after this event" (2678-2679) | key then `modifiers` (1841-1844) | OK | - | - | - |
| 13 | key `repeated` "may only enter the repeated state after pressed and before released" (2660-2662) | `input_repeat` checks `delivered_pressed_keys` (1936-1939) and `pressed_keys` (1383) | OK | - | - | - |
| 14 | modifiers "serial", group = layout_effective | ws/keyboard.rs:331-342 | OK (B-062/B-063 known for set_modifier_state/keymap swap) | - | - | - |
| 15 | modifiers sent to clients that are not focused | only to the focus (for_each_focused_kbds) | OK | - | - | - |
| 16 | Keycode arithmetic `raw() - 8` (u32) | ws/keyboard.rs:166, 304, 324. Underflow if a keycode below 8 reaches it (panic in debug, wrap in release). Virtual keyboard adds 8 first; libinput codes are >= 8 after the +8 | VERIFY, latent | S4 | no | `saturating_sub(8)` |
| 17 | `release` destructor v3 | ws/keyboard.rs:127-143 empty request, `destroyed` removes the keyboard | OK | - | yes | - |
| 18 | Hooks that unwrap the keyboard capability on leave/destroy | ws/keyboard.rs:211, 220, 266 | known: B-067 | S4 | latent | - |
| 19 | Modifier state announced at enter includes modifiers held by intercepted keys while `keys` excludes them | `focus_enter_state` (mod.rs:408-419) mixes `forwarded_pressed_keys` with `mods_state` | VERIFY (design) | S4 | yes | decide policy; test: intercept Super press, change focus |
| 20 | keymap/xkb config change replays state | B-063 (known) | known: B-063 | S3 | - | - |
| 21 | `inject_text_keysyms` | B-066 (known) | known: B-066 | S4 | - | - |
| 22 | Lock held while calling user code | B-060, B-061 (known) | known: B-060/B-061 | S3 | - | - |

## wl_touch (wayland.xml 2754-2897)

| # | XML rule | code | verdict | sev | client | fix |
|---|---|---|---|---|---|---|
| 1 | `down`: "unique ID ... ceases to be valid after a touch up" (2769-2771); one down per sequence | `TouchInternal::down` input/touch/mod.rs:598-628 does not check that the slot is already down (a second down on a live slot sends a second `down` with the same id and no `up`) (N-019) | MISSING (backend duty) | S4 | no | ignore down on a slot that has a focus |
| 2 | `up`: "No further events will be sent for this touch point" (2783-2784) | focus taken at up (mod.rs:636), later `motion`/`shape`/`orientation` for the slot find `focus == None` | OK | - | - | - |
| 3 | `frame` "terminates at least one event" (2808) | one frame per logical group, once per client via `last_frame` marker (mod.rs:665-692; ws/touch.rs:178-184) | OK | - | - | - |
| 4 | `cancel` "applies to all touch points currently active on this client's surface"; "No frame event is required" (2817-2824) | `TouchInternal::cancel` input/touch/mod.rs:694-715 sends once per client, drops all foci; `last_down` cleared ws/touch.rs:186-196 | OK | - | - | - |
| 5 | `shape` and `orientation` exist since version 6 (2836, 2869) | `touch.shape(..)` / `touch.orientation(..)` called with no `version() >= 6` test (ws/touch.rs:198-209). The backend does not check, so a wl_touch bound at v1..v5 receives opcodes 6 and 7. A C client compiled with a shorter listener reads past its listener table (N-001) | VIOLATED | S3 | no (input-driven, depends on bound version; hardware with shape reports required) | `if touch.version() >= 6` |
| 6 | shape "major/minor ... specified in surface-local coordinates" (2865-2866) | `event.major/minor` sent unscaled (ws/touch.rs:201), while down/motion apply `client_scale` (ws/touch.rs:121-133, 164-171) (N-011) | VIOLATED for scaled clients (xwayland) | S4 | no | `to_client(client_scale)` on both axes |
| 7 | "A wl_touch.down event is guaranteed to occur before the first wl_touch.shape event for this touch ID" (2849-2851) | `shape`/`orientation` need an existing slot with focus (input/touch/mod.rs:717-740). Late-bound touch: `new_touch` sends down but "TODO: send shape, orientation" (ws/touch.rs:70) | OK / known: S-015 | S4 | - | - |
| 8 | late-created wl_touch | `last_down.lock().unwrap()[slot]` (ws/touch.rs:44) | known: B-069 | S4 | latent | - |
| 9 | All touch points after the first go to the first point's surface | known: B-070 | known: B-070 | S4 | - | - |
| 10 | `release` destructor v3 | ws/touch.rs:224-248 | OK | - | yes | - |
| 11 | Lock order: `new_touch` takes `known_instances` then `inner`; event delivery holds `inner` then takes `known_instances` | ws/touch.rs:31-42 vs 84-97. Single dispatch thread, so no deadlock unless input and Wayland dispatch ever run on different threads | VERIFY | S4 | no | note only |

## zwp_relative_pointer_manager_v1 / zwp_relative_pointer_v1 (relative-pointer-unstable-v1.xml 53-134)

| # | XML rule | code | verdict | sev | client | fix |
|---|---|---|---|---|---|---|
| 1 | manager `destroy` destructor; `get_relative_pointer` new_id + wl_pointer | relative_pointer.rs:209-220 init always happens; registered only when the wl_pointer is not inert (216-218) | OK | - | yes | - |
| 2 | "shares the same focus as wl_pointer objects of the same seat and will only emit events when it has focus" (79-81) | `for_each_focused_pointer` relative_pointer.rs:149-156 same client as the focused surface; the object lives in the `PointerRc` of that seat | OK | - | - | - |
| 3 | relative_motion "same dimension as regular wl_pointer motion events" (93-94) | `delta` is converted `to_client(client_scale)` (relative_pointer.rs:132) but `delta_unaccel` is sent unconverted (133, 143-144) (N-010) | VIOLATED for scaled clients | S4 | yes (xwayland, scale != 1) | scale `delta_unaccel` too |
| 4 | utime hi/lo 64-bit microseconds (121-124) | relative_pointer.rs:135-137 | OK | - | - | - |
| 5 | "can be sent in combination with such events, but also independently" (111-112), keeps flowing while locked | `PointerTarget::relative_motion` independent of grabs/constraints (ws/pointer.rs:309-313) | OK | - | - | - |
| 6 | `destroy` destructor, cleanup | relative_pointer.rs:256-270 retains by id; list holds strong handles | known: B-126 (info) | S4 | - | - |
| 7 | Version 1 | MANAGER_VERSION = 1 (:109) | OK | - | - | - |
| 8 | `pointer.data::<PointerUserData<D>>().unwrap()` on the client's wl_pointer | relative_pointer.rs:210 (also pointer_constraints.rs:500, 527; pointer_gestures.rs:429, 441, 453). A dead wl_pointer is rejected by the backend before dispatch; a live one always carries that data | OK | - | - | - |

## zwp_pointer_constraints_v1, zwp_locked_pointer_v1, zwp_confined_pointer_v1 (pointer-constraints-unstable-v1.xml 49-334)

| # | XML rule | code | verdict | sev | client | fix |
|---|---|---|---|---|---|---|
| 1 | `already_constrained`: "only one lock or confinement may be active across all wl_pointer objects of the same seat ... If a lock or confinement is requested when another is active or requested on the same surface ... error" (59-63, 120-123) | map keyed by `PointerHandle` (= seat pointer, shared by all wl_pointers) in `PointerConstraintData` (pointer_constraints.rs:310-312, 423-459); duplicate -> `post_error(AlreadyConstrained)` at 454; the new object is already `init`ed (501-507) and is dropped without touching the original (covered by test at 823) | OK | - | yes | - |
| 2 | Error is the only code defined (value 1) | only `AlreadyConstrained` used | OK | - | - | - |
| 3 | oneshot "will never reactivate once deactivated"; "defunct" | `deactivate` removes a oneshot entry (pointer_constraints.rs:170-193); a later request on the same surface is accepted (the old object is defunct, id check protects the new one, `with_matching_constraint` 378-392) | OK | - | yes | - |
| 4 | `lifetime` enum values 1 and 2 | unknown value stored as `WEnum::Unknown`, treated as persistent (190, 251-256); the XML defines no error | OK | S4 | yes | - |
| 5 | "If the region is null the surface input region is used" (129, 165-166) | `region: Option<RegionAttributes>` None kept (499, 526) and exposed via `region()` | OK (interpretation left to the compositor) | - | - | - |
| 6 | set_region / set_cursor_position_hint "double-buffered, see wl_surface.commit" (228-229, 241, 298) | pending fields, applied in a post-commit hook (pointer_constraints.rs:258-272, 334-356, registered once at 447-449). The initial region is effective at once (not buffered; correct, it is a request argument) | OK | - | - | - |
| 7 | confined set_region "If active ... pointer ends up outside ... may be warped. If warped, a wl_pointer.motion event will be emitted, but no relative_motion" (300-304) | no warp logic in the library; compositor duty | VERIFY (sysdeck-wm pointer.rs:73-94 clamps by hit-test only, no warp) | S4 | no | - |
| 8 | "Whenever the lock is activated, it is guaranteed that the locked surface will already have received pointer focus and that the pointer will be within the region" (192-194, 272-275) | `PointerConstraintRef::activate()` (pointer_constraints.rs:149-162) checks neither; sysdeck-wm activates when `current_focus == surface` (pointer.rs:123-129) and does not test the region (N-021) | MISSING (library) | S3 | yes (client asks lock with a region the pointer is not in) | check region membership in wm `activate`; or in library doc |
| 9 | "While the lock is active wl_pointer will not emit motion events" (188-189, 137-141) | library does not suppress `wl_pointer.motion`; sysdeck-wm returns early for a locked constraint (pointer.rs:80-83) | OK (by compositor) | - | - | - |
| 10 | "If the surface ... is destroyed and the lock is not yet activated, the object is defunct and must be destroyed" (206-208) | constraint data lives in the surface data map; the object stays valid, `destroyed` -> `with_states(&self.surface)` still works on a dead surface (tree.rs:183-186 + resource keeps its data) and removes nothing | OK | - | yes | - |
| 11 | "unlocked/unconfined" sent on deactivation; pointer leaving the surface deactivates | `PointerTarget::leave` ws/pointer.rs:279-300 deactivates an active constraint and calls `remove_constraint(PointerLeave)`; no event is sent for a non-active one | OK | - | - | - |
| 12 | destroy "the compositor will unlock the pointer" (213-214, 289-290) | `destroyed` -> `remove_constraint` handler `Destroyed(constraint)` (pointer_constraints.rs:461-472, 596-657); no `unlocked` event is due | OK | - | - | - |
| 13 | set_cursor_position_hint "relative to the top left corner of the surface" | stored as given, no scaling by client_scale (pointer_constraints.rs:630-637); compositor converts | VERIFY (scaled clients) | S4 | no | convert `to_logical(client_scale)` |
| 14 | inert wl_pointer (capability removed) | object is `init`ed, constraint not stored (pointer_constraints.rs:508-517) | OK | - | - | - |
| 15 | Handler called with the pointer mutex held (leave path) | see wl_pointer #26 | VERIFY | S3 | no | - |
| 16 | `new_id` on every path | init at 501/528 before any early return | OK | - | - | - |
| 17 | Version 1 | VERSION = 1 (:35) | OK | - | - | - |

## zwp_pointer_gestures_v1, swipe, pinch, hold (pointer-gestures-unstable-v1.xml, version 3)

| # | XML rule | code | verdict | sev | client | fix |
|---|---|---|---|---|---|---|
| 1 | manager: `release` since 2, `get_hold_gesture` since 3; hold object and its events since 3 (68, 77, 245-259) | request gating by the backend; MANAGER_VERSION = 3 (pointer_gestures.rs:131) | OK | - | - | - |
| 2 | `get_*_gesture` new_id | pointer_gestures.rs:428-463 init always; registered only when the wl_pointer is not inert | OK | - | yes | - |
| 3 | "A gesture consists of begin, update (optional) and end" (97, 160) | `update` is sent only while `in_progress_on == surface` (201-219, 258-276); an object created mid-gesture sees neither update nor end (in_progress None) | OK | - | yes | - |
| 4 | "There cannot be multiple simultaneous hold, pinch or swipe gestures on a same pointer/seat, how compositors prevent these situations is implementation-dependent" (98-100) | the three kinds keep independent state (`in_progress_on` per object); a pinch begin during a swipe is delivered (N-018) | MISSING (compositor/libinput duty) | S4 | no | - |
| 5 | end "cancelled: 1 if cancelled, 0 otherwise" (147) | `bool.into()` and literal 1 (pointer_gestures.rs:164-180, 195, 237) | OK | - | - | - |
| 6 | begin during an ongoing gesture | previous gesture ended as cancelled, then begin (190-198) | OK | - | - | - |
| 7 | Pointer leaves the surface mid-gesture | `leave` cancels ongoing gestures of the client (153-183), called from `PointerTarget::leave` ws/pointer.rs:277-281 | OK | - | - | - |
| 8 | pinch/swipe `dx/dy` "in surface coordinate space" | `to_client(client_scale)` (212, 269) | OK | - | - | - |
| 9 | Surface of another client than the object | filtered by `same_client_as` (336-369) | OK | - | - | - |
| 10 | `gesture.data::<..>().unwrap()` | resource carries its data (see header) | OK | - | - | - |
| 11 | destroy hooks | 506-575 retain by id | OK | - | - | - |

## wp_cursor_shape_manager_v1 / wp_cursor_shape_device_v1 (cursor-shape-v1.xml, version 2)

| # | XML rule | code | verdict | sev | client | fix |
|---|---|---|---|---|---|---|
| 1 | get_pointer "When the pointer capability is removed ... the device becomes inert" (36-39) and the new_id must exist | cursor_shape.rs:199-212 returns BEFORE `data_init.init` when the wl_pointer has no live handle or the seat has no pointer | known: B-003 | S3 | latent | - |
| 2 | get_tablet_tool_v2 | cursor_shape.rs:221-231 always inits | OK | - | - | - |
| 3 | set_shape "The 'shape' argument must be a valid enum entry, otherwise the invalid_shape protocol error is raised" (146-147); error `invalid_shape` value 1 (124-126) | `ShapeRequest::SetShape { .. } => { // Ignore unknown shapes. }` cursor_shape.rs:314-316: no error is posted (N-003) | VIOLATED | S3 | yes | `resource.post_error(Error::InvalidShape, ..)` |
| 4 | shapes `dnd_ask` (35) and `all_resize` (36) are `since="2"` (120-121) | `shape_to_cursor_icon` maps all 36 (cursor_shape.rs:323-362) for a device created on a v1 manager, no version test (N-004) | VIOLATED | S4 | yes | reject when `resource.version() < 2` and shape in {35,36} with `invalid_shape` |
| 5 | "The serial parameter must match the latest wl_pointer.enter or zwp_tablet_tool_v2.proximity_in serial number ... Otherwise ignored" (150-152) | pointer: `allow_setting_cursor` cursor_shape.rs:283; tablet: `tablet_tool::allow_setting_cursor` 304 | OK | - | - | - |
| 6 | "The cursor actually changes only if the input device focus is one of the requesting client's surfaces" (139-140) | same helper (same-client check on the device object id) | OK | - | - | - |
| 7 | Device bound to the Seat not to the pointer handle | `CursorShapeDeviceUserDataInner::Pointer { seat }` (cursor_shape.rs:245): after remove_pointer + add_pointer the old device is no longer inert (spec: becomes inert) (N-013) | VIOLATED (minor) | S4 | latent | store a `Weak<PointerRc>` |
| 8 | `destroy` "The device cursor shape remains unchanged" | `Destroy => {}` | OK | - | - | - |
| 9 | Manager version 2 | cursor_shape.rs:151 | OK | - | - | - |

## zwp_keyboard_shortcuts_inhibit_manager_v1 / zwp_keyboard_shortcuts_inhibitor_v1 (version 1)

| # | XML rule | code | verdict | sev | client | fix |
|---|---|---|---|---|---|---|
| 1 | "If shortcuts are already inhibited for the specified seat and surface, ... `already_inhibited`" (manager inhibit_shortcuts description; error value 0) | duplicate check keyed by the WlSeat RESOURCE id (`seat.id()`), `inhibitors.get(&seat_id)` keyspace per wl_seat object: keyboard_shortcuts_inhibit/dispatch.rs:67-76, 102-110. A client that binds wl_seat twice and calls `inhibit_shortcuts` for the same surface with each gets two inhibitors and no error (N-005). The map entry is created per resource and shares one Rc list per Seat | VIOLATED | S3 | yes | key the check on the `Seat` (user data list), not on the resource id |
| 2 | `already_inhibited` raised on the manager; new_id | `post_error` + `return` before init (dispatch.rs:67-76): the client is killed, which satisfies the new_id rule | OK | - | yes | - |
| 3 | seat is a valid wl_seat | `Seat::<D>::from_resource(&seat).unwrap()` (dispatch.rs:77) | known: B-139 | S4 | latent | - |
| 4 | "If the surface is destroyed, unmapped, or loses the seat's keyboard focus, the inhibitor becomes irrelevant ... but no "inactive" event is emitted in this case" (inhibitor description) | library never ties `is_active` to focus or surface life: `Seat::keyboard_shortcuts_inhibited()` (mod.rs:224-226) is true while ANY inhibitor of the seat is active, even for an unfocused or dead surface. sysdeck-wm avoids it with its own focus check (sysdeck-wm inhibit.rs:76-85) but then sends `inactive` itself on focus loss (inhibit.rs:90-110), contrary to this sentence | VERIFY / S3 in wm: `refresh_inhibitors` calls `inactivate()` when the surface merely loses focus | S3 | yes | wm: do not send inactive on focus loss; library: doc that `keyboard_shortcuts_inhibited()` is seat-wide |
| 5 | active/inactive events | `activate()`/`inactivate()` mod.rs:135-144 send unconditionally (no dedupe; wm guards) | OK | - | - | - |
| 6 | `destroy` restores shortcuts; hook | `destroyed` dispatch.rs:121-141 removes from the list and calls the handler | OK | - | yes | - |
| 7 | Global version 1 | mod.rs:80 | OK | - | - | - |

## zwp_idle_inhibit_manager_v1 / zwp_idle_inhibitor_v1 (version 1)

| # | XML rule | code | verdict | sev | client | fix |
|---|---|---|---|---|---|---|
| 1 | create_inhibitor new_id + surface | idle_inhibit/mod.rs:104-108 calls the handler and inits | OK | - | yes | - |
| 2 | "If the surface is destroyed, unmapped, becomes occluded ... the inhibitor will not be honored" | doc on `uninhibit` says the compositor must ignore dead/invisible surfaces (mod.rs:120-128) | OK (compositor duty) | - | - | - |
| 3 | inhibitor destroy -> uninhibit; client disconnect | `uninhibit` only on explicit `Destroy` (inhibitor.rs:36-41); no `destroyed` hook, so a client that dies leaves the entry | known: B-115 | S4 | yes | add `destroyed` hook that calls `uninhibit` |
| 4 | Several inhibitors on one surface | the library passes `surface` per inhibitor; an `Destroy` of one calls `uninhibit(surface)` and a handler that keeps a set (not a counter) loses the other. sysdeck-wm keeps a Vec of surfaces and removes one entry (idle.rs:167-178): OK there | OK (library delegates) | S4 | yes | - |
| 5 | `idle_inhibit.rs`, `unreachable!()` for other requests | inhibitor.rs:39 | OK | - | - | - |

## ext_idle_notifier_v1 / ext_idle_notification_v1 (version 2)

| # | XML rule | code | verdict | sev | client | fix |
|---|---|---|---|---|---|---|
| 1 | "A zero timeout is valid and means ... notified as soon as possible" (get_idle_notification) | `Timer::from_duration(0)` (idle_notify/mod.rs:214) fires on the next loop turn | OK | - | yes | - |
| 2 | "Initially the notification object is not idle. ... becomes idle when no activity ... starting from the creation" | timer inserted at creation (mod.rs:297, 322) | OK | - | - | - |
| 3 | idled "It's a compositor protocol error to send this event twice without a resumed event in-between" | `is_idle` flag checked before `idled()` (mod.rs:219-226) | OK | - | - | - |
| 4 | resumed "twice without idled ... or prior to any idled" | sent only when `is_idle` (mod.rs:153-156, 183-186) | OK | - | - | - |
| 5 | get_idle_notification "if an idle inhibitor is active ... must not make the notification object idle"; get_input_idle_notification "ignores idle inhibitors" | `ignore_inhibitor` flag; `is_inhibited` honored at timer arm (208) and at fire (219) | OK | - | - | - |
| 6 | `get_input_idle_notification` since 2; global v2 | mod.rs:128 | OK | - | - | - |
| 7 | Destroy of a notification | `destroyed` (mod.rs:356-365) removes the list entry but NOT the calloop timer. The timer closure keeps a clone of the resource until it fires (timeout is a u32 of ms, up to about 49 days): create + destroy in a loop grows the event loop source list and memory without bound. When it fires it uses the dead resource: `data()` still works (see header), `idled()` is dropped by the backend, so there is NO panic (B-100 claims `unwrap()` panics: probably not, see N-012) | known: B-100 (panic part doubtful; the leak is the real defect) | S3 | yes | in `destroyed`: `take_timer_token()` and `loop_handle.remove(token)` |
| 8 | Many notifications per client | no cap | MISSING (not spec) | S4 | yes | cap per client |
| 9 | `_ => unimplemented!()` fallbacks | mod.rs:332, 352; all variants covered, cannot fire | OK | - | - | - |

---------------------------------------------------------------------------------------------------

## New findings (IDs for the master list)

| ID | Sev | Where | What | client |
|---|---|---|---|---|
| N-001 | S3 | ws/touch.rs:198-209 | `wl_touch.shape`/`orientation` sent with no `version() >= 6` check; backend does not gate events | no |
| N-002 | S4 | ws/pointer.rs:172-188 | v<8 `axis_discrete` accumulator is per surface but updated per wl_pointer object: two wl_pointers double-count | yes |
| N-003 | S3 | cursor_shape.rs:314-316 | invalid `shape` ignored; XML demands `invalid_shape` | yes |
| N-004 | S4 | cursor_shape.rs:323-362 | `dnd_ask`/`all_resize` (since 2) accepted on a v1 device | yes |
| N-005 | S3 | keyboard_shortcuts_inhibit/dispatch.rs:67-76 | `already_inhibited` keyed per wl_seat resource: second bind of wl_seat bypasses it | yes |
| N-006 | S3 | input/keyboard/mod.rs:1202-1216 | `release_source` forwards a release for keys whose press was never forwarded (intercepted by shortcuts) | yes (virtual keyboard, trusted) |
| N-007 | S4 | input/keyboard/mod.rs:1325-1333, 1846-1850 | key release is sent to the focus without checking `forwarded_pressed_keys` | compositor |
| N-008 | S4 | input/mod.rs:600, keyboard/mod.rs:1550 | negative repeat rate/delay accepted and advertised | no |
| N-009 | S4 | ws/pointer.rs:466-477 + compositor/handlers.rs:340 | wl_surface.offset on the cursor surface does not move the hotspot | yes |
| N-010 | S4 | relative_pointer.rs:133 | `delta_unaccel` not converted by client_scale (delta is) | yes |
| N-011 | S4 | ws/touch.rs:201 | shape major/minor not converted by client_scale | no |
| N-012 | S3 | idle_notify/mod.rs:356-365 | timer of a destroyed notification stays armed and holds the resource (extends B-100; the panic in B-100 is doubtful because `Resource::data` keeps its Arc) | yes |
| N-013 | S4 | cursor_shape.rs:245 | pointer device keyed on Seat, not on the pointer capability instance: not inert after re-add | latent |
| N-014 | S4 | ws/pointer.rs:83 | `last_enter...unwrap()` in `new_pointer` | latent |
| N-015 | S3 | input/pointer/mod.rs:597,843-847; ws/pointer.rs:279-300 | `remove_constraint`/`cursor_image` handlers run with `PointerRc.inner` locked (self-deadlock if they touch the handle) | no |
| N-016 | S4 | input/keyboard/mod.rs:1896; ws/keyboard.rs:78-83 | same-focus `set_focus` overwrites the stored enter serial; later wl_keyboard gets an enter serial nobody else saw; destruction hook leaves with the enter serial (ws/keyboard.rs:228) | yes |
| N-017 | S4 | ws/keyboard.rs:64-72 | keymap send failure returns before registering the keyboard and before `repeat_info` | no |
| N-018 | S4 | pointer_gestures.rs | no cross-kind exclusion of simultaneous swipe/pinch/hold | no |
| N-019 | S4 | input/touch/mod.rs:598-628 | `down` on a slot that is already down is forwarded | no |
| N-020 | S4 | seat global at v10 | `wl_pointer.warp` (v11) not implemented; pointer-constraint warps cannot be announced | - |
| N-021 | S3 | wm pointer.rs:123-129 (+ library `activate()`) | constraint activated without checking the pointer is inside the requested region; XML promises "pointer will be within the region" | yes |

(sysdeck-wm items above are outside the library but are the only caller: N-021, KSI #4.)

## Counts

Rows audited: wl_seat 10, wl_pointer 26, wl_keyboard 22, wl_touch 11, relative-pointer 8, pointer-constraints 17, pointer-gestures 11, cursor-shape 9, keyboard-shortcuts-inhibit 7, idle-inhibit 5, ext-idle-notify 9 = 135 rows.
- VIOLATED: 9 (wl_pointer #18; wl_keyboard #2, #8; wl_touch #5, #6; relative-pointer #3; cursor-shape #3, #4, #7; KSI #1 counted below as S3) -> by item: N-001, N-002, N-003, N-004, N-005, N-010, N-011, N-013, N-016/N-017 (partial).
- MISSING: 7 (N-006/N-007 as one row, N-008, N-009, N-018, N-019, N-021, pointer-constraints #8)
- KNOWN: 12 (B-003, B-060, B-061, B-063, B-066, B-067, B-068, B-069, B-070, B-100, B-115, B-126, B-139/B-111, S-015)
- VERIFY: 13
- OK: about 85
- New S3: N-001, N-003, N-005, N-006, N-012, N-015, N-021. New S1/S2: none. New S4: the rest.

## Could not check, and why

- Real behaviour of C clients when they receive wl_touch events above their bound version (N-001): needs a test client; verdict rests on the backend not gating events (read in the backend source).
- Whether libinput-driven `AxisFrame`s ever carry `v120` without a value (wl_pointer #17): backend code in `backend/libinput` was not in my assignment.
- Compositor-side obligations (frame after enter/motion, unmapping the replaced cursor surface, warping on confine set_region, region test on activation): only sysdeck-wm's call sites were sampled (pointer.rs, inhibit.rs, idle.rs, grep of frame calls); the rest of sysdeck-wm was not read.
- `input/dnd/*`, `input/tablet/*` and `wayland/tablet_manager` (touched only where cursor_shape shares `allow_setting_cursor`): not in this assignment.
- Thread-safety claims (lock order in touch, `Send` bounds) were reasoned from the single dispatch thread; no run.
- `SealedFile` size (does it include the NUL) not opened (utils/sealed_file.rs); the tempfile path does.
- Test that would decide the VERIFY rows: wl_pointer #26/N-015: handler of `remove_constraint(PointerLeave)` that calls `pointer.current_location()`; wl_pointer #4: stale serial + surface with xdg role; wl_keyboard #19: intercept a Super press, then change focus and read the `modifiers` event; N-018: begin pinch while a swipe is open; KSI #4: lose focus and look for an `inactive` event.
