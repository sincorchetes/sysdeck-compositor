# proto-C: shell and desktop-integration protocols (read-only audit)

Repo: the fork (src/wayland/shell, xdg_activation, xdg_foreign, xdg_system_bell.rs, foreign_toplevel_list, session_lock, security_context, src/desktop/wayland).
XML: wayland-protocols-0.32.13 (xdg-shell.xml, xdg-decoration-unstable-v1.xml, xdg-dialog-v1.xml, xdg-activation-v1.xml, xdg-foreign-unstable-v2.xml, xdg-system-bell-v1.xml, ext-foreign-toplevel-list-v1.xml, ext-session-lock-v1.xml, security-context-v1.xml), wayland-protocols-wlr-0.3.12 (wlr-layer-shell-unstable-v1.xml).
Known list read first (B-001..B-161, S-001..S-019). New findings are numbered C-001... Severity: S1 client crash/hang, S2 broken real use, S3 needs specific sequence or unenforced spec rule, S4 latent. "client" = client-reachable.
Line numbers: `~` means approximate (taken from a tool view without numbering); otherwise exact.
Paths are relative to src/wayland unless they start with desktop/.

## New findings, summary (details in the tables)

| ID | Sev | Interface | One line |
| --- | --- | --- | --- |
| C-001 | S1 | xdg_foreign | `zxdg_imported_v2.set_parent_of(surface)` with the exported surface itself re-locks the surface mutex: self-deadlock (hang) |
| C-002 | S1 (VERIFY caller) | xdg_surface.get_popup | popup parent equal to its own xdg_surface, or a 2-cycle of popups, makes `find_popup_root_surface` loop forever |
| C-003 | S3 | xdg_popup | an unmap (null-buffer commit) resets the popup role to Default: parent and positioner are lost; the next initial commit gets the client killed |
| C-004 | S3 | zxdg_imported_v2 | `destroyed` event is never sent when the export is revoked or the exported toplevel dies |
| C-005 | S3 | zxdg_imported_v2 | `set_parent_of` with a non-toplevel child is silently ignored; `invalid_surface` never raised |
| C-006 | S3 | xdg_foreign | only the last `set_parent_of` child is tracked; earlier children keep a stale parent after unexport/destroy |
| C-007 | S3 | security_context | non-AF_UNIX listening socket accepted; any accept error is returned from `process_events` (kills the calloop dispatch) |
| C-008 | S3 | xdg_dialog_v1 | not inert after its xdg_toplevel is destroyed (writes hint, calls handler on a dead toplevel) |
| C-009 | S3 | ext_session_lock_surface_v1 | initial configure is not sent when `server_pending` is None (output gone, handler did not set a size); client then killed for `commit_before_first_ack` |
| C-010 | S3 | ext_session_lock_v1 | second `get_lock_surface` on a wl_surface that already has the lock role is accepted; one more pre-commit hook per call |
| C-011 | S3 (VERIFY) | ext_session_lock_v1 | `SessionLocker::lock()` does not check the lock object is still alive: lock, then destroy before `locked`, leaves the session `Locked(dead)` forever |
| C-012 | S3 | xdg_toplevel | parent/child rules on unmap and "unmapped parent == null parent" are not implemented |
| C-013 | S4 | xdg_toplevel | unmap does not reset `SurfaceCachedState` (min, max, window geometry); toplevel destroy does |
| C-014 | S4 | xdg_wm_base | `get_xdg_surface` on a wl_surface with a non-xdg role does not raise `role` |
| C-015 | S4 | xdg_wm_base | `not_the_topmost_popup` is posted on the wl_surface object, with an xdg_wm_base code |
| C-016 | S4 | xdg_positioner | `set_anchor_rect` rejects zero size; `set_parent_size` negative raises an error the XML does not define |
| C-017 | S4 | xdg_popup.reposition | positioner completeness not checked (S-001 covers only get_popup) |
| C-018 | S4 | layer_surface | `keyboard_interactivity.on_demand` (since 4) accepted on a version 1-3 object |
| C-019 | S4 | layer_surface | unmap keeps the latest `set_layer` instead of the layer given to get_layer_surface |
| C-020 | S4 | layer_surface | after `closed`, further requests are not ignored |
| C-021 | S4 | xdg_surface geometry | effective window geometry is re-clamped lazily at read time; fully-outside geometry silently falls back to bbox; popup geometry unset gives a zero rectangle |
| C-022 | S3 (VERIFY) | xdg_popup.grab | a grab of client Y with a toplevel parent is a `not_the_topmost_popup` error if client X holds an active grab on the same seat |
| C-023 | S4 | xdg_activation | `known_tokens` grows without limit |
| C-024 | S4 | xdg_dialog_v1 | hint reset to Unknown on unmap while the xdg_dialog_v1 object lives |
| C-025 | S4 | xdg_popup.grab | `invalid_grab` is only detected at the next commit |
| C-026 | S4 | layer_surface.set_exclusive_edge | unknown bits raise `invalid_anchor`, XML names `invalid_exclusive_edge` |
| C-027 | S4 | security_context | `close_fd` of a wrong type is only logged; AlreadySet does not return (B-010 pattern) |
| C-028 | S4 (VERIFY) | ext_session_lock_surface_v1 | `dimensions_mismatch` checked only when a buffer is attached in the commit |
| C-029 | S4 | xdg_toplevel configure | `Vec<State>` to `Vec<u8>` via `from_raw_parts` changes element size and alignment of the allocation (dealloc layout mismatch) |
| C-030 | S4 | foreign_toplevel_list | identifier uniqueness and "printable" not enforced by `new_toplevel_with_identifier` |

---

## xdg_wm_base (xdg-shell.xml L28-L110, v7; code shell/xdg/handlers/wm_base.rs, shell/xdg/mod.rs)

| # | XML rule | code | verdict | sev | client | fix |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | "advertised version 7" (L28) | xdg/mod.rs:1250 `create_global(7)` | OK | - | - | - |
| 2 | destroy: "Destroying a bound xdg_wm_base object while there are surfaces still alive ... defunct_surfaces error" (L51-L55) | wm_base.rs:93-100, `known_surfaces` set filled at :60-76, removed at surface.rs:57 | OK | - | yes | - |
| 3 | get_xdg_surface: "illegal to create an xdg_surface for a wl_surface which already has an assigned role and this will result in a role error" (~L62-L66) | wm_base.rs:60-76 creates the xdg_surface with no role check; the error only comes later at get_toplevel/get_popup (surface.rs:96,184) | VIOLATED (C-014) | S4 | yes | in GetXdgSurface: if `get_role(surface)` is Some and not xdg_toplevel/xdg_popup, post `role` |
| 4 | get_xdg_surface: second xdg_surface for the same wl_surface | same arm | KNOWN: B-131 | - | - | - |
| 5 | get_xdg_surface: new_id must be created | wm_base.rs:61 always `init` | OK | - | - | - |
| 6 | create_positioner: new_id created | wm_base.rs:56-58 | OK | - | - | - |
| 7 | pong: "A client must respond to a ping with a pong"; error `unresponsive` is for the compositor | wm_base.rs:78-92 (wrong serial ignored), xdg/mod.rs:1351-1379 send_ping / unresponsive | OK | - | - | - |
| 8 | error `role` | surface.rs:96,184,85-ish,249,327 | OK (used for get_toplevel/get_popup; see C-014 for get_xdg_surface) | - | - | - |
| 9 | error `not_the_topmost_popup` | manager.rs:103-108, :428-432 | VIOLATED (C-015): posted with `wl_surface.post_error(xdg_wm_base::Error::..)`, so the error carries the wl_surface object id and an xdg_wm_base code | S4 | yes | post on the popup's `xdg_wm_base` (`XdgShellSurfaceUserData.wm_base`) |
| 10 | error `invalid_popup_parent` | never raised | KNOWN: S-002 (and see C-002 for the self/cycle case) | - | - | - |
| 11 | error `invalid_surface_state` (xdg_toplevel.state.maximized "must be obeyed ... or invalid_surface_state") | not enforced in the lib; ack with wrong serial raises it (surface.rs:320) | KNOWN: S-010 for the serial case; the "geometry not obeyed" case is MISSING S4 (policy, not detectable without geometry commit check) | S4 | yes | optional |
| 12 | error `invalid_positioner` | never raised (get_popup, reposition) | KNOWN: S-001; reposition: C-017 | - | - | - |
| 13 | unreachable!() on unknown request (wm_base.rs:~102) | generated enum, cannot happen | OK | - | - | - |

## xdg_positioner (L111-L407; code handlers/positioner.rs, xdg/mod.rs:474-864)

| # | XML rule | code | verdict | sev | client | fix |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | set_size: "If a zero or negative size is set the invalid_input error is raised" (L163) | positioner.rs:37-45 `< 1` | OK | - | yes | - |
| 2 | set_anchor_rect: "If a negative size is set the invalid_input error is raised" (L180); completeness text L141-L143 says a zero-size rect is only "not complete", reported at use | positioner.rs:47-55 raises on `< 1` (zero too) | VIOLATED (C-016): error at set time for zero, XML says only negative | S4 | yes | change to `< 0`; reject zero at use (invalid_positioner) |
| 3 | set_gravity: "If the gravity is not in the 'gravity' enum, an invalid_input error is raised" (L232-L233) | positioner.rs:62-66 ignores | KNOWN: S-014 | - | - | - |
| 4 | set_anchor / set_constraint_adjustment with invalid values | positioner.rs:57-72 ignore | KNOWN: S-014 | - | - | - |
| 5 | set_parent_size (since 3): no error defined | positioner.rs:80-93 raises invalid_input for negative | VIOLATED (C-016), error not in XML | S4 | yes | clamp or ignore |
| 6 | set_reactive / set_parent_size / set_parent_configure gated since 3 | gated by wayland-backend request versions | OK | - | - | - |
| 7 | "At the time of the request, the compositor makes a copy of the rules" (L134-L137) | surface.rs:~153-160 and popup.rs:56-70 copy `PositionerState` (Copy) | OK | - | - | - |
| 8 | offset/anchor arithmetic on client i32 | xdg/mod.rs:580-600, 642-681, 810-816 plain `+`, `-` | KNOWN: B-134 | - | - | - |
| 9 | constraint adjustment order flip, slide, resize; flip reverted if still constrained | xdg/mod.rs:695-807 | OK (slide uses "show top-left first" simplification, policy) | - | - | - |
| 10 | `anchor_has_edge` / `gravity_has_edge` `_ => unreachable!()` | only called with the four edges (mod.rs:583-596, 668-678) | OK | - | - | - |
| 11 | destroy | handled by destructor | OK | - | - | - |

## xdg_surface (L409-L600; code handlers/surface.rs, xdg/mod.rs:171-323, 1585-1675)

| # | XML rule | code | verdict | sev | client | fix |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | "Creating an xdg_surface from a wl_surface which has a buffer attached or committed is a client error" (L431) -> already_constructed | never raised | KNOWN: S-013 | - | - | - |
| 2 | "attempts to attach or manipulate a buffer prior to the first xdg_surface.configure ... errors" (L432-L434), unconfigured_buffer | toplevel hook xdg/mod.rs:1619-1625; popup hook :2013-2019 (error `UnconfiguredBuffer` on the xdg_surface) | OK | - | - | - |
| 3 | "initial commit without any buffer; compositor replies configure; client must ack; then may attach" (L436-L442) | hooks require `role.last_acked` (set only by ack_configure, mod.rs:233) before a buffer | OK | - | - | - |
| 4 | "A newly-unmapped surface ... must perform the initial commit again" (L455-L458) | toplevel: xdg/mod.rs:1635-1657 resets role; popup: :2029-2042 resets role; see C-003 for the popup consequences | toplevel OK; popup VIOLATED (C-003) | S3 | yes | popup unmap must keep `parent` and the positioner state |
| 5 | destroy: "must only be destroyed after its role object ... defunct_role_object" (L479-L480) | surface.rs:49-81 posts `xdg_wm_base.role` when `has_active_role` | KNOWN: S-011 | - | - | - |
| 6 | get_toplevel / get_popup: create the new_id or raise | surface.rs:90-150 and :153-229: error paths post and return before `init`, client is killed; success paths init | OK | - | - | - |
| 7 | get_toplevel / get_popup twice on one xdg_surface | `give_role` accepts the same role (compositor/tree.rs:172) | KNOWN: B-131 | - | - | - |
| 8 | get_popup null parent: "a parent surface must be specified using some other protocol, before committing the initial state" (L500-L501) | popup hook xdg/mod.rs:1976-1981 posts `NotConstructed` if parent is None at any commit | OK (error code is not defined by the XML; acceptable) | - | - | - |
| 9 | get_popup parent must be a surface with a role / mapped; positioner complete | surface.rs:153-183 | KNOWN: S-001, S-002 | - | - | - |
| 10 | get_popup parent == the popup's own xdg_surface, or A->B->A with two surfaces | surface.rs:~160-166 stores `parent_surface` unchecked; walk in desktop/wayland/popup/manager.rs:219-235 `while get_role(&parent)==XDG_POPUP_ROLE` never ends | VIOLATED (C-002) | S1 | yes (any xdg client) | reject at get_popup: parent wl_surface == own surface, or a walk of the parent chain (bounded) that reaches own surface => `invalid_popup_parent`. VERIFY test: client sends `get_popup(parent=itself, positioner)`; hang happens when the handler calls `PopupManager::track_popup`/`find_popup_root_surface` (B-080 says sysdeck-wm calls find_popup_root_surface) |
| 11 | set_window_geometry before a role object: not_constructed | surface.rs:231-245 uses the wl_surface role, so a surface with role but destroyed role object passes | OK (weak) | S4 | yes | check `has_active_role` |
| 12 | set_window_geometry on other role: error and stop | surface.rs:246-253 no return | KNOWN: B-009 | - | - | - |
| 13 | "The width and height of the effective window geometry must be greater than zero ... invalid_size" (L550-L552) | surface.rs:254-260 checks the request args only | PARTIAL: arg check OK; effective (clamped) size never checked | S4 | yes | see C-021 |
| 14 | "double-buffered state" (L521) | surface.rs:261-265 writes `cached_state ... pending().geometry` | OK | - | - | - |
| 15 | "effective geometry will not be recalculated unless a new call to set_window_geometry is done" (L546-L548); "clamped to the bounding rectangle" (L541-L544) | desktop/wayland/window.rs:187-201 intersects the stored rect with the *current* bbox on every read; if the intersection is empty falls back to bbox; desktop/wayland/popup/mod.rs:61-74 no clamp, unset gives `Rectangle::default()` | VIOLATED (C-021) | S4 | yes | compute and store the effective geometry in the commit hook |
| 16 | "If never set, the value is the full bounds of the surface including subsurfaces" (L532-L534) | window.rs:200 `unwrap_or(bbox)` for toplevels; popups return a zero rect (popup/mod.rs:69) | toplevel OK; popup VIOLATED (C-021) | S4 | yes | use bbox for popups |
| 17 | ack_configure: "Acking a configure event that was never sent raises an invalid_serial error" (L573) | surface.rs:313-324 raises `xdg_wm_base.invalid_surface_state` | KNOWN: S-010 | - | - | - |
| 18 | ack_configure: "error to issue multiple ack_configure requests referencing a serial from the same configure event, or ... older than the last ack" (L589-L593) | xdg/mod.rs:221-240: acked serial and all older removed from `pending_configures`; second ack, or older serial, finds nothing and raises | OK (code differs, S-010) | - | - | - |
| 19 | ack_configure "consumes ... serial numbers sent by all configure events sent on this xdg_surface prior" | xdg/mod.rs:237 `retain(c.serial > serial)` (wrap-aware `Serial` ordering) | OK | - | - | - |
| 20 | ack before a role: not_constructed | surface.rs:273-280 | OK | - | - | - |
| 21 | configure sequence: role events (configure_bounds, wm_capabilities, configure) before xdg_surface.configure | toplevel.rs:~200-250 `send_toplevel_configure`; popup.rs:~108-122 | OK | - | - | - |
| 22 | `unreachable!()` on unknown request | surface.rs:~330 | OK | - | - | - |
| 23 | requests after the wl_surface was destroyed first | `with_states` uses `surface.data::<SurfaceUserData>().unwrap()` (compositor/tree.rs:167); data stays valid on a dead object | VERIFY (S4): test = destroy wl_surface, then set_window_geometry / ack_configure / set_title on the live xdg objects; expect no panic | S4 | yes | - |
| 24 | pre-commit hook and `unmap` keep pending configures | xdg/mod.rs:1647-1649 | OK | - | - | - |

## xdg_toplevel (L600-L1240; code handlers/surface/toplevel.rs, xdg/mod.rs:866-1062, 1444-1780)

| # | XML rule | code | verdict | sev | client | fix |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | destroy "destroys the role surface and unmaps the surface" (L643-L645) | toplevel.rs:41-52 marks role inactive; `destroyed` (:~178-210) removes handle, resets role data and both cached states, calls `toplevel_destroyed` | OK (unmap itself is the handler's job) | - | - | - |
| 2 | "returns to the state it had right after get_toplevel" on unmap (L631-L634) | xdg/mod.rs:1647-1656 re-creates default capabilities; `SurfaceCachedState` (min/max/geometry) is NOT reset on unmap (it is on destroy, toplevel.rs:~197) | VIOLATED (C-013) | S4 | yes | `*states.cached_state.get::<SurfaceCachedState>().pending() = Default` in the hook |
| 3 | set_parent: "Setting a parent which is not mapped is equivalent to setting a null parent" (L675-L676) | toplevel.rs:53-73, `is_valid_parent` (shell/mod.rs:34-60) checks role only | MISSING (C-012) | S3 | yes | treat an unmapped parent as None |
| 4 | "If a surface becomes unmapped, its children's parent is set to the parent of the now-unmapped surface" (L676-L679) | no code walks children on unmap (xdg/mod.rs:1635-1657); handler `parent_changed` is not called | MISSING (C-012) | S3 | yes | in the unmap branch, reparent children whose `parent` is this surface |
| 5 | "parent must not be one of the child's descendants, and different from the child ... invalid_parent" (L682-L684) | shell/mod.rs:36-60 loop check, error at toplevel.rs:67 | OK; note `parent_changed` is still called after a failed set_parent (toplevel.rs:69-72, S4) | S4 | yes | skip the call when set_parent returned false |
| 6 | set_parent role of the parent | `is_toplevel_equivalent` requires the `xdg_toplevel` role | OK | - | - | - |
| 7 | set_title / set_app_id "not double buffered" | toplevel.rs:75-105 write at once, notify only on change | OK | - | - | - |
| 8 | show_window_menu / move / resize "must be used in response to a user action", "server may ignore if serial no longer valid" | toplevel.rs:107-127 pass serial and seat to the handler, no check here | OK (policy in the handler; VERIFY sysdeck-wm validates the serial: a wrong serial must be ignored, not acted on) | S4 | yes | - |
| 9 | resize: "Values not matching a variant of the enum will cause invalid_resize_edge" (L818-L819) | toplevel.rs:121-128 drops the request | KNOWN: S-017 | - | - | - |
| 10 | set_max_size / set_min_size negative: invalid_size (L989-L990, L1029-L1030) | toplevel.rs:130-153 | OK | - | yes | - |
| 11 | "Requesting a maximum size to be smaller than the minimum ... invalid_size" (L979, L1019) | not checked | KNOWN: S-018 | - | - | - |
| 12 | min/max "double-buffered" | toplevel.rs:315-322 writes `SurfaceCachedState.pending()` | OK | - | - | - |
| 13 | "A value of zero ... means no limit" | stored as is, documented in `SurfaceCachedState` (xdg/mod.rs:1052-1063) | OK | - | - | - |
| 14 | set_maximized etc. "compositor will respond by emitting a configure"; "If the surface was already maximized, the compositor will still emit a configure" | default handler bodies xdg/mod.rs:1130-1140 `send_configure`; unmaximize/unfullscreen default is empty (:1135, :1143) so an unset on a non-maximized surface sends no configure | VIOLATED only if the handler keeps the default (S4); VERIFY the sysdeck-wm handler answers every set/unset with a configure | S4 | yes | - |
| 15 | configure_bounds "may be sent prior to xdg_toplevel.configure", since 4 | toplevel.rs:~215-222 guarded by version >= 4, only when changed or first | OK | - | - | - |
| 16 | wm_capabilities: "Compositors must send this event once before the first xdg_surface.configure event. When the capabilities change, send again and then an xdg_surface.configure" (L1232-L1234); since 5 | xdg/mod.rs:1516-1521 (first or changed) + toplevel.rs:~224-240 version >= 5; defaults installed at surface.rs:~114-120 and again after unmap xdg/mod.rs:1652-1656 | OK | - | - | - |
| 17 | states array version gating: tiled since 2, suspended since 6, constrained_* since 7 | xdg/mod.rs:948-975 (B-145 withdrawn) | OK | - | - | - |
| 18 | states are "native endianness u32 array" | toplevel.rs:~205-214 `Vec::from_raw_parts(ptr as *mut u8, len*4, cap*4)`: allocation of align 4 freed with align 1 layout | VIOLATED (C-029), Rust UB though harmless with the system allocator | S4 | no | build the byte vec with `flat_map(to_ne_bytes)` |
| 19 | "If the width or height arguments are zero ... client decides" | `size.unwrap_or_default()` | OK | - | - | - |
| 20 | `suspended` state | only a state value; set by the handler | OK | - | - | - |
| 21 | close event: nothing to enforce | xdg/mod.rs:1678 | OK | - | - | - |
| 22 | "Attaching a null buffer to a toplevel unmaps the surface" (L636) | hook xdg/mod.rs:1608-1615 `got_unmapped` | OK | - | - | - |
| 23 | commit with buffer before the initial ack: unconfigured_buffer | xdg/mod.rs:1620-1625 | OK | - | - | - |
| 24 | unreachable!() on unknown request | toplevel.rs:~174 | OK | - | - | - |
| 25 | `parent.data::<XdgShellSurfaceUserData>().unwrap()` (toplevel.rs:54-58) | the argument type is xdg_toplevel, same user data | OK | - | - | - |

## xdg_popup (L1241-L1370; code handlers/surface/popup.rs, xdg/mod.rs:1779-2156, desktop/wayland/popup/*)

| # | XML rule | code | verdict | sev | client | fix |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | destroy: "If this xdg_popup is not the topmost popup, the xdg_wm_base.not_the_topmost_popup protocol error will be sent" (L1285-L1286) | only discovered later in `PopupNode::cleanup_and_get_alive` (manager.rs:~420-432) and posted on the wl_surface (C-015) | KNOWN: S-003 (+C-015) | S4 | yes | - |
| 2 | destroy dismisses the popup and unmaps | popup.rs:33-37, `destroyed` :~70-100 resets role and cached states, calls `popup_destroyed` | OK | - | - | - |
| 3 | grab: "must be used in response to a user action", serial; invalid_grab "tried to grab after being mapped" | popup.rs:38-54 stores `requested_grab`; xdg/mod.rs:1990-2001 posts `InvalidGrab` only at the next commit if the popup already had a buffer | PARTIAL (C-025): an after-map grab with no later commit is never reported and never denied | S4 | yes | raise in the Grab request using the cached `last_acked` presence |
| 4 | grab: "The parent of a grabbing popup must either be an xdg_toplevel surface or another xdg_popup with an explicit grab ... If the parent is a popup that did not take an explicit grab, an error will be raised" | desktop/wayland/popup/grab.rs:132-154 | KNOWN: B-109 (accepts the first grab whose parent is a grab-less popup) | - | - | - |
| 5 | grab: a grab while another client's grab is active on the same seat | grab.rs:139-148: `grab != parent` => `NotTheTopmostPopup`, which kills the client that asked, although the active grab belongs to another client | VERIFY (C-022) S3: test with client X holding a menu grab and client Y sending popup.grab for a toplevel-parent popup before the compositor dismisses X | S3 | yes | dismiss X's grab chain (or deny Y's grab with popup_done) instead of an error |
| 6 | "If the parent is a grabbing popup which has already been dismissed, this popup will be immediately dismissed" | grab.rs:142-144 `ParentDismissed` -> `dismiss_popup` (manager.rs:97-101) | OK | - | - | - |
| 7 | "Nested popups must be destroyed in the reverse order" | see 1 | KNOWN: S-003 | - | - | - |
| 8 | "A newly created xdg_popup will be stacked on top of all previously created xdg_popup surfaces associated with the same xdg_toplevel" (L1263-L1264) | manager.rs:285-300 children pushed at end, iterated in reverse | OK | - | - | - |
| 9 | "The parent of an xdg_popup must be mapped before the xdg_popup itself" (L1268) | not enforced; popup tracked at first commit (manager.rs:36-50) | MISSING (S4, no error defined) | S4 | yes | optional: dismiss when the parent is unmapped |
| 10 | configure: "For version 2 or older, the configure event is only sent once. Starting with version 3, it may be sent again if reactive or in response to reposition" (L1316-L1319) | xdg/mod.rs:1908-1924 `AlreadyConfigured` / `NotReactive`; `send_repositioned` unconditional (:1954) | OK | - | - | - |
| 11 | reposition (since 3): "xdg_popup.repositioned followed by xdg_popup.configure and xdg_surface.configure" (L1349-L1351) | popup.rs:~108-120 `send_popup_configure` emits repositioned, configure, then xdg_surface.configure | OK | - | - | - |
| 12 | reposition "Reposition an already-mapped popup" | popup.rs:56-70 no check of the mapped state; no `invalid_positioner` | MISSING (C-017) | S4 | yes | reject an incomplete positioner |
| 13 | reposition: token opaque, only last of several needs an answer | passed to the handler | OK | - | - | - |
| 14 | "The new popup position will not take effect until the corresponding configure event is acknowledged" | `PopupCachedState.last_acked` and `location()` read `with_committed_state` (popup/mod.rs:83-90) | OK | - | - | - |
| 15 | unmap/re-map of a popup: "The popup returns to initial state; client must do initial commit again" (xdg_surface L455-L458) | xdg/mod.rs:2029-2042 `*role = Default::default()` clears `parent` and `server_pending` (positioner geometry); the next commit hits :1976-1981 and posts `NotConstructed` | VIOLATED (C-003) | S3 | yes | rebuild role with the old `parent` and `server_pending` kept |
| 16 | popup_done "surface will be unmapped" | handler sends via `send_popup_done`; unmap by the compositor | OK | - | - | - |
| 17 | panics: `popup.data::<XdgPositionerUserData>().unwrap()` (surface.rs:~156, popup.rs:~60), `XdgPopupSurfaceData.unwrap()` (popup.rs:~45) | typed objects, data inserted before init | OK | - | - | - |
| 18 | `get_popup_toplevel_coords` unwrap of a parentless popup parent | manager.rs:242-275 | KNOWN: B-080 | - | - | - |
| 19 | `grab_popup` `assert_eq!`, `unwrap` | manager.rs:60-70, 101 | KNOWN: B-081 | - | - | - |
| 20 | `PopupNode::try_insert` `popup.parent().unwrap()` | called only after `kind.parent().is_some()` checked in `track_popup` (manager.rs:23-32); a parent that is cleared later (role reset) can make it None | VERIFY (S4) after C-003 | S4 | yes | `let Some(parent)` |

## xdg-decoration-unstable-v1 (zxdg_decoration_manager_v1 v2, zxdg_toplevel_decoration_v1 v2; code shell/xdg/decoration.rs)

| # | XML rule | code | verdict | sev | client | fix |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | global v2 | decoration.rs:~116 `create_global(2)` | OK | - | - | - |
| 2 | "The xdg_toplevel_decoration object must be destroyed before its xdg_toplevel" / error `orphaned` | toplevel.rs:45-51 posts `Orphaned` on the decoration object when the toplevel is destroyed first; get_toplevel_decoration on a dead toplevel -> decoration.rs:~264-270 posts on the manager | OK | - | - | - |
| 3 | `already_constructed`: toplevel already has a decoration object | decoration.rs:~273-279 (error posted on the manager object, XML enum is on zxdg_toplevel_decoration_v1) | OK (same as wlroots) | - | yes | - |
| 4 | `unconfigured_buffer` (v1 objects, buffer attached before configure) | never raised | KNOWN: S-019 | - | - | - |
| 5 | v2: "creating from an xdg_toplevel which has a buffer attached or committed is allowed" and the destroy/recreate mode retention rules | `DecorationDestroyStateMachine` (decoration.rs:~385-431), `recreated` skips `new_decoration` | OK | - | - | - |
| 6 | destroy: "Switch back to a mode without any server-side decorations at the next commit, unless a new object is created first" | decoration.rs:~318-327 + pre-commit hook :~178-200 resets modes | OK | - | - | - |
| 7 | set_mode: invalid value -> `invalid_mode` | decoration.rs:~300-306 | OK | - | yes | - |
| 8 | set_mode / unset_mode: "the compositor will respond by emitting an xdg_surface.configure" | lib only forwards to `request_mode` / `unset_mode`; the handler must call send_configure | VERIFY (S4): sysdeck-wm handler must send a configure after each request, even if the mode is unchanged | S4 | yes | - |
| 9 | configure event: mode sent "before" the xdg_surface.configure of the same sequence; a client must ack | xdg/mod.rs:1542-1552 sends the decoration event first, then toplevel/xdg_surface | OK | - | - | - |
| 10 | get_toplevel_decoration: `state.xdg_shell_state().get_toplevel(&toplevel).unwrap()` | the object is alive (checked at :~264) and in `known_toplevels` | OK | - | - | - |
| 11 | new_id created or client killed | error paths `return` after `post_error`; success inits | OK | - | - | - |

## xdg-dialog-v1 (xdg_wm_dialog_v1 v1, xdg_dialog_v1 v1; code shell/xdg/dialog.rs)

| # | XML rule | code | verdict | sev | client | fix |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | global v1 | dialog.rs:113 | OK | - | - | - |
| 2 | "Compositors must raise an already_used error if clients attempt to create multiple xdg_dialog_v1 objects for the same xdg_toplevel" (~L49) | dialog.rs:171-177 (cleared again on dialog destroy, :229-231) | OK | - | yes | - |
| 3 | "If the xdg_toplevel is destroyed, the xdg_dialog_v1 becomes inert" (L71-L72) | dialog.rs:211-232: set_modal / unset_modal / destroy call `set_dialog_hint(self.wl_surface(), ..)` and the handler with the dead toplevel; `XdgShellSurfaceUserData::destroyed` (toplevel.rs:~180) clears `decoration` but not `dialog` | VIOLATED (C-008): after xdg_toplevel destroy a `set_modal` writes `Modal` into the reset role data (a later toplevel on the same wl_surface starts as Modal) and calls `dialog_hint_changed` on a dead handle | S3 | yes | in each request, return if `!self.alive()`; clear `dialog` in toplevel `destroyed` |
| 4 | "If this object is destroyed before the related xdg_toplevel, the compositor should unapply its effects" | dialog.rs:224-228 sets Unknown | OK | - | - | - |
| 5 | unmap resets attributes (xdg_toplevel) | xdg/mod.rs:1648 `*role = Default` resets `dialog_hint` while the dialog object lives | C-024 S4: hint lost without a handler call | S4 | yes | re-apply hint if `dialog` is Some |
| 6 | "no effect on toplevels without a parent" | policy | OK | - | - | - |
| 7 | `get_xdg_dialog` `unwrap`s (dialog.rs:167, 179) | typed xdg_toplevel; alive object is in `known_toplevels` | OK | - | - | - |

## xdg-activation-v1 (xdg_activation_v1 v1, xdg_activation_token_v1 v1; code xdg_activation/*)

| # | XML rule | code | verdict | sev | client | fix |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | global v1 | mod.rs:187 | OK | - | - | - |
| 2 | token errors: `already_used` "The token has already been used previously" | dispatch.rs:~77-125: set_serial / set_app_id / set_surface / commit after commit raise `AlreadyUsed` | OK | - | yes | - |
| 3 | set_* "Must be sent before commit" | same | OK | - | - | - |
| 4 | commit -> compositor "shall then issue a done event with the token. In case the parameters are invalid, the compositor will provide an invalid token" | dispatch.rs:~108-130 always sends `done`; `token_created` false => token not stored | OK | - | - | - |
| 5 | token destroy: "The received token stays valid" | dispatch.rs:~132 `Destroy => {}` | OK | - | - | - |
| 6 | activate: "Compositors can ignore unknown activation tokens" | dispatch.rs:~46-53 | OK | - | - | - |
| 7 | token unpredictability | mod.rs:73 32 alphanumerics from `rand::rng()` | OK | - | - | - |
| 8 | memory: every committed token stays in `known_tokens` until the compositor removes it | dispatch.rs:~118-122 insert, no limit | C-023 S4 (VERIFY sysdeck-wm calls `retain_tokens`) | S4 | yes | cap per client and age out |
| 9 | new_id created | dispatch.rs:~30-43 | OK | - | - | - |

## xdg-foreign-unstable-v2 (zxdg_exporter_v2, zxdg_importer_v2, zxdg_exported_v2, zxdg_imported_v2, all v1; code xdg_foreign/*)

| # | XML rule | code | verdict | sev | client | fix |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | globals v1 | mod.rs:128-129 | OK | - | - | - |
| 2 | export_toplevel: "Only xdg_toplevel equivalent surfaces may be exported, otherwise an invalid_surface protocol error" (L88-L90) | handlers.rs:57-63 compares the wl_surface role | OK | - | yes | - |
| 3 | export_toplevel: "xdg_exported.handle will be sent immediately"; "A surface may be exported multiple times" | handlers.rs:66-80 | OK | - | - | - |
| 4 | exported: "Destroying the xdg_exported invalidates any relationship the importer may have established" (L148-L150) | `destroyed` (handlers.rs:~99-105) -> `invalidate_all_relationships` | PARTIAL: only `requested_child` (the last child) is reset, see C-006 | S3 | yes | keep a list of (child, imported) |
| 5 | exported surface destroyed -> export ends | client export: no destruction hook | KNOWN: B-104 | - | - | - |
| 6 | import_toplevel: new_id created; unknown handle: "destroyed" event "if the handle used for importing was invalid" (L193-L195) | handlers.rs:146-170 sends `destroyed()` for an unknown handle | OK | - | - | - |
| 7 | imported.destroyed: "The imported surface handle has been destroyed and any relationship set up has been invalidated ... if the exported surface or the exported surface handle has been destroyed" | `imported_by` is filled (handlers.rs:162) but never iterated to send the event; `invalidate_relationship_for` (:261-312) only clears the parent | VIOLATED (C-004) | S3 | yes | in `ExportedUserData::destroyed` and `unexport`, send `destroyed` to each in `imported_by` |
| 8 | set_parent_of: "The passed surface must be an xdg_toplevel equivalent, otherwise an invalid_surface protocol error is sent" (L181-L183) | handlers.rs:189-217: the check is `states.data_map.get::<XdgToplevelSurfaceData>()` being Some; a surface without it makes the whole block a no-op, no error | VIOLATED (C-005) | S3 | yes | else-branch: `invalid = true` |
| 9 | set_parent_of: `child == exported surface` | handlers.rs:200-202 calls `is_valid_parent(&child, parent)` inside `with_states(&child)`; `is_valid_parent` (shell/mod.rs:36-39) calls `get_role(parent)` which locks the same surface mutex (compositor/tree.rs:167-186 `with_states` holds it) | VIOLATED (C-001): self-deadlock, compositor hangs. Trigger: client exports its own toplevel, imports the handle, `set_parent_of(own surface)` | S1 | yes | call `is_valid_parent` before `with_states`, or compare `child == parent` first |
| 10 | set_parent_of "same stacking and positioning semantics as xdg_toplevel.set_parent" (L183-L185) | handlers.rs:196-205 sets `role.parent`; loop check via `is_valid_parent` | OK except mapped-parent rules (C-012) | S3 | yes | - |
| 11 | imported.destroy: "Any relationship that may have been set up will at this point be invalidated" (L173-L175) | handlers.rs:240-251 invalidates only if this imported object is `requested_by` (the last one) | VIOLATED (C-006): two imports (or two set_parent_of calls) leave the earlier child parented | S3 | yes | store `Vec<(child, imported)>` |
| 12 | importer/exporter destroy | `Destroy => {}` (handlers.rs:~94,~182) | OK | - | - | - |
| 13 | `_ => {}` arms for unknown requests | harmless | OK | - | - | - |

## xdg-system-bell-v1 (xdg_system_bell_v1 v1; code xdg_system_bell.rs)

| # | XML rule | code | verdict | sev | client | fix |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | global v1 | :58 | OK | - | - | - |
| 2 | ring: "The passed surface should correspond to a toplevel like surface role, or be null" (~L50-L53) | :92-94 forwards `Option<WlSurface>` unchecked ("should", no error) | OK (handler must not assume a role) | S4 | yes | - |
| 3 | ring rate | forwarded unthrottled | KNOWN: B-125 | - | - | - |
| 4 | destroy | :95 | OK | - | - | - |

## ext-foreign-toplevel-list-v1 (list v1, handle v1; code foreign_toplevel_list/mod.rs)

| # | XML rule | code | verdict | sev | client | fix |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | global v1 | :315-321 | OK | - | - | - |
| 2 | "the compositor must create a new handle object for each mapped toplevel" for each list instance | :382-397 (new toplevel) and :460-481 (on bind) | OK | - | - | - |
| 3 | handle init order: toplevel event, then identifier, title, app_id, done | :265-277 and :395-396 | OK | - | - | - |
| 4 | "If the compositor sends finished ... must not send any more toplevel events" (L61-L63, L97) | stop: :502-505 removes the instance from `list_instances` first, then sends `finished` | OK (a second `stop` sends `finished` twice; harmless) | S4 | yes | guard with a flag |
| 5 | closed: "The server will emit no further events ... after this event"; done "must not be sent after closed" (L148-L149, L165-L166) | :73-85 drains instances before sending closed | OK | - | - | - |
| 6 | "Any requests received aside from the destroy request must be ignored" | handle has only destroy | OK | - | - | - |
| 7 | identifier: "up to 32 printable ASCII bytes", "must not be empty", "must not be reused" (L190-L204) | :368-373 `assert!` non-empty, <=32, `is_ascii()` (control bytes pass); uniqueness not enforced | partial (C-030 S4); panic on bad identifier is KNOWN: B-114 | S4 | no (compositor call) | check printable and track used ids |
| 8 | identifier sent only at creation | only in `init_new_instance` | OK | - | - | - |
| 9 | "When a handle is destroyed, a new handle may not be created by the server until the toplevel is unmapped and then remapped" (~L123-L125) | no re-creation for the same list instance | OK | - | - | - |
| 10 | handles of a dead handle keep growing | `toplevels` only shrinks on bind / `cleanup_closed_handles` | KNOWN: B-114 | - | - | - |
| 11 | `unreachable!()` arms (:507, :531) | enum has only these requests | OK | - | - | - |
| 12 | `matches()` locks two mutexes in argument order (:260-263) | deadlock only with two threads | S4 latent | - | no | lock by pointer order |

## wlr-layer-shell-unstable-v1 (zwlr_layer_shell_v1 v5, zwlr_layer_surface_v1 v5; code shell/wlr_layer/*, desktop/wayland/layer.rs)

| # | XML rule | code | verdict | sev | client | fix |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | global v5 | mod.rs:232 | OK | - | - | - |
| 2 | get_layer_surface: "assigns the role ... or raises a protocol error if another role is already assigned" | handlers.rs:~76-80 `role` | OK | - | yes | - |
| 3 | error `invalid_layer` | handlers.rs:~65-73 | OK | - | yes | - |
| 4 | "Creating a layer surface from a wl_surface which has a buffer attached or committed is a client error" (L45-L46), `already_constructed` | never raised | KNOWN: S-007 | - | - | - |
| 5 | a second layer surface for the same wl_surface | handlers.rs:~92-104 `!inserted` branch replaces `attributes.surface` | KNOWN: B-132 | - | - | - |
| 6 | "any attempts to attach or manipulate a buffer prior to the first configure ... errors"; initial commit w/o buffer; ack before buffer | wlr_layer/mod.rs:535-543 posts `invalid_surface_state` | OK | - | - | - |
| 7 | set_size: "You must set your anchor to opposite edges in the dimensions you omit; not doing so is a protocol error" (L128-L131), `invalid_size` | mod.rs:494-508 at every commit on the pending state | OK | - | yes | - |
| 8 | set_size values are `uint` | handlers.rs:~165 `width as i32` | KNOWN: B-133 | - | - | - |
| 9 | set_anchor: invalid bitfield -> `invalid_anchor` | handlers.rs:~170-180, types.rs:~145-156 | OK | - | yes | - |
| 10 | set_exclusive_zone "A positive value is only meaningful if anchored to one edge or an edge and both perpendicular edges ... otherwise treated as zero"; -1, 0 | types.rs:~190-205; desktop/wayland/layer.rs:311-317, 373-397 uses `effective_exclusive_edge` (:467-485) | OK | - | - | - |
| 11 | "The exclusive zone includes the margin" | layer.rs:378-391 `amount + margin` | OK | - | - | - |
| 12 | margin: "Setting this value for edges you are not anchored to has no effect" | layer.rs:320-331 only for anchored edges | OK | - | - | - |
| 13 | margin / zone arithmetic with client i32 | layer.rs:270-399 `Saturating` mostly; `(source.size.w.0 - size.w.0)/2` plain | KNOWN: B-134 | - | - | - |
| 14 | keyboard_interactivity values; `invalid_keyboard_interactivity`; `on_demand` "since=4" (L246) | types.rs:113 accepts value 2 on any bound version | VIOLATED (C-018) | S4 | yes | reject `OnDemand` if `layer_surface.version() < 4` |
| 15 | set_layer (since 2) double-buffered | handlers.rs:~190-200 pending | OK | - | - | - |
| 16 | set_exclusive_edge (since 5): "The edge must be one the surface is anchored to, otherwise invalid_exclusive_edge" (L402) | checked at commit mod.rs:510-518; multi-edge value -> handlers.rs:~212-217; unknown bits -> `invalid_anchor` (C-026) | OK (+ C-026 S4) | S4 | yes | - |
| 17 | exclusive-edge `unreachable!()` in layer.rs:394, 481, 483 | edge has exactly one bit (set only if `count_ones()==1`), anchor complement of 3 bits is one bit | OK | - | - | - |
| 18 | get_popup: "This popup should have been created via xdg_surface::get_popup with the parent set to NULL, and this request must be invoked before committing the popup's initial state" (L283-L285) | handlers.rs:~212-232 overwrites `parent` without checks | KNOWN: B-135; the "before initial commit" rule is MISSING (S4) | S4 | yes | require `parent.is_none()` and `!initial_configure_sent` |
| 19 | get_popup `make_surface_handle(..).unwrap()` after a successful `upgrade` | no panic window (single thread) | OK | - | - | - |
| 20 | ack_configure semantics; error code on a wrong serial | handlers.rs:~236-262 `invalid_surface_state`; same retain as xdg | OK | - | - | - |
| 21 | "Attaching a null buffer to a layer surface unmaps it ... returns to the state it had right after get_layer_surface" (L113-L117) | mod.rs:552-569 resets role and pending state but keeps `pending.layer` (the last `set_layer`) | VIOLATED (C-019) | S4 | yes | restore the layer given at creation |
| 22 | closed: "Further changes to the surface will be ignored" (L359-L360) | `send_close` (mod.rs:397) only sends the event; requests keep updating state | MISSING (C-020) | S4 | yes | set a closed flag; return early in the request handlers |
| 23 | configure: width/height `uint` | mod.rs:391 `width as u32` of an i32 that the compositor produced (`size.max(0)` at layer.rs:399) | OK | - | - | - |
| 24 | destroy cleanup | handlers.rs:~268-296 removes from `known_layers`, `reset()`, cached states | OK | - | - | - |
| 25 | double-buffered layer state | `LayerSurfaceCachedState` | OK | - | - | - |
| 26 | arrange order of exclusive surfaces | layer.rs:276-284 | KNOWN: B-083 | - | - | - |
| 27 | `LayerSurface::eq` compares wl_surface only | mod.rs:295-300 | KNOWN: B-132 | - | - | - |
| 28 | `states.data_map.get::<LayerSurfaceData>().unwrap()` in the hook | hook is added only after the data is inserted (handlers.rs:~104-111) | OK | - | - | - |

## ext-session-lock-v1 (manager v1, lock v1, lock surface v1; code session_lock/*)

| # | XML rule | code | verdict | sev | client | fix |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | global v1 | mod.rs:72,110 | OK | - | - | - |
| 2 | "In response to the creation of this object the compositor must send either the locked or finished event" (L72-L74) | mod.rs:219-227 (`Drop` sends finished) and :244-249 (`lock()` sends locked) | OK provided the handler always consumes or drops the `SessionLocker` | - | - | - |
| 3 | "finished ... must never be sent more than once" (L169-L170) | only in `Drop`, `lock` taken once | OK | - | - | - |
| 4 | another client already holds the lock: "finished ... because there is already another ext_session_lock_v1 object held" | `Request::Lock` (mod.rs:163-169) does not look at `lock_status`; the handler is trusted to drop the locker. If it calls `lock()` while `Locked` by another object the status is overwritten (mod.rs:246) | VERIFY (C-031) S3: sysdeck-wm `lock()` must refuse when status is not Unlocked | S3 | yes | check status in the lib and send finished |
| 5 | "If the locked event is sent, making the destroy request is a protocol error" (L131-L133) | lock.rs:134-139 `invalid_destroy` | OK | - | yes | - |
| 6 | unlock_and_destroy "protocol error ... if the locked event has not been sent" (L238-L240), `invalid_unlock` | lock.rs:125-133 uses `is_locked_by(lock)` | OK | - | yes | - |
| 7 | `locked` only after a locked frame was presented | `SessionLocker::lock` is the compositor's call | policy (handler) | - | - | - |
| 8 | lock destroyed by the client before `locked` | mod.rs:244-249 sets `Locked(lock.clone())` for a dead object (destroyed() already ran at lock.rs:~140-150 and saw `Unlocked`); nothing can ever unlock | VERIFY (C-011) S3: test = `lock` then `destroy` at once while the handler holds the locker | S3 | yes | in `lock()` return/finish if `!lock.is_alive()` |
| 9 | "If the client dies while the session is locked, the compositor must not unlock" | lock.rs:~140-150 sets `Defunct` | OK | - | - | - |
| 10 | defunct recovery | | KNOWN: B-118 | - | - | - |
| 11 | get_lock_surface: "already has a role ... protocol error" (L199) `role` | lock.rs:54-57 `give_role` (error only for another role) | PARTIAL: same-role surface accepted (C-010) | S3 | yes | check `get_role(&surface).is_some()` before give_role |
| 12 | "already has a buffer attached or committed" (L199-L200) `already_constructed` | lock.rs:61-73 checks pending and current `NewBuffer` | OK | - | yes | - |
| 13 | "more than one lock surface for a given output is a duplicate_output protocol error" | lock.rs:75-87 per lock object, entries removed on surface destroy (surface.rs:~79-84) | OK | - | yes | - |
| 14 | "On binding this interface the compositor will immediately send the first configure event" (L245-L246) | lock.rs:~107-117 `send_configure` -> surface.rs:217-251: `get_pending_state` returns None if `server_pending` is None; with a missing output (no `new_surface` call) or a handler that never calls `with_pending_state`, no configure is sent | VIOLATED (C-009) | S3 | yes (output unplug race) | send the configure even with an empty state, or default `server_pending` to Some |
| 15 | "Committing the surface before acking the first configure is a protocol error" | surface.rs:318-323 `CommitBeforeFirstAck` | OK (but see 14: client killed for a configure never sent) | - | - | - |
| 16 | "Committing the surface with a null buffer at any time is a protocol error" | surface.rs:368-373 | OK | - | yes | - |
| 17 | "Failing to match these surface dimensions in the next commit after acking a configure is a protocol error" (L320-L322) | surface.rs:~330-366 only when a new buffer is attached; viewport dst honored; `buffer_dimensions` None skips | VERIFY (C-028) S4: test = ack a new size, commit with no new buffer | S4 | yes | also check existing buffer on commit |
| 18 | ack_configure: "error to issue multiple ack_configure requests referencing the same configure or ... older than the last" -> invalid_serial (L286-L289) | surface.rs:~100-125, :~188-200 same retain logic | OK | - | yes | - |
| 19 | request on a destroyed lock | `ack` uses `self.surface.upgrade()` | OK | - | - | - |
| 20 | repeated `get_lock_surface` per wl_surface adds one more pre-commit hook each time (lock.rs:~110 unconditional `add_pre_commit_hook`) | VIOLATED (C-010) | S4 | yes | add the hook only when `inserted` |
| 21 | `unreachable!()` arms (lock.rs:~151, surface.rs:~71) | enum complete | OK | - | - | - |
| 22 | lock surface destroy "If a lock surface on an active output is destroyed before unlock, the compositor must fall back to rendering a solid color" | policy; `LockSurface::alive` is wl_surface only | VERIFY in sysdeck-wm | S4 | no | - |

## security-context-v1 (manager v1, context v1; code security_context/*)

| # | XML rule | code | verdict | sev | client | fix |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | global v1; "Compositors should forbid nesting ... by not exposing the global to clients with a security context attached, or by sending the nested protocol error" | filter closure given by the caller (mod.rs:70-84); `nested` never raised by the lib | VERIFY (S3): sysdeck-wm filter must exclude sandboxed clients | S3 | yes | - |
| 2 | `invalid_listen_fd`: "listen_fd must be ready to accept ... client must call bind and listen" | mod.rs:139-145 `SO_ACCEPTCONN` check | OK for "is a listening socket"; family not checked: a listening TCP/vsock socket is accepted and `UnixListener::accept` then fails with `InvalidInput` after the connection was taken | VIOLATED (C-007) | S3 | yes (clients that see the global) | check `getsockname` family == AF_UNIX and type SOCK_STREAM |
| 3 | accept loop: errors | listener_source.rs:62-67 `Err(e) => return Err(e)` for ECONNABORTED, EMFILE, EINTR, the C-007 InvalidInput | VIOLATED (C-007): `process_events` returns Err, calloop dispatch fails; same pattern as B-130 | S3 | yes | log and `PostAction::Continue`; bound the accept loop |
| 4 | "The compositor must continue to accept connections when the Wayland client which created the security context disconnects" | listener source is independent of the protocol object | OK | - | - | - |
| 5 | close_fd "will signal hangup when the compositor should stop accepting" | listener_source.rs:~75 any readable event on close_fd removes the source (data written to the pipe also stops it) | KNOWN: B-008 | - | - | - |
| 6 | wrong close_fd type | listener_source.rs:~28-34 returns Err -> mod.rs:227-229 only logs; client not told, nothing listens | C-027 S4 | S4 | yes | raise `invalid_metadata`-like error or `invalid_listen_fd` |
| 7 | set_sandbox_engine / set_app_id / set_instance_id twice: `already_set` | mod.rs:189-215 posts and does not return (value overwritten, client killed) | OK (B-010 pattern) | S4 | yes | add `return` |
| 8 | `already_used` after commit | mod.rs:176-186 | OK | - | yes | - |
| 9 | `invalid_metadata` | never raised | KNOWN: S-016 | - | - | - |
| 10 | commit: `data.take().unwrap()` | guarded by `let Some(builder) = &mut *data` earlier | OK | - | - | - |
| 11 | `create_listener` `unreachable!()` | cannot happen | OK | - | - | - |
| 12 | contexts per client unbounded | each needs two fds and a calloop source | S4 (no new ID, fd limit protects) | S4 | yes | optional cap |

---

## Counts

Rules listed in tables: about 330 rows (OK about 190).
New findings: 30 (C-001..C-030): S1 2 (C-001 sure, C-002 depends on the handler calling `track_popup`/`find_popup_root_surface`), S2 0, S3 12 (C-003..C-012, C-022, C-031 folded into the table of ext-session-lock as VERIFY), S4 16.
Rows marked KNOWN: B-008, B-009, B-010, B-080, B-081, B-083, B-104, B-109, B-114, B-118, B-125, B-131, B-132, B-133, B-134, B-135, S-001, S-002, S-003, S-007, S-010, S-011, S-013, S-014, S-016, S-017, S-018, S-019.
VERIFY rows (need a test): C-002 handler path, C-011, C-022, C-028, C-031, xdg_surface row 23 (requests after wl_surface destroy), xdg_toplevel rows 8 and 14 (handler behavior), decoration row 8 (handler must send configure), xdg_popup row 20.

Suggested verification tests (decide the VERIFY rows):
- C-001: client exports its toplevel, imports the handle, `set_parent_of(own wl_surface)`; expect a hang (compositor stops answering).
- C-002: `get_xdg_surface(S)`, `get_popup(parent=that same xdg_surface, positioner(size 10x10, anchor_rect 1x1))`; then a commit; observe the compositor thread spinning in `find_popup_root_surface`.
- C-003: map a popup (ack, buffer), commit a null buffer, commit again without buffer; expect the client to be killed with `not_constructed`.
- C-011: `lock`, then `destroy` in the same flush while the handler delays `SessionLocker::lock`; afterwards the session must stay lockable/unlockable.
- C-009: two outputs, unplug one while the client sends `get_lock_surface` for it; expect no configure and a kill on the first commit.
- C-022: client X: menu popup with grab open; client Y sends a grab for a popup whose parent is its toplevel before X is dismissed.

## Rules I could not check, and why

- xdg_toplevel move / resize / show_window_menu / set_fullscreen serial and seat validation, the maximize/fullscreen/minimize answers, `suspended`, `constrained_*`, `configure_bounds` values, `wm_capabilities` content: the library only forwards to `XdgShellHandler` (policy lives in sysdeck-wm, a different repository, not read).
- "popup grab ... keyboard focus to the topmost grabbing popup", pointer/touch owner-events during a grab (desktop/wayland/popup/grab.rs lines 200-732, `PopupPointerGrab`, `PopupKeyboardGrab`, `PopupTouchGrab`): read only the grab bookkeeping (lines 30-200) and grep'd the rest for panics; full input-behavior read not done.
- Exclusive-zone and layer placement results, `layer_under`, focus on `keyboard_interactivity` (exclusive, on_demand ordering between layers), inheritance of keyboard interactivity by layer popups: compositor policy in sysdeck-wm.
- xdg_activation: validity policy (serial, recency, focus-stealing) and token cleanup are handler decisions (`token_created`, `request_activation`).
- ext_session_lock: rendering rules ("must blank all outputs", "locked only after a locked frame was presented", solid-color fallback, input restriction while locked): in the renderer/input paths of sysdeck-wm and the DRM code, outside my files.
- security_context: nesting prevention and metadata validation depend on the filter and `context_created` handler in sysdeck-wm.
- desktop/wayland/utils.rs (532 lines) and the rest of desktop/wayland/window.rs and layer.rs 560-790 (surface-tree helpers, frame callbacks, presentation feedback, `output.enter/leave`): not protocol state machines for my interfaces; skimmed only by search for geometry/unwrap.
- Behavior of `wayland-backend` for a request handler that returns without `data_init.init` after `post_error` (all "post_error then return" paths): assumed the client is killed and no panic follows, as the task statement allows; a test with a bad client confirms.
- Whether `Resource::is_alive`/`data()` on a destroyed wl_surface can panic (xdg_surface row 23): `with_states` code read (compositor/tree.rs:167), no test run.
