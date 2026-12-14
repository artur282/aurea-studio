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

Phase 0 (shared platform core) and milestones M1–M8 are implemented for Linux. EPUB and text-PDF import, SQLite, Piper/FFmpeg conversion with marks and resume, the egui/eframe desktop workshop (M4–M5, ADR 0004–0006), the MCP tools including `export_to_device` and OS-keyring AI configuration (M7), and the Debian/AppImage/tarball release packaging with SBOM (M8, ADR 0008) are covered by tests. Post-v1 adds an OCR fallback for scanned PDFs through Poppler + Tesseract (ADR 0009), batch conversion, an explicit update check, cached peak waveform previews, unsigned macOS/Windows binaries (ADR 0011) and native DMG/Inno Setup installers with optional signing (ADR 0014), a bundled default Spanish voice (ADR 0015), the Papel desktop redesign (ADR 0016) a chapter/sentence editor with incremental re-render (ADR 0017), a compact/clarified Papel workshop (ADR 0018), the shared Áurea app icon (ADR 0019), multi-voice casting (ADR 0020), M4B/MP3 export (ADR 0021), a pronunciation dictionary (ADR 0022), chapter restructuring with diff view (ADR 0023), background audio with ducking (ADR 0024) and OCR for image-only pages of mixed PDFs (ADR 0025). See the root `README.md`, `ROADMAP.md` and `docs/decisions/` for the current state and the decisions behind it.

## How to use it

1. Read `IMPLEMENTATION-NOTE.md` first.
2. Read the product plan for the behavior and acceptance criteria.
3. Read `00-shared-platform.md` for conventions that apply to every module.
4. Keep this directory updated when a product decision changes; the issue and the pull request should link the affected section.
