mod data;
mod db;
mod menu;
mod model;
mod request;
mod resizeable;
mod state;

use std::collections::HashMap;
use std::i64;

use reqwest::Body;
use reqwest::header::{self, HeaderMap, HeaderValue};

use crate::data::WorkspaceEnvironment;
use crate::db::Workspace;
use crate::menu::{EntryMenuMessage, WorkspaceMenuMessage};
use crate::model::WorkspaceEntryItem;
use crate::request::{ContentType, HttpRequestParameters, RequestMessage};
use crate::resizeable::{Resizable, ResizeableMessage};
use crate::state::AppState;
use crate::state::pane::PaneMessage;

fn main() -> iced::Result {
    tracing_subscriber::fmt::init();
    iced::application(AppState::default, AppState::update, AppState::view)
        .subscription(|_| Resizable::subscribe())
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

    Request(RequestMessage),
}
