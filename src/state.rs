pub mod pane;

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    f32::consts::PI,
};

use iced::{
    Element,
    Length::{Fill, FillPortion},
    Task,
    widget::{container, pane_grid, row, text},
};
use tracing::Instrument;

use crate::{
    Message,
    data::TemplateWorkspace,
    db::{self, Workspace, WorkspaceEntryCreate},
    menu::{EntryMenuMessage, WorkspaceMenu, WorkspaceMenuMessage},
    request::{self, HttpResponse, RequestMessage, ResponseMessage},
    resizeable::{ResizableX, ResizableY},
    state::pane::Pane,
};

pub struct AppState {
    /// Sqlite database. Just an Arc so cheap to clone.
    db: sqlx::sqlite::SqlitePool,

    /// Workspace buffer. Populated by entries only when necessary.
    workspaces: Vec<Workspace>,

    ws_buffer: String,

    ws_menu: WorkspaceMenu,

    ws_current: Option<TemplateWorkspace>,

    pub(super) panes: Option<iced::widget::pane_grid::State<Pane>>,

    pub(super) focus: Option<pane_grid::Pane>,

    main: ResizableX,

    req_current: Option<i64>,

    /// HTTP client, just an Arc so cheap to clone.
    http_client: reqwest::Client,

    /// Latest response per request executed. Initially empty.
    responses: HashMap<i64, HttpResponse>,
    req_running: HashSet<i64>,
    // req_views: BTreeMap<i64, ResizableY>,
}

impl Default for AppState {
    fn default() -> Self {
        iced::futures::executor::block_on(AppState::new())
    }
}

impl AppState {
    pub async fn new() -> Self {
        tracing::info!("Connecting to DB");
        let db = db::init("sqlite:/home/biblius/codium/rusty/restez/restez.db").await;

        let workspaces: Vec<_> = db::list_workspaces(db.clone()).await.unwrap();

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
            panes: None,
            focus: None,
            main: ResizableX::new(300., 100., 1000.),
            req_current: None,
            http_client: reqwest::Client::new(),
            responses: HashMap::new(),
            req_running: HashSet::new(),
            // req_views: BTreeMap::new(),
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let menus = self.ws_menu.view(&self.workspaces, &self.ws_buffer);

        let current_ws_name = self
            .ws_current
            .as_ref()
            .map(|ws| ws.name.clone())
            .unwrap_or_default();

        let main = self.view_panes();
        let side = match self.ws_current.as_ref().map(|ws| ws) {
            Some(ws) => ws.view(),
            None => iced::widget::container("Select a workspace to start working.")
                .style(|_| iced::widget::container::Style {
                    text_color: Some(iced::Color::from_rgba(1., 1., 1., 0.7)),
                    background: None,
                    border: iced::Border {
                        color: iced::Color::WHITE,
                        width: 1.,
                        radius: (PI / 2.).into(),
                    },
                    shadow: iced::Shadow::default(),
                    snap: true,
                })
                .padding(10)
                .width(FillPortion(1))
                .height(Fill)
                .into(),
        };

        let main = self.main.view(side, main);

        return iced::widget::container(
            iced::widget::column![
                menus,
                main,
                row![text(format!("Workspace: {}", current_ws_name))]
            ]
            .spacing(10)
            .height(Fill),
        )
        .into();
    }

    pub fn view_panes<'a>(&'a self) -> Element<'a, Message> {
        if let Some(panes) = self.panes.as_ref() {
            // If a pane grid is present, it means a request is loaded.
            let request = self
                .ws_current
                .as_ref()
                .unwrap()
                .get_request(self.req_current.unwrap());

            self.view_pane_content(request, panes)
        } else {
            container("Select a request to begin").into()
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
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

        #[cfg(debug_assertions)]
        if !matches!(message, Message::Resizable(_)) && !matches!(message, Message::Response(_)) {
            tracing::debug!("Message: {message:#?}");
        }

        match message {
            Message::WorkspaceAdded(ws) => {
                tracing::info!("Workspace added: {:?}", ws);
                self.workspaces.push(ws);
                self.workspaces.sort_by_key(|ws| ws.name.clone());
                self.ws_menu.choices = (0..self.workspaces.len()).collect()
            }
            Message::NewWsBufferContentChange(content) => {
                self.ws_buffer = content;
            }
            Message::AddWorkspace => {
                if self.ws_buffer.is_empty() {
                    return Task::none();
                }
                tracing::info!("Adding workspace: {}", self.ws_buffer);
                let db = self.db.clone();
                let ws_buffer = std::mem::take(&mut self.ws_buffer);
                return Task::perform(db::create_workspace(db, ws_buffer), |ws| {
                    unwrap!(ws, Message::WorkspaceAdded)
                });
            }
            Message::ReloadWorkspaces(mut ws) => {
                ws.sort_by_key(|a| a.name.clone());
                self.workspaces = ws;
                self.ws_menu.choices = (0..self.workspaces.len()).collect()
            }
            Message::WorkspaceMenu(msg) => {
                self.ws_menu.update(&msg);
                match msg {
                    WorkspaceMenuMessage::Select(i) => {
                        let workspace = self.workspaces[i].clone();

                        let id = workspace.id;

                        self.ws_current = Some(workspace.into());

                        return Task::perform(
                            db::get_workspace_entries(self.db.clone(), id as i64),
                            |entries| unwrap!(entries, Message::WorkspaceEntriesInit),
                        )
                        .chain(Task::perform(
                            db::get_environments(self.db.clone(), id as i64),
                            |envs| unwrap!(envs, Message::WorkspaceEnvsInit),
                        ));
                    }
                    _ => {}
                }
            }
            Message::WorkspaceEnvsInit(envs) => {
                let Some(ref mut workspace) = self.ws_current else {
                    tracing::warn!("Workspace env loaded, but no active workspace");
                    return Task::none();
                };

                workspace.environments = envs;

                if let Some(env) = workspace.environments.values().next() {
                    workspace.env_current = Some(env.id);
                }
            }
            Message::WorkspaceEntriesInit(items) => {
                let Some(ref mut workspace) = self.ws_current else {
                    tracing::warn!("Workspace entries loaded, but no active workspace");
                    return Task::none();
                };

                workspace.init_entries(items);
            }
            Message::EntryMenu(msg) => match msg {
                EntryMenuMessage::Add((menu_id, params)) => {
                    let Some(ref mut ws) = self.ws_current else {
                        return Task::none();
                    };

                    let ws_id = ws.id;

                    match menu_id {
                        Some(id) => {
                            if let Some(menu) = ws.menus.get_mut(&id) {
                                tracing::debug!("Updating menu: {id} ({msg:?})");
                                menu.update(&msg);
                            }
                        }
                        None => ws.menu.update(&msg),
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
                        db::create_workspace_entry(self.db.clone(), input),
                        |entry| unwrap!(entry, Message::WorkspaceEntryCreated),
                    );
                }
                EntryMenuMessage::Expand(id)
                | EntryMenuMessage::Dismiss(id)
                | EntryMenuMessage::ExpandSubmenu(id) => {
                    let Some(ref mut ws) = self.ws_current else {
                        return Task::none();
                    };

                    match id {
                        Some(id) => {
                            if let Some(menu) = ws.menus.get_mut(&id) {
                                tracing::debug!("Updating menu: {id} ({msg:?})");
                                menu.update(&msg);
                            }
                        }
                        None => ws.menu.update(&msg),
                    }
                }
            },
            Message::WorkspaceEntryCreated(entry) => {
                if let Some(ref mut ws) = self.ws_current {
                    ws.insert_entry(entry);
                    tracing::info!("Workspace current: {:#?}", ws);
                }
            }
            Message::RequestSelected(id) => {
                self.req_current = Some(id);
                // if !self.req_views.contains_key(&id) {
                //     self.req_views.insert(id, ResizableY::default());
                // }
                let pane_state = iced::widget::pane_grid::State::new(Pane {
                    id,
                    is_pinned: false,
                })
                .0;
                self.panes = Some(pane_state);
            }
            Message::Noop => {}
            Message::Pane(msg) => self.update_panes(msg),
            Message::Resizable(e) => {
                self.main.update(e.clone());
                if let Some(req) = self.req_current {
                    // self.req_views.get_mut(&req).as_mut().unwrap().update(e);
                }
            }
            Message::Request(request_message) => match request_message {
                RequestMessage::UrlUpdated(url) => {
                    let req = self
                        .ws_current
                        .as_mut()
                        .unwrap()
                        .get_request_mut(self.req_current.unwrap());
                    req.url = url;
                }
                RequestMessage::Run(id) => {
                    self.req_running.insert(id);

                    let req = self.ws_current.as_mut().unwrap().get_request(id);

                    return Task::perform(
                        {
                            let span = tracing::debug_span!("req");
                            request::send(self.http_client.clone(), req.clone().try_into().unwrap())
                                .instrument(span)
                        },
                        move |result| match result {
                            Ok(res) => Message::Response(ResponseMessage::Success(id, res)),
                            Err(e) => {
                                tracing::error!("error sending request: {e}");
                                let mut source = e.source();
                                while let Some(e) = source {
                                    tracing::error!("  - {e}");
                                    source = e.source();
                                }
                                // TODO: requests can fail for various reasons, not just
                                // during sending
                                Message::Response(ResponseMessage::Error(id, e.to_string()))
                            }
                        },
                    );
                }
                RequestMessage::SectionUpdate(up) => {
                    let req = self
                        .ws_current
                        .as_mut()
                        .unwrap()
                        .get_request_mut(self.req_current.unwrap());
                    match up {
                        request::RequestSectionUpdate::Params => req.show_params = !req.show_params,
                        request::RequestSectionUpdate::Headers => {
                            req.show_headers = !req.show_headers
                        }
                        request::RequestSectionUpdate::Body => req.show_body = !req.show_body,
                    }
                }
            },
            Message::Response(msg) => match msg {
                ResponseMessage::Success(req_id, res) => {
                    self.req_running.remove(&req_id);
                    self.responses.insert(req_id, res);
                    tracing::debug!("response inserted");
                }
                ResponseMessage::Error(req_id, e) => {
                    self.req_running.remove(&req_id);
                    tracing::info!("TODO: Display error for req {req_id}; {e}")
                }
            },
        }
        Task::none()
    }
}
