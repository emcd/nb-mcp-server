## Purpose
Define the nb MCP tool surface for note-taking workflows.
## Requirements
### Requirement: Tool surface

The system SHALL expose the `nb` multiplexed tool with the following subcommands:
`status`, `notebooks`, `add`, `show`, `delete`, `move`, `list`, `search`,
`todo`, `do`, `undo`, `tasks`, `todos`, `bookmark`, `folders`, `mkdir`, `import`,
`show_image`.

The system SHALL also expose each subcommand as a direct first-class MCP tool
with unprefixed server-local names: `status`, `notebooks`, `add`, `show`,
`delete`, `move`, `list`, `search`, `todo`, `do`, `undo`, `tasks`, `todos`, `bookmark`,
`folders`, `mkdir`, `import`, `show_image`.

The system SHALL additionally expose direct-only first-class tools backed by
the pinned `nb-api` release with no multiplexed alias: `replace_note_body`,
`edit_note_substring`, `edit_note_lines`, `retitle_note`, `edit_note_tags`,
`show_note_lines`, `search_note_lines`.

First-class tools SHALL use typed parameter schemas with direct dispatch,
bypassing the multiplexed command parsing path. The `show_note_lines` envelope
SHALL carry document-level `eol` + `has_final_eol` (no per-line terminator) and
numeric `.index` `selector` + `numeric_id` alongside `path`; the
`search_note_lines` envelope SHALL carry plain-`String` hit `text` with no EOL
fields and no `numeric_id` (upstream exposes neither on that type), per the
`text-first-wire` capability.

The multiplexed `nb` tool SHALL remain as the compact/backcompat compatibility
surface for the retained subcommands only. Both surfaces SHALL produce identical results for equivalent operations.

Listing renderings are scoped per tool: `notebooks`, `list`, `search`, and
`folders` SHALL render native `ListEntry` values (names for `notebooks`,
annotated with the server-resolved default notebook marker) as one text
line per entry carrying selector, path, kind, and numeric id when indexed.
`todos` SHALL render the JSON `TodoSummary` array per the Todo container
listing requirement and SHALL NOT be rendered as text `ListEntry` lines.
`tasks` SHALL render detailed `TaskEntry` lines per the Tasks detailed
listing requirement. Empty scopes SHALL render the owned empty signal
(`0 tasks.`, `[]`), never an error.

#### Scenario: First-class tool availability
- **WHEN** a client requests tool schemas via `tools/list`
- **THEN** all 25 first-class tools are listed with typed parameter schemas

#### Scenario: Multiplexed tool preservation
- **WHEN** a client invokes `nb` with `command` and `args`
- **THEN** the operation succeeds identically to the equivalent first-class tool

#### Scenario: Multiplexed todos parity
- **WHEN** a client invokes `nb` with `command: "nb.todos"` and parameters
  identical to a direct `todos` call
- **THEN** both produce the identical `TodoSummary` list

#### Scenario: Cross-surface equivalence (read-only)
- **WHEN** a client invokes `list` directly and also invokes `nb` with `command: "list"` using identical parameters
- **THEN** both produce identical output

#### Scenario: Cross-surface equivalence (mutations)
- **WHEN** a client invokes a mutation tool (e.g., `add`) directly and also via multiplexed `nb` with identical parameters
- **THEN** both apply the same validation, routing, and library invocation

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

### Requirement: Direct-only exclusion from multiplexed surface
The multiplexed `nb` tool SHALL reject `replace_note_body`, `edit_note_substring`, `edit_note_lines`, `retitle_note`, `edit_note_tags`, `show_note_lines`, and `search_note_lines` as subcommands with guidance naming the direct tool, and SHALL reject the removed `edit` subcommand with guidance naming the replacement direct tools.

#### Scenario: Direct-only rejection
- **WHEN** a client invokes multiplexed `nb` with `command: "edit_note_lines"`
- **THEN** the request is rejected with guidance to invoke the direct `edit_note_lines` tool

### Requirement: Content handling
The system SHALL accept raw string content for `add` and `edit`, including
content that contains backticks.

#### Scenario: Backtick content
- **WHEN** a client submits content containing backticks
- **THEN** the stored note preserves the backticks

### Requirement: Tag normalization
The system SHALL accept tags as bare strings and prefix them with `#` when
invoking nb. Tags already prefixed with `#` SHALL be preserved.

#### Scenario: Tag prefixes
- **WHEN** tags are provided without a `#` prefix
- **THEN** the system prefixes them before invoking nb

### Requirement: Delete confirmation
The system SHALL require an explicit confirmation flag to delete a note.

#### Scenario: Delete without confirmation
- **WHEN** a delete request omits confirmation
- **THEN** the system rejects the request

### Requirement: Folder scoping
The system SHALL support folder scoping for listing and creating notes.

#### Scenario: Folder creation
- **WHEN** a note is created with a folder
- **THEN** the note is created within that folder

### Requirement: MiMo/Xiaomi schema compatibility
All first-class tool parameter schemas SHALL render `Option<T>` fields as plain
single types (e.g., `"type": "string"`) rather than nullable unions
(e.g., `["string", "null"]`). This is required for compatibility with
Xiaomi/MiMo tool-call serializers that truncate JSON at nullable-union properties.

#### Scenario: Optional scalar fields are plain types
- **WHEN** a first-class tool has an `Option<String>` parameter
- **THEN** the schema renders as `"type": "string"` without `anyOf`/`oneOf`/nullable unions

#### Scenario: Optional fields remain optional
- **WHEN** a first-class tool has an `Option<String>` parameter with `#[serde(default)]`
- **THEN** the field is absent from the schema's `required` array

### Requirement: Error string consistency
Error messages for equivalent validation failures SHALL use consistent wording
across multiplexed and first-class tool surfaces.

#### Scenario: Empty-queries error alignment
- **WHEN** a client invokes `search` with an empty `queries` array
- **THEN** the error message matches the wording used by multiplexed `nb.search` with empty queries

### Requirement: Todo container listing
The system SHALL list todo containers (the `.todo.md` notes themselves,
not checklist items) as a JSON array of `TodoSummary` objects carrying
`id`, `title`, `path`, `task_count`, `completed_count`, and `state`.
An empty scope SHALL return an empty array, never an error.

#### Scenario: Container fields
- **WHEN** a notebook holds a todo with two checklist tasks, none completed
- **THEN** `todos` returns one entry with `task_count` 2,
  `completed_count` 0, `state` `open`, and a non-empty `id` and `path`
  ending in `.todo.md`

#### Scenario: Empty scope
- **WHEN** no todo containers exist under the requested scope
- **THEN** `todos` succeeds with an empty JSON array

#### Scenario: Folder-only scope exclusion
- **WHEN** `todos` is called with `recursive: false` on a notebook
  whose todos live only in subfolders
- **THEN** the result is an empty array

#### Scenario: State filtering
- **WHEN** `todos` is called with a `status` filter of `closed` after
  the container is marked done, and `open` before
- **THEN** only the matching containers are returned in each call

### Requirement: Tasks contract language
The system SHALL describe the `tasks` tool on both surfaces, in help,
and in the README as listing checklist items *within* todos, naming
`todos` as the container listing. The `tasks` behavior SHALL NOT change.

#### Scenario: Tasks description points at todos
- **WHEN** a client reads the `tasks` tool description or help entry
- **THEN** it states checklist items and names `todos` for containers

### Requirement: Todo filter vocabulary
The system SHALL accept `status` (`open`|`closed`, alias `state`) as the
`todos` filter and SHALL document that output `state` reads
`open`|`done`.

#### Scenario: Alias acceptance
- **WHEN** `todos` is called with `state: "open"`
- **THEN** it filters exactly as `status: "open"` does

#### Scenario: Output state spelling
- **WHEN** a todo container is open, then marked done
- **THEN** its listed `state` reads `open` before and `done` after

### Requirement: Malformed container refusal wording
The system SHALL refuse a `todos` listing whose scope contains a
non-UTF-8 `.todo.md` container with a diagnostic naming the listing
and the container path, and SHALL NOT present the `show` diagnostic.

#### Scenario: Unreadable container
- **WHEN** a scope contains a `.todo.md` file that is not valid UTF-8
- **THEN** `todos` fails with a message naming the todo listing and
  the container path, without `Invalid args for show` wording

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

### Requirement: Status output contract
The system SHALL render notebook worktree status identically on
both surfaces. When the notebook worktree is dirty, porcelain
status lines SHALL pass through unchanged, including the
upstream index-only reconciliation annotation. When the
worktree is healthy (empty porcelain), the result SHALL be the
owned clean signal `<notebook>: clean` naming the resolved
notebook (per-command notebook override wins over the
server-configured default). A missing notebook SHALL fail with
the existing typed not-found behavior and SHALL create nothing.
`status` SHALL report per-notebook worktree state only.

#### Scenario: Clean signal with server default label
- **WHEN** a client calls `status` without a notebook argument on a healthy notebook
- **THEN** both surfaces return `<default-notebook>: clean`

#### Scenario: Clean signal with explicit override label
- **WHEN** a client calls `status` with an explicit healthy notebook argument
- **THEN** both surfaces return `<override-notebook>: clean`

#### Scenario: Dirty pass-through
- **WHEN** the notebook worktree has modified or untracked paths
- **THEN** the porcelain lines pass through unchanged on both surfaces

#### Scenario: Index-only annotation pass-through
- **WHEN** only `.index` reconciliation is pending
- **THEN** the upstream annotation passes through unchanged

#### Scenario: Missing notebook creates nothing
- **WHEN** a client calls `status` for a notebook that does not exist
- **THEN** the call fails typed not-found and no notebook directory is created

### Requirement: Image read

The system SHALL expose `show_image` as an opt-in, dedicated read for
non-textual attachments, on both surfaces with identical results. Its
wire argument is the standard `id` (alias `selector`) plus an optional
bare `notebook`, routed deliberately as a notebook-relative exact path:
the input SHALL be qualified MCP-side (relative, normalized, confined)
and read via exact-path semantics, with no numeric-id or title fallback
resolution and no selector shadowing (the named exact file is the read
target). Numeric-id addressing SHALL NOT be promised for attachments in
v1, even though imports may register ids. Images SHALL never be inlined
by `show` or by any listing, which remain text-only.

A successful raster read (PNG, JPEG, WebP, GIF) SHALL return, in order,
a JSON metadata text block (`path` as the normalized notebook-relative
path, `mime_type`, `byte_length`, `fingerprint` as the `b3:` digest of
the exact raw bytes, `width`/`height` from header-only parsing or
`null` when unknown or truncated) followed by a native MCP
`ImageContent` block carrying the verbatim stored bytes. No LFS-backing
field SHALL be reported on success: raw bytes cannot distinguish a
smudged payload from an ordinary identical file, and backing SHALL
never be inferred from extension or content. The claimed MIME type
(from the final component's suffix) SHALL be verified against the
payload's magic bytes before encoding; header parsing SHALL NOT
decompress pixels.

Reads SHALL be bounded before encoding by a fixed 524288-byte inclusive
limit scoped to bytes admitted for encoding or return: a fail-closed
stat precheck on the same resolved notebook and confined exact path
(absolute, escaping, symlink-traversing, and nonregular targets refuse
typed before any read or length report; missing notebook or path refuses typed
`NotFound` without creation or foreign size disclosure; symlink
components refuse before following or reporting any length), and a
post-read length verification of every actual read before encoding.
Existence and length checks SHALL precede suffix qualification: a
missing literal path refuses `NotFound` even when its suffix would be
unsupported.
Oversize payloads SHALL refuse typed naming actual and maximum bytes
with a CLI fallback hint, never truncating and emitting no partial
content. After the read, Git LFS pointer detection SHALL take priority
over all other payload checks and refuse typed; pointer bytes SHALL
never be emitted as images. The supported suffix set (final component,
case-insensitive) SHALL be exactly png/jpg/jpeg/webp/gif (raster,
magic-verified; mismatch or unrecognized signature refuses typed) and
svg; `svgz` and all other suffixes SHALL refuse typed. SVG SHALL return
metadata plus its XML as text blocks under a narrow contract: strict
UTF-8 and a complete `<svg>` opening tag as the document root (prolog
scanned once, doctype-subset comments inert) only, with no
full-document well-formedness validation, returned inert with no
rendering or external resolution; non-UTF-8 or non-SVG-root input SHALL refuse
typed. A textual target SHALL refuse typed hinting `show`. `show` on a
supported image format SHALL hint `show_image` in its refusal (suffix
from the final path component for path inputs; for numeric-id inputs,
whose error carries only selector and `actual_type`, the last suffix
of that remainder within the single lookup — never the full remainder
as the extension — directing callers to the listed or imported path),
while unsupported formats keep the generic refusal with no dead-end
hint in both path and numeric cases. Qualified `notebook:path` inputs
SHALL refuse typed outright, with no splitting or matching against the
`notebook` argument. Every failure SHALL emit diagnostic text only —
no ImageContent block and no partial payload.

#### Scenario: Raster image read
- **WHEN** a client invokes `show_image` with the path-shaped selector of a PNG within the limit
- **THEN** the result block order is JSON metadata text (normalized relative `path`, `mime_type`, `byte_length`, `b3:` fingerprint over the raw bytes, header `width`/`height`) followed by an `image/png` ImageContent block whose bytes match the stored file, and no LFS-backing claim is reported

#### Scenario: Exact-limit admission and oversize refusal
- **WHEN** the addressed raster file is exactly 524288 bytes, or one byte over
- **THEN** the exact-limit file is admitted normally, while the over-limit file refuses typed naming actual (524289) and maximum (524288) bytes with a CLI fallback hint, emits no ImageContent or partial content, and truncates nothing

#### Scenario: SVG returns metadata plus XML text
- **WHEN** a client invokes `show_image` with the path-shaped selector of a well-formed UTF-8 `.svg` file
- **THEN** the result carries the JSON metadata block (including `image/svg+xml` mime type and dimensions from attributes or viewBox, or `null`) followed by the XML as a text block, with no ImageContent block and no external resolution

#### Scenario: LFS pointer refusal has priority
- **WHEN** the addressed `.png` file's working-tree bytes are an un-smudged Git LFS pointer
- **THEN** the call refuses typed identifying the pointer state (not a magic mismatch), and emits no ImageContent block

#### Scenario: Magic mismatch and unknown signature refusals
- **WHEN** a `.png` payload carries JPEG magic, or a `.png` payload carries no recognizable signature
- **THEN** the call refuses typed naming the claimed type and the detected or unrecognized signature, and emits no ImageContent block

#### Scenario: Truncated header yields null dimensions
- **WHEN** a payload has valid PNG magic but a truncated IHDR header
- **THEN** the read still succeeds with `width`/`height` null and the ImageContent block present

#### Scenario: SVG root recognition only
- **WHEN** an addressed `.svg` file contains mismatched nesting such as `<svg><g></svg>`
- **THEN** the read succeeds returning metadata plus the XML inert as text (no well-formedness validation beyond strict UTF-8 and root recognition, no rendering, no external resolution)

#### Scenario: Non-SVG or non-UTF-8 refusal
- **WHEN** an addressed `.svg` file is non-UTF-8 or has no `<svg>` root element
- **THEN** the call refuses typed, emits no XML or ImageContent block, and resolves no external references

#### Scenario: Text target refusal and show hint
- **WHEN** `show_image` addresses a textual note, or `show` addresses a path with a supported image suffix in a dotted folder or multi-dot basename (e.g. `folder.with.dots/img.v2.png`)
- **THEN** the call refuses typed hinting the sibling surface (`show` or `show_image` respectively, suffix derived from the final component) and mutates nothing

#### Scenario: Unsupported format keeps the generic refusal
- **WHEN** `show` addresses an unsupported format such as `.bmp` or `.svgz`, by path or by numeric id
- **THEN** the refusal carries no `show_image` hint (no dead-end guidance) and remains text-only

#### Scenario: Numeric selector has no fallback
- **WHEN** `show_image` is invoked with a numeric-id selector for an imported supported image whose literal numeric path does not exist, or `show` is invoked with that numeric id
- **THEN** `show_image` performs no id/title resolution and fails typed `NotFound` for the literal path, while `show`'s refusal (last suffix extracted from the `actual_type` remainder in the single lookup) directs the caller to the listed or imported path for use with `show_image`

#### Scenario: Qualified input rejected
- **WHEN** `show_image` receives a qualified `notebook:path` input, with or without a matching `notebook` argument
- **THEN** the call refuses typed outright (no split-and-match routing), hinting the bare relative path plus separate `notebook` argument, and emits no ImageContent block

#### Scenario: Confinement refusals
- **WHEN** `show_image` addresses an absolute path, a `..`-escaping path, a symlink escaping the notebook, or a nonregular target
- **THEN** the call refuses typed before any read, discloses no foreign length or bytes, and emits no ImageContent block

#### Scenario: Missing image or notebook is typed NotFound
- **WHEN** `show_image` addresses a path that does not exist, or names a notebook that does not exist
- **THEN** the call fails typed `NotFound`, creates nothing (including no notebook), and emits no ImageContent block
