## Context

`master` carries the `adapt-nb-api-0-4-0` delta (approved, implemented,
not yet synced to main specs): 23 first-class tools, multiplexed
compat surface, text-first envelopes, `WrongKind` translation. The
`tasks` tool maps to `nb todos tasks` (checklist items) on both
surfaces; neither surface lists todo containers, while the `nb` CLI
does (`nb todos`, default subcommand). Fleet report
`nb-mcp-server:todos/mcp/64` (documentation-o) hit the gap directly.
`nb-api 0.4.6` (`Cargo.toml`, crates.io) exposes `list_todos`
(native, zero spawns, `TodoSummary` with explicit `state`) and raises
`NonUtf8 { selector, path, kind: "todo", mime_hint: None }` for
malformed containers instead of skipping them. Stakeholders: Reviewer
General (Tier-1, review `reviews/10` follow-up), operator (release
gating only).

## Goals / Non-Goals

**Goals:**
- Expose `todos` on both surfaces with `folder` / `status`
  (`open`|`closed`, alias `state`) / `recursive` (default true) /
  `notebook`, returning the `TodoSummary` vec as JSON (`[]` when
  empty, never an error).
- Correct every `tasks` description to checklist-items language with
  a pointer to `todos`; use `status` canonically with the `state`
  alias noted, and document input `open`/`closed` vs output
  `open`/`done`.
- Translate the `todos`-path `NonUtf8` refusal into listing wording
  naming the container; keep the refusal; leave the `show` path
  byte-identical.
- Cover with real_nb (container fields, empty scope, folder-only
  exclusion, multiplexed parity, state flip, malformed container)
  and stdio (empty scope, tool count, schema presence) regressions.

**Non-Goals:**
- A `classify`/dry-run tool (separate idea); `move`-folder routing
  (no upstream op); changing `tasks` behavior or its empty-signal
  semantics; syncing `adapt-nb-api-0-4-0` to main specs (separate
  `opsx-sync` concern); version bump/tag (release step).

## Decisions

- **Reuse the TodoSummary shape verbatim.** Serialize the upstream
  vec directly (no envelope struct): `id`/`title`/`path`/
  `task_count`/`completed_count`/`state` is already the agreed
  contract from the nb-api 0.5 input round. *Alternative (wrap in
  `{todos: [...]}`)* rejected: every other list-shaped read (`list`,
  `folders`, `search`) returns the bare payload; consistency wins.
- **Filter vocabulary matches `tasks`, not upstream.** Accept
  `status: open|closed` (alias `state`) and map `Closed` →
  `TodoState::Done` at dispatch, so both todo tools speak the same
  filter words the CLI uses. Output keeps upstream `open`/`done`
  spellings and the help text says so explicitly.
- **Refuse loudly on malformed containers, in listing words.**
  `list_todos` returns the first unreadable `.todo.md` as
  `NonUtf8`; the MCP layer presents it as a todo-listing failure
  naming `{path}` with convert/remove/raw-bytes guidance. Skipping
  would silently under-report; a `show`-worded error would
  misdirect (the caller never asked for a read). `show` and its
  `NonUtf8` arm are untouched.
- **No multiplexed-only gaps.** Every first-class tool in this
  change also exists as an `nb.*` command with parity coverage, per
  the compat-surface contract in the adapt delta.

## Risks / Trade-offs

- [Risk] Callers conflate `todos` with `tasks` despite the new
  wording → Mitigation: each description names the other tool and
  its domain in one sentence; README table rows are adjacent;
  help shape-hints state the split.
- [Risk] Malformed-container refusal blocks whole-scope listing
  (fail-closed on first bad file) → Mitigation: matches upstream
  semantics (no silent skips); diagnostic names the exact file so
  the caller can fix or remove it and retry.
- [Risk] `state` vs `status` confusion across surfaces →
  Mitigation: `status` canonical everywhere new text was written,
  `state` alias accepted and noted, input-vs-output spellings
  documented in tool text, help, and README.

## Migration Plan

1. Implement schemas/dispatch/both surfaces/error adapter/help/
   README/CHANGELOG (done, commit `dedf0d8`, gate green).
2. Tier-1 review of this change (packet references `reviews/10`
   findings as addressed).
3. `openspec validate --all --strict`; push; QA green; release
   bump/tag per the normal flow (not in this change).

## Open Questions

- None blocking. `classify` pre-flight and `move`-folder routing
  are tracked separately (`ideas/`, upstream-dependent).
