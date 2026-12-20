# nb-api Specification

## Purpose
Define the API boundary between nb CLI operations and the MCP server.
## Requirements
### Requirement: nb-api public API
The `nb-api` crate SHALL expose `NbClient` with public methods for all note-taking operations: `show_notebook_status`, `list_notebook_names`, `show_notebook_path`, `create_notebook`, `classify`, `show_note` (native-`String` text), `show_note_lines` (document-level `eol` + `has_final_eol`, bare-text edits), `search_note_lines` (`PatternSyntax` + case-sensitivity axes), `search_notes_typed`, `list_notes_typed`, `list_folders_typed`, `list_tasks_typed`, `list_tasks_detailed`, `list_todos`, `add_note`, `add_todo`, `add_bookmark`, `add_folder`, `delete_note`, `delete_folder`, `move_note`, `mark_task_done`, `unmark_task_done`, `replace_note_body` (`&str`), `edit_note_substring` (`String` pattern/replacement), `edit_note_lines` (bare-text `LineEdit`), `retitle_note` (`&str`), `edit_note_tags`, `read_note_source_bytes` (raw-bytes hatch), `import_note`, `import_url`. Verbatim `String` listing surfaces (`list_notes`, `search_notes`, `list_tasks`, `list_folders`, `list_notebooks`) SHALL NOT exist; typed replacements return `Vec<ListEntry>` (names only for notebooks) with native scope semantics. `import_note` SHALL take `&Path` with no `convert` parameter and return `Result<CommitOutcome, NbError>`. `NbError` SHALL include `InvalidSearchPattern`, `FetchFailed`, and `ConvertFailed` typed variants for search, fetch, and conversion failures. The dependency boundary
is preserved: published crates.io floor only (no path dependency),
native text with no `ByteString` or base64 dependency for structured
text, and folder `.index` maintenance plus typed-error contracts
from predecessor deltas.

#### Scenario: Full CRUD surface
- **WHEN** a consumer depends on `nb-api`
- **THEN** all note-taking operations are available as public methods on `NbClient`

#### Scenario: Typed listings replace strings
- **WHEN** a consumer lists notes, tasks, folders, or notebooks
- **THEN** results are `ListEntry` values (or plain names), never display text

#### Scenario: File-only import
- **WHEN** a consumer imports a local path
- **THEN** the result is a `CommitOutcome`; URL-shaped sources and `convert`
  no longer exist in the signature

### Requirement: Standalone dependency boundary
The `nb-api` crate SHALL NOT depend on `rmcp`. `schemars` SHALL be an optional feature, disabled by default.

#### Scenario: No MCP dependencies
- **WHEN** `nb-api` is compiled without the `schemars` feature
- **THEN** no MCP-specific crate is required as a dependency

### Requirement: Configuration
The `nb-api` crate SHALL expose a `Config` type containing only nb-relevant fields: notebook name, create_notebook flag, allow_top_level_notes flag, and the `nbrc_mode` store-selection policy. `disable_git_signing` SHALL NOT exist. The `Config` also carries `disable_commit_signatures` (default `true`, preserves explicit suppression) and `access_network` (default `false`, zero network activity), both shipped in 0.5.1 (2026-12-14 ruling); non-textual admission with
LFS backing (`initialize_lfs`, `allow_nontextual_without_lfs`) and
regex-default search shipped in 0.5.4 (api/21+api/24, api/22).

#### Scenario: Config isolation
- **WHEN** a consumer constructs `NbClient`
- **THEN** only nb-relevant configuration is required; MCP-specific fields are not part of `nb-api::Config`

#### Scenario: Store policy configured
- **WHEN** a consumer constructs `Config`
- **THEN** `nbrc_mode` selects the store policy instead of any signing flag

### Requirement: Error types
The `nb-api` crate SHALL expose `NbError` as the error type for all operations and `SearchMode`, `TaskStatus`, `LineEol`, `Occurrence` as operation parameter enums. `NbError` SHALL include `NonUtf8 { selector, path, kind, mime_hint }` for non-UTF-8-but-text files and `IndexLockTimeout { path, timeout_ms }` for `.index` lock contention alongside the existing typed variants. There SHALL be no `ByteString` type and no `EditMode`.

#### Scenario: Error and enum availability
- **WHEN** a consumer uses `nb-api`
- **THEN** all error and parameter types are available from the `nb-api` crate

### Requirement: Published dependency workflow
After the split, `nb-mcp-server` SHALL depend on `nb-api` via a crates.io published version only, without a path dependency.

#### Scenario: Dependency declaration
- **WHEN** a consumer reads `nb-mcp-server/Cargo.toml`
- **THEN** the `nb-api` dependency SHALL specify a compatible published version without a `path` field

#### Scenario: Build succeeds with published crate
- **WHEN** `cargo build` is run in `nb-mcp-server`
- **THEN** it SHALL resolve `nb-api` from crates.io and compile successfully

#### Scenario: Tests pass with published crate
- **WHEN** `cargo test` is run in `nb-mcp-server`
- **THEN** all tests SHALL pass using the published `nb-api` crate
