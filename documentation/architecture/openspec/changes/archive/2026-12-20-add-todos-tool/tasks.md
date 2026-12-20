## 1. MCP surface (implemented, commit `dedf0d8`)

- [x] 1.1 `TodosArgs` (`folder`, `status` + `state` alias, `recursive` default true, `notebook`) in `src/mcp/schemas.rs`
- [x] 1.2 `dispatch_todos` + `nb.todos` multiplexed arm in `src/mcp/dispatch.rs` mapping `Closed` → `Done`
- [x] 1.3 `todos_result` JSON envelope in `src/mcp/errors.rs` with listing-flavored `NonUtf8` refusal
- [x] 1.4 First-class `todos` tool registration + `nb` command list entry in `src/mcp/server.rs`
- [x] 1.5 `TodoSummary` re-export in `src/nb.rs`
- [x] 1.6 Help entries (`nb.todos`, `todos`), shape-hints split line, list counts in `src/mcp/help.rs`
- [x] 1.7 `tasks` contract language corrected on both surfaces, help, README table (behavior unchanged)
- [x] 1.8 `README.md` Todos table row; `CHANGELOG.md` Unreleased entry

## 2. Regression cover

- [x] 2.1 real_nb container fields, empty-as-`[]`, folder-only exclusion, multiplexed parity, state flip
- [x] 2.2 real_nb malformed-container refusal names listing, not `show`
- [x] 2.3 stdio empty-scope `todos` + tool-count/schema presence assertions
- [x] 2.4 Full gate green (`fmt --check`, `clippy -D warnings`, `cargo test --locked` 69+11, `cargo package --list`, linecheck)

## 3. Review readiness

- [x] 3.1 `openspec validate add-todos-tool --strict` passes
- [x] 3.2 Tier-1 updated packets sent; findings in `reviews/9`,
  `reviews/11`, `reviews/12` addressed via held fixups, autosquashed
  after final approval (`reviews/13`)
- [x] 3.3 Pushed; hosted QA green on the release commit; tagged
  `v0.17.0`; GitHub release + crates.io `0.17.0` published
