# proto-D: data, output and text protocols, audited against the XML

Repo: the fork. All paths below are relative to `src/` unless absolute. Read-only audit; nothing run.
Columns: # | XML rule | code | verdict | sev | client-reachable | one-line fix.
Verdicts: VIOLATED, MISSING (rule never enforced), OK, VERIFY, KNOWN:ID.
Code abbreviations: `dd/mod.rs` = wayland/selection/data_device/mod.rs, `dd/device.rs`, `dd/source.rs` likewise; `sel/` = wayland/selection/.

Note: wayland-backend does NOT check `since` on outgoing events (server_impl/client.rs:121-161), so an event sent above the object version is a spec violation, not a panic.

---

## wl_data_device_manager (wayland.xml:1080-1151; advertised v3, dd/mod.rs:588)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| M1 | `create_data_source` new_id must be created | dd/mod.rs:818-820 `data_init.init` | OK | - | - | - |
| M2 | `get_data_device` new_id must be created | dd/mod.rs:821-841: when `Seat::from_resource` is None only `error!` and returns, `id` never initialised (backend panic). Same pattern in primary_selection/mod.rs:394-399, ext_data_control/mod.rs:239-245, wlr_data_control/mod.rs:245-251. Not listed in B-111/B-139 (those name text_input, input_method, tablet, keyboard_shortcuts_inhibit) | VIOLATED | S4 | no (needs a removed seat; seats never removed) | `post_error`/init an inert device instead of returning |
| M3 | v4 adds `release` destructor on the manager; global is v3 | dd/mod.rs:588 | OK (version gating; v4 request simply not offered) | S4 | - | bump to 4 and ignore |
| M4 | `dnd_action` enum bitfield none/copy/move/ask | `DndAction::vec_from_wl` dd/mod.rs:169-180 | OK | - | - | - |
| M5 | "action events with a none action will be sent to both source and destination if there is no match" | dd/mod.rs:343-367 (`action` only when `chosen != data.chosen_action`, initial value `empty`) so a no-match start never emits `action(none)` to either side | VERIFY | S4 | yes | test: dest sets_actions with no overlap, expect `action(0)` |

## wl_data_source (wayland.xml:764-917)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| S1 | `offer`: add mime types, several times | dd/source.rs:65-67 pushes with no cap, no dedupe | KNOWN:B-102 | S3 | yes | cap 1024, dedupe |
| S2 | `set_actions`: "dnd_actions must contain only values of the enum, otherwise it will result in a protocol error" (invalid_action_mask) | dd/source.rs:68-75: `WEnum::Unknown` only `error!()`, no post_error. S-008 lists only the offer side; the source side is not in S-xxx | MISSING | S4 | yes | `post_error(InvalidActionMask)` |
| S3 | `set_actions`: "must be made once only, and can only be made on sources used in drag-and-drop ... before start_drag. Attempting to use the source other than for drag-and-drop will raise a protocol error" (invalid_source) | dd/source.rs:61-76 accepts any number of calls at any time; `invalid_source` never raised anywhere (grep) | MISSING | S4 | yes | track `actions_set` and `used`, raise InvalidSource |
| S4 | `target` event: "Sent when a target accepts pointer_focus or motion events ... type is NULL ... feedback during drag-and-drop" | `Source::accepted` is a no-op default (input/dnd/mod.rs:71-73) and `impl Source for WlDataSource` (dd/source.rs:118-150) does not override it, so `target` is never sent. Offer `accept` calls `source.accepted()` (dd/mod.rs:271-274 region) into the void. Only feedback channel for v1/v2 sources | MISSING | S3 | yes | implement `accepted` -> `self.target(mime)` and send `target(None)` on enter/leave |
| S5 | `send` event with fd | dd/source.rs:131-134 | OK | - | - | - |
| S6 | `cancelled`: "For objects of version 2 or older, cancelled will only be emitted if the data source was replaced" | `Source::cancel` sends unconditionally, no version test (dd/source.rs:142-144); called from DnD cancel/drop paths (input/dnd/grab.rs:287,312) and offer destroy (dd/mod.rs:296-298) | VIOLATED | S4 | yes | gate on `version() >= 3` for the DnD callers, keep for selection replacement |
| S7 | `action` is since 3 | `choose_action` sends `self.action()` with no version test (dd/source.rs:127-129; also `disable()` dd/mod.rs:392-394 sends action(none) to every source) | VIOLATED | S4 | yes | `if version() >= EVT_ACTION_SINCE` |
| S8 | `dnd_drop_performed`, `dnd_finished` since 3 | gated dd/source.rs:136-149 | OK | - | - | - |
| S9 | "If source is destroyed, the drag-and-drop session will be cancelled" (start_drag, wayland.xml:942-943) | `DataSourceUserData::destroyed` (dd/source.rs:83-109) handles only used_sources/selection. `DnDGrab` keeps `Arc<WlDataSource>` (input/dnd/grab.rs:43) and never checks `data_source.alive()` in `update_focus`/`button`/`drop` (grab.rs:222-330). Drag goes on with a dead source: offers are created from its stale metadata, drop may report `validated`, events go nowhere | MISSING | S3 | yes (client destroys source or dies mid-drag) | in `destroyed` end the pointer/touch grab, or check `alive()` at the top of motion/button |
| S10 | destroy cleanup | dd/source.rs:83-109 removes from `used_sources`, clears clipboard if it was the selection (`set_clipboard_selection(None)` re-broadcasts) | OK | - | - | - |
| S11 | request `destroy` destructor | dd/source.rs:76 | OK | - | - | - |

## wl_data_offer (wayland.xml:571-762)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| O1 | `accept`: v>=3 "determines the final result ... if no mime accepted the DnD is cancelled"; v<=2 feedback only | dd/mod.rs:260-275 sets `accepted` from the mime check; `accepted` starts `true` (dd/mod.rs:440) so a v<3 offer is validated whatever the target did | KNOWN:B-112 | S4 | yes | start `false` for v>=3 only, keep for v<3 |
| O2 | `accept` after `finish` is an error | dd/mod.rs:276-292 (`InvalidFinish` only when `source` is None and `finished`) | OK | - | - | - |
| O3 | `receive` may happen many times, before and after drop | dd/mod.rs:276-291 `valid` needs `data.active`; `active` stays true after drop until `finish`/`disable` | OK | - | - | - |
| O4 | `receive` with mime not offered | silently ignored, fd dropped (closed) dd/mod.rs:281-287 | OK (no error defined) | - | - | - |
| O5 | selection offers: `receive` | sel/offer.rs:126-193 checks `contains_mime_type`, sends to source or compositor | OK | - | - | - |
| O6 | `destroy` after drop for a v1/v2 offer | dd/mod.rs:294-299: `if dropped && !finished { source.cancel() }`. A v<3 destination never calls `finish`; destroying the offer after a successful drop is the normal end, so the source gets `cancelled` and, being v3-capable, treats the drop as failed (it is also never sent `dnd_finished`) | VIOLATED | S3 | yes (any v1/v2 destination) | only cancel when `offer.version() >= 3` |
| O7 | `finish`: "error to perform this request after a NULL mime type has been set in accept or no action was received" (invalid_finish) | no-action case: dd/mod.rs:301-306 OK. NULL-mime case: dd/mod.rs:308-318 just skips `source.finished()` when `!accepted`, no error | MISSING | S4 | yes | `post_error(InvalidFinish)` when `!data.accepted` |
| O8 | `finish` "untimely" (enum invalid_finish "finish request was called untimely") | `finish` before `drop` is accepted and sends `dnd_finished` to the source mid-drag (dd/mod.rs:308-318 does not test `data.dropped`) | VERIFY | S4 | yes | test: finish right after enter with a chosen action |
| O9 | "If finish is received for a non drag and drop operation, invalid_finish is raised" | selection offers: sel/offer.rs:126-175 returns `None` for every request except `receive` (lines 145,154,163,172), so `finish` on a selection offer is ignored | MISSING | S4 | yes | raise InvalidFinish in the Core branch |
| O10 | `set_actions` "can only be made on drag-and-drop offers, a protocol error will be raised otherwise" (invalid_offer) | same: ignored on selection offers (sel/offer.rs:145); `InvalidOffer` never used | MISSING | S4 | yes | raise InvalidOffer |
| O11 | `set_actions`: dnd_actions only enum values, else invalid_action_mask; preferred single value else invalid_action | unknown bits -> `unwrap_or(None)` (dd/mod.rs:324-326); multi-bit preferred -> InvalidAction OK (dd/mod.rs:329-341). Unknown bits in preferred also become None and pass | KNOWN:S-008 | S4 | yes | raise errors on `Unknown` |
| O12 | `set_actions`: "If the preferred action is not in the wl_data_offer.source_actions mask, an error will be raised" | no check (dd/mod.rs:343-367); preferred outside the source mask just yields a different/none action | MISSING | S4 | yes | InvalidAction when `preferred` set and not in source mask (verify wlroots behaviour first) |
| O13 | `set_actions` after `finish` is an error | dd/mod.rs:369-375 | OK | - | - | - |
| O14 | `offer` events right after creation; `source_actions` since 3 | dd/mod.rs:476-483 (version-gated) | OK | - | - | - |
| O15 | `action` event only for v>=3, "only one action (or none)" | dd/mod.rs:361-364 gated; `.expect("single value")` at 366-368 | KNOWN:B-082 | S4 | no | return early instead of expect |
| O16 | "`action` no longer emitted after drop ... compositor shall no longer induce a different action" | `set_actions` after drop still emits when chosen changes (dd/mod.rs:360-364), allowed by the ask clause; compositor modifier-driven changes only from `Source`, none after drop | OK | - | - | - |
| O17 | "`source_actions` ... anytime the source changes its offered actions" | dd/mod.rs:515-526 sends on motion only, i.e. a source `set_actions` change is delivered at the next motion, not immediately (and the source cannot change it anyway: S3 above) | OK | S4 | - | - |
| O18 | `destroy` destructor, state cleanup | dd/mod.rs:223-230 empty `destroyed`; offers hold `Arc<S>` until destroyed | OK | - | - | - |
| O19 | mime_types per offer | one `offer` event per mime, uncapped (B-102) | KNOWN:B-102 | S3 | yes | cap |

## wl_data_device (wayland.xml:919-1078)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| D1 | `start_drag`: "origin surface is the surface where the drag originates and the client must have an active implicit grab that matches the serial" | dd/device.rs:81 and :114 call `pointer.has_grab(serial)`/`touch.has_grab(serial)` which only compare `serial` with the current grab serial (input/pointer/mod.rs:208-210, input/touch/mod.rs:314-316). `origin` is never compared with the grab focus and the requesting client is never compared with the grab owner. Serials are a global sequential u32 counter, so a second client can guess the live button serial and start a drag with its own source while another client's implicit grab is active. A second `start_drag` with the same serial during an active DnD also passes (the DnD grab carries that serial) | VIOLATED | S3 | yes | require `grab_start_data().focus` surface == `origin` (or same client) |
| D2 | `start_drag`: icon "given the role of a drag-and-drop icon. If the icon surface already has another role, it raises a protocol error" | dd/device.rs:83-88, 116-121 `give_role` -> `Error::Role`; but the error is skipped when no grab matches (silent deny at :145) | OK | - | - | - |
| D3 | `start_drag` denied (no matching grab) | dd/device.rs:145 only `debug!`; source not cancelled, icon unroled. Spec defines no error | OK | S4 | yes | send `cancelled` to the source |
| D4 | "The given source may not be used in any further set_selection or start_drag requests. Attempting to reuse ... may send a used_source error" | dd/device.rs:66-77 and :160-170: comment says "no-one enforces it"; `Error::UsedSource` never posted; `used_sources.insert` overwrites | MISSING (spec says "may") | S4 | yes | `if insert().is_some() { post_error(UsedSource) }` |
| D5 | `set_selection`: serial of the triggering event | dd/device.rs:147-... checks keyboard focus only, serial ignored | KNOWN:B-124 | S4 | yes | design decision |
| D6 | `set_selection` NULL unsets | dd/device.rs:176-... `set_clipboard_selection(None)` | OK | - | - | - |
| D7 | `selection` event: "sent immediately before receiving keyboard focus and when a new selection is set while the client has keyboard focus. Switching surface within the same client doesn't send a new selection" | sel/seat_data.rs:48-57 (`set_clipboard_focus` only on client change), :79-95; ordering data_offer -> offer* -> selection at seat_data.rs:181-199 | OK | - | - | - |
| D8 | "selection ... immediately before receiving keyboard focus": caller must call `set_data_device_focus` before `wl_keyboard.enter` | no caller in this repo (grep shows none outside sel/); sysdeck-wm must do it | VERIFY | S4 | no | test: focus change, check event order on a client |
| D9 | `data_offer` introduces offer; offer events follow immediately | dd/mod.rs:476-485, seat_data.rs:181-199 | OK | - | - | - |
| D10 | "data_offer is valid until a new data_offer or NULL is received or until the client loses keyboard focus" | an old selection offer keeps working after focus loss: `OfferReplyData` (sel/offer.rs:177-193) has no focus or generation check; a background client holding an old offer can still `receive` | MISSING | S4 | yes | track focus generation in `OfferReplyData` |
| D11 | `enter`: serial, surface, x, y, offer (null allowed) | dd/mod.rs:445-452 client-local: `enter(.., None)`; remote: offer created, `enter(Some)` at :485 | OK | - | - | - |
| D12 | `leave`: "client must destroy the offer introduced at enter" | after a drop, `leave` is sent right after `drop` (input/dnd/grab.rs:300 then :327). A v>=3 destination that obeys `leave` destroys the offer before `finish`, and then `destroy` after drop sends `cancelled` (O6). Smithay-lineage behaviour; the XML does not forbid it | VERIFY | S4 | yes | test with a v3 client: drop, then finish after leave; compare wlroots/weston (neither sends leave after drop) |
| D13 | `motion` time/x/y | dd/mod.rs:529-533 | OK | - | - | - |
| D14 | `drop`: "ended because the implicit grab is removed" | input/dnd/grab.rs:364-371 (all buttons released), :486-494 touch; v>=3 device skipped when no action chosen (dd/mod.rs:555-562) | OK | - | - | - |
| D15 | drop over no surface cancels source ("didn't happen over a surface") | grab.rs:296-315: `validated=false` -> `source.cancel()` | OK | - | - | - |
| D16 | drop with `accept(NULL)` | `drop` is still delivered when an action is chosen (dd/mod.rs:555-566) while the source gets `cancelled` (grab.rs:311-312) | VERIFY | S4 | yes | decide: skip `drop` when `!accepted` |
| D17 | `release` (v2) destructor | dd/device.rs:185-192 plus `destroyed` :194-205 remove the device from seat data | OK | - | - | - |
| D18 | per-seat device, requests on a seat that is gone | dd/device.rs:55-58 returns silently (destructor still handled by backend) | OK | - | - | - |
| D19 | DnD enter delayed until mimes exist | grab.rs:254-262 (empty mime list defers `enter`) - the XML says nothing; harmless | OK | - | - | - |

## zwp_primary_selection_unstable_v1 (primary-selection-unstable-v1.xml; v1, primary_selection/mod.rs:151)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| P1 | manager `create_source`/`get_device` create objects | primary_selection/mod.rs:374-376, 377-401; unmanaged-seat branch leaves `id` uninitialised | VIOLATED (same as M2) | S4 | no | init inert device |
| P2 | device `set_selection`: "previous owner will receive cancelled"; NULL unsets | sel/seat_data.rs:98-111 cancels old source unless same | OK | - | - | - |
| P3 | `set_selection` serial | primary_selection/device.rs:55-... focus only | KNOWN:B-124 | S4 | yes | - |
| P4 | `selection` event ordering (data_offer, offers, selection) and "valid until focus lost" | seat_data.rs:181-199; stale offers not revoked | MISSING (as D10) | S4 | yes | - |
| P5 | source `offer` | primary_selection/source.rs:59-61 uncapped | KNOWN:B-102 | S3 | yes | - |
| P6 | destroy requests on manager, device, offer, source | primary_selection/mod.rs:403, device.rs:83-92, source.rs:49 | OK | - | - | - |
| P7 | source destroyed while current primary | primary_selection/source.rs:60-94 clears and re-broadcasts | OK | - | - | - |
| P8 | `send`/`cancelled` events | sel/source.rs:48-56 | OK | - | - | - |

## gtk_primary_selection (gtk-primary-selection.xml)

Not implemented in this fork (grep for `gtk_primary_selection`/`GtkPrimarySelection` in `src/` finds nothing). Nothing to check.

## ext_data_control_v1 (ext-data-control-v1.xml; v1, ext_data_control/mod.rs:110)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| E1 | manager `create_data_source`, `get_data_device`, `destroy` | ext_data_control/mod.rs:207-249; unmanaged seat leaves `id` uninitialised (:239-245) | VIOLATED (as M2) | S4 | no | - |
| E2 | `set_selection`/`set_primary_selection`: "Attempting to use a previously used source triggers used_source" | ext_data_control/device.rs:49-62, 84-100 (`insert().is_some()` -> UsedSource) | OK | - | - | - |
| E3 | `set_primary_selection`: "compositor will ignore this request if it does not support primary selection" | device.rs:81-83 `if !self.primary { return }` | OK | - | - | - |
| E4 | source `offer`: "Calling this after set_selection is a protocol error" (invalid_offer) | ext_data_control/source.rs:58-61 pushes unconditionally; `InvalidOffer` never posted | KNOWN:S-016 | S4 | yes | track `used`, post_error |
| E5 | "The first selection event is sent upon binding the device" and first primary_selection if supported | ext_data_control/mod.rs:230-237 | OK | - | - | - |
| E6 | `primary_selection` events only "if the compositor supports primary selection" | sel/seat_data.rs:124-125: `ExtDataControl(_) => update_data_control` for Primary too, ignoring the manager's `primary` flag (device.primary false). A device bound to a compositor without primary support still receives later `primary_selection` events | VIOLATED | S4 | yes | filter on `device.primary` in `send_selection` |
| E7 | `finished` "no longer valid" (seat destroyed -> inert) | never sent; seats are never removed | VERIFY | S4 | no | - |
| E8 | `cancelled` when replaced | sel/source.rs:48-52 | OK | - | - | - |
| E9 | offer `receive` many times | sel/offer.rs:126-193 | OK | - | - | - |
| E10 | source mime list | uncapped | KNOWN:B-102 | S3 | yes | - |
| E11 | destroy requests (manager/device/source/offer), source destroyed clears selection | ext device.rs:133-148, source.rs:62-109 | OK | - | - | - |

## zwlr_data_control_unstable_v1 (wlr-data-control-unstable-v1.xml; v2, wlr_data_control/mod.rs:113)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| W1 | manager requests; unmanaged seat leaves `id` uninitialised (:245-251) | wlr_data_control/mod.rs:213-256 | VIOLATED (as M2) | S4 | no | - |
| W2 | `set_selection` used source -> used_source | wlr_data_control/device.rs:47-63 | OK | - | - | - |
| W3 | `set_primary_selection` (since 2), "ignore ... if not supported" | wlr device.rs:81-85 filter by client | OK | - | - | - |
| W4 | source `offer` after `set_selection`: "protocol error" (invalid_offer, wlr xml :199-210) | wlr_data_control/source.rs:57-60 pushes unconditionally | KNOWN:S-016 | S4 | yes | - |
| W5 | primary_selection event since 2 | sel/seat_data.rs:122-124 version-gated | OK | - | - | - |
| W6 | primary filter: a client the compositor denies primary selection (`primary_selection_filter` false) | initial send respects it (wlr mod.rs:241) and `set_primary_selection` is ignored, but later `send_selection(.., Primary, .., true)` goes to every wlr device v>=2 with no filter (seat_data.rs:122-124). A filtered client still reads the primary selection after the first change | VIOLATED | S3 | yes | store the filter result in the device user data and test it in `send_selection` |
| W7 | first selection at bind | wlr mod.rs:238-243 | OK | - | - | - |
| W8 | `finished` when seat destroyed | never sent | VERIFY | S4 | no | - |
| W9 | mime uncapped | - | KNOWN:B-102 | S3 | yes | - |

## wl_output (wayland.xml:2900-3140; advertised v4, output/mod.rs:238)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| Wo1 | binding sends geometry, mode(s), scale, name, description, done | output/handlers.rs:52-100 (order geometry, mode*, name+description (v4), scale, done) | OK | - | - | - |
| Wo2 | `mode`: "there will always be one mode, the current mode" | handlers.rs:54-76: if `modes` is empty or `current_mode` is not in `modes`, no current mode is sent; only `warn!` | VIOLATED | S4 | no (compositor config) | always send `current_mode` |
| Wo3 | `scale`: positive, "may be sent after binding or if the output scale changes" | bind sends `inner.scale.integer_scale()` (handlers.rs:83), but changes send `integer_scale / client_scale` rounded up (mod.rs:280-283). A client with a non-1 `client_scale` gets two different values | VERIFY | S3 | yes | apply the same client_scale division at bind; test with a client_scale != 1 |
| Wo4 | `scale` must be non-zero positive | mod.rs:281 `(x / client_scale).max(1.).ceil() as i32`; `client_scale == 0.0` gives `i32::MAX` | VIOLATED | S4 | no (latent) | clamp client_scale |
| Wo5 | every property change is followed by `done` (v>=2) | mod.rs:284-286 | OK | - | - | - |
| Wo6 | `geometry` sent whenever properties change | mod.rs:277: only when transform or location change; physical size/subpixel/make/model are fixed after creation | OK | - | - | - |
| Wo7 | `mode` re-sent for the new current mode; flags | mod.rs:260-276 | OK | - | - | - |
| Wo8 | `name` once per object; `description` "whenever it changes" | name once at bind (handlers.rs:77-80); no setter exists for description, so it never changes | OK | - | - | - |
| Wo9 | `release` (v3) destructor, state cleanup | handlers.rs:128-141 `destroyed` removes instance | OK | - | - | - |
| Wo10 | name/description only v4, done v2 | handlers.rs:77-86 | OK | - | - | - |
| Wo11 | `wl_surface.enter` for existing surfaces at bind | handlers.rs:88-95 | OK | - | - | - |

## zxdg_output_manager_v1 / zxdg_output_v1 (xdg-output-unstable-v1.xml; v3, handlers.rs / xdg.rs)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| X1 | `get_xdg_output` creates the object for the given wl_output | output/handlers.rs:173 `Output::from_resource(&wl_output).unwrap()` before `init` | KNOWN:B-101 | S2 | yes | return/inert on None |
| X2 | creation burst: logical_position, logical_size, (v2) name, description, (v<3) done | xdg.rs:62-92 | OK | - | - | - |
| X3 | v3: "after all properties have been sent, a wl_output.done event is sent" (on creation and on update) | creation xdg.rs:89-91; update by the caller `wl_change_current_state` (mod.rs:284-286) after xdg update (mod.rs:256-258) | OK | - | - | - |
| X4 | `done` deprecated since 3: not sent for v3 | xdg.rs:85-87, 146-149 | OK | - | - | - |
| X5 | logical_size "is sent after creating" | xdg.rs:68-76 skipped when the output has no current mode | VIOLATED | S4 | no | - |
| X6 | logical_size on scale/mode/transform change; position on location change | xdg.rs:125-140 | OK | - | - | - |
| X7 | logical size rounding | wl_output and layer map disagree | KNOWN:B-108 | S4 | yes | - |
| X8 | destroy requests, instance cleanup | handlers.rs:154-166, :186 | OK | - | - | - |
| X9 | `name`/`description` for v2, once | xdg.rs:79-82 | OK | - | - | - |

## zwp_text_input_v3 (text-input-unstable-v3.xml; XML v2, advertised v1 text_input/mod.rs:67)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| T1 | `get_text_input` creates object | text_input/mod.rs:154-173; `Seat::from_resource(..).unwrap()` first | KNOWN:B-111 | S4 | no | - |
| T2 | enter "must send this event to all" text inputs of the client | text_input_handle.rs:117-126, 23-36 | OK | - | - | - |
| T3 | enter sent again with no leave when the IM or a text input appears | text_input/mod.rs:170-172, input_method/mod.rs:207-209 | KNOWN:B-153 | S4 | yes | - |
| T4 | `leave` "sent before the enter for the new focus"; "after leave compositor must ignore requests from any text input until next enter" | seat/keyboard.rs:277-288 (leave, then `set_focus(None)`); requests discarded without focus (text_input_handle.rs:246-252). But when an IM disappears (input_method_handle.rs:379-385) `leave()` is sent while `focus` stays set, so requests from the client are processed again if an IM comes back before the next real enter | VERIFY | S4 | yes | clear focus or mark "left" in `leave()` |
| T5 | `enable`: "Requests to enable a text input when another text input is enabled on the same seat must be ignored" | text_input_handle.rs:300-303 drops the whole commit if another id is active | OK | - | - | - |
| T6 | `disable` / `destroy`: "Also disables all surfaces enabled through this wp_text_input object" | `destroyed` (text_input_handle.rs:366-390) clears nothing if the client keeps another instance: `active_text_input_id` stays pointing at the dead id and IM is not deactivated | KNOWN:B-147 | S3 | yes | clear `active_text_input_id` when it equals the destroyed id |
| T7 | `enable`/`disable` double buffered, applied on `commit`; "applied in the order of arrival" | text_input_handle.rs:270-275, 295-331 (`pending.enable` last write wins) | OK | - | - | - |
| T8 | "After an enter event or disable request all state information is invalidated" | `pending_state` is not reset on `enter` or at leave (text_input_handle.rs:117-126); a request sent before `leave` and committed after the next `enter` replays old `enable` | VERIFY | S4 | yes | clear `pending_state` of every instance in `enter()` |
| T9 | `set_surrounding_text`: cursor and anchor are byte offsets within text; "Indices must not point to middle bytes"; text max 4000 | text_input_handle.rs:276-278 stores `cursor as u32`, `anchor as u32` unchecked; not checked against `text.len()` or char boundaries | KNOWN:B-146 | S4 | yes | validate or drop |
| T10 | `set_text_change_cause`: unknown value | `unwrap_or(Other)` at :279-283 | OK | - | - | - |
| T11 | `set_content_type`: unknown hint/purpose | `from_bits_truncate`, `unwrap_or(Normal)` at :284-289 | OK | - | - | - |
| T12 | `set_cursor_rectangle`: initial empty = unsupported; negative sizes | :290-294 maps invalid or empty to `None` (indistinguishable from "not sent") | OK | - | - | - |
| T13 | v2: cursor rectangle applied on the next wl_surface.commit | not implemented, global is v1 | OK | - | - | - |
| T14 | `commit`: "must count the number of commit requests from each object and use the count as serial in done" | text_input_handle.rs:232-235 increments always, `done(serial)` at :157-168 uses it; `serial += 1` unchecked (:89) can panic in debug after 2^32 commits | OK (S4 latent overflow) | S4 | yes | `wrapping_add` |
| T15 | requests discarded without IM | :241-244 unless compositor-IM mode | OK | - | - | - |
| T16 | `done` with mismatching serial for discarded state | `done(0)` (text_input_handle.rs:163); a client with serial 0 commits never exists (active implies >=1 commit) | OK | - | - | - |
| T17 | `commit` from an instance that is not the active one with no enable | :321-326 discarded | OK | - | - | - |
| T18 | v2 requests/events (`set_available_actions`, show/hide panel, action, language, preedit_hint) and `invalid_action` | not offered at v1; `_ => unreachable!()` (:362, mod.rs:177) would panic if the global is bumped without handling | OK (latent) | S4 | no | handle before bumping |
| T19 | `preedit_string`/`commit_string`/`delete_surrounding_text` double buffered "reset on done" | forwarded unbuffered from the IM (input_method_handle.rs:262-283); the text input client does the buffering, `done` follows only on IM `commit` | OK | - | - | - |

## zwp_input_method_v2 (+ popup surface, keyboard grab, manager) (input-method-unstable-v2.xml; v1)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| I1 | "There must be no more than one input method object per seat"; newcomer gets `unavailable` as the only event | input_method_handle.rs:58-68 | OK | - | - | - |
| I2 | inert instance: "Any further requests and events except destroy must be ignored" but new_id requests must be created | input_method_handle.rs:237-259: inert `grab_keyboard` shares the active grab state | KNOWN:B-105 | S3 | yes (trusted) | - |
| I3 | `get_input_method` new_id/unwraps | input_method/mod.rs:200 (`Seat unwrap` B-111), :210 `get_keyboard().unwrap()` | KNOWN:B-152 | S3 | no | - |
| I4 | `activate`: resets state; popups visible; surrounding_text/content_type follow before done | input_method_handle.rs:155-178, text_input_handle.rs:332-357 | OK | - | - | - |
| I5 | `deactivate`: "compositor must make all existing popup surfaces invisible until next activate" | input_method_handle.rs:180-198 dismisses and unparents | OK | - | - | - |
| I6 | `deactivate`+`done` sent even when never activated, on every focus enter and leave | seat/keyboard.rs:245-247, 280-282 and text_input_handle.rs:313-319 (a disable commit by an inactive instance) | VERIFY | S4 | yes | only when `active` was set; test IM client counting done events vs its own commit serial (they stay consistent because `Instance::done` bumps serial) |
| I7 | `commit(serial)`: "serial equal to the number of done events already issued ... otherwise proceed but do not change the current state" | input_method_handle.rs:45-48 `done()` bumps; :284-296 compares and forwards `done(discard)` | OK | - | - | - |
| I8 | requests issued in the inactive state "must be accepted" | commit_string/preedit/delete become no-ops without an active text input (:262-283) | OK | - | - | - |
| I9 | `get_input_popup_surface`: role "input_popup"; "if the surface already has an assigned role, the compositor must issue a protocol error" | :297-306 posts error code 0 (no enum in the XML) and returns; killed client, so new_id left uninitialised is acceptable | OK | - | - | - |
| I10 | popup "must be visible if and only if the input method is in the active state" | :307-329: on creation, `new_popup` is called whenever the text input has a focus (`text_input_handle.focus()`), even when the IM is inactive (no text input enabled) | VIOLATED | S3 | yes (trusted) | only call `new_popup` when an active text input exists |
| I11 | popup dismissed when popup object or IM is destroyed; second popup replaces first | `popup_handle.surface` never cleared; replaced without dismissing | KNOWN:B-151 | S3 | yes | - |
| I12 | `text_input_rectangle` event on cursor changes | input_method_handle.rs:133-153; a newly created popup gets none until the next change | VIOLATED | S4 | yes | send the stored rectangle at creation |
| I13 | `grab_keyboard`: "compositor must not further process any event after it has been forwarded"; releasing the object releases the grab | input_method_keyboard_grab.rs:43-105 forwards; `destroyed` (:153-160) unsets the seat grab unconditionally | KNOWN:B-105 | S3 | yes | - |
| I14 | keyboard grab `input` unwrap/underflow | :65 and :85 `inner.grab.as_ref().unwrap()`, `keycode.raw() - 8` | KNOWN:B-149, B-150 | S4 | yes | - |
| I15 | grab `key` "serial number of the key event" | `active_text_input_serial_or_default` replaces the key serial with the text input's commit counter (input_method_keyboard_grab.rs:97-105) when a text input is active; modifiers events do the same | VERIFY | S4 | yes | use `serial` for key/modifiers, test with an IM client that compares |
| I16 | grab `repeat_info` sent on creation, before any key; rate/delay not negative | input_method_handle.rs:349 | OK | - | - | - |
| I17 | grab `keymap` + `modifiers` at grab; keymap re-sent when the seat keymap changes | input_method_handle.rs:350-366; keyboard_grab.rs:49-76 | OK | - | - | - |
| I18 | `destroy`: "Destroys the object and any associated child objects (popup, grab)" | `destroyed` (input_method_handle.rs:379-385) only clears `instance` and sends text-input `leave`; popup and grab children survive | KNOWN:B-151, B-105 | S3 | yes | - |
| I19 | grab `release` destructor | keyboard_grab.rs:166-175 | OK | - | - | - |
| I20 | manager `destroy`: "objects originating from it remain valid" | input_method/mod.rs:225 | OK | - | - | - |
| I21 | `commit_string`/`set_preedit_string` text max 4000 bytes, cursor offsets | forwarded unchecked; indices are not validated against text | VERIFY | S4 | yes | validate `cursor_begin/end` within text and on boundaries |
| I22 | filter: only trusted clients | input_method/mod.rs:178-180 `can_view` | OK | - | - | - |

## zwp_virtual_keyboard_v1 (virtual-keyboard-unstable-v1.xml; v1)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| V1 | manager `create_virtual_keyboard` creates the object; "should present an error when an untrusted client requests a new keyboard" (`unauthorized`) | virtual_keyboard/mod.rs:178-191 inits unconditionally; `unauthorized` never posted. Gating is only by `can_view` (:157-159), which already prevents binding | OK (S4 note: no per-request check) | S4 | no | - |
| V2 | `create_virtual_keyboard` seat arg | stored as `WlSeat` without validation (:182-183); handler decides the seat | OK | - | - | - |
| V3 | `keymap`: fd + size; format from the enum | :237-258; `size` is trusted: `Keymap::new_from_fd(fd, size)` maps `size` bytes of the client file | KNOWN:B-138 | S2 | yes (trusted) | fstat + cap |
| V4 | `keymap` format other than no_keymap/xkb_v1 | :249-257 warn and ignore (the enum value for an error exists only in newer protocol) | OK | S4 | - | - |
| V5 | `key`/`modifiers`: "Keymap must be set before issuing this request" -> `no_keymap` error | :276-282, :323-329 | OK | - | - | - |
| V6 | `key` state values | :287-293 any non-zero is Pressed | OK | - | - | - |
| V7 | `key`: pressed list used to release keys on destroy | :296-306 `Vec::contains` and `push` per request: a client sending N distinct keycodes costs O(N^2) compares and 4N bytes with no bound | VIOLATED | S4 | yes (trusted) | use a `HashSet` and cap at e.g. 256 |
| V8 | all requests share one clock | not checked | OK (unenforceable) | - | - | - |
| V9 | destroy: release held keys, remove device | :348-383 | OK | - | - | - |
| V10 | key code arithmetic | input.rs:163 `saturating_add(8)` | OK | - | - | - |
| V11 | `modifiers` absolute masks | forwarded as `Special(Modifiers)` :331-339; compositor applies | OK | - | - | - |

## tablet-v2 (stable/tablet/tablet-v2.xml; XML v2, advertised v1 tablet_manager/mod.rs:97). Pads are not implemented at all.

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| Tb1 | manager `get_tablet_seat` creates object | tablet_manager/mod.rs:172-186; `Seat::from_resource(..).unwrap()` first | KNOWN:B-139 | S4 | no | - |
| Tb2 | tablet_seat on bind: "sends tablet_added and tool_added events"; tablets, then tools | tablet_seat.rs:23-41 | OK | - | - | - |
| Tb3 | `pad_added` / `zwp_tablet_pad_*` | no pad code anywhere (grep `tablet_pad` finds only virtual_keyboard/input.rs unused types) | OK (feature absent, `pad_added` never sent) | S4 | - | - |
| Tb4 | tablet initial burst: name ("if no descriptive name, this event is not sent"), id (if known), path, done; bustype v2 | tablet.rs:97-118: `name` always sent even when empty; bustype never (v1) | VIOLATED (name) | S4 | no | skip empty name |
| Tb5 | tablet `removed` then client destroys | tablet.rs:150-162 `Drop for WpTabletHandle` | OK | - | - | - |
| Tb6 | tool initial burst: type, hardware_serial "if the physical tool can be identified by a unique serial ... if the tool has no serial number and this event is missing, the tool is tied to the tablet it first comes into proximity with", hardware_id_wacom, capabilities, done | tablet_tool.rs:180-216: `hardware_serial` and `hardware_id_wacom` are sent unconditionally, also with value 0. A tool with no serial is advertised as uniquely identifiable and movable between tablets | VIOLATED | S3 | yes | send only when non-zero |
| Tb7 | tool `done` ends initial burst | tablet_tool.rs:216 | OK | - | - | - |
| Tb8 | `set_cursor`: "only takes effect if the tool is in proximity of one of the requesting client's surfaces"; serial of proximity_in | allow_setting_cursor (tablet_tool.rs:629-668): grab-owner shortcut skips the serial (:639-645), otherwise serial must equal `last_proximity_in` and focus must be the same client | OK | - | - | - |
| Tb9 | `set_cursor` role: "If the surface already has another role or has previously been used as cursor surface for a different tool, a protocol error is raised" | tablet_tool.rs:446-455: shares `CURSOR_IMAGE_ROLE` with wl_pointer cursors, so a pointer-cursor surface passes, and one surface can serve two tools. The role check runs after the serial gate, so a wrong-role surface with a stale serial gets no error | VIOLATED | S4 | yes | track owning tool in surface data; check role before the serial gate |
| Tb10 | `set_cursor` NULL hides; hotspot update with the same surface | :485, :456-481 | OK | - | - | - |
| Tb11 | `proximity_in`: "If any button is logically down when the tool comes into proximity, the button event is sent after proximity_in within the same frame" | input/tablet/tool/mod.rs:862-913 replays down and buttons after proximity_in, `frame_pending` set, frame by caller | OK | - | - | - |
| Tb12 | `proximity_out`: "button release events for each button held, before proximity_out, in the same frame" | tool/mod.rs:915-974 | OK | - | - | - |
| Tb13 | `up`/`down` + proximity ordering; "up, followed by proximity_out and a frame" | tool/mod.rs:939-962 (axis pressure 0, up, proximity_out) | OK | - | - | - |
| Tb14 | `removed`: "If the tool is currently in proximity, a proximity_out event will be sent before the removed event" | `Drop for WpTabletToolHandle` (tablet_tool.rs:376-386) sends `removed` with no proximity_out; reached by `add_tool` overwrite, `remove_tool`, `clear_tools` (input/tablet/mod.rs:470-497, 581-588) while the tool is in proximity | VIOLATED | S3 | no (compositor action, e.g. unplug) | send proximity_out + frame first |
| Tb15 | tool events grouped by `frame` | frame emitted on `frame_pending` (tool/mod.rs:1106-1121) incl. previous focus | OK | - | - | - |
| Tb16 | tool bound while in proximity of that client: replay proximity_in, down, buttons, axes, motion | tablet_tool.rs:219-241 replays proximity_in/down/frame only; `last_proximity_in.unwrap()` (:227), `guard.tablet.unwrap()` (:223) | KNOWN:B-110, B-155, S-015 | S4 | no | - |
| Tb17 | events without a matching `proximity_in` (no wp_tablet for that seat) | motion/down/button/frame go to every instance of the client | KNOWN:B-154 | S4 | yes | - |
| Tb18 | pressure/distance normalised 0..65535, slider -65535..65535 | tablet_tool.rs:303-335 (`as u32` saturating cast; slider `as i32`) | OK | - | - | - |
| Tb19 | motion coordinates surface-local, client scale | :288-299 | OK | - | - | - |
| Tb20 | double `proximity_in` on a tool already in proximity: "a synthetic ProximityOut will be generated" | input/tablet/tool/mod.rs:252-266: `inner` (the `MutexGuard` taken at :252) is still held when `proximity_out_impl` runs, and that function (:738-756) and the grab it calls (`handle.proximity_out`) lock `handle.inner` again: self-deadlock of the compositor thread on a second prox-in without prox-out (libinput after a VT switch or a missed prox-out) | VIOLATED | S2 | no (hardware/compositor sequence) | `drop(inner)` before `proximity_out_impl`, or re-lock after |
| Tb21 | tool `hardware` getters on out-of-proximity tools | tool/mod.rs:608,613,814 | KNOWN:B-161 | S4 | no | - |
| Tb22 | tablet/tool maps keyed by descriptor | input/tablet/mod.rs | KNOWN:B-156 | S4 | no | - |

## wl_fixes (wayland.xml:3377-3440; advertised v1, fixes.rs:25)

| # | XML rule | code | verdict | sev | reach | fix |
|---|---|---|---|---|---|---|
| F1 | `destroy_registry`: registry destroyed, `delete_id` emitted, no more events on it | fixes.rs:62-66 `backend_handle().destroy_object::<D>(&registry.id())`; errors only logged. Whether new globals still try to announce to the destroyed registry is up to wayland-backend | VERIFY | S4 | yes | test: destroy registry, then create a global; expect no events/panic and `delete_id` received |
| F2 | `ack_global_remove` (v2), `invalid_ack_remove` | global is v1 so neither can arrive; the compositor removes globals at once | KNOWN:S-016 (cannot trigger at v1) | S4 | no | - |
| F3 | `destroy` destructor | fixes.rs:67 | OK | - | - | - |
| F4 | `_ => unreachable!()` | fixes.rs:68: opcode 2 (`ack_global_remove`) cannot be received at v1; backend rejects since>version | OK | - | - | - |

---

## Counts

Rows per verdict (counted over the tables above with grep on the verdict cell).

Rows: 180. VIOLATED 21, MISSING 11, VERIFY 14, KNOWN 31, OK 103 (verdict cell by first token; rows that are OK with an S4 note count as OK; "VIOLATED (same as M2)" counts as VIOLATED).

New findings of S3 or above that a client can reach: D1 start_drag origin/serial not tied to the grab owner, S9 source destroyed mid-drag does not cancel the drag, O6 destroying a v1/v2 offer after a drop sends cancelled to the source, S4 wl_data_source.target never sent, W6 wlr primary filter bypassed by later events, I10 input popup mapped while the IM is inactive (trusted client), Tb6 tablet hardware_serial always sent. S2 but not client-reachable: Tb20 second proximity_in on a tool already in proximity self-deadlocks.

## Not checked, and why

- gtk_primary_selection: not implemented in this fork.
- zwp_tablet_pad_*: not implemented (no code to check).
- The `set_data_device_focus` / `set_primary_focus` call order against `wl_keyboard.enter` (D8) lives in sysdeck-wm, outside this repo.
- Whether `wayland-backend` stops announcing globals to a registry destroyed through `wl_fixes.destroy_registry` (F1): library behaviour, needs a test client.
- Behaviour of libinput/xkbcommon (SIGBUS in B-138) not re-derived; taken from the known list.
- `DndFocus` for non-WlSurface focus types, `desktop/` DnD icon rendering and `wl_surface.offset` on the icon surface: outside the listed directories.
- Pointer-constraints/`wl_pointer` cursor role interactions with the shared `CURSOR_IMAGE_ROLE` beyond Tb9: not read.
