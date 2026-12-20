## MODIFIED Requirements

### Requirement: Tool surface
The system SHALL expose the `nb` multiplexed tool with the following subcommands:
`status`, `notebooks`, `add`, `show`, `delete`, `move`, `list`, `search`,
`todo`, `do`, `undo`, `tasks`, `todos`, `bookmark`, `folders`, `mkdir`, `import`.

The system SHALL also expose each subcommand as a direct first-class MCP tool
with unprefixed server-local names: `status`, `notebooks`, `add`, `show`,
`delete`, `move`, `list`, `search`, `todo`, `do`, `undo`, `tasks`, `todos`,
`bookmark`, `folders`, `mkdir`, `import`.

The system SHALL additionally expose direct-only first-class tools backed by
the pinned `nb-api` release with no multiplexed alias: `replace_note_body`,
`edit_note_substring`, `edit_note_lines`, `retitle_note`, `edit_note_tags`,
`show_note_lines`, `search_note_lines`.

First-class tools SHALL use typed parameter schemas with direct dispatch,
bypassing the multiplexed command parsing path. The `show_note_lines`
envelope SHALL carry document-level `eol` + `has_final_eol` (no per-line
terminator) and numeric `.index` `selector` + `numeric_id` alongside `path`;
the `search_note_lines` envelope SHALL carry plain-`String` hit `text` with
no EOL fields and no `numeric_id` (upstream exposes neither on that type),
per the `nb-api-0-4-wire` capability.

The multiplexed `nb` tool SHALL remain as the compact/backcompat compatibility
surface for the retained subcommands only. Both surfaces SHALL produce
identical results for equivalent operations.

Listing renderings are scoped per tool: `notebooks`, `list`, `search`, and
`folders` SHALL render native `ListEntry` values (names for `notebooks`,
annotated with the server-resolved default notebook marker) as one text
line per entry carrying selector, path, kind, and numeric id when indexed.
`todos` SHALL render the JSON `TodoSummary` array per the Todo container
listing requirement and SHALL NOT be rendered as text `ListEntry` lines.
`tasks` SHALL render detailed `TaskEntry` lines per the Tasks detailed
listing requirement. Empty scopes SHALL render the owned empty signal
(`0 tasks.`, `[]`), never an error.

Sync order: `adapt-nb-api-0-4-0` archives and syncs first, then
`add-todos-tool`, reconciling this replacement last against their
combined Tool surface text, which this requirement preserves
(direct-only tools, line envelopes, todos parity).

#### Scenario: First-class tool availability
- **WHEN** a client requests tool schemas via `tools/list`
- **THEN** all 24 first-class tools are listed with typed parameter schemas

#### Scenario: Multiplexed tool preservation
- **WHEN** a client invokes `nb` with `command` and `args`
- **THEN** the operation succeeds identically to the equivalent first-class tool

#### Scenario: Cross-surface equivalence (read-only)
- **WHEN** a client invokes `list` directly and also invokes `nb` with `command: "list"` using identical parameters
- **THEN** both produce identical output

#### Scenario: Cross-surface equivalence (mutations)
- **WHEN** a client invokes a mutation tool (e.g., `add`) directly and also via multiplexed `nb` with identical parameters
- **THEN** both apply the same validation, routing, and library invocation

#### Scenario: Multiplexed todos parity
- **WHEN** a client invokes `nb` with `command: "nb.todos"` and parameters
  identical to a direct `todos` call
- **THEN** both produce the identical `TodoSummary` list

#### Scenario: Listing renders entries
- **WHEN** a notebook holds notes under the requested scope
- **THEN** `list` returns one line per entry with selector, path, kind,
  and numeric id when the entry is indexed

#### Scenario: Empty scope signal
- **WHEN** no items exist under the requested scope
- **THEN** the listing succeeds with the owned empty signal for that tool

#### Scenario: Missing notebook is not an empty scope
- **WHEN** a listing names a notebook that does not exist
- **THEN** the call fails typed `NotFound`, distinct from the empty-scope signal, and creates nothing

## ADDED Requirements

### Requirement: Tasks detailed listing
The system SHALL render `tasks` from `list_tasks_detailed` `TaskEntry`
values, each carrying item text and open/closed state. The entry line
carries selector, path, text, state, and numeric id when indexed. The
`TaskEntry` snapshot fingerprint SHALL NOT be rendered as a document
fingerprint and SHALL NOT be accepted as one by any edit path.

#### Scenario: Task text present
- **WHEN** a todo holds checklist items
- **THEN** each `tasks` line names the item text and its state alongside
  the `#task-<n>` selector

### Requirement: Search regex semantics
The system SHALL interpret each `search` query as a regular expression
(ERE approximated via the Rust regex crate), case-insensitively, with
per-file Any/All semantics over parsed title and body. Notes search
passes (Regex, true) mirroring `nb search`; line search passes
(Literal, false), preserving former line-search semantics for accepted
patterns. Patterns exceeding the compile-size budget SHALL refuse
typed `InvalidSearchPattern` under either syntax, literals included.
An invalid pattern SHALL fail with a typed sanitized diagnostic and no
partial results. Known syntax deltas (no backreferences/lookahead,
leftmost corner differences) are enumerated normatively upstream.

#### Scenario: Regex query matches
- **WHEN** a client searches with a regex-shaped query such as `a.c`
- **THEN** files whose parsed title or body matches the pattern are returned

#### Scenario: Invalid pattern fails typed
- **WHEN** a client searches with an invalid pattern such as `[`
- **THEN** the call fails with a typed sanitized diagnostic and returns no results

### Requirement: Import commit-outcome contract
The system SHALL perform `import` from a local file path or, when network
access is enabled, an `http`/`https` URL, and return the standard
commit-outcome envelope (`commit_created`, `ops[0]` with path, selector,
numeric id, and fingerprint when the admitted body carries one). The
`convert` argument SHALL exist: with a URL source it requests sandboxed
HTML-to-Markdown conversion; with a local file source it SHALL be
ignored (nb parity). Textual admission requires a Text-classified
normalized destination and valid UTF-8; all local imports (textual
included) SHALL be capped at 10 MiB. Non-textual files SHALL be admitted
only when LFS-backed for the path/type or explicitly allowed without
LFS; LFS initialization covers only managed non-textual extensions, so
covered and uncovered destinations differ. Symlinks SHALL
follow-and-admit the opened target (the link basename names the
destination; symlink-to-directory meets the directory refusal);
directories and special files SHALL be refused with recovery guidance.
URL-shaped sources SHALL be fetched only when network access is
enabled. A `convert: true` URL import requires UTF-8 fetched input and
commits converted content directly (no destination classification or
binary admission), not via the unconverted classifier.
Fetch failures SHALL surface as sanitized diagnostics carrying no URL
tokens or raw client errors. A taken destination SHALL fail hard with
`PathCollision`, never auto-suffix; the refusal leaves any existing
note and history unchanged, while a notebook created by the ensure
step may remain.

#### Scenario: File import succeeds
- **WHEN** a client imports an existing local UTF-8 regular file with a Text-classified destination
- **THEN** the result is a commit outcome naming the mangled destination
  path, canonical selector, fresh numeric id, and content fingerprint

#### Scenario: URL import refused when network disabled
- **WHEN** a client imports a URL-shaped source and network access is not enabled
- **THEN** the call fails before any network activity with guidance naming `--allow-network`

#### Scenario: URL import succeeds when enabled
- **WHEN** a client imports an `http`/`https` URL with `convert: false` and network access is enabled
- **THEN** the fetched bytes are routed through the same local/unconverted admission path as file import (cap, backing gate, collision) and the result is a commit outcome naming the destination,
  or a sanitized failure diagnostic on fetch error

#### Scenario: Non-textual refused without backing
- **WHEN** a client imports a binary file into a notebook with no LFS backing and without the allow-without-LFS option
- **THEN** the call fails typed naming the remediation (enable LFS backing or the explicit allow option), and no bytes are committed

#### Scenario: Non-textual admitted with backing or allow option
- **WHEN** a client imports a binary file at or under 10 MiB into an LFS-backed notebook, or with the allow-without-LFS option enabled
- **THEN** the result is a commit outcome naming the destination path,
  canonical selector, and fresh numeric id, with no fingerprint field
  (binary bodies carry none; the field is omitted by the outcome renderer)

#### Scenario: Covered versus uncovered managed destination
- **WHEN** a binary import targets a managed-extension destination (e.g. `.png`) in an LFS-initialized notebook
- **THEN** the import is backed and admitted under the same rules as backing
- **AND WHEN** the destination extension is not covered by the managed block and no manual rule covers the path
- **THEN** the import refuses typed unless the allow-without-LFS option is enabled

#### Scenario: Symlink import follows target
- **WHEN** a client imports a path that is a symlink to a regular file
- **THEN** the opened target content is admitted under the same rules as a direct file, named by the link basename

#### Scenario: Convert on URL succeeds
- **WHEN** a client imports an HTML URL with `convert: true` and network enabled
- **THEN** the fetched HTML is converted first (UTF-8 input required,
  bounded conversion), then committed directly via the
  converted-content path under the derived destination name — no
  destination Text classification or binary admission applies, even
  when a filename override carries a binary-classified extension;
  taken destinations still refuse hard with `PathCollision`

#### Scenario: Convert on non-UTF8 URL refuses
- **WHEN** a client imports a URL with `convert: true` whose fetched body is not valid UTF-8
- **THEN** the call refuses typed before conversion and commits nothing

#### Scenario: Convert on local file ignored
- **WHEN** a client imports a local file with `convert: true`
- **THEN** the file imports verbatim, matching nb copy semantics

#### Scenario: Conversion unavailable refuses typed
- **WHEN** conversion is requested and pandoc is missing or launch/conversion fails
- **THEN** the call fails with a sanitized conversion diagnostic naming
  the category (missing, spawn-blocked, failed, timed out, oversized)

#### Scenario: Oversized textual import refused
- **WHEN** a client imports a textual local file over 10 MiB
- **THEN** the call refuses typed naming the cap and creates no notebook, note, or commit (oversize is enforced pre-ensure)

#### Scenario: Collision fails hard
- **WHEN** the mangled destination already exists
- **THEN** the call fails with `PathCollision`; the existing note and
  history are unchanged, and a notebook created by the ensure step may remain

### Requirement: Show title routing
The system SHALL resolve `show` inputs in a single `show_note` call
under one gate/store resolution — exact path, then numeric id with
dead-slot fallthrough, then root-scope exact title (inherited upstream
precedence). The server SHALL NOT split a normal show into
classify-then-read across separate store resolutions. Qualified
selectors (embedded notebook) SHALL be preserved end-to-end.

#### Scenario: Title resolves
- **WHEN** a client shows a note by its exact root-scope title
- **THEN** the note is returned with its canonical selector

#### Scenario: Dead numeric id falls through
- **WHEN** a numeric id slot is blanked or dead
- **THEN** resolution falls through to the title table instead of failing

#### Scenario: Qualified selector preserved
- **WHEN** a client shows a note by qualified selector with no separate notebook argument
- **THEN** the same note is returned with its canonical qualified selector

#### Scenario: Folder target refuses typed
- **WHEN** a client shows a folder target
- **THEN** the call fails with the typed folder diagnostic naming `folders`/`list`, never a silent reroute
