## MODIFIED Requirements

### Requirement: Tool surface

The system SHALL expose the `nb` multiplexed tool with the following subcommands:
`status`, `notebooks`, `add`, `show`, `delete`, `move`, `list`, `search`,
`todo`, `do`, `undo`, `tasks`, `todos`, `bookmark`, `folders`, `mkdir`, `import`.

The system SHALL also expose each subcommand as a direct first-class MCP tool
with unprefixed server-local names: `status`, `notebooks`, `add`, `show`,
`delete`, `move`, `list`, `search`, `todo`, `do`, `undo`, `tasks`, `todos`,
`bookmark`, `folders`, `mkdir`, `import`.

#### Scenario: First-class tool availability
- **WHEN** a client requests tool schemas via `tools/list`
- **THEN** all 24 first-class tools are listed with typed parameter schemas

#### Scenario: Multiplexed todos parity
- **WHEN** a client invokes `nb` with `command: "nb.todos"` and parameters
  identical to a direct `todos` call
- **THEN** both produce the identical `TodoSummary` list

## ADDED Requirements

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
