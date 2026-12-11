# ADR 0004: desktop shell uses egui/eframe after the GPUI G4 probe

**Status:** accepted, 2026-12-11
**Context:** M4 needs a desktop shell. The plan's G4 gate asks whether GPUI is stable enough; if not, it requires a documented blocker and forbids a silent switch.

## Probe evidence

- `gpui 0.3.0` (crates.io): fails on the pinned stable toolchain because `gpui-macros` uses the unstable `trim_prefix_suffix` feature.
- `gpui 0.2.2`: fails through `xattr 0.2.3`, which references `libc::ENOATTR`, removed from current libc on Linux.
- The host lacks `libxkbcommon` pkg-config metadata, although the runtime libraries exist.

## Decision

M4 ships an **egui/eframe 0.38** shell. It is pure Rust, compiles and links on the pinned stable toolchain, and runs on X11. The `aurea-ui` crate is a thin renderer: it reads the library through `aurea-pipeline`/`aurea-store` and delegates import, voice installation and conversion to the shared services. No business rule lives in the UI.

## Alternatives rejected

- **Nightly workspace:** makes every crate and CI depend on nightly for one consumer; too much risk for a portfolio repository.
- **Pinning an old libc** to satisfy `xattr`: a fragile workspace-wide pin that a routine `cargo update` would break.
- **Tauri:** webview-based, contradicts the pure-Rust goal.
- **No UI:** M4 is the next milestone and the product's demo needs a desktop workshop.

## Consequences

- CI stays on stable and the toolchain file is unchanged.
- The desktop shell has no automated visual test; the workspace tests cover the model (`UiModel`) and services, and visual QA is manual through `computer-use-linux`.
- GPUI remains a future option: replacing the shell would touch only `crates/aurea-ui`.
- The shell covers library, import, convert with live progress and cancel, voices and jobs.