## 1. Floor and harness migration

- [x] 1.1 Raise `nb-api` floor to `0.5.4` in `Cargo.toml` (both deps)
  and update `Cargo.lock`; confirm `cargo build` resolves from crates.io
- [x] 1.2 Migrate test harness: stdio shim suites to `new_hermetic`,
  real-nb suite to `new_nb_wrapper` with `NB_API_TEST_NB`; delete
  retired `NbTestEnv::new` / `build` call sites
- [x] 1.3 Baseline validation: `cargo test` (both feature sets),
  doctests, `cargo package` — no behavior changes yet

## 2. Typed listing renderers

- [x] 2.1 Add `ListEntry` line renderer (selector, path, kind,
  numeric id when indexed, graceful absent-id) plus owned empty
  signals per tool; cover `list`, `search`, `folders`, `notebooks`
  (names-only, one per line, server-resolved default marker
  annotated) on both surfaces
- [x] 2.2 Migrate `tasks` to `list_tasks_detailed` (`TaskEntry` carries
  text/state; no per-entry re-read; snapshot fingerprint never passed
  as a document fingerprint); preserve `0 tasks.` empty signal with
  regression tests
- [x] 2.3 Migrate `todos` recursion mapping to
  `list_todos(recursive=true)`; confirm one-level `list` behavior
  against existing scope tests (no MCP-side walk)
- [x] 2.4 Regression tests: exact empty-scope text per listing,
  missing-notebook typed error distinct from empty scope,
  unindexed-file absent-id rendering, cross-surface parity
- [x] 2.5 Search regex regression tests: ERE-shaped query matches via
  regex semantics, invalid pattern fails typed/sanitized, literal
  substring queries still match, oversized literal refuses
  `InvalidSearchPattern` under both syntaxes (gated on api/22)
- [x] 2.6 Host-contract tests: dispatch lock observable lifetime
  (held through observable `import_url` return incl. client
  cancellation, released after return; detached-reaper persistence
  does not hold the lock); no overlapping launches during spawn
  window; documented unsupported hosts (foreign-child reaping,
  incompatible atfork handlers, retaining fork workers)

## 3. Import contract (BREAKING)

- [x] 3.1 Keep `convert` on `ImportArgs` and thread it to `import_url`
  (local files ignore it, nb parity); route URL-shaped sources to
  `import_url` and local paths to `import_note` (verbatim);
  symlink follow-and-admit; non-textual admitted only when
  LFS-backed or explicitly allowed (≤10 MiB); dirs/special refuse
  with 1:1 guidance; taken destination fails hard
  (`PathCollision`; existing note/history unchanged, newly ensured
  notebook may remain)
- [x] 3.2 Render import through the commit-outcome envelope
  (`ops[0]` path/selector/numeric id/fingerprint)
- [x] 3.3 Regression tests: file success shape, each refusal kind,
  collision boundary (existing note/history unchanged; ensured
  notebook may remain), binary outcome omits fingerprint field,
  covered-vs-uncovered managed LFS destination, `convert` fidelity
  round-trip on a converted fixture (pandoc-gated: refusal-path
  asserted where exec is unavailable), URL refusal naming the flag when network is
  disabled, oversized textual import refusal
- [x] 3.4 Add `--allow-network` + `NB_MCP_ALLOW_NETWORK` mapped to
  `access_network` at client construction; map `FetchFailed`,
  `ConvertFailed`, and `InvalidSearchPattern` to sanitized
  diagnostics; document the trusted-URL caveat. Add `--initialize-lfs` + `NB_MCP_INITIALIZE_LFS` and
  `--allow-nontextual-without-lfs` +
  `NB_MCP_ALLOW_NONTEXTUAL_WITHOUT_LFS` mapped to the upstream LFS
  switches
- [x] 3.5 Both-surface import parity tests: identical scenarios
  (file, URL gated, binary backed/allowed, convert, collision) via
  multiplexed `nb.import` and first-class `import` with identical
  outcomes

## 4. Signing policy, network flag, and store selection (BREAKING)

- [x] 4.1 Replace `--no-commit-signing` with opt-out
  `--allow-commit-signing` + `NB_MCP_ALLOW_COMMIT_SIGNING` mapped to
  `disable_commit_signatures=false` (default `true` preserves current
  suppression byte-identically); delete the `git_signing` module and
  its unit test; drop the old flag from both dev-server configs
  (parser ignores unknown args meanwhile)
- [x] 4.2 Add `--nbrc-mode` + `NB_MCP_NBRC_MODE` (`ignore|parse|evaluate`,
  default `parse` picked); rewrite README store-location section (rc
  consulted before `NB_DIR`, per-mode fallback matrix, no rc caching,
  sandbox note)
- [x] 4.3 Regression tests: rc-assign-wins, missing-rc fallthrough,
  unreadable/invalid rc hard-errors typed naming rc path,
  per-command notebook never overrides store
- [x] 4.4 Policy-mapping tests: CLI and env mode values map
  ignore/parse/evaluate correctly; missing/invalid mode values (flag
  without value, bogus env) reject startup typed, never silently
  defaulting or evaluating

## 5. Show title routing (63)

- [x] 5.1 Verify single-`show_note` precedence on both surfaces (exact
  path → numeric with dead-slot fallthrough → root-scope exact title;
  qualified selectors preserved; shadow/dead slots; typed folder
  errors). No classify-then-read split; change code only on divergence
- [x] 5.2 Pin the precedence table with regression tests on both
  surfaces (exact path, numeric id, dead-slot fallthrough, root-scope
  exact title, qualified selector, folder typed error)

## 6. Docs, validation, and release prep

- [x] 6.1 README + tool/help text: import contract, precedence,
  empty signals, retained `nth` quirk, `live-nb` interplay,
  trusted-URL deployment contract, conversion host qualification
- [x] 6.2 Full validation: `cargo fmt --check`, both clippy flavors,
  nextest without/with `live-nb`, doctests, `cargo package`,
  linecheck exit 0
- [x] 6.3 CHANGELOG entry for `0.18.0` (each removal with replacement
  path); Tier-1 review packet (hash-bound) approved at folded tip
  (reviews/20); QA green on the release commit locally and in
  pre-commit hooks (CI QA gates the tag after push)

## 7. Upstream release gates (all resolved)

- [x] 7.1 api/21+api/24 combined non-textual admission + LFS —
  RESOLVED in nb-api 0.5.4 (2026-12-20)
- [x] 7.2 api/22 regex-default search release — RESOLVED in nb-api
  0.5.4 (`PatternSyntax` axes + `InvalidSearchPattern`)
- [x] 7.3 api/23 direct-execve conversion release — RESOLVED in
  nb-api 0.5.3 (2026-12-19; macOS and any-glibc Linux convert)
