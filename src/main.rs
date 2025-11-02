mod data;
mod db;
mod error;
mod menu;
mod model;
mod request;
mod resizeable;
mod state;

use std::collections::HashMap;
use std::i64;

use crate::data::WorkspaceEnvironment;
use crate::db::Workspace;
use crate::error::AppError;
use crate::menu::{EntryMenuMessage, WorkspaceMenuMessage};
use crate::model::WorkspaceEntryItem;
use crate::request::{RequestMessage, ResponseMessage};
use crate::resizeable::{ResizableX, ResizeableMessage};
use crate::state::AppState;
use crate::state::pane::PaneMessage;

pub type AppResult<T> = Result<T, AppError>;

fn main() -> iced::Result {
    tracing_subscriber::fmt::init();
    iced::application(AppState::default, AppState::update, AppState::view)
        .subscription(|_| resizeable::subscribe())
        .run()
}

#[derive(Debug, Clone)]
pub enum Message {
    AddWorkspace,
    WorkspaceAdded(Workspace),
    ReloadWorkspaces(Vec<Workspace>),
    NewWsBufferContentChange(String),
    Noop,
    WorkspaceMenu(WorkspaceMenuMessage),

    WorkspaceEnvsInit(HashMap<i64, WorkspaceEnvironment>),
    WorkspaceEntriesInit(Vec<WorkspaceEntryItem>),

    EntryMenu(EntryMenuMessage),
    WorkspaceEntryCreated(WorkspaceEntryItem),

    RequestSelected(i64),

    Pane(PaneMessage),

    Resizable(ResizeableMessage),

    /// Messages from working on requests in the main view.
    Request(RequestMessage),

    /// Message triggered when a response is received from a sent request.
    Response(ResponseMessage),
}
