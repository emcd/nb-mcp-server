## MODIFIED Requirements

### Requirement: Typed NonUtf8 and IndexLockTimeout handling

The system SHALL translate `NonUtf8 { selector, path, kind, mime_hint }` into a typed MCP error carrying the MIME hint and `read_note_source_bytes` / external `nb show <selector> --print --no-color` guidance (never base64 bytes); non-textual targets SHALL keep returning `UnsupportedShowTarget`. The system SHALL translate `IndexLockTimeout { path, timeout_ms }` into a retry-later diagnostic naming path and timeout. No raw-bytes MCP tool SHALL be added; `NbClient::read_note_source_bytes` remains the single escape hatch outside MCP.

Transient cross-process write contention at the dispatch layer
— `DirtyBaseline`, `IndexLockTimeout`, and staging `git add`
failures caused by Git's `index.lock` — SHALL be retried with
bounded jittered backoff (initial attempt plus at most three
retries) before any error is surfaced. Retries SHALL preserve
the caller's write preconditions verbatim on every attempt
(for `replace_note_body`, the caller's fingerprint); a fresh
read SHALL NOT authorize a write the caller did not
precondition. Unknown-outcome errors
(`IndeterminateCommit`, `RecoveryRequired`) and other genuine
conflicts SHALL NOT be retried. Staging collisions SHALL be
classified only on positive lock-exists evidence naming Git's
own lock file from a staging command; other staging failures
(permanent errors, unrelated filenames) SHALL fall through
unmapped and unretried. A staging index.lock collision that
exhausts the retry budget SHALL render as a typed busy
diagnostic with retry guidance, never raw git error text, and
without claiming a wait duration. The dispatch lock SHALL be
retained across backoff between convert-import attempts.

#### Scenario: Non-UTF-8 text diagnostic

- **WHEN** `show` targets a non-UTF-8-but-text file
- **THEN** the MCP error names `mime_hint` and directs raw retrieval outside MCP

#### Scenario: Index lock contention retries then succeeds

- **WHEN** the `.index` read-append lock or Git `index.lock` is held by a concurrent writer who finishes within the retry budget
- **THEN** the operation succeeds after bounded jittered retries without surfacing an error

#### Scenario: Contention budget exhausted

- **WHEN** contention persists past the retry budget
- **THEN** the MCP error reports path + `timeout_ms` for `IndexLockTimeout` with retry-later guidance, or the typed busy diagnostic for staging collisions

#### Scenario: Busy-before-stale preserves peer bytes

- **WHEN** a `replace_note_body` caller's fingerprint is stale (a peer committed in between) and contention precedes fingerprint validation
- **THEN** the retry preserves the caller's fingerprint, fails typed fingerprint mismatch, and leaves peer bytes and HEAD unchanged

#### Scenario: Busy-then-unchanged succeeds

- **WHEN** contention clears within the retry budget and the note is unchanged since the caller's read
- **THEN** the retry with the caller's original fingerprint succeeds

#### Scenario: Unknown outcome is not retried

- **WHEN** a commit's completion is indeterminate or recovery is required
- **THEN** the error surfaces typed immediately for inspection, with no automatic retry
