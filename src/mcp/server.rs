//! First-class tool registrations, multiplexed routing entry, and startup.

use anyhow::Result;
use rmcp::{
    ErrorData as McpError, ServiceExt,
    handler::server::wrapper::Parameters,
    model::{CallToolResult, ServerCapabilities, ServerConfig},
    tool, tool_handler, tool_router,
    transport::stdio,
};
use tracing::info;

use crate::Config;
use crate::nb::{NbClient, derive_git_notebook_name};

use super::McpServer;
use super::help::help_tool;
use super::schemas::*;

#[tool_router]
impl McpServer {
    fn new(config: &Config) -> Result<Self> {
        let nb_config = config.to_nb_api_config();
        let nb = NbClient::new(&nb_config)?;
        // Mirror the client's own default resolution (configured
        // notebook, else git-derived) for the notebooks marker.
        let default_notebook =
            nb_config.notebook.clone().or_else(derive_git_notebook_name);
        Ok(Self {
            nb,
            default_notebook,
            allow_network: config.allow_network,
            dispatch_lock: std::sync::Arc::new(tokio::sync::Mutex::new(())),
        })
    }

    #[tool(
        description = r#"nb note-taking tool. Invoke with {"command":"nb.<subcommand>","args":{...}} and pass args as a JSON object (stringified JSON is not accepted). Unknown args are rejected. This is a curated wrapper (not a 1:1 map of nb CLI flags). New note commands require folder by default; use nb.mkdir to create folders and nb.folders to list them. notebook must be a bare notebook name; use folder for folders and id/selector for notes. Note-targeting commands accept id (alias: selector); returned identifiers are nb selectors, not repo filesystem paths. nb.list renders one line per entry (selector | path | kind | #id); empty scopes return []. nb.search queries are regexes (case-insensitive) with optional mode any|all. nb.import of a URL requires --allow-network (trusted URLs only); convert applies only to URL sources. Commands: status, add, show, delete, move, list, search, todo, do, undo, tasks, todos, bookmark, folders, mkdir, notebooks, import, show_image. The legacy edit command is removed; use the direct body-aware tools (replace_note_body, edit_note_substring, edit_note_lines, retitle_note, edit_note_tags) and line tools (show_note_lines, search_note_lines). Use `help` for exact schemas."#
    )]
    async fn nb(
        &self,
        Parameters(call): Parameters<NbCall>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_nb(call).await
    }

    #[tool(
        description = "Return sub-command help and JSON schemas. Query 'nb' for command list or 'nb.<command>' for details."
    )]
    async fn help(
        &self,
        Parameters(params): Parameters<HelpParams>,
    ) -> Result<CallToolResult, McpError> {
        let _guard = self.dispatch_lock.clone().lock_owned().await;
        help_tool(params)
    }

    // First-class tools with typed schemas.
    // These bypass the multiplexed command dispatch and expose typed schemas
    // directly. Reuse existing arg structs and dispatch logic.

    #[tool(
        name = "add",
        description = "Create a new note (DocumentKind::Note). Do NOT use for todos or checklists — use the `todo` tool instead; todo-shaped content (checkboxes, Tasks heading) is rejected. The folder field is required by default; use nb.mkdir to create folders and nb.folders to list them."
    )]
    async fn nb_add(
        &self,
        Parameters(args): Parameters<AddArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_add(args).await
    }

    #[tool(
        name = "search",
        description = "Full-text search notes. queries[] is required (non-empty) and each query is a regular expression (case-insensitive). mode: any (default, OR) or all (AND). Invalid patterns fail with a typed diagnostic."
    )]
    async fn nb_search(
        &self,
        Parameters(args): Parameters<SearchArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_search(args).await
    }

    #[tool(
        name = "todo",
        description = "Create a todo item (DocumentKind::Todo) with checkbox state and optional checklist tasks. Use this — not `add` — for anything with checkboxes or a Tasks section. The folder field is required by default; title is required; optional description/content and tasks[] create checklist items."
    )]
    async fn nb_todo(
        &self,
        Parameters(args): Parameters<TodoArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_todo(args).await
    }

    #[tool(
        name = "list",
        description = "List notes with optional filtering. One line per entry: selector | path | kind | #numeric_id (id segment omitted when unindexed). Empty scopes return []."
    )]
    async fn nb_list(
        &self,
        Parameters(args): Parameters<ListArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_list(args).await
    }

    #[tool(
        name = "status",
        description = "Show a notebook's Git worktree status: porcelain lines for each dirty path, or `<notebook>: clean` when healthy (per-notebook worktree state only)."
    )]
    async fn nb_status(
        &self,
        Parameters(args): Parameters<StatusArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_status(args).await
    }

    #[tool(
        name = "notebooks",
        description = "List available notebooks (list-only; notebook creation/deletion is not exposed via MCP). One name per line; the server-resolved default is annotated (default)."
    )]
    async fn nb_notebooks(&self) -> Result<CallToolResult, McpError> {
        self.dispatch_notebooks().await
    }

    #[tool(
        name = "show",
        description = "Read a note's content as a text-first structured envelope (selector, path, kind, todo_state, title, tags, body, body_contiguous, fingerprint). Non-UTF-8 or non-textual targets return a typed error with recovery guidance; use id (alias: selector) to identify the note."
    )]
    async fn nb_show(
        &self,
        Parameters(args): Parameters<ShowArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_show(args).await
    }

    #[tool(
        name = "show_image",
        description = "Read a stored image as dual-channel MCP content: a JSON metadata text block (path, mime_type, byte_length, b3: fingerprint, header width/height or null) plus a native ImageContent block for PNG/JPEG/WebP/GIF, or the XML text block for SVG. Opt-in only; `show` and listings stay text-only. Takes a notebook-relative path as id (alias: selector) — numeric-id and title resolution are not supported — plus optional notebook. Bounded to 524288 raw bytes with typed refusals (oversize, Git LFS pointer, magic-byte mismatch); failures never emit partial images."
    )]
    async fn nb_show_image(
        &self,
        Parameters(args): Parameters<ShowImageArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_show_image(args).await
    }

    #[tool(
        name = "replace_note_body",
        description = "Replace the entire body of a note. Requires the body fingerprint from a preceding `show` to prevent stale overwrites. Direct-only tool; no multiplexed alias."
    )]
    async fn nb_replace_note_body(
        &self,
        Parameters(args): Parameters<ReplaceNoteBodyArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_replace_note_body(args).await
    }

    #[tool(
        name = "edit_note_substring",
        description = r#"Edit a note body by replacing one or more occurrences of a byte pattern. `occurrence` is {"type": "first"}, {"type": "all"}, or {"type": "nth", "n": N} with one-based N; `expected_count` must match the actual match count; an optional fingerprint guards against stale edits. Known quirk: an out-of-range N currently succeeds as a no-op instead of erroring (upstream defect, fix pending) — verify the body changed when N may exceed the match count. Direct-only tool; no multiplexed alias."#
    )]
    async fn nb_edit_note_substring(
        &self,
        Parameters(args): Parameters<EditNoteSubstringArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_edit_note_substring(args).await
    }

    #[tool(
        name = "edit_note_lines",
        description = r#"Apply a batch of disjoint line edits (insert/delete/replace) to a note body, verified against anchors from one original snapshot. Line references are {"number", "anchor"} pairs copied verbatim from `show_note_lines` output — e.g. {"number": 3, "anchor": "b3l1:…"} — never construct anchors by hand. Direct-only tool; no multiplexed alias."#
    )]
    async fn nb_edit_note_lines(
        &self,
        Parameters(args): Parameters<EditNoteLinesArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_edit_note_lines(args).await
    }

    #[tool(
        name = "retitle_note",
        description = "Change a note's title without changing its path. Direct-only tool; no multiplexed alias."
    )]
    async fn nb_retitle_note(
        &self,
        Parameters(args): Parameters<RetitleNoteArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_retitle_note(args).await
    }

    #[tool(
        name = "edit_note_tags",
        description = "Add and/or remove tags on a note in one atomic operation. Direct-only tool; no multiplexed alias."
    )]
    async fn nb_edit_note_tags(
        &self,
        Parameters(args): Parameters<EditNoteTagsArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_edit_note_tags(args).await
    }

    #[tool(
        name = "show_note_lines",
        description = "List body lines of a contiguous-body note with anchors and window metadata. Direct-only tool; no multiplexed alias."
    )]
    async fn nb_show_note_lines(
        &self,
        Parameters(args): Parameters<ShowNoteLinesArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_show_note_lines(args).await
    }

    #[tool(
        name = "search_note_lines",
        description = "Search body line texts for a byte pattern and return anchored matching lines. Direct-only tool; no multiplexed alias."
    )]
    async fn nb_search_note_lines(
        &self,
        Parameters(args): Parameters<SearchNoteLinesArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_search_note_lines(args).await
    }

    #[tool(
        name = "delete",
        description = "Delete a note or folder. Use id (alias: selector) to identify the target. Folders delete only when empty unless recursive is true."
    )]
    async fn nb_delete(
        &self,
        Parameters(args): Parameters<DeleteArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_delete(args).await
    }

    #[tool(
        name = "move",
        description = "Move or rename a note. Use id (alias: selector) to identify the note. destination can be a folder path (ending with /) or a new filename."
    )]
    async fn nb_move(
        &self,
        Parameters(args): Parameters<MoveArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_move(args).await
    }

    #[tool(
        name = "do",
        description = "Mark a todo as complete. Use id (alias: selector) to identify the todo. Optional task_number for checklist items."
    )]
    async fn nb_do(
        &self,
        Parameters(args): Parameters<TaskIdArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_do(args).await
    }

    #[tool(
        name = "undo",
        description = "Reopen a completed todo. Use id (alias: selector) to identify the todo. Optional task_number for checklist items."
    )]
    async fn nb_undo(
        &self,
        Parameters(args): Parameters<TaskIdArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_undo(args).await
    }

    #[tool(
        name = "tasks",
        description = "List checklist items within todos (not the todo containers themselves — use `todos` for those). One line per item: selector (with #task-<n>) | path | text | open|closed | #id; empty scopes return 0 tasks. (the snapshot fingerprint is never a document fingerprint). Optional status filter (open or closed). recursive defaults to true; set false for folder-only scope."
    )]
    async fn nb_tasks(
        &self,
        Parameters(args): Parameters<TasksArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_tasks(args).await
    }

    #[tool(
        name = "todos",
        description = "List todo containers as summaries (id, title, path, task counts, state). Use `tasks` for the checklist items within them. Optional status filter (open or closed; alias `state`) — output state reads open|done. recursive defaults to true; set false for folder-only scope."
    )]
    async fn nb_todos(
        &self,
        Parameters(args): Parameters<TodosArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_todos(args).await
    }

    #[tool(
        name = "bookmark",
        description = "Save a URL as a bookmark. The folder field is required by default."
    )]
    async fn nb_bookmark(
        &self,
        Parameters(args): Parameters<BookmarkArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_bookmark(args).await
    }

    #[tool(
        name = "folders",
        description = "List folders in notebook (one typed line per folder; [] when empty). Optional parent to list subfolders."
    )]
    async fn nb_folders(
        &self,
        Parameters(args): Parameters<FoldersArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_folders(args).await
    }

    #[tool(name = "mkdir", description = "Create a folder in the notebook.")]
    async fn nb_mkdir(
        &self,
        Parameters(args): Parameters<MkdirArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_mkdir(args).await
    }

    #[tool(
        name = "import",
        description = "Import a file or URL into notebook. The folder field is required by default. URL sources require --allow-network (trusted URLs only) and convert requests HTML-to-Markdown conversion; local files ignore convert. Non-textual imports need LFS backing or --allow-nontextual-without-lfs; all imports are capped at 10 MiB. Returns the standard commit-outcome envelope."
    )]
    async fn nb_import(
        &self,
        Parameters(args): Parameters<ImportArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.dispatch_import(args).await
    }
}

#[tool_handler]
impl rmcp::ServerHandler for McpServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_instructions(
            "MCP server for nb notebooks with typed tools for LLM-friendly note-taking. \
             Handles markdown escaping and notebook qualification automatically. \
             Exception: `show_image` takes a bare notebook-relative path as its id, \
             not a selector — numeric-id and title resolution are not supported there.",
        )
    }
}

pub async fn run(config: Config) -> Result<()> {
    let server = McpServer::new(&config)?;
    info!("starting nb-mcp server");
    if let Some(ref nb) = config.notebook {
        info!(notebook = %nb, "using configured notebook");
    }
    let service = server.serve(stdio()).await?;
    info!("nb-mcp server ready");
    service.waiting().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        time::{Duration, Instant},
    };

    use super::*;
    use crate::nb::{NbClient, ResolutionMode};

    /// Releases the delayed peer on drop so a failed assertion can
    /// never strand the server thread; the thread also bounds its
    /// wait and responds anyway.
    struct ReleaseOnDrop(Arc<AtomicBool>);

    impl Drop for ReleaseOnDrop {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    /// Deterministic proof of the shielded-convert handoff: park
    /// the library call inside a delayed fetch, then actually drop
    /// (abort) the requesting dispatch future. The dispatch lock
    /// must remain held — the spawned task owns the guard — until
    /// the library call returns observably, and must release only
    /// after that return. The stdio cancellation test observes
    /// transport behavior separately; this test does not depend on
    /// handler-token semantics.
    ///
    /// The delayed fetch answers with a non-UTF-8 body: the convert
    /// branch then fails its UTF-8 precondition *pre-ensure*, so
    /// the exercise never touches a store and needs no process
    /// environment mutation — the guard handoff is what is pinned.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn dropped_convert_future_retains_dispatch_lock_until_return() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let received = Arc::new(AtomicBool::new(false));
        let release = Arc::new(AtomicBool::new(false));
        let _release_on_drop = ReleaseOnDrop(Arc::clone(&release));
        {
            let received = Arc::clone(&received);
            let release = Arc::clone(&release);
            std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0u8; 8192];
                let _ = stream.read(&mut buf);
                received.store(true, Ordering::SeqCst);
                let deadline = Instant::now() + Duration::from_secs(30);
                while !release.load(Ordering::SeqCst)
                    && Instant::now() < deadline
                {
                    std::thread::sleep(Duration::from_millis(5));
                }
                let body: &[u8] = b"\xff\xfe not utf-8";
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(body);
            });
        }

        let nb_config = nb_api::Config {
            notebook: Some("host-contract-fixture".to_string()),
            nbrc_mode: ResolutionMode::IgnoreNbrc,
            access_network: true,
            ..Default::default()
        };
        let server = McpServer {
            nb: NbClient::new(&nb_config).expect("nb client"),
            default_notebook: Some("host-contract-fixture".to_string()),
            allow_network: true,
            dispatch_lock: Arc::new(tokio::sync::Mutex::new(())),
        };

        let import_server = server.clone();
        let caller = tokio::spawn(async move {
            import_server
                .dispatch_import(ImportArgs {
                    source: format!("http://127.0.0.1:{port}/page.html"),
                    folder: Some("imports".to_string()),
                    filename: None,
                    convert: true,
                    notebook: None,
                })
                .await
        });

        // Wait until the library call is parked in the fetch.
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        while !received.load(Ordering::SeqCst) {
            assert!(
                tokio::time::Instant::now() < deadline,
                "fetch never reached the delayed server"
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }

        // Actually drop the requesting future (abort) and await
        // the aborted caller, proving the caller future is gone
        // before the lock is probed.
        caller.abort();
        let caller_outcome = caller.await;
        assert!(
            caller_outcome.is_err(),
            "aborted caller must resolve as cancelled"
        );

        let probe = tokio::time::timeout(
            Duration::from_millis(300),
            server.dispatch_lock.clone().lock_owned(),
        )
        .await;
        assert!(
            probe.is_err(),
            "lock must remain held after the caller future is              dropped while the library call is parked"
        );

        release.store(true, Ordering::SeqCst);
        let acquired = tokio::time::timeout(
            Duration::from_secs(15),
            server.dispatch_lock.clone().lock_owned(),
        )
        .await;
        assert!(
            acquired.is_ok(),
            "lock must release once the shielded library call              returns observably"
        );
    }
}
