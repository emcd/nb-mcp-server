//! Multiplexed `nb` tool routing: command parsing and the
//! subcommand match shared by the compact backcompat surface.

use anyhow::Result;
use rmcp::{ErrorData as McpError, model::CallToolResult};

use crate::nb::{NoteTarget, PatternSyntax};

use super::McpServer;
use super::errors::{
    entries_result, notebooks_result, outcome_result, show_result,
    status_result, tasks_result, todo_shaped_add_rejection,
    todo_shaped_content, todos_result, tool_error,
};
use super::retry::with_busy_retry;
use super::schemas::*;

impl McpServer {
    pub(crate) async fn dispatch_nb(
        &self,
        call: NbCall,
    ) -> Result<CallToolResult, McpError> {
        macro_rules! parse_or_return {
            ($ty:ty, $value:expr) => {
                match parse_args::<$ty>($value) {
                    Ok(args) => args,
                    Err(message) => return Ok(tool_error(message)),
                }
            };
        }

        let command = call.command.trim();
        if command.is_empty() {
            return Ok(tool_error(
                "Invalid command: command must be non-empty.\n\
                 Hint: call help with query 'nb' to list available commands.",
            ));
        }

        // Strip "nb." prefix if present.
        let subcommand = command.strip_prefix("nb.").unwrap_or(command);

        // One dispatch lock for the whole call: no subprocess launch
        // (git, rc evaluation, converter spawn) overlaps another
        // call's launch window on either surface.
        let dispatch_guard = self.dispatch_lock.clone().lock_owned().await;

        let result = match subcommand {
            "status" => {
                let args: StatusArgs = parse_or_return!(StatusArgs, call.args);
                let notebook = args.notebook.as_deref();
                let result = with_busy_retry(|| {
                    let nb = &self.nb;
                    async move { nb.show_notebook_status(notebook).await }
                })
                .await;
                status_result(
                    result,
                    notebook.or(self.default_notebook.as_deref()),
                )
            },
            "notebooks" => notebooks_result(
                with_busy_retry(|| {
                    let nb = &self.nb;
                    async move { nb.list_notebook_names().await }
                })
                .await,
                self.default_notebook.as_deref(),
            ),
            "add" => {
                let args: AddArgs = parse_or_return!(AddArgs, call.args);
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
                outcome_result(
                    with_busy_retry(|| {
                        let nb = &self.nb;
                        async move {
                            nb.add_note(title, content, tags, folder, notebook)
                                .await
                        }
                    })
                    .await,
                )
            },
            "show" => {
                let args: ShowArgs = parse_or_return!(ShowArgs, call.args);
                let (id, notebook) = (&args.id, args.notebook.as_deref());
                show_result(
                    with_busy_retry(|| {
                        let nb = &self.nb;
                        async move {
                            nb.show_note(NoteTarget::selector(id), notebook)
                                .await
                        }
                    })
                    .await,
                )
            },
            "show_image" => {
                let args: ShowImageArgs =
                    parse_or_return!(ShowImageArgs, call.args);
                self.dispatch_show_image_locked(args, dispatch_guard).await
            },
            "edit" => {
                return Ok(tool_error(
                    "Invalid command: edit was removed in the nb-api 0.3 cutover.\n\
                     Hint: use the direct body-aware tools replace_note_body, \
                     edit_note_substring, edit_note_lines, retitle_note, or \
                     edit_note_tags.",
                ));
            },
            "delete" => {
                let args: DeleteArgs = parse_or_return!(DeleteArgs, call.args);
                let args_ref = &args;
                outcome_result(
                    with_busy_retry(|| {
                        let me = self;
                        async move { me.perform_delete_inner(args_ref).await }
                    })
                    .await,
                )
            },
            "move" => {
                let args: MoveArgs = parse_or_return!(MoveArgs, call.args);
                let (id, destination, notebook) =
                    (&args.id, &args.destination, args.notebook.as_deref());
                outcome_result(
                    with_busy_retry(|| {
                        let nb = &self.nb;
                        async move {
                            nb.move_note(
                                NoteTarget::selector(id),
                                destination,
                                notebook,
                            )
                            .await
                        }
                    })
                    .await,
                )
            },
            "list" => {
                let args: ListArgs = parse_or_return!(ListArgs, call.args);
                let (folder, tags, limit, notebook) = (
                    args.folder.as_deref(),
                    &args.tags,
                    args.limit,
                    args.notebook.as_deref(),
                );
                entries_result(
                    with_busy_retry(|| {
                        let nb = &self.nb;
                        async move {
                            nb.list_notes(folder, tags, limit, notebook).await
                        }
                    })
                    .await,
                )
            },
            "search" => {
                let args: SearchArgs = parse_or_return!(SearchArgs, call.args);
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
                entries_result(
                    with_busy_retry(|| {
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
                    .await,
                )
            },
            "todo" => {
                let args: TodoArgs = parse_or_return!(TodoArgs, call.args);
                let (title, description, tasks, tags, folder, notebook) = (
                    &args.title,
                    args.description.as_deref(),
                    &args.tasks,
                    &args.tags,
                    args.folder.as_deref(),
                    args.notebook.as_deref(),
                );
                outcome_result(
                    with_busy_retry(|| {
                        let nb = &self.nb;
                        async move {
                            nb.add_todo(
                                title,
                                description,
                                tasks,
                                tags,
                                folder,
                                notebook,
                            )
                            .await
                        }
                    })
                    .await,
                )
            },
            "do" => {
                let args: TaskIdArgs = parse_or_return!(TaskIdArgs, call.args);
                let (id, task_number, notebook) =
                    (&args.id, args.task_number, args.notebook.as_deref());
                outcome_result(
                    with_busy_retry(|| {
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
                    .await,
                )
            },
            "undo" => {
                let args: TaskIdArgs = parse_or_return!(TaskIdArgs, call.args);
                let (id, task_number, notebook) =
                    (&args.id, args.task_number, args.notebook.as_deref());
                outcome_result(
                    with_busy_retry(|| {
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
                    .await,
                )
            },
            "tasks" => {
                let args: TasksArgs = parse_or_return!(TasksArgs, call.args);
                let (folder, status, recursive, notebook) = (
                    args.folder.as_deref(),
                    args.status,
                    args.recursive,
                    args.notebook.as_deref(),
                );
                tasks_result(
                    with_busy_retry(|| {
                        let nb = &self.nb;
                        async move {
                            nb.list_tasks_detailed(
                                folder, status, recursive, notebook,
                            )
                            .await
                        }
                    })
                    .await,
                    args.status,
                )
            },
            "todos" => {
                let args: TodosArgs = parse_or_return!(TodosArgs, call.args);
                let args_ref = &args;
                todos_result(
                    with_busy_retry(|| {
                        let me = self;
                        async move { me.dispatch_todos_inner(args_ref).await }
                    })
                    .await,
                )
            },
            "bookmark" => {
                let args: BookmarkArgs =
                    parse_or_return!(BookmarkArgs, call.args);
                let (url, title, tags, comment, folder, notebook) = (
                    &args.url,
                    args.title.as_deref(),
                    &args.tags,
                    args.comment.as_deref(),
                    args.folder.as_deref(),
                    args.notebook.as_deref(),
                );
                outcome_result(
                    with_busy_retry(|| {
                        let nb = &self.nb;
                        async move {
                            nb.add_bookmark(
                                url, title, tags, comment, folder, notebook,
                            )
                            .await
                        }
                    })
                    .await,
                )
            },
            "folders" => {
                let args: FoldersArgs =
                    parse_or_return!(FoldersArgs, call.args);
                let (parent, notebook) =
                    (args.parent.as_deref(), args.notebook.as_deref());
                entries_result(
                    with_busy_retry(|| {
                        let nb = &self.nb;
                        async move { nb.list_folders(parent, notebook).await }
                    })
                    .await,
                )
            },
            "mkdir" => {
                let args: MkdirArgs = parse_or_return!(MkdirArgs, call.args);
                let (path, notebook) = (&args.path, args.notebook.as_deref());
                outcome_result(
                    with_busy_retry(|| {
                        let nb = &self.nb;
                        async move { nb.add_folder(path, notebook).await }
                    })
                    .await,
                )
            },
            "import" => {
                let args: ImportArgs = parse_or_return!(ImportArgs, call.args);
                return Ok(self
                    .dispatch_import_locked(args, dispatch_guard)
                    .await);
            },
            "replace_note_body"
            | "edit_note_substring"
            | "edit_note_lines"
            | "retitle_note"
            | "edit_note_tags"
            | "show_note_lines"
            | "search_note_lines" => {
                return Ok(tool_error(format!(
                    "Invalid command: {subcommand} is a direct-only tool with no multiplexed alias.\n\
                     Hint: invoke the direct `{subcommand}` tool instead of the multiplexed `nb` tool."
                )));
            },
            _ => {
                return Ok(tool_error(format!(
                    "Unknown subcommand: {command}.\n\
                     Hint: call help with query 'nb' for available commands."
                )));
            },
        };

        Ok(result)
    }
}

fn parse_args<T: serde::de::DeserializeOwned + Default>(
    value: serde_json::Value,
) -> Result<T, String> {
    if value.is_null() {
        return Ok(T::default());
    }
    let value = match value {
        serde_json::Value::Object(map) => {
            if map.is_empty() {
                return Ok(T::default());
            }
            serde_json::Value::Object(map)
        },
        other => {
            return Err(format!(
                "Invalid args for command.\n\
                 Reason: args must be a JSON object, got {}.\n\
                 Hint: pass args as a JSON object (not a stringified JSON payload).",
                json_type_name(&other)
            ));
        },
    };

    serde_json::from_value::<T>(value).map_err(|err| {
        format!(
            "Invalid args for command.\n\
             Reason: {}.\n\
             Hint: check required fields with help query 'nb.<command>'.",
            err
        )
    })
}
fn json_type_name(value: &serde_json::Value) -> &'static str {
    match value {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "boolean",
        serde_json::Value::Number(_) => "number",
        serde_json::Value::String(_) => "string",
        serde_json::Value::Array(_) => "array",
        serde_json::Value::Object(_) => "object",
    }
}
