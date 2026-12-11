# Working plans

This directory contains the complete plan for this product and the shared platform. It is the specification used by the implementation and review work.

| File | Content |
|---|---|
| `portfolio-2027.md` | The two-product portfolio decision, the market evidence and the shared platform rules. |
| `00-shared-platform.md` | Conventions, AI provider registry, MCP, CLI, security, testing and documentation standards. |
| `03-aurea-studio.md` | The product specification, architecture, milestones, risks and open questions. |
| `04-roadmap.md` | Phase order, dependencies, pre-flight cut and decision gates. |
| `IMPLEMENTATION-NOTE.md` | What changed from the original monorepo recommendation and what exists in this repository today. |

## Status

Phase 0 (shared platform core), milestones M1–M3 (EPUB import, SQLite library, Piper/FFmpeg pipeline, sentence marks and CLI conversion with resume) and the M7 MCP tool set (shared pipeline plus `list_books`, `list_voices`, `job_status`, `convert_book`) are implemented in this repository. The desktop shell (M4) ships with egui/eframe after rejecting GPUI in the G4 probe (ADR 0004); app-managed Piper and voice downloads (ADR 0005) plus USB/zip and one-time LAN export (ADR 0006) are implemented. PDF, LAN export, MCP AI helpers and packaging are not built yet. See the root `README.md`, `ROADMAP.md` and `docs/decisions/0002-m1-m3-implementation.md` for the honest current state.

## How to use it

1. Read `IMPLEMENTATION-NOTE.md` first.
2. Read the product plan for the behavior and acceptance criteria.
3. Read `00-shared-platform.md` for conventions that apply to every module.
4. Keep this directory updated when a product decision changes; the issue and the pull request should link the affected section.
