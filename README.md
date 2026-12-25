# sysdeck-compositor

Building blocks for the Wayland compositor of [sysdeck](https://github.com/sincorchetes/sysdeck), in Rust. It is **based on [Smithay](https://github.com/Smithay/smithay)** and is not meant for other window managers: it keeps what `sysdeck-wm` uses and nothing else.

## What it is

- Wayland only. X11 applications run through `xwayland-satellite`, a separate process, so there is no XWM and no X11 backend here.
- The backends and renderers `sysdeck-wm` uses: DRM/KMS with GBM and EGL, libinput, udev, libseat, winit (nested, on Wayland), GLES, multi-GPU.
- The Wayland protocols `sysdeck-wm` offers, and the ones written here for it (color management, asynchronous page flips, client counts, DRM lease by descriptor).
- The package is `sysdeck-compositor` and the library is `sysdeck_compositor`, so the code says `use sysdeck_compositor::…` (version 0.2.0: until then the library was still named `smithay`).

The rules of work (language, license, workflow, what goes in and what stays in `sysdeck-wm`) are in [`AGENTS.md`](AGENTS.md).

## Build

It needs the system libraries of the `sysdeck` devenv (`libwayland`, `libxkbcommon`, `libgbm`, `libinput`, `libseat`, `libudev`…). The features `sysdeck-wm` uses are `backend_drm backend_egl backend_gbm backend_libinput backend_session_libseat backend_udev backend_winit desktop renderer_gl renderer_multi wayland_frontend`; `AGENTS.md` has the commands.

## Origin and license

sysdeck-compositor began as a copy of Smithay's `master` at commit `d2d9bbba` (2026-12-04) and keeps the full history, so every original author stays credited. It is not affiliated with or endorsed by Smithay.

- Code that comes from Smithay stays under the MIT license ([`LICENSE-MIT`](LICENSE-MIT)).
- Changes made here are licensed under the **GPL-3.0-or-later** ([`LICENSE`](LICENSE)).
- The combined work is distributed under the GPL-3.0-or-later, so a program that links against this crate must be GPL-compatible too.
- [`NOTICE`](NOTICE) has the details and the exact point where the GPL starts.
