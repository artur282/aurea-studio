# 0020 — Multi-voice casting

- Status: accepted
- Date: 2026-12-14

## Context

Books commonly mix narration and dialogue, and users asked for different Piper
voices per character or chapter. The pipeline previously resolved one voice per
job and synthesized every sentence with it.

## Decision

- Schema v3 adds nullable `voice_id` columns to `chapters` and `sentences`,
  plus a `book_casting` table for a per-book `dialogue_voice`.
- `aurea_core::text::is_dialogue` detects dialogue deterministically: a
  sentence whose first non-space character opens a quote or is a dialogue dash.
- Effective voice precedence is: sentence override, then the dialogue voice for
  dialogue sentences, then the chapter override, then the job voice.
- `aurea_tts` gains per-sentence synthesis inputs (`SentenceInput`) and a
  `Synthesizer::synthesize_for` hook; the pipeline owns a `VoiceBank` that
  dispatches to each installed voice and resamples WAVs whose sample rate
  differs from the default voice.
- Chapter cache hashes include the effective spoken text and voice per sentence,
  so casting changes only re-synthesize affected chapters.
- The editor, `cast` CLI subcommands and `book.marks.json` keep the visible
  sentence text unchanged.

## Consequences

- Marks schema is unchanged; the Android sidecar still reads visible text.
- Referenced voices must be installed before conversion; a clear missing-voice
  error stops the job before synthesis.
- Dialogue detection is heuristic and deterministic; per-sentence overrides
  remain the escape hatch for unusual prose.
