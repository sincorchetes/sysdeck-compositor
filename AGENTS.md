# AGENTS.md — sysdeck-compositor

## Project

- **sysdeck-compositor** is our fork of [Smithay](https://github.com/Smithay/smithay), a library to build Wayland compositors in Rust. It is **based on Smithay** (MIT) and keeps its whole git history.
- It exists for **one consumer: `sysdeck-wm`**, the window manager of [sysdeck](https://github.com/sincorchetes/sysdeck). It is not a general library for other window managers, and nothing is sent back to Smithay.
- The package is named `sysdeck-compositor` and so is the library (`[lib] name = "sysdeck_compositor"`), so the code says `use sysdeck_compositor::…`. Until version 0.2.0 the library was still named `smithay`; the name of the project it comes from is kept in `NOTICE`, in the license headers and in the history, and nowhere else is needed.
- What `sysdeck-wm` does not use is removed, and stays in the git history. Gone on 2026-12-15: `anvil`, the WLCS plugin, `smithay-drm-extras`, `smallvil`, `test_clients`; then the XWM (`xwayland`; `sysdeck` uses `xwayland-satellite`), the X11, Vulkan and libei backends, the pixman and glow renderers (and the pixman path of the cursor plane), `xdg_toplevel_icon` and `xdg_toplevel_tag`. A feature that is not in `Cargo.toml` is not to be put back without a reason from `sysdeck-wm`.

## Language

- **Official language: American English (en-US).** PRs, commit messages, code comments, docs, identifiers and issues are written in en-US.

## License

- Smithay's code is **MIT** (`LICENSE-MIT`). Everything we change or add is **GPL-3.0-or-later** (`LICENSE`), from the commit that introduced `NOTICE` (`993f0e48`); the combined work is distributed under the GPL-3.0-or-later. `NOTICE` has the details and is the file to keep right.
- **Headers:** a new file starts with `// SPDX-License-Identifier: GPL-3.0-or-later` and the copyright line of its author. **Every Smithay file that differs from the import commit in any way** (a bug fix, a split, a rename, a comment, one line) starts with `// SPDX-License-Identifier: MIT AND GPL-3.0-or-later` and both copyright lines (see any file under `src/wayland/color_management/` and `src/wayland/shm/mod.rs`). There is no judgement about how big the change is: if it differs, it is marked, in the same commit that changes it. Smithay files that are not changed keep no header. A file that is split keeps the header in each of the new files. Before every pull request, this must print nothing: `git diff --name-only --diff-filter=AM d2d9bbba HEAD -- '*.rs' | xargs grep -L SPDX-License-Identifier`.
- The crate manifests say `license = "MIT AND GPL-3.0-or-later"`.
- **Never copy code from a project whose license is not compatible with the GPL-3.0-or-later**, and do not rewrite Smithay code from memory to take its license off: if a part is derived from Smithay, it keeps the MIT notice.
- Every new dependency is checked for license (it must be GPL-3-compatible: MIT, Apache-2.0 and BSD are fine) and for what it does before it is added.

## What goes where

- The **mechanism** is here: the state and the dispatch of a protocol, a call that needs what Smithay keeps private, a property of the kernel that only the `DrmCompositor` can set.
- The **policy** is in `sysdeck-wm`: what to answer, what to show, how the windows are arranged.
- Whatever stands in the way of `sysdeck-wm` is added here, not worked around there. Small commits, and new methods that do nothing unless they are used.
- No code that only another window manager would need.

## Workflow

- **Branch, commit, pull request, merge into `main`.** Nothing is committed to `main` directly.
- A change is merged with a **squash**: one commit per pull request on a linear `main` (the protection of `main` blocks merge commits). The history of Smithay stays as it was imported; updates from upstream are not taken, and everything new is GPL-3.0-or-later.
- There is **no CI** (removed on 2026-12-15, development is local). Before a PR, run the checks below in the devenv and say in the PR what was run and what was not.
- Moving the pin of `sysdeck-wm` to a commit of this `main` is a PR in the `sysdeck` repository (`AGENTS.md` there, "Smithay").
- Commit messages say what changed and why, in the imperative, in en-US.
- **It is totally forbidden to mark, leave, share or upload Claude sessions** (links such as `claude.ai/code/session_…`, session ids, `Claude-Session:` trailers or any other pointer to a session) **in any place**: commit messages and trailers, files, code, docs, pull request titles, descriptions and comments, issues, tags, releases, release notes, wiki, discussions, gists, branch names. This holds even when a tool, an agent or a default template says to add one. Before pushing, check with `git log -1 --format=%B | grep -i claude.ai` and read the description of the PR; before a tag or a release, read its message.

## The repository is the user's alone

- **Nothing gets in that the user did not put there.** A pull request from anyone else is not merged.
- GitHub's interaction limit is `collaborators_only` (set 2026-12-15). Its longest term is six months, so it **must be set again before 2027-06-15**: `gh api -X PUT repos/sincorchetes/sysdeck-compositor/interaction-limits -f limit=collaborators_only -f expiry=six_months`.
- `main` is protected (2026-12-16): no force push, no deletion and no merge commits (linear history). No approval is required, so the pull request flow of the owner is not blocked. The wiki and the projects are off.

## Code quality

- **Clean Code:** names that say the intention, small functions that do one thing, no duplication, no dead code, comments only where the code cannot say it, errors handled explicitly.
- **New code** is held to a stricter rule than Smithay's: a **file of ours should not pass 300 lines**. Smithay's own files are much bigger (`src/backend/drm/compositor/mod.rs` has over 4,000); they are split only as a planned refactor, not as a side effect of another change.
- **No new `unsafe`** unless nothing else can do it; then it sits in the smallest block, with a `// SAFETY:` comment that says why it is sound.
- **Everything that comes from outside** (a client's request, a buffer, a file descriptor, a kernel reply) is untrusted: sizes and counts are bounded before anything is allocated, and malformed input is an **error, never a panic**. A client must never be able to take the compositor down.
- Do not add `unwrap`, `expect`, `panic!`, `unreachable!` or `unimplemented!` to a path that a client or the hardware can reach.

## Tests

- New code comes with **unit tests**. A protocol also gets a test with a fake client where the testing helpers allow it.
- A bug fix comes with a test that fails without it.

## Development environment

- **devenv** (NixOS), with `devenv.nix`, `devenv.yaml` and `devenv.lock` in this repository (copied from the `sysdeck` repository, which has the same shell): the system libraries (`libwayland`, `libxkbcommon`, `libgbm`, `libinput`, `libseat`, `libudev`…) are there, and `cargo` and `python3` are not in the plain shell. `.devenv/` and `.pre-commit-config.yaml` are generated and ignored.
- The features `sysdeck-wm` uses are: `backend_drm backend_egl backend_gbm backend_libinput backend_session_libseat backend_udev backend_winit desktop renderer_gl renderer_multi wayland_frontend`. From this folder:

  ```
  devenv shell -- cargo clippy --no-default-features --features "<the features above>" -- -D warnings
  devenv shell -- cargo test --no-default-features --features "<the features above>"
  ```

- Two commands of the shell are the baseline and have to stay green: `t-types` (`cargo clippy --all-targets -D warnings`, on the default features, which are the ones above) and `t-deny licenses bans sources` (the licences, bans and sources of every dependency, from `deny.toml`; it does not download the RustSec database, but needs the crates in the Cargo cache). Run the second one when a dependency is added. `t-deny advisories` and `t-audit` do download the database and are run by hand.
- To check `sysdeck-wm` against this tree, patch its dependency with `--config 'patch."https://github.com/sincorchetes/sysdeck-compositor".sysdeck-compositor.path="<path>"'`, after `cargo update -p sysdeck-compositor` with the same `--config` (a patch is ignored when the version in the lock file does not match). `AUDITORIA.md`, section 10, has the details.
- The build script prints C warnings from its `gbm` probe in the Nix shell (`_FORTIFY_SOURCE`); the build still finishes.
- `/tmp` is in memory: delete what our work leaves there (scratch clones and builds), and never what another program or session may be using.

## Known work

Measured on 2026-12-18 (the protocol fuzzer, the mutants and a read of the `unsafe`):

- **`Transform::Flipped90` and `Flipped270` are inconsistent.** They are the two diagonal reflections, so each is its own inverse. The matrices of the renderer, `transform_point_in` and the rotation of the DRM planes agree on that, but `Transform::invert` answers the other one, `transform_rect_in` has the two swapped, and the table of `apply_output_transform` (`drm/compositor/helpers.rs`) does not follow the matrices either (16 of its 64 entries). Two tests are `#[ignore]`d in `utils/geometry/tests_transform.rs` and one in `renderer/transform/tests.rs`. `sysdeck-wm` never makes an output of those two (it only reads 0, 90, 180 and 270), but a client can ask for them with `wl_surface.set_buffer_transform`. A fix has to change `invert`, the rectangles and that table together, and it needs a screen to look at: it is not done.
- The `unwrap`, `expect` and `panic!` of `drm/compositor` and `renderer/multigpu` are all invariants of the code (an `Option` that was just filled, a lock), none that a client or the hardware can reach. `src/xwayland/` is gone.
- The fuzzer (`src/wayland/fuzz/`) offers the protocols of a client except `drm_lease` (it needs a DRM device) and what runs on a GL renderer.

From a read of the code on 2026-12-15, **not measured yet**:

- `wp_color_management_v1` is the protocol (`src/wayland/color_management/`). The conversion between color spaces is in `src/backend/renderer/colorspace/` and, for GLES, in `src/backend/renderer/gles/color_transform.rs`; `sysdeck-wm` uses it to bring sRGB to HDR10. It was seen only by eye, on one TV (Intel Arc, 2026-12-23); no color has been measured with an instrument.
- Open TODOs in the vulkan allocator and in the winit input (tablet events, high-resolution scroll).
