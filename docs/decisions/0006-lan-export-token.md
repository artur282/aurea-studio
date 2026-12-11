# ADR 0006: LAN export with a one-time token

**Status:** accepted, 2026-12-11
**Context:** M5 requires exporting a converted bundle to a phone over the LAN or USB without cloud accounts or telemetry.

## Decision

- **USB:** `export <book-id> --to <folder> [--zip]` copies `book.opus`, `book.marks.json`, `metadata.json` and `cover.jpg` into `<folder>/<slug>/` and optionally writes `<slug>.zip`. Files are staged and renamed; an existing export requires `--force`.
- **LAN:** `export <book-id> --serve [--timeout 600]` builds the same zip in `temp/export/`, binds a small HTTP server to the LAN, and prints a URL plus an ASCII QR code. The link contains a 128-bit random token derived from a UUIDv7, expires after the timeout (10 minutes by default), and serves exactly one download before shutting down.
- The server answers only `GET /download/<token>`; any other path returns 404, so there is no directory listing or traversal.
- The URL host is the machine's local IPv4 address (UDP connect probe, no packets sent), falling back to 127.0.0.1.
- No cloud, no telemetry, no persistent server: one process, one bundle, one download.

## Consequences

- The phone-side bundle importer is a separate product concern; this ADR only fixes the desktop contract.
- The zip is created in the workspace temp directory and removed when the server stops, including on expiry.
- A LAN link is capability-based: whoever holds the token while it is valid can download once. It is not an authentication system.