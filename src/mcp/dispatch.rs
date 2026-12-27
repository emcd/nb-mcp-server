//! Dispatch for the multiplexed `nb` tool and all first-class tools.

use std::path::Path;

use anyhow::Result;
use rmcp::{
    ErrorData as McpError,
    model::{CallToolResult, ContentBlock},
};

use crate::nb::{EntityKind, NbError, NoteTarget, PatternSyntax, TodoState};

use super::McpServer;
use super::envelopes::{
    convert_mcp_line_edits, search_note_lines_result, show_note_lines_result,
};
use super::errors::{
    entries_result, is_busy_retryable, nb_error_result, notebooks_result,
    outcome_result, parse_fingerprint, show_result, status_result,
    tasks_result, todo_shaped_add_rejection, todo_shaped_content,
    todos_result, tool_error,
};
use super::retry::{BUSY_MAX_RETRIES, busy_backoff, with_busy_retry};

/// URL-shaped import sources route to `import_url`; everything else
/// is a local path for `import_note` (mirrors the upstream refusal
/// shape: local import refuses any `://` source).
fn is_url_shaped(source: &str) -> bool {
    source.contains("://")
}

/// JSON metadata block for a successful `show_image` read. No
/// LFS-backing claim is reported: raw bytes cannot distinguish a
/// smudged payload from an ordinary identical file.
fn image_metadata_json(
    rel: &str,
    mime_type: &str,
    byte_length: usize,
    width: Option<u32>,
    height: Option<u32>,
    bytes: &[u8],
) -> String {
    serde_json::json!({
        "path": rel,
        "mime_type": mime_type,
        "byte_length": byte_length,
        "fingerprint": super::image::fingerprint_hex(bytes),
        "width": width,
        "height": height,
    })
    .to_string()
}

use super::schemas::*;

impl McpServer {
    // First-class dispatch methods.
    // These reuse the same NbClient methods as dispatch_nb.

    pub(crate) async fn dispatch_add(
        &self,
        args: AddArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        if todo_shaped_content(&args.content) {
            return Ok(todo_shaped_add_rejection());
        }
        let (title, content, tags, folder, notebook) = (
            args.title.as_deref(),
            &args.content,
            &args.tags,
            args.folder.as_deref(),
            args.notebook.as_deref(),
        );
        let result =
            with_busy_retry(|| {
                let nb = &self.nb;
                async move {
                    nb.add_note(title, content, tags, folder, notebook).await
                }
            })
            .await;
        Ok(outcome_result(result))
    }

    pub(crate) async fn dispatch_search(
        &self,
        args: SearchArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        if args.queries.is_empty() {
            return Ok(tool_error(
                "Invalid args for search.\n\
                 Reason: queries must be a non-empty array.\n\
                 Hint: pass queries as an array of one or more strings.",
            ));
        }
        let (queries, mode, tags, folder, notebook) = (
            &args.queries,
            args.mode,
            &args.tags,
            args.folder.as_deref(),
            args.notebook.as_deref(),
        );
        let result = with_busy_retry(|| {
            let nb = &self.nb;
            async move {
                nb.search_notes(
                    queries,
                    mode,
                    PatternSyntax::Regex,
                    true,
                    tags,
                    folder,
                    notebook,
                )
                .await
            }
        })
        .await;
        Ok(entries_result(result))
    }

    pub(crate) async fn dispatch_todo(
        &self,
        args: TodoArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        let (title, description, tasks, tags, folder, notebook) = (
            &args.title,
            args.description.as_deref(),
            &args.tasks,
            &args.tags,
            args.folder.as_deref(),
            args.notebook.as_deref(),
        );
        let result = with_busy_retry(|| {
            let nb = &self.nb;
            async move {
                nb.add_todo(title, description, tasks, tags, folder, notebook)
                    .await
            }
        })
        .await;
        Ok(outcome_result(result))
    }

    pub(crate) async fn dispatch_list(
        &self,
        args: ListArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        let (folder, tags, limit, notebook) = (
            args.folder.as_deref(),
            &args.tags,
            args.limit,
            args.notebook.as_deref(),
        );
        let result = with_busy_retry(|| {
            let nb = &self.nb;
            async move { nb.list_notes(folder, tags, limit, notebook).await }
        })
        .await;
        Ok(entries_result(result))
    }

    pub(crate) async fn dispatch_status(
        &self,
        args: StatusArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        let notebook = args.notebook.as_deref();
        let result = with_busy_retry(|| {
            let nb = &self.nb;
            async move { nb.show_notebook_status(notebook).await }
        })
        .await;
        Ok(status_result(
            result,
            args.notebook
                .as_deref()
                .or(self.default_notebook.as_deref()),
        ))
    }

    pub(crate) async fn dispatch_notebooks(
        &self,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        let result = with_busy_retry(|| {
            let nb = &self.nb;
            async move { nb.list_notebook_names().await }
        })
        .await;
        Ok(notebooks_result(result, self.default_notebook.as_deref()))
    }

    pub(crate) async fn dispatch_show(
        &self,
        args: ShowArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        let (id, notebook) = (&args.id, args.notebook.as_deref());
        let result =
            with_busy_retry(|| {
                let nb = &self.nb;
                async move {
                    nb.show_note(NoteTarget::selector(id), notebook).await
                }
            })
            .await;
        Ok(show_result(result))
    }

    pub(crate) async fn dispatch_show_image(
        &self,
        args: ShowImageArgs,
    ) -> Result<CallToolResult, McpError> {
        let guard = self.dispatch_lock.clone().lock_owned().await;
        Ok(self.dispatch_show_image_locked(args, guard).await)
    }

    /// Opt-in image read under an already-acquired dispatch guard.
    /// Paths-only routing with MCP-side bounds: fail-closed confined
    /// stat precheck, gated raw hatch read, and post-read verification
    /// before any encoding. Every failure emits diagnostic text only.
    pub(crate) async fn dispatch_show_image_locked(
        &self,
        args: ShowImageArgs,
        _guard: tokio::sync::OwnedMutexGuard<()>,
    ) -> CallToolResult {
        let rel = match super::image::qualify_image_input(&args.id) {
            Ok(rel) => rel,
            Err(message) => return tool_error(message),
        };
        let notebook = args.notebook.as_deref();
        let not_found = || {
            nb_error_result(NbError::NotFound {
                selector: rel.clone(),
            })
        };
        let oversize = |actual: u64| {
            tool_error(format!(
                "Image read refused: `{rel}` is {actual} bytes, exceeding the \
                 {}-byte limit.\n\
                 Hint: shrink or split the image locally, or retrieve it outside \
                 MCP with the nb CLI.",
                super::image::IMAGE_MAX_BYTES
            ))
        };
        let root = match with_busy_retry(|| {
            let nb = &self.nb;
            async move { nb.show_notebook_path(notebook).await }
        })
        .await
        {
            Ok(root) => root,
            Err(err) => return nb_error_result(err),
        };
        let root_canon = match root.canonicalize() {
            Ok(path) => path,
            Err(_) => return not_found(),
        };
        // Exact stat first (existence, symlink components, regular
        // file, length) before any suffix or payload qualification:
        // a missing literal path is NotFound even when its suffix
        // would be unsupported, and no length is reported through a
        // symlink component.
        match super::image::stat_confined(&root_canon, &rel) {
            Ok(_) => {},
            Err(super::image::StatError::NotFound) => return not_found(),
            Err(super::image::StatError::SymlinkComponent) => {
                return tool_error(format!(
                    "Invalid args for show_image.\n\
                     Reason: `{}` traverses a symbolic link.\n\
                     Hint: pass the real notebook-relative path of the stored file.",
                    args.id
                ));
            },
            Err(super::image::StatError::EscapesNotebook) => {
                return tool_error(format!(
                    "Invalid args for show_image.\n\
                     Reason: `{}` resolves outside the notebook.\n\
                     Hint: pass a path inside the notebook, such as `assets/img.png`.",
                    args.id
                ));
            },
            Err(super::image::StatError::NonRegular) => {
                return tool_error(format!(
                    "Invalid args for show_image.\n\
                     Reason: `{rel}` is not a regular file.\n\
                     Hint: pass the path of a stored image file."
                ));
            },
            Err(super::image::StatError::Oversize(actual)) => {
                return oversize(actual);
            },
        }
        let bytes = match with_busy_retry(|| {
            let nb = &self.nb;
            let rel = rel.clone();
            async move {
                nb.read_note_source_bytes(NoteTarget::path(rel), notebook)
                    .await
            }
        })
        .await
        {
            Ok(bytes) => bytes,
            Err(err) => return nb_error_result(err),
        };
        let suffix = super::image::final_suffix(&rel).unwrap_or_default();
        let processed =
            match super::image::process_payload(&rel, &suffix, &bytes) {
                Ok(processed) => processed,
                Err(message) => return tool_error(message),
            };
        let metadata = image_metadata_json(
            &rel,
            processed.mime_type,
            bytes.len(),
            processed.width,
            processed.height,
            &bytes,
        );
        if let Some(text) = processed.svg_text {
            return CallToolResult::success(vec![
                ContentBlock::text(metadata),
                ContentBlock::text(text),
            ]);
        }
        use base64::Engine as _;
        let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
        CallToolResult::success(vec![
            ContentBlock::text(metadata),
            ContentBlock::image(encoded, processed.mime_type),
        ])
    }

    pub(crate) async fn dispatch_replace_note_body(
        &self,
        args: ReplaceNoteBodyArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        let fingerprint = match parse_fingerprint(&args.fingerprint) {
            Ok(fp) => fp,
            Err(err) => return Ok(nb_error_result(err)),
        };
        let target = NoteTarget::selector(&args.id);
        // The caller's fingerprint is the write precondition on
        // EVERY attempt: busy retries preserve it verbatim, so a
        // peer commit landing during contention surfaces as the
        // typed mismatch instead of being silently overwritten.
        // A fresh read must never authorize a write the caller
        // did not precondition.
        let (new_body, notebook) = (&args.new_body, args.notebook.as_deref());
        let result = with_busy_retry(|| {
            let nb = &self.nb;
            let target = target.clone();
            let fingerprint = fingerprint.clone();
            async move {
                nb.replace_note_body(target, new_body, fingerprint, notebook)
                    .await
            }
        })
        .await;
        Ok(outcome_result(result))
    }

    pub(crate) async fn dispatch_edit_note_substring(
        &self,
        args: EditNoteSubstringArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        let fingerprint = match args.fingerprint.as_deref() {
            Some(value) => match parse_fingerprint(value) {
                Ok(fp) => Some(fp),
                Err(err) => return Ok(nb_error_result(err)),
            },
            None => None,
        };
        let target = NoteTarget::selector(args.id);
        let (pattern, replacement, occurrence, expected_count, notebook) = (
            &args.pattern,
            &args.replacement,
            args.occurrence,
            args.expected_count,
            args.notebook.as_deref(),
        );
        let result = with_busy_retry(|| {
            let nb = &self.nb;
            let target = target.clone();
            let occurrence = occurrence.clone();
            let fingerprint = fingerprint.clone();
            async move {
                nb.edit_note_substring(
                    target,
                    pattern,
                    replacement,
                    occurrence,
                    expected_count,
                    fingerprint,
                    notebook,
                )
                .await
            }
        })
        .await;
        Ok(outcome_result(result))
    }

    pub(crate) async fn dispatch_edit_note_lines(
        &self,
        args: EditNoteLinesArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        let target = NoteTarget::selector(args.id);
        let edits = convert_mcp_line_edits(args.edits);
        let notebook = args.notebook.as_deref();
        let result = with_busy_retry(|| {
            let nb = &self.nb;
            let target = target.clone();
            let edits = edits.clone();
            async move { nb.edit_note_lines(target, edits, notebook).await }
        })
        .await;
        Ok(outcome_result(result))
    }

    pub(crate) async fn dispatch_retitle_note(
        &self,
        args: RetitleNoteArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        let target = NoteTarget::selector(args.id);
        let (title, notebook) = (&args.title, args.notebook.as_deref());
        let result = with_busy_retry(|| {
            let nb = &self.nb;
            let target = target.clone();
            async move { nb.retitle_note(target, title, notebook).await }
        })
        .await;
        Ok(outcome_result(result))
    }

    pub(crate) async fn dispatch_edit_note_tags(
        &self,
        args: EditNoteTagsArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        let target = NoteTarget::selector(args.id);
        let (add, remove, notebook) =
            (&args.add, &args.remove, args.notebook.as_deref());
        let result =
            with_busy_retry(|| {
                let nb = &self.nb;
                let target = target.clone();
                async move {
                    nb.edit_note_tags(target, add, remove, notebook).await
                }
            })
            .await;
        Ok(outcome_result(result))
    }

    pub(crate) async fn dispatch_show_note_lines(
        &self,
        args: ShowNoteLinesArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        let target = NoteTarget::selector(args.id);
        let (offset, limit, notebook) =
            (args.offset, args.limit, args.notebook.as_deref());
        let result =
            with_busy_retry(|| {
                let nb = &self.nb;
                let target = target.clone();
                async move {
                    nb.show_note_lines(target, offset, limit, notebook).await
                }
            })
            .await;
        Ok(show_note_lines_result(result))
    }

    pub(crate) async fn dispatch_search_note_lines(
        &self,
        args: SearchNoteLinesArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        let target = NoteTarget::selector(args.id);
        let (pattern, notebook) = (&args.pattern, args.notebook.as_deref());
        let result = with_busy_retry(|| {
            let nb = &self.nb;
            let target = target.clone();
            async move {
                nb.search_note_lines(
                    target,
                    pattern,
                    PatternSyntax::Literal,
                    false,
                    notebook,
                )
                .await
            }
        })
        .await;
        Ok(search_note_lines_result(result))
    }

    pub(crate) async fn dispatch_delete(
        &self,
        args: DeleteArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        let args_ref = &args;
        Ok(outcome_result(
            with_busy_retry(|| {
                let me = self;
                async move { me.perform_delete_inner(args_ref).await }
            })
            .await,
        ))
    }

    /// Shared delete routing (caller holds the dispatch lock):
    /// folder targets surface as typed `WrongKind` from
    /// `delete_note` and follow to `delete_folder` behind the same
    /// tool on both surfaces.
    pub(crate) async fn perform_delete_inner(
        &self,
        args: &DeleteArgs,
    ) -> Result<crate::nb::CommitOutcome, NbError> {
        let result = self
            .nb
            .delete_note(
                NoteTarget::selector(&args.id),
                args.notebook.as_deref(),
            )
            .await;
        let is_folder = matches!(
            &result,
            Err(NbError::WrongKind { actual, .. })
                if *actual == EntityKind::Folder
        );
        if is_folder {
            self.nb
                .delete_folder(
                    NoteTarget::selector(&args.id),
                    args.recursive,
                    args.notebook.as_deref(),
                )
                .await
        } else {
            result
        }
    }

    pub(crate) async fn dispatch_move(
        &self,
        args: MoveArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        let (id, destination, notebook) =
            (&args.id, &args.destination, args.notebook.as_deref());
        let result = with_busy_retry(|| {
            let nb = &self.nb;
            async move {
                nb.move_note(NoteTarget::selector(id), destination, notebook)
                    .await
            }
        })
        .await;
        Ok(outcome_result(result))
    }

    pub(crate) async fn dispatch_do(
        &self,
        args: TaskIdArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        let (id, task_number, notebook) =
            (&args.id, args.task_number, args.notebook.as_deref());
        let result = with_busy_retry(|| {
            let nb = &self.nb;
            async move {
                nb.mark_task_done(
                    NoteTarget::selector(id),
                    task_number,
                    notebook,
                )
                .await
            }
        })
        .await;
        Ok(outcome_result(result))
    }

    pub(crate) async fn dispatch_undo(
        &self,
        args: TaskIdArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        let (id, task_number, notebook) =
            (&args.id, args.task_number, args.notebook.as_deref());
        let result = with_busy_retry(|| {
            let nb = &self.nb;
            async move {
                nb.unmark_task_done(
                    NoteTarget::selector(id),
                    task_number,
                    notebook,
                )
                .await
            }
        })
        .await;
        Ok(outcome_result(result))
    }

    pub(crate) async fn dispatch_tasks(
        &self,
        args: TasksArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        let (folder, status, recursive, notebook) = (
            args.folder.as_deref(),
            args.status,
            args.recursive,
            args.notebook.as_deref(),
        );
        let result = with_busy_retry(|| {
            let nb = &self.nb;
            async move {
                nb.list_tasks_detailed(folder, status, recursive, notebook)
                    .await
            }
        })
        .await;
        Ok(tasks_result(result, args.status))
    }

    pub(crate) async fn dispatch_todos(
        &self,
        args: TodosArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        let args_ref = &args;
        Ok(todos_result(
            with_busy_retry(|| {
                let me = self;
                async move { me.dispatch_todos_inner(args_ref).await }
            })
            .await,
        ))
    }

    /// Todos listing without locking (caller holds the lock).
    /// Recursion delegates to the upstream `list_todos` scope
    /// handling; there is no MCP-side walk.
    pub(crate) async fn dispatch_todos_inner(
        &self,
        args: &TodosArgs,
    ) -> Result<Vec<crate::nb::TodoSummary>, NbError> {
        let state = args.status.map(|status| match status {
            TodosStateFilter::Open => TodoState::Open,
            TodosStateFilter::Closed => TodoState::Done,
        });
        self.nb
            .list_todos(
                args.folder.as_deref(),
                state,
                args.recursive,
                args.notebook.as_deref(),
            )
            .await
    }

    pub(crate) async fn dispatch_bookmark(
        &self,
        args: BookmarkArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        let (url, title, tags, comment, folder, notebook) = (
            &args.url,
            args.title.as_deref(),
            &args.tags,
            args.comment.as_deref(),
            args.folder.as_deref(),
            args.notebook.as_deref(),
        );
        let result = with_busy_retry(|| {
            let nb = &self.nb;
            async move {
                nb.add_bookmark(url, title, tags, comment, folder, notebook)
                    .await
            }
        })
        .await;
        Ok(outcome_result(result))
    }

    pub(crate) async fn dispatch_folders(
        &self,
        args: FoldersArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        let (parent, notebook) =
            (args.parent.as_deref(), args.notebook.as_deref());
        let result = with_busy_retry(|| {
            let nb = &self.nb;
            async move { nb.list_folders(parent, notebook).await }
        })
        .await;
        Ok(entries_result(result))
    }

    pub(crate) async fn dispatch_mkdir(
        &self,
        args: MkdirArgs,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        let (path, notebook) = (&args.path, args.notebook.as_deref());
        let result = with_busy_retry(|| {
            let nb = &self.nb;
            async move { nb.add_folder(path, notebook).await }
        })
        .await;
        Ok(outcome_result(result))
    }

    pub(crate) async fn dispatch_import(
        &self,
        args: ImportArgs,
    ) -> Result<CallToolResult, McpError> {
        let guard = self.dispatch_lock.clone().lock_owned().await;
        Ok(self.dispatch_import_locked(args, guard).await)
    }

    /// Import under an already-acquired dispatch guard. URL-shaped
    /// sources route to `import_url` behind the network opt-in;
    /// local paths route to `import_note` verbatim (`convert`
    /// ignored, nb parity). Convert-on-URL runs on a spawned task
    /// that owns the guard: cancelling the requesting call detaches
    /// the await but the task keeps the lock until the library call
    /// returns observably.
    pub(crate) async fn dispatch_import_locked(
        &self,
        args: ImportArgs,
        guard: tokio::sync::OwnedMutexGuard<()>,
    ) -> CallToolResult {
        if is_url_shaped(&args.source) && args.convert && self.allow_network {
            // Shielded convert attempts: each spawned task owns the
            // guard until the library call returns observably and
            // returns it with the result; busy failures retain the
            // returned guard across backoff into the next attempt.
            let mut guard = guard;
            let mut attempt = 0u32;
            loop {
                let nb = self.nb.clone();
                let source = args.source.clone();
                let folder = args.folder.clone();
                let filename = args.filename.clone();
                let notebook = args.notebook.clone();
                let handle = tokio::spawn(async move {
                    let guard = guard;
                    let result = nb
                        .import_url(
                            &source,
                            folder.as_deref(),
                            filename.as_deref(),
                            true,
                            notebook.as_deref(),
                        )
                        .await;
                    (result, guard)
                });
                match handle.await {
                    Ok((Ok(outcome), _guard)) => {
                        return outcome_result(Ok(outcome));
                    },
                    Ok((Err(err), returned_guard))
                        if attempt < BUSY_MAX_RETRIES
                            && is_busy_retryable(&err) =>
                    {
                        // Retain guard ownership across backoff so
                        // the whole-call lock never lapses between
                        // attempts (server-cli whole-call rule).
                        tokio::time::sleep(busy_backoff(attempt)).await;
                        attempt += 1;
                        guard = returned_guard;
                    },
                    Ok((Err(err), _guard)) => return outcome_result(Err(err)),
                    Err(err) => {
                        return tool_error(format!(
                            "Conversion import failed: {err}.\n\
                             Hint: import without conversion, or retry."
                        ));
                    },
                }
            }
        }
        let _guard = guard;
        let args_ref = &args;
        outcome_result(
            with_busy_retry(|| {
                let me = self;
                async move { me.perform_import(args_ref).await }
            })
            .await,
        )
    }

    /// Unshielded import routing (caller holds the dispatch lock).
    /// The network-disabled refusal is the upstream-shaped
    /// validation error so presentation maps it to the
    /// `--allow-network` hint.
    async fn perform_import(
        &self,
        args: &ImportArgs,
    ) -> Result<crate::nb::CommitOutcome, NbError> {
        if is_url_shaped(&args.source) {
            if !self.allow_network {
                return Err(NbError::ValidationError {
                    reason: "URL import is disabled (set access_network \
                             to allow network fetches)"
                        .to_string(),
                    location: None,
                });
            }
            return self
                .nb
                .import_url(
                    &args.source,
                    args.folder.as_deref(),
                    args.filename.as_deref(),
                    args.convert,
                    args.notebook.as_deref(),
                )
                .await;
        }
        self.nb
            .import_note(
                Path::new(&args.source),
                args.folder.as_deref(),
                args.filename.as_deref(),
                args.notebook.as_deref(),
            )
            .await
    }
}
