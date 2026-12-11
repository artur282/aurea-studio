# ADR 0002: M1–M3 implementation decisions

**Status:** accepted, 2026-12-11
**Context:** implementing plan milestones M1 (core, SQLite, EPUB), M2 (Piper/FFmpeg/marks) and M3 (CLI with resume) before the GPUI shell.

## Decisions

1. **Crate boundaries.** `ai-core` and `mcp-kit` stay the platform layer from Phase 0. The product adds `aurea-core` (domain, text, marks, job state machine), `aurea-import` (EPUB), `aurea-store` (SQLite) and `aurea-tts` (Piper, FFmpeg, voice packages). `apps/aurea-studio` is the CLI and the future desktop entry point. `aurea-core` owns no UI and no process execution.
2. **Marks schema.** Plan §3.5 is authoritative: one book-level `book.marks.json` with `version`, `book_id`, `title`, `author`, `language`, `voice`, `duration_ms` and per-chapter sentences with `start_ms`/`end_ms`. Áurea currently writes per-chapter camelCase sidecars; emitting those directly is an M5 interoperability task. Sentence times come from real WAV frame counts, never estimates.
3. **Speed.** Piper speed uses `--length_scale = 1 / speed`, so speed 1.5 asks Piper for a 0.667 length scale.
4. **Resume and temp files.** A job owns `temp/<job-id>/chapters/` with one Ogg/Opus file and one `ChapterAudio` JSON per chapter; job and chapter states live in SQLite. Opening the library moves `running` jobs to `paused`, so a crash is recoverable. Completed chapters are reused from the cache, never re-encoded. On success the job cache is removed unless `--keep-temp`; on cancel it is preserved so resume is possible. This is a deliberate refinement of plan §4.4's “cleanup on cancel” wording: resume (M3 acceptance) requires the cache to survive.
5. **Atomic output.** Chapter audio, `book.opus`, `book.marks.json` and `metadata.json` are written to `.tmp` files and renamed. A crash never leaves a half-valid bundle.
6. **Data root.** `~/AureaStudio` by default (`--data-dir` or `AUREA_STUDIO_HOME` override it), with `library.db`, `library/`, `voices/`, `output/` and `temp/`. Books are self-contained: the source EPUB and cover are copied into `library/<book-id>/`.
7. **Error and exit-code contract.** One shared `CoreError` maps to the plan's exit codes: 2 invalid input, 4 conversion/storage failure, 5 missing dependency. `ai-core` keeps its own codes for AI commands (3 unavailable).
8. **Voice source of truth.** The voices folder is authoritative at runtime; installing a voice also caches its metadata in SQLite so the future UI has data without rescanning.

## Consequences

- The CLI and the future UI call the same core, import, store and TTS services.
- A finished bundle is not overwritten without `--force`; a paused job resumes without `--force`.
- Real Piper synthesis remains unverified on the development machine until `piper` and a voice package are installed; the pipeline is covered with a fake synthesizer and real FFmpeg Opus encoding.