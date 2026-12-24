# HDR output on the DRM backend

What the fork gives to a compositor that wants to send HDR through a connector. The fork has the mechanism;
what to ask for, and when, is the policy of the compositor.

## What is there

- **HDR metadata and colorspace** (`DrmSurface::use_hdr`, `DrmCompositor::use_hdr`): the properties
  `HDR_OUTPUT_METADATA` and `Colorspace` of the connectors, set in the commit. The EDID of the display is read
  with `hdr_capabilities`. See `src/backend/drm/hdr/` and `src/backend/drm/surface/atomic/hdr.rs`.
- **Bits per component** (`DrmSurface::use_max_bpc`, `DrmCompositor::use_max_bpc`): the property `max bpc` of
  the connectors. Below.
- **A display that gives no luminance** (`HdrOutput::hdr10_unknown_light`): the same HDR10 as `hdr10` (PQ,
  BT.2020 primaries, D65), with the four luminance fields at `0` instead of a number made up. What a display
  does with `0` is up to its firmware, and this has not been looked at on one; see "What is not verified".

Everything is off until a caller asks for it: a compositor that never calls these gets the behavior it had.

## Bits per component: `max bpc`

A display that takes 10 bits may still be sent 8 plus dithering: the driver chooses a number below `max bpc`
of the connector. In HDR with PQ the dithering shows as bands. `use_max_bpc(Some(10))` asks for 10 bits;
`use_max_bpc(None)` leaves the connectors as they were. A value bigger than 10 can make the driver fall to a
chroma subsampling or refuse the mode on HDMI, so a caller should start with 10.

How it works, like `use_hdr`:

1. The request is **tested first** with a commit that only tests (`ALLOW_MODESET | TEST_ONLY`). If the kernel
   refuses it, nothing changes: `max_bpc()` keeps its value, and the error says why.
2. The change needs a modeset, so `commit_pending` is `true` afterwards.
3. The property is written in the commit that follows, for every connector of the surface.

What happens in the cases that are not the plain one:

- **Cloned outputs** (several connectors on one CRTC): a connector that does not have `max bpc` is left as it
  is. If none has it, the request is refused with `UnknownProperty`.
- **The range:** each connector has its own range for the property. A value that one of them does not accept
  refuses the request for all, with an error that names the connector and its range.
- **The value before:** the first time a connector is forced, its value is kept (`remember_max_bpc`, just
  before the commit that forces it). `use_max_bpc(None)` writes it back. A connector that leaves the surface
  gets it back in the commit that takes it out. The value kept is dropped with the commit that gave it back.
- **A display that was changed** (hotplug of another monitor on the same connector): the value kept is
  brought into the range that the property accepts *at that moment*, so that the commit is not refused for a
  value that the new display cannot take.
- **`clear()` and a reset of the device** do not revert `max bpc`, so it keeps the value kept.
- **`clear()` (and so the drop of the surface) does revert the HDR output**, when the surface had one: the
  same commit that turns the CRTC off puts `Colorspace` back to `Default` and `HDR_OUTPUT_METADATA` to no
  blob. Seen on an Intel Arc (xe) with a Samsung TV on 2026-12-24: without it, the console that came after
  the session was sent the HDR infoframe (PQ, BT.2020) at 1920×1080. A reset of the device does not do it.

## What is not verified

- No commit has been made against real hardware by the tests: they cover what to write (`max_bpc_props`) and
  the state, with no device. That the kernel takes the value, and that the driver then sends the bits, needs a
  display, and has to be looked at with it.
- `max bpc` may need a modeset on a driver and not on another; the commit asks for one in any case.
- That `0` in the luminance fields means "unknown" is **not** taken from the text of CTA-861-G (it is not at
  hand). What a given display does with it has to be seen with the display: compare the blob of
  `HDR_OUTPUT_METADATA` before and after with `drm_info`, and the picture.
