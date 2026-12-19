# ADR 0027 — UI pass: pickers, covers, voice preview, settings and self-update

- Status: accepted
- Date: 2026-12-19
- Issue: #41

## Context

A use pass over the Pressing Room desktop shell found eight concrete gaps:

- the add-book path bar occupied the whole library width and its empty-path
  status message ("Type the path to an EPUB or PDF file first") was noise;
- adding books required typing a path instead of using the desktop file
  picker, and there was no way to import a folder of books;
- the shelf and book detail always drew procedural jackets even when the
  importer had already extracted a real `cover_path`;
- the public voice catalog had search but no language filter and no way to
  hear a voice before downloading the rest of a book;
- the UI scale setting could break the layout when changed;
- the Settings "Type specimen" panel added no working value;
- Settings > Folders had text fields without file explorers;
- `update check` only reported the release URL; there was no in-app or CLI
  way to install it.

## Decision

- **Library**: remove the path bar. `Add book` opens the native file picker
  filtered to EPUB/PDF with `rfd`; `Scan folder` picks a folder and
  `aurea_pipeline::import_folder` imports every EPUB/PDF recursively
  (skipping hidden directories), reporting imported, duplicate and failed
  counts. Drag-and-drop remains.
- **Covers**: `aurea-ui::cover` decodes `book.cover_path` with the `image`
  crate (JPEG/PNG/GIF/WebP), caches one texture per path in egui context
  temp data, center-crops to the jacket face and falls back to the existing
  procedural art when the file is missing or undecodable.
- **Voices**: `VoiceCatalog::languages` and `search_filtered` expose a
  language-family filter; `preview_phrase` provides a short localized
  sample and the catalog Preview action synthesizes it with Piper into the
  workspace temp folder and plays it through `ffplay` (or `afplay` on
  macOS). A voice is downloaded and registered first if it is not installed.
- **Settings**: remove `font_scale` and the zoom application (legacy stored
  settings still load and drop the field on the next save); remove the Type
  specimen column; add Browse buttons for Output folder, Export folder and
  background audio using the native pickers.
- **Self-update**: move the release logic into
  `aurea_pipeline::update`. `check` parses GitHub's latest release, selects
  the platform asset (Linux tarball or AppImage, macOS DMG, Windows zip)
  and the `SHA256SUMS` URL. `install` downloads both, verifies SHA-256,
  then replaces the running executable, the AppImage path or the macOS
  `.app` bundle. The UI exposes Check for updates, Install X, progress and
  Restart now; the CLI adds `update install`. Package-managed installs whose
  binary is not writable fail with a clear message instead of corrupting
  anything.

## Consequences

- New dependencies: `rfd` and `image` in `aurea-ui`; `ureq`, `flate2` and
  `tar` in `aurea-pipeline`.
- Settings no longer persist or apply a UI zoom; the ADR 0026 follow-up
  "studio ledger with a live type specimen" and the direct import bar are
  retired.
- Visual snapshots changed for Library, Voices and Settings; the populated
  visual fixture now carries a real cover image to pin the cover path.
- Self-update is explicit (button or CLI) and verified; there is no silent
  background installation or telemetry.
