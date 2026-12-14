# 0021 — M4B and MP3 audiobook export

- Status: accepted
- Date: 2026-12-14

## Context

The converted bundle is folder-oriented (`book.opus`, marks, cover, metadata)
and is ideal for Áurea, but many audiobook players expect a single M4B or MP3
file with embedded chapters and cover art.

## Decision

- `aurea_pipeline::audiobook` exports a completed bundle through FFmpeg:
  - M4B: mono AAC 64 kbps, `+faststart`, `-f ipod`, chapters and metadata from
    an FFmpeg `ffmetadata` file generated from `book.marks.json`.
  - MP3: mono LAME 64 kbps with ID3v2.3 chapters and metadata.
- Cover images are looked up in the bundle (`cover.jpg`, `cover.png`,
  `cover.jpeg`, `cover.webp`) and embedded as an attached picture.
- Output is `destination/<bundle-slug>.<ext>`, written to a temporary file and
  renamed atomically; existing files require `--force`.
- CLI: `export --format bundle|m4b|mp3` (default `bundle`); M4B/MP3 support
  only `--to` and `--force`. The desktop export card exposes the format.

## Consequences

- FFmpeg remains the only runtime dependency, consistent with ADR 0012.
- The bundle layout is unchanged; M4B/MP3 are additional export artifacts.
