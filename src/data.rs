//! Application data.

use crate::{
    Message,
    db::{Workspace, WorkspaceEntry},
    menu::{WorkspaceActionMenu, WorkspaceEntryActionMenu},
    model::{WorkspaceCollection, WorkspaceEntryItem},
    request::WorkspaceRequest,
};
use iced::{
    Border, Color, Element, Length,
    widget::{container, row, text},
};
use iced::{
    Length::Fill,
    widget::{button, rule, scrollable, space},
};
use iced::{Shadow, widget};
use std::{collections::HashMap, f32::consts::PI};

#[derive(Debug)]
pub struct TemplateWorkspace {
    /// Workspace id.
    pub id: i64,

    /// Workspace name.
    pub name: String,

    /// Workspace environment variables accessible by all
    /// child entries.
    pub environments: HashMap<i64, WorkspaceEnvironment>,

    /// Workspace entities, either directories or requests.
    roots: Vec<i64>,

    /// Current working environment.
    pub env_current: Option<i64>,

    /// Indexes entry IDs directly to their nodes.
    indexes: HashMap<i64, WorkspaceNode>,

    /// Workspace menus for adding entries.
    pub menus: HashMap<i64, WorkspaceEntryActionMenu>,

    pub menu: WorkspaceActionMenu,
}

impl From<Workspace> for TemplateWorkspace {
    fn from(value: Workspace) -> Self {
        Self {
            id: value.id,
            name: value.name.clone(),
            environments: HashMap::new(),
            roots: Vec::new(),
            env_current: None,
            indexes: HashMap::new(),
            menus: HashMap::new(),
            menu: WorkspaceActionMenu::new(value.id, value.name),
        }
    }
}

impl TemplateWorkspace {
    pub fn view<'a>(&'a self) -> Element<'a, Message> {
        let mut sidebar = vec![];

        self.sidebar_recursive(&mut sidebar, &self.roots, 0.);

        let workspaces = scrollable(
            container(widget::column![self.menu.view(), rule::horizontal(8)].extend(sidebar))
                .padding(10), //.width(Length::FillPortion(1)),
        );

        container(workspaces)
            // .style(|_| container::Style {
            //     text_color: Some(Color::from_rgba(1., 0.5, 0.5, 0.7)),
            //     background: None,
            //     border: Border {
            //         color: Color::from_rgb(1., 0.5, 0.5),
            //         width: 1.,
            //         radius: (PI / 2.).into(),
            //     },
            //     shadow: Shadow::default(),
            //     snap: true,
            // })
            .height(Length::Fill)
            .width(Fill)
            .padding(10)
            .into()
    }

    pub fn get_request(&self, id: i64) -> &WorkspaceRequest {
        let Some(WorkspaceNode::Request(req)) = self.indexes.get(&id) else {
            panic!["no request for id {}", id];
        };

        &req.request
    }

    pub fn get_request_mut(&mut self, id: i64) -> &mut WorkspaceRequest {
        let Some(WorkspaceNode::Request(req)) = self.indexes.get_mut(&id) else {
            panic!["no request for id {}", id];
        };

        &mut req.request
    }

    fn sidebar_recursive<'a>(
        &'a self,
        sidebar: &mut Vec<Element<'a, Message>>,
        entries: &[i64],
        indent: f32,
    ) {
        for id in entries {
            let Some(entry) = self.indexes.get(&id) else {
                continue;
            };

            match entry {
                WorkspaceNode::Collection(col) => {
                    let id = col.entry.entry.id;

                    sidebar.push(self.menus[&id].view(indent).into());

                    if self.menus[&id].expanded {
                        self.sidebar_recursive(sidebar, &col.entries, indent + 10.);
                    }
                }
                WorkspaceNode::Request(req) => {
                    let row = row![
                        space::horizontal().width(indent),
                        button(text(if req.request.entry.name.is_empty() {
                            "New request".to_string()
                        } else {
                            req.request.entry.name.clone()
                        }))
                        .on_press(Message::RequestSelected(req.request.entry.id))
                        .width(Length::Fill)
                    ];
                    sidebar.push(row.into());
                }
            }
        }
    }

    pub fn insert_entry(&mut self, entry: WorkspaceEntryItem) {
        let id = entry.id();
        let parent = entry.parent_id();

        let entry = match entry {
            WorkspaceEntryItem::Collection(col) => {
                let entry = &col.entry;
                self.menus.insert(
                    entry.id,
                    WorkspaceEntryActionMenu::new(entry.id, entry.name.clone()),
                );
                WorkspaceNode::Collection(CollectionNode {
                    entry: col,
                    parent,
                    entries: vec![],
                })
            }
            WorkspaceEntryItem::Request(req) => WorkspaceNode::Request(RequestNode {
                parent,
                request: req,
            }),
        };

        self.indexes.insert(id, entry);

        let Some(parent) = parent else {
            self.roots.push(id);
            return;
        };

        let Some(parent) = self.indexes.get_mut(&parent) else {
            return;
        };

        match parent {
            WorkspaceNode::Collection(col) => col.entries.push(id),
            WorkspaceNode::Request(_) => {}
        }
    }

    pub fn init_entries(&mut self, entries: Vec<WorkspaceEntryItem>) {
        let entries = entries
            .into_iter()
            .map(|entry| match entry {
                WorkspaceEntryItem::Collection(col) => WorkspaceNode::Collection(CollectionNode {
                    entry: col,
                    parent: None,
                    entries: vec![],
                }),
                WorkspaceEntryItem::Request(req) => WorkspaceNode::Request(RequestNode {
                    parent: None,
                    request: req,
                }),
            })
            .collect::<Vec<_>>();

        let mut relations = vec![];

        // Index all entries
        for entry in entries {
            if let Some(parent_id) = entry.entry().parent_id {
                relations.push((entry.entry().id, parent_id))
            } else {
                self.roots.push(entry.entry().id)
            }

            self.indexes.insert(entry.id(), entry);
        }

        for (child, parent) in relations.iter() {
            let Some(parent) = self.indexes.get_mut(&parent) else {
                continue;
            };

            match parent {
                WorkspaceNode::Collection(col) => col.entries.push(child.clone()),
                WorkspaceNode::Request(_) => {}
            }
        }

        let mut menus = HashMap::new();

        for id in self.roots.iter() {
            let Some(entry) = self.indexes.get(&id) else {
                continue;
            };

            match entry {
                WorkspaceNode::Collection(col) => {
                    let entry = &col.entry.entry;
                    menus.insert(
                        entry.id,
                        WorkspaceEntryActionMenu::new(entry.id, entry.name.clone()),
                    );
                    self.index_menus(&mut menus, &col);
                }
                WorkspaceNode::Request(_) => {}
            }
        }

        self.menus = menus;

        tracing::debug!("Loaded workspace: {self:#?}");
    }

    fn index_menus(
        &self,
        menus: &mut HashMap<i64, WorkspaceEntryActionMenu>,
        col: &CollectionNode,
    ) {
        let entry = &col.entry.entry;
        menus.insert(
            entry.id,
            WorkspaceEntryActionMenu::new(entry.id, entry.name.clone()),
        );

        for id in col.entries.iter() {
            let Some(entry) = self.indexes.get(&id) else {
                continue;
            };

            match entry {
                WorkspaceNode::Collection(col) => {
                    self.index_menus(menus, &col);
                }
                WorkspaceNode::Request(_) => {}
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct WorkspaceEnvironment {
    pub id: i64,

    /// Workspace environment name.
    pub name: String,

    /// Variables in this environment. Maps their names to the values.
    pub variables: HashMap<String, TemplateEnvironmentVariable>,
}

#[derive(Debug, Clone)]
pub struct TemplateEnvironmentVariable {
    pub id: i64,
    pub name: String,
    pub value: Option<String>,
    pub secret: bool,
}

#[derive(Debug)]
enum WorkspaceNode {
    Collection(CollectionNode),
    Request(RequestNode),
}

impl WorkspaceNode {
    fn entry(&self) -> &WorkspaceEntry {
        match self {
            WorkspaceNode::Collection(c) => &c.entry.entry,
            WorkspaceNode::Request(r) => &r.request.entry,
        }
    }
}

#[derive(Debug)]
struct CollectionNode {
    entry: WorkspaceCollection,

    /// ID of the parent node.
    parent: Option<i64>,
    entries: Vec<i64>,
}

#[derive(Debug)]
struct RequestNode {
    parent: Option<i64>,
    request: WorkspaceRequest,
}

impl WorkspaceNode {
    pub fn id(&self) -> i64 {
        match self {
            WorkspaceNode::Collection(c) => c.entry.entry.id,
            WorkspaceNode::Request(r) => r.request.entry.id,
        }
    }
}
