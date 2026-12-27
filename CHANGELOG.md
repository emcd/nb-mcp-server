# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.18.3] - 2026-12-27

### Changed

- Raised the `nb-api` floor to `0.6.1`: cooperating nb-api
  processes now serialize commits across processes on an OS
  advisory lock (`nb-api-transaction.lock` in the Git common
  directory; exclusive for commits, shared for gated native
  sections), so per-session servers on one notebook no longer
  collide at staging when they arrive simultaneously. No API
  changes; MCP tool schemas are unchanged. Inherited behavior:
  gated operations (including gated reads) now create/open
  that lockfile and refuse with an Io error if the Git
  directory denies it, even uncontended; the lockfile is
  never written or unlinked by the library. A
  `GateTimeout` carrying the new `"cross-process"` gate label
  renders as a transaction-lock busy diagnostic and is not
  retried at the dispatch layer (nb-api already waited its
  full gate budget before refusing). The bounded dispatch
  retry from 0.18.2 remains as defense-in-depth for
  non-cooperating holders and mixed old/new process pairs,
  which degrade to the pre-lock contention residuals.

## [0.18.2] - 2026-12-24

### Changed

- `status` on a healthy notebook now renders the owned clean
  signal (`<notebook>: clean`) instead of an empty success;
  dirty notebooks still return porcelain lines. Tool
  descriptions document the output shape (per-notebook worktree
  status only).
- Mutating dispatch now retries transient cross-process write
  contention (dirty baseline, Git index-lock timeout, and
  staging `index.lock` collisions) with bounded jittered
  backoff, gated reads included; URL imports may repeat their
  fetch/conversion across retries, and retries are whole
  operations. `replace_note_body` preserves the caller's
  fingerprint on every attempt, so peer commits landing during
  contention surface as typed conflicts instead of being
  overwritten. Staging lock collisions render as a typed busy
  diagnostic instead of raw git errors, and the dirty-baseline
  hint mentions concurrent-writer clearing. `IndexLockTimeout`
  covers both lockfiles (Git `index.lock` and the notebook
  `.nb-api-index.lock`, including `.index` rewrite contention).

## [0.18.1] - 2026-12-23

### Changed

- Raised the `nb-api` floor to `0.6.0`: adopts the plain
  listing/search method names and `NoteTarget` selector routing
  on the show/delete/move/task surfaces. MCP tool schemas and
  legacy selector routing are unchanged. Inherited behavior:
  gated notebook entry (including gated reads) now boundedly
  waits about two seconds for an external Git `index.lock` and
  refuses with the existing notebook-index-busy diagnostic
  naming that lock if it persists; the foreign lock is never
  deleted. Source-breaking for Rust callers of the re-exported
  `NbClient` (`nb_mcp_server::nb`): the former `_typed` method
  names are gone (plain names instead), the six id surfaces take
  `NoteTarget`, and the upstream `classify` surface is removed
  (this server never used it). Also carries the aligned
  top-level README (161 lines) with the full reference moved to
  `documentation/usage.md`.

## [0.18.0] - 2026-12-20

### Changed (BREAKING)

- Raised the `nb-api` floor to `0.5.4`. Listing tools now render
  server-owned typed lines instead of upstream display text:
  `list`, `search`, and `folders` emit `selector | path | kind |
  #id` per entry (numeric segment omitted when unindexed) with
  `[]` for empty scopes; `notebooks` emits names only, one per
  line, with the server-resolved default annotated `(default)`;
  and `tasks` renders detailed per-item lines (text + state,
  `#task-<n>` selector) with `0 tasks.` empty signals. A missing
  notebook is a typed error, distinct from an empty scope.
- `search` queries are now regular expressions (case-insensitive,
  mirroring `nb search`); invalid patterns and compiled-size
  overflow refuse typed with no partial results. Plain literal
  substrings keep matching, and `search_note_lines` stays literal.
- **Removed `--no-commit-signing`.** Signing is now opt-out policy:
  pass `--allow-commit-signing` (or `NB_MCP_ALLOW_COMMIT_SIGNING`)
  to defer to your untouched git configuration; the default
  preserves library checkpoint suppression byte-identically (stale
  fleet configs carrying the retired flag are ignored, so they keep
  working). The server no longer writes signing configuration to
  notebook repositories in either mode, and signing settings
  previously mutated by the retired flag are left untouched, not
  reverted — owners should review per-repo `commit.gpgsign` /
  `tag.gpgsign` settings.
- `import` follows the new admission contract: local files import
  verbatim (`convert` now applies to URL sources only, as in `nb`);
  URL sources require `--allow-network` and trusted-URL deployment
  (see below); non-textual files admit only when LFS-backed or
  `--allow-nontextual-without-lfs` is set; all imports cap at
  10 MiB (textual local imports included — over-cap sources refuse
  before creating anything); taken destinations fail hard with no
  auto-suffix; binary outcomes omit the `fingerprint` field.
- Store selection: `--nbrc-mode` (`ignore|parse|evaluate`, default
  `parse`) now decides rc handling. The rc file is consulted before
  `NB_DIR` under `parse`/`evaluate` (an rc `NB_DIR` assignment
  wins), so `NB_DIR`-always-wins is gone; missing/invalid mode
  values reject startup instead of silently defaulting.

### Added

- `--allow-network` / `NB_MCP_ALLOW_NETWORK`: opt-in URL import
  fetches (`access_network`, default off). `--allow-network` is
  feature consent only, not a destination policy: deployments must
  restrict URL selection to trusted sources or enforce destination
  policy on every connection (including redirects and DNS)
  themselves.
- `--initialize-lfs` / `NB_MCP_INITIALIZE_LFS` and
  `--allow-nontextual-without-lfs` /
  `NB_MCP_ALLOW_NONTEXTUAL_WITHOUT_LFS`, propagated to the
  upstream LFS admission switches (both default off).
- Tool dispatch is serialized behind one lock held for the whole
  call on both surfaces, carrying the upstream conversion host
  contracts (converter spawn windows never overlap other launches;
  conversion stays serialized through observable return across
  client cancellation).

## [0.17.0] - 2026-12-05

### Added

- Added a first-class `todos` tool (plus the `nb.todos` multiplexed
  command): lists todo containers as summaries (`id`, `title`,
  `path`, `task_count`, `completed_count`, `state`) with optional
  status (alias `state`) and recursive filters; output state reads
  `open`/`done`. `tasks` keeps listing the checklist items within
  todos; its descriptions now say so explicitly.

## [0.16.3] - 2026-11-25

### Changed

- Raised the `rmcp` floor to `3.11.0`: the server answers the
  `server/discover` probe (SEP-2575 stateless discovery) instead of
  terminating on a non-`initialize` first message, while
  `initialize`-first clients keep working unchanged; unknown tool
  arguments now surface as a tool error result instead of a
  JSON-RPC error.

## [0.16.2] - 2026-11-19

### Changed

- Raised the `nb-api` floor to `0.4.6`: child processes spawn with
  `TERM=dumb`, so terminal color sequences never leak into parsed
  command output regardless of deployment terminal; unset `NB_DIR`
  now resolves through `~/.nbrc` (`$NBRC_PATH`) to `~/.nb` with a
  warning instead of failing notebook reads.

## [0.16.1] - 2026-11-17

### Changed

- Raised the `nb-api` floor to `0.4.5`: `CommandFailed` diagnostics
  render the process exit as `exit 1` (or `exit unknown`) instead of
  leaking `Option` debug formatting (`exit Some(1)`). Folder deletes
  follow the new typed `WrongKind` variant (expected file kinds,
  observed `Folder`) instead of the removed string-matched plan
  message; notebook status now resolves natively, with the stdio
  shim harness creating real git notebook dirs to match.

## [0.16.0] - 2026-11-10

### Changed

- Raised the `nb-api` floor to `0.4.4`: `tasks` maps to `nb todos tasks`
  with real recursive scope enumeration, and empty scopes return an
  empty-tasks signal instead of an error; tag edits re-serialize the
  canonical grouped form with no orphan hashtag lines; folder deletes
  route to the new `delete_folder` op (recursive-only, no force) with
  marker cleanup and parent-index blanking; the commit guard absorbs
  tracked-only `.index` reconciliation instead of refusing, with an
  index-aware status note; selectors colliding with `nb` subcommand
  vocabulary resolve directly from the filesystem instead of
  misdispatching.

## [0.15.0] - 2026-10-22

### Changed

- Rebuilt the body-aware MCP surface on the published `nb-api 0.4.1`
  release: all structured text is native UTF-8 strings with no base64
  anywhere on the wire, `show_note_lines` declares document-level `eol`
  (`lf`/`crlf`) plus `has_final_eol` instead of per-line terminators, and
  line-edit `content` is bare text with the library appending document
  EOL.
- Surfaced notebook numeric identity: reads and mutation outcomes carry
  `selector` plus `numeric_id`, and `<folder>/<id>` / `<id>` are accepted
  as note addresses (ids are folder-local, positional, and never reused;
  paths stay canonical). New notes use filenames mangled from the title.
- Translated the new `NonUtf8` and `IndexLockTimeout` failures into
  recovery-oriented MCP diagnostics (raw-bytes guidance outside MCP,
  retry-later on index contention).
- Rejected todo-shaped `add` content (checkbox lines or a `Tasks`
  heading outside fenced code blocks) with a hint to use the `todo`
  tool instead.

## [0.14.0] - 2026-07-19

### Added

- Added actionable MCP diagnostics for folder/non-text `show` targets and
  duplicate title headings, with matching behavior across first-class and
  multiplexed tools.

### Changed

- Required callers to choose an explicit `edit` mode. The advertised
  whole-note mode is `overwrite`; `append` and `prepend` remain available, and
  `replace` remains accepted as a compatibility alias.
- Removed native usage hints from empty list and folder responses.

### Fixed

- Prevented inherited Git routing variables from redirecting notebook Git
  operations into the caller's repository.
- Corrected commit-signing overrides when the parent process already defines
  Git configuration environment entries.

## [0.13.0] - 2026-06-19

### Added

- Completed the typed first-class MCP tool surface alongside the compact
  multiplexed `nb` tool.
- Added direct tools for note, todo, organization, status, and notebook
  operations.

## [0.12.0] - 2026-06-02

### Changed

- Rejected unknown MCP command arguments instead of silently ignoring them.

## [0.11.0] - 2026-06-01

### Changed

- Hardened notebook routing validation for agent callers.
- Required folders for new content by default to protect notebook
  organization.

## [0.10.0] - 2026-05-11

### Changed

- Aligned todo creation arguments and documentation with the native `nb` CLI.

## [0.9.0] - 2026-04-04

### Changed

- Required MCP `args` payloads to be JSON objects.
- Required array-based search queries with an explicit matching mode.
- Returned actionable tool errors for argument validation failures.

## [0.8.0] - 2026-03-31

### Added

- Added checklist items to todo creation and recursive task listing by default.

### Changed

- Removed the confirmation field from delete operations.
- Normalized folder creation paths and clarified todo status output.

## [0.7.0] - 2026-02-24

### Changed

- Expanded todo task command shapes for native CLI parity.
- Added compatibility aliases and clearer argument-shape and scope guidance.

## [0.6.0] - 2026-02-17

### Added

- Added explicit `replace`, `append`, and `prepend` edit modes.

## [0.5.1] - 2026-02-12

### Fixed

- Prevented notebook initialization from blocking on Git signing prompts.

## [0.5.0] - 2026-02-05

### Added

- Added `--show-paths` for inspecting resolved notebook and state paths.

## [0.4.0] - 2026-02-05

### Changed

- Created missing notebooks automatically by default.

## [0.3.0] - 2026-02-04

### Added

- Added the `--version` CLI flag.

### Changed

- Hardened notebook resolution and the MCP tool surface.
- Renamed notebook configuration for clearer project routing.

## [0.2.0] - 2026-01-31

### Added

- Published the initial Rust MCP server for safe JSON-based access to the `nb`
  CLI.
- Added note, todo, bookmark, folder, notebook, import, move, and search
  operations with explicit notebook routing.
- Added XDG-compliant logging, ANSI stripping, and prebuilt release binaries.

[0.17.0]: https://github.com/emcd/nb-mcp-server/compare/v0.16.3...v0.17.0
[0.16.3]: https://github.com/emcd/nb-mcp-server/compare/v0.16.2...v0.16.3
[0.16.2]: https://github.com/emcd/nb-mcp-server/compare/v0.16.1...v0.16.2
[0.16.1]: https://github.com/emcd/nb-mcp-server/compare/v0.16.0...v0.16.1
[0.16.0]: https://github.com/emcd/nb-mcp-server/compare/v0.15.0...v0.16.0
[0.15.0]: https://github.com/emcd/nb-mcp-server/compare/v0.14.0...v0.15.0
[0.14.0]: https://github.com/emcd/nb-mcp-server/compare/v0.13.0...v0.14.0
[0.13.0]: https://github.com/emcd/nb-mcp-server/compare/v0.12.0...v0.13.0
[0.12.0]: https://github.com/emcd/nb-mcp-server/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/emcd/nb-mcp-server/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/emcd/nb-mcp-server/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/emcd/nb-mcp-server/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/emcd/nb-mcp-server/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/emcd/nb-mcp-server/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/emcd/nb-mcp-server/compare/v0.5.1...v0.6.0
[0.5.1]: https://github.com/emcd/nb-mcp-server/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/emcd/nb-mcp-server/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/emcd/nb-mcp-server/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/emcd/nb-mcp-server/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/emcd/nb-mcp-server/releases/tag/v0.2.0
