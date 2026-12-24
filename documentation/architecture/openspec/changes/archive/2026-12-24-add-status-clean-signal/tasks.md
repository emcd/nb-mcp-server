## 1. Implementation

- [x] 1.1 Render owned `<notebook>: clean` signal on empty
  porcelain via a shared status renderer on both surfaces
  (explicit override label wins over server default)
- [x] 1.2 Document the output shape in tool/help descriptions
  (per-notebook worktree status only)
- [x] 1.3 Regression tests: clean signal on both surfaces,
  dirty porcelain pass-through, missing notebook typed error
  with no creation
- [x] 1.4 Update live tool-surface design entries (stats/info
  wording) to the status contract

## 2. Release

- [x] 2.1 Tier-1 approval (reviews/22), then sync this delta
  and archive this change in the approved order
