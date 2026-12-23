//! nb client re-exports from `nb-api`.
//!
//! Preserves the re-export and import location for the listed types
//! so dependents that named `nb_mcp_server::nb::{NbClient, NbError,
//! SearchMode, TaskStatus, ...}` continue to compile. Method names on
//! `NbClient` follow the upstream `nb-api` 0.6 surface.

pub use nb_api::{
    BodyFragment, BoundaryAt, CommitOutcome, DocumentKind, EntityKind,
    Fingerprint, KindSet, LineAnchor, LineEdit, LineEol, LinePosition,
    LineRef, ListEntry, NbClient, NbError, NoteTarget, Occurrence,
    PatternSyntax, ResolutionMode, SearchMode, SearchNoteLines, ShowNote,
    ShowNoteLines, TaskEntry, TaskStatus, TodoState, TodoSummary,
    derive_git_notebook_name,
};
