# ADR 0009: OCR fallback for scanned PDFs

**Status:** accepted, 2026-12-11
**Context:** ADR 0007 made text-layer PDFs importable but rejected scans. A scanned book is a normal input for Aurea Studio, and a rejection is a dead end for the user.

## Decision

- OCR is a fallback in `aurea-import`, not a separate conversion stage. It runs only when the whole PDF has no extractable text; a mixed PDF keeps its text pages and does not OCR image-only pages in this iteration.
- Poppler (`pdftoppm`) rasterizes pages at 200 DPI (accepted range 72–600) into a private temporary directory. Tesseract recognizes each rendered page with `-l <language>` and writes plain text to stdout. The importer applies the same paragraph healing and normalization as the text-layer path.
- Both tools are optional system dependencies. Missing tools or missing Tesseract language data return `CoreError::MissingDependency`, which the CLI maps to exit code 5 with an install hint. They are not bundled: Tesseract language data plus Poppler would add tens of megabytes and a native licensing surface that the desktop app does not need to own.
- The language comes from `--ocr-language`; otherwise the PDF/import language hint is mapped to a Tesseract code (`es`→`spa`, `en`→`eng`, `fr`→`fra`, …); unknown hints fall back to `eng`.
- `--no-ocr` preserves the text-layer-only behaviour. The API exposes the same switch through `ImportOptions::without_ocr`.
- OCR produces no bounding boxes or confidence data. Sentence marks still come from Piper audio durations, exactly like the text-layer path.
- A checked-in scanned fixture exercises the real tools. The test is gated by `AUREA_OCR_TESTS=1`; CI installs Poppler and Tesseract and sets the variable.

## Consequences

- Scanned PDFs import when the user has Poppler and Tesseract installed, with no cloud OCR and no new Rust native dependency.
- The first OCR import of a long book is slower than text extraction; the importer is synchronous and has no progress callback yet.
- Mixed PDFs (some text pages, some scans) still lose the image-only pages. Page-level OCR is a future refinement.
- OCR quality depends on scan quality, font, language data and layout; one chapter per page and the existing paragraph rules are unchanged.
