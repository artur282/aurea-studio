# 0025 — OCR image-only pages in mixed PDFs

- Status: accepted
- Date: 2026-12-14

## Context

ADR 0009 added OCR when a PDF had no text layer at all. Mixed PDFs (for example
a scanned chapter inside a digital book) kept their text pages but silently
dropped image-only pages.

## Decision

- When OCR is enabled and any page has no extracted text, the PDF importer
  renders pages with `pdftoppm` and runs Tesseract only on the empty pages.
- Pages that already have a text layer are never sent through OCR.
- When every page has text, Poppler and Tesseract are not invoked.
- An OCR-disabled import keeps the text pages and skips image-only pages.

## Consequences

- Mixed PDFs import complete content when OCR tools are installed, at the cost
  of rendering only the missing pages.
- The behavior remains gated by `--no-ocr` and `AUREA_OCR_TESTS` in CI.
