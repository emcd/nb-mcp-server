## 1. Review

- [ ] 1.1 Tier-1 proposal review of this change (packet in `reviews/`),
  including the supersession of the `reviews/22` reconcile direction

## 2. Sync and archive

- [ ] 2.1 Sync deltas to mains: remove the `nb-api` capability spec;
  `server-cli` gains the Published nb-api dependency requirement
- [ ] 2.2 Run `openspec validate --all --strict` on the synced tree
  (pre-archive `--all` 7 items including this change, `--specs` 6;
  post-archive `--all` 6)
- [ ] 2.3 Archive the change in the usual approved order

## 3. Close-out

- [ ] 3.1 Close `todos/mcp/71` as done-via-retirement
- [ ] 3.2 Record the sync/archive refs in the review thread; push only on
  operator approval (no code changes in this change)
