# 0024 — Background audio with ducking

- Status: accepted
- Date: 2026-12-14

## Context

Users asked for ambient music under narration. A flat mix either buries the
voice or requires hand-tuned gain automation.

## Decision

- `aurea_tts::mix_background` mixes a looped background track under speech with
  an FFmpeg `sidechaincompress` chain driven by the speech signal, then
  `amix` keeps the speech duration.
- The gain defaults to 0.15 (0.0..=1.0) and is configurable per conversion.
- The pipeline keeps chapter synthesis and caching speech-only; the final
  assembly concatenates chapters to a temporary Opus and then mixes the
  background into `book.opus`. Metadata records the background file name and
  volume.
- CLI: `convert --background <file> --background-volume <0..1>` and the same
  flags on `batch`. Desktop settings persist the track path and volume.

## Consequences

- Changing only the background with `--force` reuses every chapter cache.
- The background path is resolved at conversion time and never copied into the
  bundle; an unreadable path fails before a job starts.
