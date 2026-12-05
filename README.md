# nb-mcp

MCP server for [nb](https://github.com/xwmx/nb) notebooks, with typed
tools for LLM-friendly note-taking.

## Motivation

Using `nb` directly via shell has two problems for LLM assistants:

1. **Backtick escaping**: Markdown content with backticks triggers shell command substitution, corrupting notes.

2. **Notebook context**: `nb` assumes a default notebook, making per-project use awkward.

This MCP server solves both by:

- Accepting content as JSON parameters (no shell escaping needed)
- Qualifying all commands with an explicit notebook

## Quick Start

### Prerequisites

Install `nb` by following the official instructions:
[nb installation guide](https://github.com/xwmx/nb#installation).

### Installation

From [crates.io](https://crates.io/crates/nb-mcp-server):

```bash
cargo install nb-mcp-server
```

See the [changelog](CHANGELOG.md) for release history and upgrade notes.

Or download a prebuilt binary from [GitHub Releases](https://github.com/emcd/nb-mcp-server/releases).

### Build from Source

```bash
cargo build --release
```

### Run

With default notebook from environment:

```bash
NB_MCP_NOTEBOOK=myproject ./target/release/nb-mcp
```

Or via CLI argument (takes precedence):

```bash
./target/release/nb-mcp --notebook myproject
```

Disable commit and tag signing in the notebook repository:

```bash
./target/release/nb-mcp --notebook myproject --no-commit-signing
```

Allow new notes at the notebook root instead of requiring a folder:

```bash
./target/release/nb-mcp --notebook myproject --allow-top-level-notes
```

Print the installed version:

```bash
./target/release/nb-mcp --version
```

Show the resolved notebook path and state directory:

```bash
./target/release/nb-mcp --show-paths
```

### MCP Configuration

Add to your MCP client configuration (e.g., `.mcp.json`):

```json
{
  "mcpServers": {
    "nb": {
      "command": "/path/to/nb-mcp",
      "args": ["--notebook", "myproject"]
    }
  }
}
```

## Commands

The canonical access path is the first-class tools below, each with
a typed schema. The multiplexed `nb` tool (with a `command` parameter)
remains as the compact backcompat surface for the retained commands.
The `args` field must be a JSON object. Stringified JSON payloads are rejected.
Unknown `args` fields are rejected instead of ignored; use the exact command
schema fields or documented aliases.
Returned identifiers such as `coordination/mcp/1` or
`myproject:coordination/mcp/1` are `nb` selectors, not filesystem paths in the
current repository. Notebook storage follows the `nb` store layout
(`NB_DIR`, `~/.nbrc`, `~/.nb`; see Store Location).
The `notebook` argument must be a bare notebook name. Use `folder` for folder
paths and `id` / `selector` for note selectors. Existing-item commands accept
copied selectors such as `myproject:coordination/mcp/1`, but reject conflicts
with a separate `notebook` argument.

### First-Class Tools

The first-class tools below are the canonical interface, each with a
typed schema: `add`, `show`, `delete`, `move`, `list`, `search`,
`todo`, `do`, `undo`, `tasks`, `todos`, `bookmark`, `folders`, `mkdir`,
`import`, `status`, `notebooks`, plus the body-aware tools
`replace_note_body`, `edit_note_substring`, `edit_note_lines`,
`retitle_note`, `edit_note_tags`, and the line tools
`show_note_lines`, `search_note_lines`. The multiplexed `nb` tool
bypasses nothing: it routes to the same handlers and remains only as
the backcompat surface for the retained commands.

### Notes

| Command | Description | Key Arguments |
|---------|-------------|---------------|
| `nb.add` | Create a note | `title`, `content`, `tags[]`, `folder` required by default |
| `nb.show` | Read a note (structured envelope) | `id` (alias: `selector`) |
| `nb.delete` | Delete a note | `id` (alias: `selector`) |
| `nb.move` | Move or rename a note | `id` (alias: `selector`), `destination` |
| `nb.list` | List notes | `folder`, `tags[]`, `limit` (`[ ]` / `[x]` indicate todo status; leading glyphs are item markers) |
| `nb.search` | Full-text search | `queries[]` (required), `mode` (`any` default, `all`), `tags[]` |

### Todos

| Command | Description | Key Arguments |
|---------|-------------|---------------|
| `nb.todo` | Create a todo | `folder` required by default, `title`, optional `description` (alias: `content`), optional `tasks[]`, `tags[]` |
| `nb.do` | Mark complete | `id` (alias: `selector`), optional `task_number` |
| `nb.undo` | Reopen | `id` (alias: `selector`), optional `task_number` |
| `nb.tasks` | List checklist items within todos | optional `status` (`open` or `closed`), optional `recursive` (`true` default) — use `nb.todos` for the todo containers |
| `nb.todos` | List todo containers as summaries | optional `status` (`open`/`closed`; alias `state`; output state reads `open`/`done`), optional `recursive` (`true` default) |

### Organization

| Command | Description | Key Arguments |
|---------|-------------|---------------|
| `nb.bookmark` | Save a URL | `url`, `folder` required by default, `title`, `tags[]`, `comment` |
| `nb.import` | Import file/URL | `source`, `folder` required by default, `filename`, `convert` |
| `nb.folders` | List folders | `parent` |
| `nb.mkdir` | Create folder | `path` |
| `nb.notebooks` | List notebooks only | (none) |
| `nb.status` | Notebook info | (none) |

## Examples

Create a note with code:

```json
{
  "command": "nb.add",
  "args": {
    "title": "API Design Notes",
    "content": "# API Design\n\nUse `GET /items` for listing.\n\n```python\nresponse = client.get('/items')\n```",
    "tags": ["design", "api"],
    "folder": "docs"
  }
}
```

Search for notes:

```json
{
  "command": "nb.search",
  "args": {
    "queries": ["API", "design"],
    "mode": "any",
    "tags": ["design"]
  }
}
```

## Tagging Suggestions

For multi-LLM projects, consider using consistent tag prefixes (optional).
Example categories and prefixes:

| Category | Pattern | Examples |
|----------|---------|----------|
| Collaborator | `llm-<name>` | `llm-claude`, `llm-gpt` |
| Component | `component-<name>` | `component-api`, `component-ui` |
| Task type | `task-<type>` | `task-bug`, `task-feature` |
| Status | `status-<state>` | `status-review`, `status-blocked` |

## Body-Aware Editing

The legacy `nb.edit` tool (and its `overwrite`/`append`/`prepend` modes)
was removed in the `nb-api 0.3` cutover. The body-aware replacement tools
are **direct-only** (no multiplexed `nb.*` aliases) and are designed to
prevent the destructive whole-note-overwrite failure mode that the old
surface enabled:

- `replace_note_body` — replace the entire note body with plain UTF-8
  `new_body`. Requires the body `fingerprint` from a preceding `show`; a
  stale fingerprint is rejected with re-read guidance so you cannot
  overwrite a note you have not just read.
- `edit_note_substring` — replace one or more occurrences of a plain-text
  `pattern` with `replacement`. `expected_count` must match the actual
  match count; an optional fingerprint guards against stale edits.
- `edit_note_lines` — apply a batch of disjoint insert/delete/replace
  `edits` verified against line anchors from one original snapshot;
  `content` is bare text (no terminator bytes; the library appends the
  document EOL, so single-line replaces never merge the next line).
- `retitle_note` — change the title without changing the path.
- `edit_note_tags` — add and/or remove tags in one atomic operation.

These tools address notes by a flat `id` (alias `selector`) string exactly
like `show`/`delete`/`move`; notebook-relative filenames are not exposed,
and qualified selectors returned by `show`/`show_note_lines`/
`search_note_lines` round-trip directly as `id`. Since `nb-api 0.4`,
numeric `.index` ids are surfaced too: reads and mutation outcomes carry
`selector` plus `numeric_id`, and `<folder>/<id>` / `<id>` are accepted as
`id` (ids are folder-local, positional, and never reused; path stays
canonical). Body content (`pattern`, `replacement`, `title`,
`new_body`, line-edit `content`) and line/search `text`/`title` are native
UTF-8 strings with no base64 anywhere on the wire. Line-level reads
are available through `show_note_lines` (bounded, anchored windows with a
document-level `eol` declaration — `lf`/`crlf` plus `has_final_eol` —
instead of per-line terminators) and `search_note_lines` (anchored
matches, no EOL fields by design), which support search-to-edit
without reading the whole note. New notes get nb-faithful filenames
mangled from the title (`Hello World Title` → `hello_world_title.md`).

`add` creates notes only: todo-shaped content (checkbox lines or a
`Tasks` heading outside fenced code blocks) is rejected with a hint to
use the `todo` tool instead.

Invoking multiplexed `nb.edit` is rejected with recovery guidance naming
the replacement tools. The body-aware and line tools are direct-only:
invoking them through the multiplexed `nb` tool is rejected.

## Results

`show` returns a structured envelope: `selector`, `path`, `kind`
(`note`, `todo`, `bookmark`), `todo_state`, `title`, `tags`, `body`
(full UTF-8 text), `body_contiguous`, `fingerprint`, and `numeric_id`.
No base64 field is exposed: sources that are not valid UTF-8 fail
with guidance to retrieve raw bytes outside MCP (the `nb` CLI)
instead of returning bytes. Reads that cannot be served (for
example `show` on a folder) fail with guidance naming the right
tool (`folders`/`list`); the server never silently re-routes `show`
to another command.

Mutating tools (`add`, `todo`, `bookmark`, `mkdir`, `delete`, `move`,
`do`, `undo`, and the body-aware tools) return a commit outcome:
whether a commit was created, the before/after revision markers, and
per-operation `path`/`selector`/`numeric_id`. Idempotent no-op
mutations report that no commit was created. The `fingerprint` in a
`show` result is opaque: pass it back to the body-aware tools so a
stale edit is rejected instead of overwriting changes made since the
read.

## Errors

Failures are plain-language diagnostics with a recovery hint, on both
the multiplexed `nb.*` surface and the first-class tool surface. No
internal type or variant names appear in tool responses. Common cases:

- Reading something that is not a text note (folder, archive, image):
  the error names the item and points at `folders`/`list`.
- Wrong item kind for the operation (for example marking a plain
  note done): the error names the item, what it is, and what the
  operation needs.
- `add` content shaped like a todo, or a title duplicating the
  content's own H1: the error names the conflict and the fix (use the
  `todo` tool; drop the duplicate).
- Stale fingerprints, anchors, or match counts: re-read and retry
  with fresh values; the diagnostic says which.
- Dirty notebook worktree/index, busy notebook (retry later), and
  path problems: each names the cause and the next step (commit or
  clean the tree first; wait and retry; pick a different path).

## Configuration

### Notebook Resolution

Priority order:

1. Per-command `notebook` argument (highest)
2. CLI `--notebook` flag
3. `NB_MCP_NOTEBOOK` environment variable
4. Git-derived default from the master worktree path

If no notebook can be resolved, commands fail with a configuration error. The
server does not fall back to `nb`'s default notebook.

If the resolved notebook does not exist, the server creates it automatically.
Use `--no-create-notebook` to disable automatic creation.

### Store Location

Notebook storage lives under `NB_DIR` when set (explicit configuration
always wins). When `NB_DIR` is unset, the server follows the `nb`
convention: `~/.nbrc` (`$NBRC_PATH`) when it names a store, else
`~/.nb`. A warning is logged only when the rc file is present but
ambiguous; a missing rc file falls back silently.

Note: this precedence is bug-compatible with `nb-api` 0.4.6 and
differs from `nb` itself, which always evaluates `~/.nbrc` — a plain
`NB_DIR` assignment there overrides an inherited `NB_DIR`. The next
release will match `nb`: the rc file will always be evaluated,
regardless of whether `NB_DIR` is set.

### Logging

Logs are written to `~/.local/state/nb-mcp/{project}--{worktree}.log` (XDG-compliant).

For Git worktrees, logs are named after both the master project and the
worktree basename to avoid collisions between multiple MCP server instances.

Use `--show-paths` to print the resolved notebook path and state directory.

### Folder Requirement

By default, note-creating commands require a `folder` argument so agents do not
accidentally litter project notebook roots. This applies to `nb.add`, `nb.todo`,
`nb.bookmark`, and `nb.import`. Use `nb.mkdir` to create new folders and
`nb.folders` to list existing folders.

Set `NB_MCP_ALLOW_TOP_LEVEL_NOTES=true` or pass `--allow-top-level-notes` to
permit root-level note creation.

### Notebook Overrides

Mutating commands warn after successful writes when the `notebook` argument
targets a notebook other than the project default. Cross-notebook writes remain
allowed for collaboration across teams, but the warning helps catch accidental
notebook/folder confusion.

The `notebook` argument accepts only bare notebook names, not selector syntax.
For example, use `notebook: "other-team"` with `folder: "todos/mcp"`, not
`notebook: "other-team:todos/mcp"`.

Control log level with `RUST_LOG`:

```bash
RUST_LOG=debug nb-mcp --notebook myproject
```

### Commit Signing

Use `--no-commit-signing` to disable commit and tag signing in the notebook
repository. The server updates the notebook repository's local Git config so
signing prompts do not block MCP tool calls.

## Related Projects

- [nb-api](https://github.com/emcd/nb-api) — Typed Rust interface to the `nb` CLI. Published on [crates.io](https://crates.io/crates/nb-api). This MCP server depends on `nb-api` for all note-taking primitives; the body-aware editing surface, typed errors, structured results, and sanitized empty listings all come from `nb-api 0.4`.

## Contributing

See the contribution guide and code of conduct:

- [Contribution guide](https://github.com/emcd/nb-mcp-server/blob/master/documentation/contribution.md)
- [Code of conduct](https://github.com/emcd/nb-mcp-server/blob/master/documentation/conduct.md)

## License

[Apache 2.0](https://github.com/emcd/nb-mcp-server/blob/master/LICENSE)
