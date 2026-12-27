//! Recovery-oriented error translation plus shared result and guard helpers.

use rmcp::model::{CallToolResult, ContentBlock};
use serde::Serialize;

use crate::nb::{
    CommitOutcome, EntityKind, Fingerprint, KindSet, ListEntry, NbError,
    ShowNote, TaskEntry, TaskStatus, TodoSummary,
};

use super::envelopes::ShowEnvelope;

pub(crate) fn parse_fingerprint(value: &str) -> Result<Fingerprint, NbError> {
    value.parse()
}

pub(crate) fn tool_error(message: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(message.into())])
}

/// A fenced code block opener: marker character plus run length, per
/// CommonMark rules (up to three leading spaces, run of at least three).
/// The closing fence must use the same marker, a run at least as long, and
/// carry no info text — so a shorter same-marker run (e.g. a documented
/// nested ``` sample inside a ```` fence) stays content, and an indented
/// (4+ space) marker line never opens a fence.
struct OpenFence {
    marker: char,
    len: usize,
}

/// Parse a fence marker line: up to three leading spaces, then a run of at
/// least three backticks or tildes. Returns marker, run length, and the
/// trailing remainder (info text, if any).
pub(crate) fn fence_marker(line: &str) -> Option<(char, usize, &str)> {
    let spaces = line.bytes().take_while(|&b| b == b' ').count();
    if spaces > 3 {
        return None;
    }
    let rest = &line[spaces..];
    let marker = rest.chars().next()?;
    if marker != '`' && marker != '~' {
        return None;
    }
    let len = rest.chars().take_while(|&c| c == marker).count();
    if len < 3 {
        return None;
    }
    // CommonMark: a backtick fence's info string must not contain a
    // backtick, so such a line is not an opener at all (tilde fences may
    // retain backticks in info). Without this, an invalid opener could
    // swallow a following real checklist into phantom fenced content.
    let info = &rest[len..];
    if marker == '`' && info.contains('`') {
        return None;
    }
    Some((marker, len, info))
}

/// Detect todo-shaped `add` content: markdown checkboxes (`-`/`*` + `[ ]`/`[x]`/`[X]`)
/// or an ATX `Tasks` heading, in either case outside fenced code blocks.
/// Inline code spans do not exempt a line.
pub(crate) fn todo_shaped_content(content: &str) -> bool {
    let mut fence: Option<OpenFence> = None;
    for line in content.lines() {
        if let Some((marker, len, info)) = fence_marker(line) {
            match &fence {
                None => {
                    fence = Some(OpenFence { marker, len });
                },
                Some(open)
                    if open.marker == marker
                        && len >= open.len
                        && info.trim().is_empty() =>
                {
                    fence = None;
                },
                _ => {},
            }
            continue;
        }
        if fence.is_some() {
            continue;
        }
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed
            .strip_prefix('-')
            .or_else(|| trimmed.strip_prefix('*'))
            .map(str::trim_start)
        {
            let bytes = rest.as_bytes();
            if bytes.len() >= 3
                && bytes[0] == b'['
                && (bytes[1] == b' ' || bytes[1] == b'x' || bytes[1] == b'X')
                && bytes[2] == b']'
            {
                return true;
            }
        }
        let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
        if (1..=6).contains(&hashes) {
            let rest = &trimmed[hashes..];
            if rest.starts_with([' ', '\t']) && rest.trim() == "Tasks" {
                return true;
            }
        }
    }
    false
}

pub(crate) fn todo_shaped_add_rejection() -> CallToolResult {
    tool_error(
        "Invalid args for add.\n\
         Reason: content looks like a todo (checkbox or Tasks heading); `add` \
         creates a note, not a todo.\n\
         Hint: use the `todo` tool instead of `add` for checklists.",
    )
}

/// Present a `Result<CommitOutcome, NbError>` as a structured JSON tool result.
pub(crate) fn outcome_result(
    result: Result<CommitOutcome, NbError>,
) -> CallToolResult {
    match result {
        Ok(outcome) => json_success(&outcome),
        Err(err) => CallToolResult::error(vec![ContentBlock::text(
            present_nb_error(&err),
        )]),
    }
}

/// Present a `Result<ShowNote, NbError>` as the structured envelope.
pub(crate) fn show_result(
    result: Result<ShowNote, NbError>,
) -> CallToolResult {
    match result {
        Ok(shown) => json_success(&ShowEnvelope::from_show(shown)),
        Err(err) => CallToolResult::error(vec![ContentBlock::text(
            present_nb_error(&err),
        )]),
    }
}

/// Present a `Result<String, NbError>` notebook status (porcelain)
/// as text. A healthy notebook has empty porcelain, which renders
/// the owned clean signal naming the notebook (`{name}: clean`)
/// instead of an empty success; dirty porcelain and the upstream
/// index-only annotation pass through unchanged.
pub(crate) fn status_result(
    result: Result<String, NbError>,
    notebook: Option<&str>,
) -> CallToolResult {
    match result {
        Ok(output) if output.trim().is_empty() => {
            let signal = match notebook {
                Some(name) => format!("{name}: clean"),
                None => "clean".to_string(),
            };
            CallToolResult::success(vec![ContentBlock::text(signal)])
        },
        Ok(output) => {
            CallToolResult::success(vec![ContentBlock::text(output)])
        },
        Err(err) => CallToolResult::error(vec![ContentBlock::text(
            present_nb_error(&err),
        )]),
    }
}

/// Present a serializable typed result (lines/search lines) as JSON.
#[allow(dead_code)]
fn typed_result<T: Serialize>(result: Result<T, NbError>) -> CallToolResult {
    match result {
        Ok(value) => json_success(&value),
        Err(err) => CallToolResult::error(vec![ContentBlock::text(
            present_nb_error(&err),
        )]),
    }
}

/// Present a `Result<Vec<TodoSummary>, NbError>` (todo containers)
/// as a structured JSON tool result. A non-UTF-8 container still
/// refuses, but the diagnostic names the listing (not `show`).
pub(crate) fn todos_result(
    result: Result<Vec<TodoSummary>, NbError>,
) -> CallToolResult {
    match result {
        Ok(summaries) => json_success(&summaries),
        Err(NbError::NonUtf8 {
            selector,
            path,
            kind,
            mime_hint,
        }) => CallToolResult::error(vec![ContentBlock::text(format!(
            "Todo listing failed: container `{path}` ({kind}) is not valid UTF-8, \
             so its title, state, and task counts cannot be reported.{}\n\
             Hint: convert or remove the unreadable container, or inspect its \
             raw bytes outside MCP with `nb show {selector} --print --no-color`.",
            mime_hint
                .as_deref()
                .map(|m| format!(" Detected {m}."))
                .unwrap_or_default()
        ))]),
        Err(err) => CallToolResult::error(vec![ContentBlock::text(
            present_nb_error(&err),
        )]),
    }
}

fn entity_kind_label(kind: &EntityKind) -> String {
    match kind {
        EntityKind::Note => "note".to_string(),
        EntityKind::Todo => "todo".to_string(),
        EntityKind::Bookmark => "bookmark".to_string(),
        EntityKind::Folder => "folder".to_string(),
        EntityKind::Other { reason } => format!("other:{reason}"),
        _ => "other".to_string(),
    }
}

/// Render typed list entries as one text line per entry:
/// `selector | path | kind | #id` (the numeric id segment is
/// omitted when the entry is not indexed).
fn render_list_entries(entries: &[ListEntry]) -> String {
    entries
        .iter()
        .map(|entry| {
            let mut line = format!(
                "{} | {} | {}",
                entry.selector,
                entry.path,
                entity_kind_label(&entry.kind)
            );
            if let Some(numeric_id) = entry.numeric_id {
                line.push_str(&format!(" | #{numeric_id}"));
            }
            line
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Present a `Result<Vec<ListEntry>, NbError>` (list/search/folders)
/// as text lines. Empty scopes render the owned `[]` signal;
/// missing notebooks surface as the typed upstream error instead.
pub(crate) fn entries_result(
    result: Result<Vec<ListEntry>, NbError>,
) -> CallToolResult {
    match result {
        Ok(entries) if entries.is_empty() => {
            CallToolResult::success(vec![ContentBlock::text("[]")])
        },
        Ok(entries) => CallToolResult::success(vec![ContentBlock::text(
            render_list_entries(&entries),
        )]),
        Err(err) => CallToolResult::error(vec![ContentBlock::text(
            present_nb_error(&err),
        )]),
    }
}

/// Render detailed task entries: `selector | path | text |
/// open|closed | #id` (numeric segment omitted when unindexed).
/// The upstream snapshot fingerprint is never rendered here.
fn render_task_entries(entries: &[TaskEntry]) -> String {
    entries
        .iter()
        .map(|entry| {
            let state = match entry.state {
                TaskStatus::Open => "open",
                TaskStatus::Closed => "closed",
            };
            let mut line = format!(
                "{} | {} | {} | {}",
                entry.selector, entry.path, entry.text, state
            );
            if let Some(numeric_id) = entry.numeric_id {
                line.push_str(&format!(" | #{numeric_id}"));
            }
            line
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Present a `Result<Vec<TaskEntry>, NbError>` (tasks) as text
/// lines, with the owned empty signals (`0 tasks.`, `0 open
/// tasks.`, `0 closed tasks.`) preserved per status filter.
pub(crate) fn tasks_result(
    result: Result<Vec<TaskEntry>, NbError>,
    status: Option<TaskStatus>,
) -> CallToolResult {
    match result {
        Ok(entries) if entries.is_empty() => {
            let signal = match status {
                Some(TaskStatus::Open) => "0 open tasks.",
                Some(TaskStatus::Closed) => "0 closed tasks.",
                None => "0 tasks.",
            };
            CallToolResult::success(vec![ContentBlock::text(signal)])
        },
        Ok(entries) => CallToolResult::success(vec![ContentBlock::text(
            render_task_entries(&entries),
        )]),
        Err(NbError::NonUtf8 {
            selector,
            path,
            kind,
            mime_hint,
        }) => CallToolResult::error(vec![ContentBlock::text(format!(
            "Task listing failed: container `{path}` ({kind}) is not valid \
             UTF-8, so its checklist items cannot be reported.{}\n\
             Hint: convert or remove the unreadable container, or inspect \
             its raw bytes outside MCP with `nb show {selector} \
             --print --no-color`.",
            mime_hint
                .as_deref()
                .map(|m| format!(" Detected {m}."))
                .unwrap_or_default()
        ))]),
        Err(err) => CallToolResult::error(vec![ContentBlock::text(
            present_nb_error(&err),
        )]),
    }
}

/// Present notebook names (one per line; the server-resolved
/// default annotated `(default)`). Empty stores render `[]`.
pub(crate) fn notebooks_result(
    result: Result<Vec<String>, NbError>,
    default_notebook: Option<&str>,
) -> CallToolResult {
    match result {
        Ok(names) if names.is_empty() => {
            CallToolResult::success(vec![ContentBlock::text("[]")])
        },
        Ok(names) => {
            let lines: Vec<String> = names
                .iter()
                .map(|name| {
                    if Some(name.as_str()) == default_notebook {
                        format!("{name} (default)")
                    } else {
                        name.clone()
                    }
                })
                .collect();
            CallToolResult::success(vec![ContentBlock::text(lines.join("\n"))])
        },
        Err(err) => CallToolResult::error(vec![ContentBlock::text(
            present_nb_error(&err),
        )]),
    }
}

/// Present an `Err(NbError)` as a structured error result.
pub(crate) fn nb_error_result(err: NbError) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(present_nb_error(&err))])
}

pub(crate) fn json_success(value: &impl Serialize) -> CallToolResult {
    match serde_json::to_value(value) {
        Ok(json) => CallToolResult::success(vec![
            ContentBlock::json(json).unwrap_or_else(|_| {
                ContentBlock::text("failed to serialize result".to_string())
            }),
        ]),
        Err(_) => CallToolResult::success(vec![ContentBlock::text(
            "failed to serialize result".to_string(),
        )]),
    }
}

/// A staging `git add` that lost the race for Git's `index.lock`
/// to a concurrent cross-process writer. Presentation maps this
/// to a typed busy diagnostic (never the raw git exit-128 text);
/// the dispatch retry loop also treats it as retryable.
pub(crate) fn is_staging_index_lock_collision(err: &NbError) -> bool {
    let (command, stderr) = match err {
        NbError::CommandFailed {
            command, stderr, ..
        } => (command, stderr),
        _ => return false,
    };
    // Both staging shapes nb-api emits (`git add -A`, always
    // first, and force-path `git add -f -- <rel>`), plus positive
    // lock-exists evidence: a creation failure quoting a path
    // whose basename is exactly `index.lock` (any Git dir --
    // `.git`, a separate git dir's `metadata`, linked-worktree
    // dirs -- on either separator) with `File exists`.
    // Permission failures, unrelated filenames merely mentioning
    // `index.lock`, and non-English locales are permanent or
    // unknown and must fall through unmapped and unretried:
    // the evidence requirements are deliberately conservative.
    let tokens: Vec<&str> = command.split_whitespace().collect();
    let shape_ok = tokens.starts_with(&["git", "add", "-A"])
        || tokens.starts_with(&["git", "add", "-f", "--"]);
    // Positive evidence must bind in ONE diagnostic line: a
    // creation failure quoting a path whose basename is exactly
    // `index.lock`, immediately followed by the `: File exists`
    // reason. A merely-mentioning path segment elsewhere (e.g. a
    // directory literally named "File exists") or split-line
    // text must not match.
    let lock_exists = stderr.lines().any(|line| {
        (line.contains("Unable to create")
            || line.contains("unable to create"))
            && (line.contains("/index.lock': File exists")
                || line.contains("\\index.lock': File exists"))
            && !line.contains("Permission denied")
    });
    shape_ok && lock_exists
}

/// Errors worth a bounded jittered retry at the dispatch layer:
/// transient cross-process contention that clears on its own.
/// Unknown-outcome errors (`IndeterminateCommit`,
/// `RecoveryRequired`) and genuine conflicts (stale fingerprints,
/// anchors, validation) are never retried. `GateTimeout` is not
/// retried either, on any gate label: nb-api already waited its
/// full gate budget (including the cross-process transaction
/// lock queue) before refusing.
pub(crate) fn is_busy_retryable(err: &NbError) -> bool {
    matches!(
        err,
        NbError::DirtyBaseline { .. } | NbError::IndexLockTimeout { .. }
    ) || is_staging_index_lock_collision(err)
}

pub(crate) fn present_nb_error(err: &NbError) -> String {
    match err {
        NbError::UnsupportedShowTarget {
            selector,
            actual_type,
        } => {
            // Folder targets keep the folders hint even when the
            // folder name carries an image-like suffix (`folder.png`).
            let hint = if actual_type == "folder" {
                "Hint: for folders use `folders` or `list`; for other \
                 non-text types there is no MCP read operation in this \
                 release."
                    .to_string()
            } else {
                match super::image::show_hint_suffix(selector, actual_type) {
                    Some(suffix)
                        if super::image::is_supported_image_suffix(&suffix) =>
                    {
                        "Hint: this target is an image; read it with \
                         `show_image` using its listed or imported path."
                            .to_string()
                    },
                    _ => "Hint: for folders use `folders` or `list`; for other \
                         non-text types there is no MCP read operation in this \
                         release."
                        .to_string(),
                }
            };
            format!(
                "Invalid args for show.\n\
                 Reason: selector `{selector}` resolved to a non-textual type \
                 ({actual_type}); `show` reads text notes only.\n\
                 {hint}"
            )
        },
        NbError::DuplicateTitleHeading { title, heading } => format!(
            "Invalid args for add.\n\
             Reason: title `{title}` duplicates the first H1 heading in content \
             (`{heading}`); both produce a top-level title and double-render.\n\
             Hint: remove the duplicate H1 from content, or omit the separate \
             `title` field."
        ),
        NbError::FingerprintMismatch { target, .. } => format!(
            "Stale edit rejected: body fingerprint does not match the current \
             note `{}`.\n\
             Hint: re-read the note with `show` and retry with the fresh \
             fingerprint.",
            target.value()
        ),
        NbError::AnchorMismatch {
            target,
            number,
            guidance,
        } => format!(
            "Stale edit rejected for `{target}` line {number}: {guidance}.\n\
             Hint: re-read the note lines with `show_note_lines` and retry with \
             fresh anchors."
        ),
        NbError::OccurrenceMismatch { expected, actual } => format!(
            "Substring edit rejected: expected {expected} match(es) but found \
             {actual}.\n\
             Hint: re-read the note and correct expected_count."
        ),
        NbError::OverlappingEdits { indices } => format!(
            "Line edit batch rejected: edits at indices {indices:?} overlap.\n\
             Hint: provide disjoint edits against one original snapshot."
        ),
        NbError::InvalidLineWindow {
            offset,
            limit,
            total_lines,
        } => format!(
            "Invalid line window: offset={offset} limit={limit} but note has \
             {total_lines} line(s).\n\
             Hint: re-read with `show_note_lines` and use valid bounds."
        ),
        NbError::EmptySubstringPattern => {
            "Substring edit rejected: the pattern must be non-empty.\n\
             Hint: provide a non-empty pattern."
                .to_string()
        },
        NbError::FragmentedBody {
            fragment_count,
            guidance,
        } => format!(
            "Body operation rejected: the note has {fragment_count} body \
             fragment(s), so line/substring/body-replace operations are not \
             available. {guidance}\n\
             Hint: metadata operations (`retitle_note`, `edit_note_tags`) still \
             apply."
        ),
        NbError::DirtyBaseline { guidance } => format!(
            "Mutation rejected because the notebook worktree/index is dirty.\n\
             Hint: commit or clean the notebook worktree/index before retrying. \
             If another session may be writing concurrently, wait a few \
             seconds and retry first -- in-flight peer writes clear on \
             their own. ({guidance})"
        ),
        NbError::IndeterminateCommit {
            pre_revision,
            post_revision_observed,
            guidance,
        } => format!(
            "Commit completion is unknown (pre={pre_revision}, \
             post={post_revision_observed:?}).\n\
             Hint: do not auto-retry the same plan blindly; inspect HEAD and \
             notebook status first. ({guidance})"
        ),
        NbError::RecoveryRequired {
            pre_revision,
            post_revision_observed,
            status_observed,
            preserved_paths,
            guidance,
        } => format!(
            "Recovery required after a failed commit (pre={pre_revision}, \
             post={post_revision_observed:?}, preserved={preserved_paths:?}).\n\
             Hint: inspect HEAD and status before any retry. \
             status={status_observed:?} ({guidance})"
        ),
        NbError::GateTimeout { gate, timeout_ms }
            if gate == "cross-process" =>
        {
            format!(
                "Notebook is busy: another process holds the cross-process \
             transaction lock; the operation timed out after \
             {timeout_ms}ms waiting for it.\n\
             Hint: retry later; concurrent notebook operations are \
             serialized."
            )
        },
        NbError::GateTimeout { gate, timeout_ms } => format!(
            "The notebook `{gate}` is busy; the operation timed out after \
             {timeout_ms}ms.\n\
             Hint: retry later; concurrent notebook operations are serialized."
        ),
        NbError::PathCollision { path, plan_index } => format!(
            "Path collision at `{path}` (plan op {plan_index:?}).\n\
             Hint: choose a different path or resolve the existing item first."
        ),
        NbError::PathIgnored {
            path,
            guidance,
            plan_index,
        } => format!(
            "Path `{path}` is Git-ignored (plan op {plan_index:?}); the \
             transaction cannot represent it.\n\
             Hint: {guidance}"
        ),
        NbError::PlanValidation {
            kind,
            message,
            plan_index,
        } => format!(
            "Plan validation ({kind}) failed at op {plan_index:?}: {message}"
        ),
        NbError::UnsupportedStructure { reason } => {
            format!("Unsupported notebook structure: {reason}")
        },
        NbError::NonUtf8 {
            selector,
            path,
            kind,
            mime_hint,
        } => format!(
            "Invalid args for show.\n\
             Reason: `{selector}` (`{path}`, kind={kind}) is not valid UTF-8{}; \
             structured reads carry text only, never base64 bytes.\n\
             Hint: retrieve raw bytes outside MCP with \
             `nb show {selector} --print --no-color` and handle locally.",
            mime_hint
                .as_deref()
                .map(|m| format!("; detected {m}"))
                .unwrap_or_default()
        ),
        NbError::IndexLockTimeout { path, timeout_ms } => format!(
            "The notebook index at `{path}` is busy; the lock wait timed out \
             after {timeout_ms}ms and nothing was mutated.\n\
             Hint: retry later; concurrent notebook operations are serialized."
        ),
        NbError::InvalidFingerprint { reason } => format!(
            "Invalid fingerprint: {reason}.\n\
             Hint: a fingerprint is `b3:` followed by 64 lowercase hex digits, \
             obtained from `show`."
        ),
        NbError::WrongKind {
            expected,
            actual,
            selector,
            path,
        } => {
            let found = match actual {
                EntityKind::Folder => "a folder",
                EntityKind::Note => "a note",
                EntityKind::Todo => "a todo",
                EntityKind::Bookmark => "a bookmark",
                _ => "an item of another type",
            };
            let wanted = match expected {
                KindSet::File => "a note, todo, or bookmark",
                KindSet::Document => "a text note, todo, or bookmark",
                KindSet::Todo => "a todo",
                KindSet::Folder => "a folder",
            };
            let hint = match actual {
                EntityKind::Folder => {
                    "for folders use `folders` or `list`; folder deletes \
                     accept `recursive: true`"
                },
                _ => "pick an item of the expected kind and retry",
            };
            format!(
                "Invalid args for this operation.\n\
                 Reason: `{selector}` (`{path}`) is {found}, but the operation \
                 needs {wanted}.\n\
                 Hint: {hint}."
            )
        },
        NbError::InvalidSearchPattern { .. } => "Invalid search pattern.\n\
             Reason: the search query is not a valid pattern (invalid \
             regex syntax or compiled-pattern size limit exceeded).\n\
             Hint: simplify the query and retry; no results were returned."
            .to_string(),
        NbError::FetchFailed { url, reason } => format!(
            "URL import fetch failed for {url}: {reason}.\n\
             Hint: check the URL and network connectivity, or import a \
             local file instead. URL import requires trusted sources \
             when `--allow-network` is enabled."
        ),
        NbError::ConvertFailed { reason } => {
            let hint = match reason.as_str() {
                "pandoc_missing" => {
                    "install a sandbox-capable pandoc (2.15 or later) on \
                     PATH, or import without conversion"
                },
                "timeout" => {
                    "retry with a smaller page, or import without conversion"
                },
                "output_too_large" => {
                    "the converted output exceeds the size cap; import \
                     without conversion or trim the source page"
                },
                "invalid_utf8" => {
                    "the converter produced non-UTF-8 output; import \
                     without conversion"
                },
                "spawn_failed" => {
                    "conversion could not start on this host; import \
                     without conversion"
                },
                _ => {
                    "import without conversion, or fix the source page and retry"
                },
            };
            format!(
                "Conversion failed ({reason}).\n\
                 Hint: {hint}."
            )
        },
        NbError::ValidationError { reason, .. } => {
            let hint = if reason.contains("URL import is disabled") {
                "restart the server with --allow-network (or set \
                 NB_MCP_ALLOW_NETWORK=true) to allow URL imports from \
                 trusted sources"
                    .to_string()
            } else if reason.contains("must be a local file path") {
                "URL sources need network access enabled \
                 (--allow-network); local paths import directly"
                    .to_string()
            } else if reason.contains("10 MiB") {
                "split or trim the source so it fits the 10 MiB import \
                 size limit"
                    .to_string()
            } else if reason.contains("allow_nontextual_without_lfs") {
                "enable LFS backing for the notebook (create it with \
                 --initialize-lfs) or restart the server with \
                 --allow-nontextual-without-lfs"
                    .to_string()
            } else if reason.contains("not valid UTF-8 text (binary refused)")
            {
                "conversion requires UTF-8 fetched input; import \
                 without conversion for binary bodies"
                    .to_string()
            } else {
                "correct the arguments and retry".to_string()
            };
            format!(
                "Invalid args for this operation.\n\
                 Reason: {reason}.\n\
                 Hint: {hint}."
            )
        },
        NbError::CommandFailed {
            command, stderr, ..
        } if is_staging_index_lock_collision(err) => {
            let _ = (command, stderr);
            "Notebook is busy: another writer holds the Git index lock \
             during staging.\n\
             Hint: wait briefly and retry; this call created no commit. \
             If retrying a targeted edit, re-read the note first for a \
             fresh fingerprint -- a peer may have changed it."
                .to_string()
        },
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn staging_collision() -> NbError {
        NbError::CommandFailed {
            command: "git add -f -- coordination/engine/notes.md".to_string(),
            stderr: "fatal: Unable to create '/nb/.git/index.lock': \
                     File exists."
                .to_string(),
            exit_code: Some(128),
        }
    }

    #[test]
    fn staging_index_lock_collision_is_busy_and_retryable() {
        let err = staging_collision();
        assert!(is_staging_index_lock_collision(&err));
        assert!(is_busy_retryable(&err));
        let presented = present_nb_error(&err);
        assert!(
            presented.contains("Notebook is busy"),
            "busy diagnostic expected: {presented}"
        );
        assert!(
            !presented.contains("exit 128") && !presented.contains("git add"),
            "raw git error must not leak: {presented}"
        );
    }

    #[test]
    fn staging_classifier_rejects_permission_and_unrelated_filename() {
        // Permission denied on the lock path is permanent, not contention.
        let denied = NbError::CommandFailed {
            command: "git add -f -- f/notes.md".to_string(),
            stderr: "fatal: Unable to create '/nb/.git/index.lock': \
                     Permission denied"
                .to_string(),
            exit_code: Some(128),
        };
        assert!(!is_staging_index_lock_collision(&denied));
        assert!(!is_busy_retryable(&denied));
        assert!(present_nb_error(&denied).contains("exit 128"));

        // A staged file merely mentioning index.lock is not a collision.
        let unrelated = NbError::CommandFailed {
            command: "git add -f -- index.lock.md".to_string(),
            stderr: "error: unable to index file 'index.lock.md'".to_string(),
            exit_code: Some(128),
        };
        assert!(!is_staging_index_lock_collision(&unrelated));
        assert!(!is_busy_retryable(&unrelated));

        // Non-staging git commands never match, even with lock text.
        let other_cmd = NbError::CommandFailed {
            command: "git status --porcelain".to_string(),
            stderr: "fatal: Unable to create '/nb/.git/index.lock': \
                     File exists."
                .to_string(),
            exit_code: Some(128),
        };
        assert!(!is_staging_index_lock_collision(&other_cmd));
    }

    #[test]
    fn staging_classifier_matches_both_shapes_and_alt_gitdirs() {
        // `git add -A` (always first) into a separate git dir.
        let add_all = NbError::CommandFailed {
            command: "git add -A".to_string(),
            stderr: "fatal: Unable to create \
                     '/separate/metadata/index.lock': File exists."
                .to_string(),
            exit_code: Some(128),
        };
        assert!(is_staging_index_lock_collision(&add_all));
        assert!(is_busy_retryable(&add_all));

        // Force-path shape into a linked-worktree git dir.
        let force = NbError::CommandFailed {
            command: "git add -f -- notes.md".to_string(),
            stderr: "fatal: Unable to create \
                     '/repo/.git/worktrees/wt/index.lock': File exists."
                .to_string(),
            exit_code: Some(128),
        };
        assert!(is_staging_index_lock_collision(&force));

        // Basename must be exact: a lock-suffixed filename is not Git's lock.
        let suffixed = NbError::CommandFailed {
            command: "git add -A".to_string(),
            stderr: "fatal: Unable to create '/nb/.git/index.lock.md': \
                     File exists."
                .to_string(),
            exit_code: Some(128),
        };
        assert!(!is_staging_index_lock_collision(&suffixed));
        assert!(!is_busy_retryable(&suffixed));

        // Non-English git output: conservative fallthrough.
        let localized = NbError::CommandFailed {
            command: "git add -A".to_string(),
            stderr: "fatal: Unable to create '/nb/.git/index.lock': \
                     Datei existiert."
                .to_string(),
            exit_code: Some(128),
        };
        assert!(!is_staging_index_lock_collision(&localized));
    }

    #[test]
    fn staging_classifier_binds_reason_to_lock_basename_same_line() {
        // "File exists" as a path segment (a directory literally
        // named so) with a different reason must not match.
        let read_only = NbError::CommandFailed {
            command: "git add -A".to_string(),
            stderr: "fatal: Unable to create \
                     '/tmp/File exists/metadata/index.lock': \
                     Read-only file system."
                .to_string(),
            exit_code: Some(128),
        };
        assert!(!is_staging_index_lock_collision(&read_only));
        assert!(!is_busy_retryable(&read_only));

        // Basename and reason split across lines must not match.
        let split = NbError::CommandFailed {
            command: "git add -A".to_string(),
            stderr: "fatal: Unable to create '/nb/.git/index.lock'\n\
                     error: File exists elsewhere"
                .to_string(),
            exit_code: Some(128),
        };
        assert!(!is_staging_index_lock_collision(&split));
    }

    #[test]
    fn other_command_failures_pass_through_and_are_not_retryable() {
        let err = NbError::CommandFailed {
            command: "git rev-parse HEAD".to_string(),
            stderr: "fatal: ambiguous argument".to_string(),
            exit_code: Some(128),
        };
        assert!(!is_busy_retryable(&err));
        assert!(present_nb_error(&err).contains("exit 128"));
    }

    #[test]
    fn dirty_baseline_hint_mentions_concurrent_writers() {
        let presented = present_nb_error(&NbError::DirtyBaseline {
            guidance: "commit or clean first".to_string(),
        });
        assert!(
            presented.contains("another session may be writing"),
            "concurrent-writer clause expected: {presented}"
        );
        assert!(is_busy_retryable(&NbError::DirtyBaseline {
            guidance: "g".to_string()
        }));
    }

    #[test]
    fn cross_process_gate_timeout_names_lock_and_is_not_retryable() {
        let err = NbError::GateTimeout {
            gate: "cross-process".to_string(),
            timeout_ms: 60_000,
        };
        let presented = present_nb_error(&err);
        assert!(
            presented.contains("cross-process transaction lock"),
            "transaction-lock diagnostic expected: {presented}"
        );
        assert!(
            !presented.contains("notebook `cross-process`"),
            "gate label must not render as a notebook name: {presented}"
        );
        // nb-api already waited its full gate budget before
        // refusing, so the dispatch layer must not re-wait.
        assert!(!is_busy_retryable(&err));
    }

    #[test]
    fn show_hint_numeric_and_dotted_cases() {
        // Single-token actual_type from a numeric selector.
        let png_numeric = present_nb_error(&NbError::UnsupportedShowTarget {
            selector: "probe:assets/1".to_string(),
            actual_type: "png".to_string(),
        });
        assert!(
            png_numeric.contains("`show_image`"),
            "numeric png hints show_image: {png_numeric}"
        );
        // Dotted remainder: last suffix of actual_type decides.
        let dotted = present_nb_error(&NbError::UnsupportedShowTarget {
            selector: "probe:assets/2".to_string(),
            actual_type: "with.dots/img.v2.png".to_string(),
        });
        assert!(
            dotted.contains("`show_image`"),
            "dotted remainder png hints: {dotted}"
        );
        // Unsupported numeric types keep the generic refusal.
        let bmp_numeric = present_nb_error(&NbError::UnsupportedShowTarget {
            selector: "probe:assets/3".to_string(),
            actual_type: "bmp".to_string(),
        });
        assert!(
            !bmp_numeric.contains("show_image"),
            "numeric bmp has no dead-end hint: {bmp_numeric}"
        );
    }

    #[test]
    fn genuine_conflicts_are_not_retryable() {
        let err = NbError::FingerprintMismatch {
            target: crate::nb::NoteTarget::selector("nb:f/1.md"),
            guidance: "re-read and retry".to_string(),
        };
        assert!(!is_busy_retryable(&err));
    }
}
