use crate::{db::WorkspaceEntry, request::WorkspaceRequest};

#[derive(Debug, Clone)]
pub struct WorkspaceCollection {
    /// Database entry of the workspace entry representing this collection.
    pub entry: WorkspaceEntry,
}

#[derive(Debug, Clone)]
pub enum WorkspaceEntryItem {
    Collection(WorkspaceCollection),
    Request(WorkspaceRequest),
}

impl WorkspaceEntryItem {
    pub fn new_req(req: WorkspaceRequest) -> Self {
        Self::Request(req)
    }

    pub fn new_col(col: WorkspaceCollection) -> Self {
        Self::Collection(col)
    }

    pub fn id(&self) -> i64 {
        match self {
            WorkspaceEntryItem::Collection(c) => c.entry.id,
            WorkspaceEntryItem::Request(r) => r.entry.id,
        }
    }

    pub fn parent_id(&self) -> Option<i64> {
        match self {
            WorkspaceEntryItem::Collection(c) => c.entry.parent_id,
            WorkspaceEntryItem::Request(r) => r.entry.parent_id,
        }
    }
}
