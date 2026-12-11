# ADR 0001: pure-Rust workspace with a shared core

**Status:** accepted, 2026-12-11
**Context:** Aurea Studio is the only Rust product in the portfolio. The plan already separates the provider registry and MCP kit from the UI.
**Decision:** one Cargo workspace with `crates/ai-core`, `crates/mcp-kit` and `apps/aurea-studio`. The core crates are shared inside the workspace; the Python core does not apply here.
**Alternatives considered:** a single binary crate (faster start, harder testing); a separate `ai-core` repository (clean reuse, extra release overhead with no second Rust consumer).
**Consequences:** the core remains testable without GPUI, and the CLI and future UI call the same services. The workspace can grow with `aurea-import`, `aurea-tts` and `aurea-store` without changing the repository boundary.
