## MODIFIED Requirements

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

## ADDED Requirements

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
