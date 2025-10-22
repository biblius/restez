use crate::db::{RequestHeader, RequestParams, WorkspaceEntry};

#[derive(Debug, Clone)]
pub struct WorkspaceCollection {
    /// Database entry of the workspace entry representing this collection.
    pub entry: WorkspaceEntry,
}

#[derive(Debug, Clone)]
pub struct WorkspaceRequest {
    /// Workspace entry representing this request.
    pub entry: WorkspaceEntry,

    /// Request method.
    pub method: String,

    /// The request URL
    pub url: String,

    /// Request HTTP body.
    pub body: Option<String>,

    /// MIME type of body used for parsing.
    pub content_type: Option<String>,

    /// HTTP header pairs.
    pub headers: Vec<RequestHeader>,
}

impl WorkspaceRequest {
    pub fn from_params_and_headers(
        entry: WorkspaceEntry,
        params: RequestParams,
        headers: Vec<RequestHeader>,
    ) -> Self {
        WorkspaceRequest {
            entry,
            method: params.method,
            url: params.url,
            body: params.body,
            content_type: params.content_type,
            headers: headers,
        }
    }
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
