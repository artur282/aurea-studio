# Agent guide

## Read first

- `README.md`
- `docs/plans/README.md`
- `docs/plans/03-aurea-studio.md`
- `docs/plans/00-shared-platform.md`
- `AGENTS.md`

## Rules

- One issue = one behavior. Open or link the issue before committing a feature.
- Direct commits to `main` are allowed for the maintainer; never force push or delete `main`.
- Run `make check` before every commit.
- Keep code, tests and docs in the same change.
- Never commit API keys, tokens, `.env` files, books or personal data.
- Do not add AI attribution to commits.
- Update `docs/plans/` when a product decision changes.

## Workspace

- `crates/ai-core` is the provider registry and adapters.
- `crates/mcp-kit` is the MCP stdio kit.
- `apps/aurea-studio` is the CLI and, later, the desktop entry point.
- Keep business logic out of the UI and out of the CLI; both call the same core services.

## Edit surfaces

- `crates/**` for the shared Rust core.
- `apps/**` for product entry points.
- `docs/**` for plans, ADRs and limits.
- `.github/**` for repository automation.

Never edit `target/`, generated build files or secrets.

## Verification

    make check
    make build
