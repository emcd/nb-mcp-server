## Why

`nb tasks` (checklist items within todos) has no container counterpart on either
MCP surface: there is no way to list the todo notes themselves. The `nb` CLI
does have one (`nb todos [<notebook>:][<folder>/] [open|closed]`, the default
subcommand), so the gap is MCP-only — a documentation-o fleet report hit exactly
this (todos exist, `tasks` reports checklist items or empty). `nb-api 0.4.6`
ships a native zero-spawn `list_todos` returning `TodoSummary`
(`id`/`title`/`path`/`task_count`/`completed_count`/`state`), so the container
listing needs no new upstream work.

## What Changes

- Add a first-class `todos` tool plus the `nb.todos` multiplexed command:
  `folder` scope, `status` filter (`open`/`closed`, alias `state`),
  `recursive` default true. Returns the `TodoSummary` vec as JSON
  (empty scope returns `[]`, not an error).
- Correct the `tasks` contract language everywhere it appears (tool
  description, both help surfaces, README table): `tasks` lists
  checklist items *within* todos and points at `todos` for the
  containers. No behavior change to `tasks`.
- Translate the `NonUtf8` refusal on the `todos` path into a
  listing-flavored diagnostic (names the container and the listing,
  keeps the refusal, preserves the `show` path untouched): a malformed
  container surfaces instead of being skipped, per upstream.
- Canonical filter spelling is `status` (alias `state`) matching the
  `tasks` tool; output `state` reads `open`/`done` (upstream
  `TodoState` serialization).

## Capabilities

### New Capabilities

- `todos-container-listing`: first-class `todos` tool + `nb.todos`
  command over native `list_todos`; `TodoSummary` JSON envelope;
  listing-flavored `NonUtf8` refusal naming the container.

### Modified Capabilities

- `tool-surface`: `tasks` contract language corrected on both
  surfaces, README, and help (checklist items, pointer to `todos`).
  Composes with the approved-but-unsynced `adapt-nb-api-0-4-0` delta:
  adds `todos` to the 23-tool first-class list and the multiplexed
  command list; leaves the adapt change's envelopes, guards, and
  error mappings untouched.

## Impact

- `src/mcp.rs` (schemas, dispatch both surfaces, error adapter
  `todos_result`), `src/nb.rs` re-exports (`TodoSummary`),
  `README.md` table, `CHANGELOG.md` (Unreleased entry).
- `tests/integration`: real_nb container/fields/empty/exclusion/
  parity/state-filter/NonUtf8-listing regressions; stdio empty-scope
  + tool-count assertions (24 first-class tools).
- No version bump/tag in this change; release follows the normal
  review → QA-green → tag flow. Upstream `nb-api 0.4.6` already
  released; no upstream work required.
