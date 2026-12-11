# ADR 0003: GPUI gate G4, shared pipeline and MCP server

**Status:** accepted, 2026-12-11
**Context:** M1–M3 are implemented. The next plan milestones are M4 (GPUI shell) and M7 (MCP tools). The product needs one conversion service shared by CLI, UI and MCP.

## Decisions

1. **G4 outcome: M4 is blocked, not silently replaced.** `gpui 0.3.0` from crates.io fails to compile on the pinned stable toolchain: `gpui-macros` uses the unstable `trim_prefix_suffix` library feature. The host also lacks `libxkbcommon` pkg-config metadata. The workspace keeps the stable toolchain. Moving the whole workspace to nightly, or choosing another UI stack, is an explicit product decision that is not taken here. M4 stays open with this blocker documented (issue #10).
2. **Shared pipeline.** Conversion orchestration moved from the CLI into `crates/aurea-pipeline`: job selection and resume, chapter cache under `temp/<job-id>/chapters`, per-chapter progress, final assembly (`book.opus`, marks, metadata, cover), job state transitions and failure handling. The CLI, the future UI and the MCP server call the same service; callers only provide paths, a request and a progress callback.
3. **MCP server.** `crates/aurea-mcp` exposes read tools (`list_books`, `list_voices`, `job_status`) and one write tool (`convert_book`, guarded by `--allow-write`) over the existing `mcp-kit` stdio server. A conversion call blocks the server for its duration in v1; the server is local and single-user. `export_to_device` waits for M5.
4. **AI helpers stay optional and unbuilt.** The MCP issue also lists AI helpers; the deterministic tool set ships first.

## Consequences

- The CLI behavior is unchanged; its end-to-end test still covers import → convert → resume.
- The UI, when unblocked, does not need to reimplement conversion.
- M4 requires a decision: nightly toolchain, a GPUI version that compiles on stable, or another UI stack. Until then the CLI and MCP are the product surface.