//! MCP tool surface: schemas, envelopes, dispatch, errors, and help.

mod dispatch;
mod envelopes;
mod errors;
mod help;
mod image;
mod retry;
mod router;
mod schemas;
mod server;
mod svg;

use std::sync::Arc;

use tokio::sync::Mutex;

use crate::nb::NbClient;

#[derive(Clone)]
pub(crate) struct McpServer {
    nb: NbClient,
    /// Server-resolved default notebook name (CLI/env, else
    /// git-derived), used to annotate the `notebooks` listing.
    default_notebook: Option<String>,
    /// Whether URL import fetches are permitted (`--allow-network`).
    allow_network: bool,
    /// One dispatch lock held for the whole tool call on both
    /// surfaces, so no subprocess launch overlaps a converter
    /// spawn window (see the exported host contracts).
    dispatch_lock: Arc<Mutex<()>>,
}

pub use server::run;
