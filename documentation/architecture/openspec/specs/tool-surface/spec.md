## Purpose
Define the nb MCP tool surface for note-taking workflows.
## Requirements
### Requirement: Tool surface

The system SHALL expose the `nb` multiplexed tool with the following subcommands:
`status`, `notebooks`, `add`, `show`, `delete`, `move`, `list`, `search`,
`todo`, `do`, `undo`, `tasks`, `todos`, `bookmark`, `folders`, `mkdir`, `import`.

The system SHALL also expose each subcommand as a direct first-class MCP tool
with unprefixed server-local names: `status`, `notebooks`, `add`, `show`,
`delete`, `move`, `list`, `search`, `todo`, `do`, `undo`, `tasks`, `todos`, `bookmark`,
`folders`, `mkdir`, `import`.

The system SHALL additionally expose direct-only first-class tools backed by
`nb-api 0.4.1` with no multiplexed alias: `replace_note_body`,
`edit_note_substring`, `edit_note_lines`, `retitle_note`, `edit_note_tags`,
`show_note_lines`, `search_note_lines`.

First-class tools SHALL use typed parameter schemas with direct dispatch,
bypassing the multiplexed command parsing path. The `show_note_lines` envelope
SHALL carry document-level `eol` + `has_final_eol` (no per-line terminator) and
numeric `.index` `selector` + `numeric_id` alongside `path`; the
`search_note_lines` envelope SHALL carry plain-`String` hit `text` with no EOL
fields and no `numeric_id` (upstream exposes neither on that type), per the
`nb-api-0-4-wire` capability.

The multiplexed `nb` tool SHALL remain as the compact/backcompat compatibility
surface for the retained subcommands only. Both surfaces SHALL produce identical results for equivalent operations.

#### Scenario: First-class tool availability
- **WHEN** a client requests tool schemas via `tools/list`
- **THEN** all 24 first-class tools are listed with typed parameter schemas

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
- **THEN** both apply the same validation, routing, and nb CLI invocation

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
