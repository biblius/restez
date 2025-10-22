use std::cell::RefCell;
use std::rc::Rc;

use iced::Padding;
use iced::widget::text;
use iced::{
    Element, Length,
    widget::{button, column, horizontal_rule, row, scrollable, text::Wrapping, text_input},
};

use iced_aw::{
    DropDown,
    drop_down::{self, Offset},
};

use crate::Message;
use crate::data::TemplateWorkspace;
use crate::db::WorkspaceEntryType;

#[derive(Clone, Debug)]
pub enum WorkspaceMenuMessage {
    Select(usize),
    Dismiss,
    Expand,
}

pub struct WorkspaceMenu {
    /// Choices index into [crate::AppState::workspaces].
    pub choices: Vec<usize>,
    pub expanded: bool,
}

impl WorkspaceMenu {
    pub fn update(&mut self, message: &WorkspaceMenuMessage) {
        match message {
            WorkspaceMenuMessage::Select(_) => {
                self.expanded = false;
            }
            WorkspaceMenuMessage::Dismiss => self.expanded = false,
            WorkspaceMenuMessage::Expand => self.expanded = !self.expanded,
        }
    }

    pub fn view<'a>(
        &'a self,
        workspaces: &'a [Rc<RefCell<TemplateWorkspace>>],
        new_ws_buffer: &'a str,
    ) -> Element<'a, Message> {
        let underlay = row!(
            button("Workspace").on_press(Message::WorkspaceMenu(WorkspaceMenuMessage::Expand))
        );

        let mut options = column![
            column![text("Add"), horizontal_rule(8)].padding(Padding::ZERO.bottom(1)),
            row![
                text_input("Workspace name", new_ws_buffer)
                    .width(Length::FillPortion(11))
                    .on_input(Message::NewWsBufferContentChange),
                button(text("+").center())
                    .width(Length::Fill)
                    .on_press(Message::AddWorkspace),
            ]
            .padding(Padding::ZERO.bottom(4)),
            column![text("Select"), horizontal_rule(8)].padding(Padding::ZERO.bottom(1))
        ];

        options = options.extend(self.choices.iter().map(|choice| {
            button(text(workspaces[*choice].borrow().name.clone()).wrapping(Wrapping::None))
                .on_press(Message::WorkspaceMenu(WorkspaceMenuMessage::Select(
                    *choice,
                )))
                .width(Length::Fill)
                .into()
        }));

        let overlay = scrollable(options.spacing(0.5));

        DropDown::new(underlay, overlay, self.expanded)
            .width(600)
            .on_dismiss(Message::WorkspaceMenu(WorkspaceMenuMessage::Dismiss))
            .alignment(drop_down::Alignment::BottomEnd)
            .offset(Offset::new(-100., 40.))
            .into()
    }
}

#[derive(Debug, Clone)]
pub struct WorkspaceActionMenu {
    /// Workspace ID.
    pub id: i64,
    pub name: String,
    pub expanded: bool,
}

impl WorkspaceActionMenu {
    pub fn new(id: i64, name: String) -> Self {
        Self {
            id,
            name,
            expanded: false,
        }
    }

    pub fn update(&mut self, message: &EntryMenuMessage) {
        match message {
            EntryMenuMessage::Add(_) => {
                self.expanded = false;
            }
            EntryMenuMessage::Dismiss(_) => self.expanded = false,
            EntryMenuMessage::Expand(_) => self.expanded = !self.expanded,
        }
    }

    pub fn view(&self) -> Element<'static, Message> {
        let underlay = row![
            text(self.name.clone()).width(Length::FillPortion(11)),
            button("+")
                .on_press(Message::EntryMenu(EntryMenuMessage::Expand(None)))
                .width(Length::Fill)
        ];

        let add_col = AddEntryParams {
            parent_id: None,
            r#type: WorkspaceEntryType::Collection,
        };

        let add_req = AddEntryParams {
            parent_id: None,
            r#type: WorkspaceEntryType::Request,
        };

        let options = column![
            button("Add collection")
                .width(Length::Fill)
                .padding(Padding::ZERO.bottom(1))
                .on_press(Message::EntryMenu(EntryMenuMessage::Add((None, add_col)))),
            button("Add request")
                .width(Length::Fill)
                .padding(Padding::ZERO.bottom(1))
                .on_press(Message::EntryMenu(EntryMenuMessage::Add((None, add_req)))),
        ];

        DropDown::new(underlay, options, self.expanded)
            .width(600)
            .on_dismiss(Message::EntryMenu(EntryMenuMessage::Dismiss(None)))
            .alignment(drop_down::Alignment::BottomEnd)
            .offset(Offset::new(-100., 40.))
            .into()
    }
}

#[derive(Debug, Clone)]
pub struct WorkspaceEntryActionMenu {
    /// Entry ID.
    pub id: i64,
    pub name: String,
    pub expanded: bool,
}

impl WorkspaceEntryActionMenu {
    pub fn new(id: i64, name: String) -> Self {
        Self {
            id,
            name,
            expanded: false,
        }
    }

    pub fn update(&mut self, message: &EntryMenuMessage) {
        match message {
            EntryMenuMessage::Add(_) => {
                self.expanded = false;
            }
            EntryMenuMessage::Dismiss(_) => self.expanded = false,
            EntryMenuMessage::Expand(_) => self.expanded = !self.expanded,
        }
    }

    pub fn view(&self) -> Element<'static, Message> {
        let underlay = row![
            text(if self.name.is_empty() {
                "New Collection".to_string()
            } else {
                self.name.clone()
            }),
            button("+").on_press(Message::EntryMenu(EntryMenuMessage::Expand(Some(self.id))))
        ];

        let add_col = AddEntryParams {
            parent_id: Some(self.id),
            r#type: WorkspaceEntryType::Collection,
        };

        let add_req = AddEntryParams {
            parent_id: Some(self.id),
            r#type: WorkspaceEntryType::Request,
        };

        let options = column![
            button("Add collection")
                .width(Length::Fill)
                .padding(Padding::ZERO.bottom(1))
                .on_press(Message::EntryMenu(EntryMenuMessage::Add((
                    Some(self.id),
                    add_col
                )))),
            button("Add request")
                .width(Length::Fill)
                .padding(Padding::ZERO.bottom(1))
                .on_press(Message::EntryMenu(EntryMenuMessage::Add((
                    Some(self.id),
                    add_req
                )))),
        ];

        DropDown::new(underlay, options, self.expanded)
            .width(600)
            .on_dismiss(Message::EntryMenu(EntryMenuMessage::Dismiss(Some(self.id))))
            .alignment(drop_down::Alignment::BottomEnd)
            .offset(Offset::new(-100., 40.))
            .into()
    }
}

/// Contains entry menu IDs.
#[derive(Debug, Clone, Copy)]
pub enum EntryMenuMessage {
    Add((Option<i64>, AddEntryParams)),
    Dismiss(Option<i64>),
    Expand(Option<i64>),
}

#[derive(Debug, Clone, Copy)]
pub struct AddEntryParams {
    pub parent_id: Option<i64>,
    pub r#type: WorkspaceEntryType,
}
