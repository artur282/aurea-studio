# Aurea Studio agent notes

This file holds project-specific build rules. See `README.md` for product features.

## Read first

- `README.md`
- `docs/plans/README.md`
- `docs/plans/03-aurea-studio.md`
- `docs/plans/00-shared-platform.md`
- `AGENTS.md`

## Build and verification

- `cargo test --workspace` is the final word. `make check` also runs `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings`; run it after every code change.
- For a focused loop, use `cargo test -p ai-core`, `cargo test -p mcp-kit`, `cargo test -p aurea-studio` or `cargo check --workspace`.
- Real audio tests are gated by `AUREA_AUDIO_TESTS=1`. CI must not require Piper, FFmpeg or a GPU.
- Never commit API keys, tokens, `.env` files, books or personal data.
- Do not add AI attribution to commits.
- Commits and pushes are allowed. Every commit and push must be based on a feature; do not commit unrelated changes together.
- Push authorization is required only for projects under `/home/arthur/Documentos/Desarrollo/trabajo`.
- For projects under `/home/arthur/Documentos/Desarrollo/personal`, every committed and pushed feature must be linked to an issue. Create the issue first if it does not exist.

## Git workflow

- **Work only on `main`.** No feature branches: features land as commits on `main`.
- **One feature, many commits.** Split each feature into a series of commits so every step is a separate checkpoint that can be inspected or reverted on its own. Keep each commit a coherent, buildable step; never mix unrelated changes in one commit.
- **Open the issue before starting, close it when done.** A feature starts by creating its issue, and that issue is closed once the feature is finished.
- **Release after the session's issues are closed.** When every issue opened in the session is closed, run the release if the change is release-worthy.

### Release

The release workflow (`.github/workflows/release.yml`) runs on any `v*` tag push and publishes a Linux tarball with `SHA256SUMS`.

1. Bump `version` in the root `Cargo.toml` under `[workspace.package]`.
2. Refresh `Cargo.lock`.
3. Update version references in `README.md` and `ROADMAP.md` when they mention it.
4. Commit as `chore(release): bump aurea-studio to X.Y.Z`.
5. Tag `vX.Y.Z` on a green commit and push the tag.

There is no auto-update in v1. Never reuse a tag. A tag is not a release until the `publish` job succeeds.

## Workspace

- `crates/ai-core` is the provider registry and adapters.
- `crates/mcp-kit` is the MCP stdio kit.
- `apps/aurea-studio` is the CLI and, later, the desktop entry point.
- Keep business logic out of the UI and out of the CLI; both call the same core services.

## Fast iteration

There is no Blaze integration in this workspace. Use `cargo check` and the focused `cargo test -p ...` commands for the edit loop; `make check` and CI remain the final authority.

## GUI QA

For the GPUI desktop, use the `computer-use-linux` MCP on Linux instead of screenshots or blind clicks.

Workflow:

1. `get_app_state({ app_name_or_bundle_identifier, include_screenshot: false, max_tree_bytes: 0 })` -> snapshot_id.
2. `get_tree_page({ snapshot_id, query })` to locate controls by name or role.
3. `list_windows` / `activate_window` before targeted keyboard input.
4. Act with `element_index` + `snapshot_id`: click, type_text, perform_action, set_value. Use `press_key` for Enter/Escape.
5. Verify with a fresh `get_app_state`; check the resulting tree node, not just `ok`.
6. Screenshots only for canvas, games, or other accessibility-free surfaces.

## Edit surfaces

- `crates/**` for the shared Rust core.
- `apps/**` for product entry points.
- `docs/**` for plans, ADRs and limits.
- `.github/**` for repository automation.

Never edit `target/`, generated build files or secrets.
