# AGENTS.md

Local MCP server (Rust, stdio, JSON-RPC) for Jira and Confluence Cloud. See `README.md` for setup and the tool list.

## Layout

| File | Role |
|---|---|
| `src/main.rs` | stdio loop, MCP methods, `--list-tools`, `--version` |
| `src/tools.rs` | tool registry, shared argument helpers, `INSTRUCTIONS` sent on `initialize` |
| `src/jira.rs`, `src/confluence.rs` | tool definitions and implementations, one function per tool |
| `src/client.rs` | HTTP client: Basic auth, path validation, 401 config reload, multipart upload |
| `src/config.rs` | credentials file, env overrides, keychain fallback for the token |
| `src/keychain.rs` | macOS Keychain storage for the API token (no-op elsewhere) |
| `src/setup.rs` | interactive `--setup`: prompts, verifies the token, saves it |
| `src/markdown.rs` | markdown to ADF (Jira) and storage XHTML (Confluence); ADF to text |

## Adding or changing a tool

1. Add the definition in `definitions()` and the arm in `call()` of the owning module.
2. Write the description as full sentences; it is the only documentation the model sees. State argument formats and non-obvious behaviour.
3. Run `cargo run -q -- --list-tools` and paste the output between the `tools:` markers in `README.md`. A test fails if you forget.
4. If the tool has a rule an agent will get wrong without being told, add one line to `INSTRUCTIONS` (keep it under 1200 bytes; a test enforces this).
5. Add a unit test for any pure logic (body builders, converters). Network calls are not unit-tested.

## Checks

```bash
cargo fmt && cargo clippy --all-targets && cargo test
```

All three must be clean before a PR.

## Live testing

There is no automated live suite. Verify behaviour changes against a real site with a dedicated test ticket and a throwaway page; restore every field you changed, delete what you created, and expect search results to lag behind writes. Never claim an API behaviour in a tool description without having observed it; the link-direction bug came from an unverified assumption.

## Conventions

- Rust edition 2024; no comments unless explaining a non-obvious why; prefer descriptive names.
- Tool errors are returned as `isError` results, never panics.
- Responses are trimmed for the model: drop noise, keep ids, keys, names and states.
- Never log or echo the API token. Test fixtures must not contain real credentials.

## Git

Work on a feature branch; never push to `main`. Conventional Commits, imperative, one line under 72 characters. PRs go through `gh` as the account that owns the repo.
