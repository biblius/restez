mod data;
mod db;
mod menu;
mod model;

use std::cell::RefCell;
use std::collections::HashMap;
use std::i64;
use std::rc::Rc;

use iced::widget::{row, text};
use iced::{Element, Length, Task};

use crate::data::{RCell, TemplateWorkspace, WorkspaceEnvironment};
use crate::db::{Workspace, WorkspaceEntryCreate};
use crate::menu::{EntryMenuMessage, WorkspaceMenu, WorkspaceMenuMessage};
use crate::model::WorkspaceEntryItem;

fn main() -> iced::Result {
    tracing_subscriber::fmt::init();
    iced::run("restEZ", update, view)
}

pub struct AppState {
    /// Sqlite database. Just an Arc so cheap to clone.
    db: sqlx::sqlite::SqlitePool,

    /// Workspace buffer. Populated by entries only when necessary.
    workspaces: Vec<Rc<RefCell<TemplateWorkspace>>>,
    ws_buffer: String,

    ws_menu: WorkspaceMenu,

    ws_current: Option<RCell<TemplateWorkspace>>,
}

impl AppState {
    pub async fn new() -> Self {
        tracing::info!("Connecting to DB");
        let db = db::init("sqlite:/home/biblius/codium/rusty/restez/restez.db").await;

        let workspaces: Vec<_> = db::list_workspaces(db.clone())
            .await
            .unwrap()
            .into_iter()
            .map(|ws| Rc::new(RefCell::new(TemplateWorkspace::from(ws))))
            .collect();

        let ws_menu = WorkspaceMenu {
            choices: (0..workspaces.len()).collect(),
            expanded: false,
        };

        tracing::info!("State loaded");

        Self {
            db,
            workspaces,
            ws_buffer: String::with_capacity(64),
            ws_menu,
            ws_current: None,
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        iced::futures::executor::block_on(AppState::new())
    }
}

#[derive(Debug, Clone)]
enum Message {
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
}

macro_rules! unwrap {
    ($result:ident, $msg:path) => {
        match $result {
            Ok(ws) => $msg(ws),
            Err(e) => {
                tracing::error!("{e}");
                Message::Noop
            }
        }
    };
    ($result:ident, $msg:path, $err_msg:literal $(,)? $($args:expr),*) => {
        match $result {
            Ok(ws) => $msg(ws),
            Err(e) => {
                tracing::error!($err_msg, $($args),*);
                Message::Noop
            }
        }
    };
}

fn update(state: &mut AppState, message: Message) -> Task<Message> {
    tracing::debug!("Message: {message:#?}");

    match message {
        Message::WorkspaceAdded(ws) => {
            tracing::info!("Workspace added: {:?}", ws);
            state.workspaces.push(Rc::new(RefCell::new(ws.into())));
            state.workspaces.sort_by_key(|ws| ws.borrow().name.clone());
            state.ws_menu.choices = (0..state.workspaces.len()).collect()
        }
        Message::NewWsBufferContentChange(content) => {
            state.ws_buffer = content;
        }
        Message::AddWorkspace => {
            if state.ws_buffer.is_empty() {
                return Task::none();
            }
            tracing::info!("Adding workspace: {}", state.ws_buffer);
            let db = state.db.clone();
            let ws_buffer = std::mem::take(&mut state.ws_buffer);
            return Task::perform(db::create_workspace(db, ws_buffer), |ws| {
                unwrap!(ws, Message::WorkspaceAdded)
            });
        }
        Message::ReloadWorkspaces(mut ws) => {
            ws.sort_by_key(|a| a.name.clone());
            state.workspaces = ws
                .into_iter()
                .map(|ws| Rc::new(RefCell::new(TemplateWorkspace::from(ws))))
                .collect();
            state.ws_menu.choices = (0..state.workspaces.len()).collect()
        }
        Message::WorkspaceMenu(msg) => {
            state.ws_menu.update(&msg);
            match msg {
                WorkspaceMenuMessage::Select(i) => {
                    let workspace = state.workspaces[i].clone();

                    let id = workspace.borrow().id;

                    state.ws_current = Some(workspace);

                    return Task::perform(
                        db::get_workspace_entries(state.db.clone(), id as i64),
                        |entries| unwrap!(entries, Message::WorkspaceEntriesInit),
                    )
                    .chain(Task::perform(
                        db::get_environments(state.db.clone(), id as i64),
                        |envs| unwrap!(envs, Message::WorkspaceEnvsInit),
                    ));
                }
                _ => {}
            }
        }
        Message::WorkspaceEnvsInit(envs) => {
            let Some(ref workspace) = state.ws_current else {
                tracing::warn!("Workspace env loaded, but no active workspace");
                return Task::none();
            };

            let mut workspace = workspace.borrow_mut();

            workspace.environments = envs;

            if let Some(env) = workspace.environments.values().next() {
                workspace.env_current = Some(env.id);
            }
        }
        Message::WorkspaceEntriesInit(items) => {
            let Some(ref workspace) = state.ws_current else {
                tracing::warn!("Workspace entries loaded, but no active workspace");
                return Task::none();
            };

            let mut workspace = workspace.borrow_mut();

            workspace.update_entries(items);
        }
        Message::EntryMenu(msg) => match msg {
            EntryMenuMessage::Add((menu_id, params)) => {
                let Some(ws) = state.ws_current.as_ref() else {
                    return Task::none();
                };

                let ws_id = ws.borrow().id;

                match menu_id {
                    Some(id) => {
                        if let Some(menu) = ws.borrow_mut().menus.get_mut(&id) {
                            tracing::debug!("Updating menu: {id} ({msg:?})");
                            menu.update(&msg);
                        }
                    }
                    None => ws.borrow_mut().menu.update(&msg),
                }

                let input = match params.r#type {
                    db::WorkspaceEntryType::Request => WorkspaceEntryCreate::Request {
                        name: String::new(),
                        workspace_id: ws_id,
                        parent_id: params.parent_id,
                        method: "GET".to_string(),
                        url: String::new(),
                    },
                    db::WorkspaceEntryType::Collection => WorkspaceEntryCreate::Collection {
                        name: String::new(),
                        workspace_id: ws_id,
                        parent_id: params.parent_id,
                    },
                };

                return Task::perform(
                    db::create_workspace_entry(state.db.clone(), input),
                    |entry| unwrap!(entry, Message::WorkspaceEntryCreated),
                );
            }
            EntryMenuMessage::Dismiss(id) | EntryMenuMessage::Expand(id) => {
                let Some(ws) = state.ws_current.as_ref() else {
                    return Task::none();
                };

                match id {
                    Some(id) => {
                        if let Some(menu) = ws.borrow_mut().menus.get_mut(&id) {
                            tracing::debug!("Updating menu: {id} ({msg:?})");
                            menu.update(&msg);
                        }
                    }
                    None => ws.borrow_mut().menu.update(&msg),
                }
            }
        },
        Message::WorkspaceEntryCreated(entry) => {
            let Some(ws) = state.ws_current.as_ref() else {
                return Task::none();
            };

            ws.borrow_mut().insert_entry(entry);

            tracing::info!("Workspace current: {:#?}", ws);
        }
        Message::Noop => {}
    }
    Task::none()
}

fn view(state: &AppState) -> Element<'_, Message> {
    let menus = state.ws_menu.view(&state.workspaces, &state.ws_buffer);

    match state.ws_current.as_ref().map(|ws| ws.borrow()) {
        Some(ws) => {
            let ws_name = ws.name.clone();
            let main = ws.view();
            return iced::widget::column![
                menus,
                main,
                row![text(format!("Workspace: {}", ws_name))]
            ]
            .into();
        }
        None => {
            let main = iced::widget::container("Select a workspace to start working.")
                .center(Length::Fill)
                .padding(10);
            iced::widget::column![
                menus,
                main,
                row![text(format!(
                    "Workspace: {}",
                    state
                        .ws_current
                        .as_ref()
                        .map_or(String::new(), |w| w.borrow().name.clone())
                ))]
            ]
            .into()
        }
    }
}
