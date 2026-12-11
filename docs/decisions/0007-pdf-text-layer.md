# ADR 0007: PDF import through the text layer

**Status:** accepted, 2026-12-11
**Context:** M6 requires importing PDF books and producing the same sentence marks as EPUB input. OCR is out of scope for v1.

## Decision

- Use `pdf-extract` 0.12 over `lopdf` 0.42 to read the text layer page by page. No native PDFium, Poppler or external binary is required.
- Every page with extractable text becomes one chapter titled `Page N`. This is the documented chapter fallback; PDF heading detection is not attempted.
- Lines are joined into paragraphs at blank lines, hard-wrapped lines are joined with a space, and a hyphen at a line break before a lowercase letter is healed. The shared core normalizer then applies the same rules as EPUB text.
- Metadata comes from the PDF Info dictionary (`Title`, `Author`); the file stem is the title fallback. PDF carries no reliable language, so the import hint or `und` is used.
- Encrypted PDFs return `CoreError::Encrypted`. A PDF without a text layer returns a clear `UnsupportedFormat` error that points at OCR instead of producing an empty book.
- Covers are not extracted from PDFs in v1.

## Consequences

- Scanned PDFs stay unsupported until an OCR milestone. **Update:** ADR 0009 adds that milestone as an opt-in system fallback; the text layer remains the fast path.
- Complex layouts may produce imperfect paragraph boundaries, but conversion, marks and the bundle contract are unchanged.
- The dependency set is pure Rust and works in CI without system libraries.
