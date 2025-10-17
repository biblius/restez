mod data;
mod db;

use iced::widget::{button, text, text_input};
use iced::{Element, Task};
use sqlx::SqlitePool;

use crate::model::Workspace;

fn main() -> iced::Result {
    tracing_subscriber::fmt::init();
    iced::run("RestEZ", update, view)
}

fn update(state: &mut AppState, message: Message) -> Task<Message> {
    match message {
        Message::WorkspaceAdded => {
            return Task::perform(list_workspaces(state.db.clone()), |ws| match ws {
                Ok(ws) => Message::ReloadWorkspaces(ws),
                Err(e) => {
                    tracing::error!("Error loading workspaces {e}");
                    Message::Noop
                }
            });
        }
        Message::ContentChange(content) => {
            state.ws_buffer = content;
        }
        Message::AddWorkspace => {
            if state.ws_buffer.is_empty() {
                return Task::none();
            }
            tracing::info!("Adding workspace: {}", state.ws_buffer);
            return Task::perform(
                create_workspace(state.db.clone(), std::mem::take(&mut state.ws_buffer)),
                |_| Message::WorkspaceAdded,
            );
        }
        Message::ReloadWorkspaces(ws) => {
            state.workspaces = ws;
        }
        Message::Noop => {}
    }
    Task::none()
}

fn view(state: &AppState) -> Element<'_, Message> {
    let add_new: Element<_> = button(text("Add")).on_press(Message::AddWorkspace).into();

    let input: Element<_> = text_input("Workspace name", &state.ws_buffer)
        .on_input(Message::ContentChange)
        .into();

    let mut column = iced::widget::column![add_new, input];
    for workspace in state.workspaces.iter() {
        column = column.extend(vec![text(workspace.name.clone()).into()]);
    }
    column.into()
}

#[derive(Debug, Clone)]
enum Message {
    ReloadWorkspaces(Vec<Workspace>),
    WorkspaceAdded,
    AddWorkspace,
    ContentChange(String),
    Noop,
}

pub struct AppState {
    /// Sqlite database. Just an Arc so cheap to clone.
    pub db: sqlx::sqlite::SqlitePool,
    pub workspaces: Vec<model::Workspace>,
    pub ws_buffer: String,
}

impl AppState {
    pub async fn new() -> Self {
        tracing::info!("Connecting to DB");
        let db = db::init("sqlite:/home/biblius/codium/rusty/restez/restez.db").await;

        let workspaces = list_workspaces(db.clone()).await.unwrap();
        tracing::info!("State loaded");
        Self {
            db,
            workspaces,
            ws_buffer: String::with_capacity(64),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        iced::futures::executor::block_on(AppState::new())
    }
}

async fn create_workspace(db: SqlitePool, name: String) -> Result<model::Workspace, String> {
    match sqlx::query_as!(
        model::Workspace,
        "INSERT INTO workspaces (name) VALUES (?) RETURNING id, name",
        name
    )
    .fetch_one(&db)
    .await
    {
        Ok(workspace) => Ok(workspace),
        Err(e) => Err(e.to_string()),
    }
}

async fn list_workspaces(db: SqlitePool) -> Result<Vec<model::Workspace>, String> {
    match sqlx::query_as!(model::Workspace, "SELECT id, name FROM workspaces")
        .fetch_all(&db)
        .await
    {
        Ok(workspaces) => Ok(workspaces),
        Err(e) => Err(e.to_string()),
    }
}

pub mod model {
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct Workspace {
        pub id: i64,
        pub name: String,
    }

    #[derive(Debug, Serialize, Deserialize)]
    pub struct WorkspaceEnv {
        pub id: i64,
        pub workspace_id: i64,
        pub name: String,
    }

    #[derive(Debug, Serialize, Deserialize)]
    pub struct WorkspaceEnvVariable {
        pub id: i64,
        pub env_id: i64,
        pub name: String,
        pub value: String,
        pub secret: bool,
    }

    #[derive(Debug, Serialize, Deserialize)]
    pub struct Collection {
        pub id: i64,
        pub workspace_id: i64,
        pub parent_id: Option<i64>,
        pub name: String,
        pub r#type: String, // `type` is a reserved keyword in Rust
    }

    #[derive(Debug, Serialize, Deserialize)]
    pub struct CollectionVariable {
        pub id: i64,
        pub collection_id: i64,
        pub name: String,
        pub value: String,
    }

    #[derive(Debug, Serialize, Deserialize)]
    pub struct HttpRequest {
        pub id: i64,
        pub workspace_id: i64,
        pub collection_id: Option<i64>,
        pub name: String,
        pub method: String,
        pub url: String,
    }

    #[derive(Debug, Serialize, Deserialize)]
    pub struct RequestBody {
        pub id: i64,
        pub request_id: i64,
        pub content_type: String,
        pub body: String,
    }

    #[derive(Debug, Serialize, Deserialize)]
    pub struct RequestHeader {
        pub id: i64,
        pub request_id: i64,
        pub name: String,
        pub value: String,
    }
}
