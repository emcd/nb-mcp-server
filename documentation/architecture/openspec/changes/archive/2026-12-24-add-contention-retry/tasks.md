## 1. Implementation

- [x] 1.1 Bounded jittered retry (initial + 3) for
  DirtyBaseline / IndexLockTimeout / staging index.lock
  collisions across dispatch on both surfaces
- [x] 1.2 replace_note_body preserves caller fingerprint on
  every retry (busy-before-stale typed mismatch regression;
  busy-then-unchanged success regression)
- [x] 1.3 Typed busy presentation for staging collisions and
  concurrent-writer dirty-baseline hint
- [x] 1.4 Unit/integration regression coverage for retry
  policy, presentation mapping, and genuine-conflict exclusion

## 2. Release

- [x] 2.1 Tier-1 approval (reviews/26), then sync this delta
  and archive this change in the approved order
