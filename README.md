# atlassian-mcp

[![Latest release](https://img.shields.io/github/v/release/meslab/atlassian-mcp)](https://github.com/meslab/atlassian-mcp/releases/latest)
[![Listed on mcpservers.org](https://mcpservers.org/badge.svg)](https://mcpservers.org/servers/meslab/atlassian-mcp)

A local [MCP](https://modelcontextprotocol.io) server for Jira and Confluence Cloud. It calls the Atlassian REST APIs directly with an API token stored on your machine; nothing is proxied through a third party.

## Install

Homebrew. macOS arm64 and Linux x86_64 get a prebuilt bottle; other platforms build from source and need `rust`:

```bash
brew install meslab/tap/atlassian-mcp
atlassian-mcp --version
```

From source, at the [latest release tag](https://github.com/meslab/atlassian-mcp/releases/latest) (the releases carry source archives only):

```bash
TAG=$(curl -fsSL https://api.github.com/repos/meslab/atlassian-mcp/releases/latest | jq -er .tag_name)
git clone --branch "$TAG" --depth 1 https://github.com/meslab/atlassian-mcp
cargo install --locked --path atlassian-mcp
```

`atlassian-mcp --help` prints the usage, configuration and registration summary.

## Quick start

```bash
mkdir -p ~/.config/atlassian-mcp
cat > ~/.config/atlassian-mcp/config.json <<'EOF'
{"site": "example.atlassian.net", "email": "you@example.com", "api_token": "<token>"}
EOF
chmod 600 ~/.config/atlassian-mcp/config.json

printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"atlassian_request","arguments":{"method":"GET","path":"/rest/api/3/myself"}}}' \
  | atlassian-mcp
```

Or run `atlassian-mcp --setup` in a terminal. It prompts for the site, email and token, checks the token against `/rest/api/3/myself`, and saves it: to the macOS Keychain when available, otherwise to the config file with mode 600.

Create the token at <https://id.atlassian.com/manage-profile/security/api-tokens>. Use a classic (unscoped) token: scoped tokens must go through the `api.atlassian.com` gateway, which this server does not use.

## Configuration

| Source | Details |
|---|---|
| `~/.config/atlassian-mcp/config.json` | `{"site", "email", "api_token"}`. `api_token` may be omitted when the token is in the keychain. The server refuses to start if the file is readable by group or others. |
| macOS Keychain (service `atlassian-mcp`, account `<email>@<site>`) | Written by `--setup`. Used when the config file has no `api_token`. Other platforms have no keychain support and need the token in the file. |
| `ATLASSIAN_MCP_CONFIG` | Path to an alternative config file. |
| `ATLASSIAN_SITE`, `ATLASSIAN_EMAIL`, `ATLASSIAN_API_TOKEN` | Override the file when all three are set. |

The credentials are read at startup and re-read once after a `401`, so a rotated token takes effect without restarting the server. Requests go only to `https://<site>`; `atlassian_request` rejects absolute URLs and protocol-relative paths.

## Registering with a harness

OpenCode (`~/.config/opencode/opencode.json`):

```json
{"mcp": {"atlassian": {"type": "local", "command": ["atlassian-mcp"], "enabled": true}}}
```

Claude Code:

```bash
claude mcp add --scope user atlassian -- atlassian-mcp
```

If a harness cannot find the command on its `PATH`, use the absolute path from `command -v atlassian-mcp` (for Homebrew on Apple silicon, `/opt/homebrew/bin/atlassian-mcp`). Restart the harness after registering.

The server sends short `instructions` on `initialize` (see `tools::INSTRUCTIONS`); harnesses that support them put them in the model's context automatically.

## Tools

<!-- tools:start -->
| Tool | What it does | Required arguments |
|---|---|---|
| `jira_search` | Search Jira issues with JQL | `jql` |
| `jira_get_issue` | Get a Jira issue by key | `key` |
| `jira_create_issue` | Create a Jira issue | `project`, `summary` |
| `jira_edit_issue` | Edit a Jira issue | `key` |
| `jira_assign_issue` | Assign a Jira issue | `key`, `assignee` |
| `jira_transition_issue` | Move an issue to a status by transition name; lists transitions if name is omitted | `key` |
| `jira_add_comment` | Add a markdown comment to a Jira issue | `key`, `body` |
| `jira_get_comments` | List comments on a Jira issue as plain text | `key` |
| `jira_edit_comment` | Replace the body of an existing comment (markdown) | `key`, `comment_id`, `body` |
| `jira_delete_comment` | Delete a comment | `key`, `comment_id` |
| `jira_list_projects` | List Jira projects visible to the token, optionally filtered by a name/key query | - |
| `jira_get_create_meta` | Without issue_type: list the issue types of a project | `project` |
| `jira_search_users` | Find users by name or email fragment; returns accountIds for assignment | `query` |
| `jira_add_worklog` | Log time on an issue | `key`, `time_spent` |
| `jira_get_worklogs` | List worklogs on an issue | `key` |
| `jira_list_link_types` | List issue link types (name plus inward/outward wording) | - |
| `jira_link_issues` | Link two issues so that "from_key <outward wording> to_key" holds, using the link type's outward wording from jira_list_link_types (e.g. Blocks: from_key blocks to_key; Duplicate: from_key duplicates to_key) | `link_type`, `from_key`, `to_key` |
| `jira_delete_link` | Delete an issue link by id (ids are listed in an issue's issuelinks field) | `link_id` |
| `jira_get_changelog` | Show the change history of an issue (who changed which field from what to what) | `key` |
| `jira_add_attachment` | Attach a local file to an issue | `key`, `path` |
| `confluence_list_spaces` | List Confluence spaces (id, key, name, type) | - |
| `confluence_search` | Search Confluence with CQL (e.g. type = page AND space = "KEY" AND title ~ "x") | `cql` |
| `confluence_get_page` | Get a Confluence page (storage format body) by id | `id` |
| `confluence_get_children` | List the direct child pages of a page | `id` |
| `confluence_create_page` | Create a page in a space, optionally under a parent page | `space_id`, `title`, `body` |
| `confluence_update_page` | Update a page's title and/or body; omitted fields keep their value and the version is bumped | `id` |
| `confluence_move_page` | Move a page under a new parent, in the same space or another (the page takes the parent's space) | `id`, `parent_id` |
| `confluence_delete_page` | Move a page to the space trash (recoverable by a space admin until the trash is purged) | `id` |
| `confluence_add_comment` | Add a footer comment to a page | `page_id`, `body` |
| `confluence_get_comments` | List footer comments on a page (bodies in storage format) | `page_id` |
| `confluence_add_labels` | Add labels to a page | `id`, `labels` |
| `confluence_get_labels` | List the labels on a page | `id` |
| `atlassian_request` | Raw call to any Atlassian REST path on the configured site (e.g. /rest/api/3/myself, /wiki/api/v2/spaces) | `method`, `path` |
<!-- tools:end -->

The table is generated: `cargo run -q -- --list-tools`. A unit test fails when it is stale.

## Behaviour worth knowing

- **Markdown input.** Jira descriptions and comments and Confluence page bodies take markdown: headings, bold, italic, inline code, links, bullet and numbered lists, quotes, fenced code, rules. Tables and nested lists are not supported. Confluence also accepts `format: "storage"` for raw XHTML (needed for macros such as `toc`).
- **Bounded JQL.** Jira rejects unbounded queries; include `project = X` or a date restriction.
- **Search lag.** Newly written issues appear in `jira_search` after a few seconds and pages in `confluence_search` after a few minutes. Verify writes with `jira_get_issue` or `confluence_get_page`.
- **Paging.** `jira_search` returns a `next_page_token` when more results exist; pass it back as `next_page_token` to fetch the next page.
- **Link direction.** `jira_link_issues` reads "`from_key` <outward wording> `to_key`": for `Blocks`, `from_key` blocks `to_key`.
- **Concurrent Confluence edits.** `confluence_update_page` and `confluence_move_page` re-read the page and retry on a `409` up to four attempts in total, with a 750 ms pause between them. The last successful write wins; there is no merge.
- **Moving pages.** `confluence_move_page` sets `parentId` with the v2 `PUT /pages/{id}` endpoint when the target parent is in the page's space. Across spaces it uses the v1 `PUT /wiki/rest/api/content/{id}` endpoint with a `space.key` and `ancestors`: the v2 endpoint ignores a space change, and v2 rejects a cross-space parent. Verified on maprium.atlassian.net: a published page and a draft each moved from the AWS space to a personal space and kept their status and version. Permissions and attachments after a cross-space move are not verified.
- **Output is trimmed.** Avatar URLs, `self` links and similar noise are removed from Jira responses.

## Development

```bash
cargo fmt && cargo clippy --all-targets && cargo test
```

The unit tests need no network. There is no automated live suite; to test against a real site, use a dedicated test ticket and a throwaway page, restore state afterwards, and remember that search results lag behind writes.

## Security

- Treat the token as a secret. It has your account's full permissions, so rotate it if it is ever exposed (for example pasted into a chat).
- `jira_add_attachment` uploads any local file path it is given. Review files for confidential content before attaching.
- Deleting comments, links and pages (to trash) is possible through the tools; harnesses should confirm those with the user.

## License

MIT; see [LICENSE](LICENSE).
