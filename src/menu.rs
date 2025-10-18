use iced::Padding;
use iced::widget::text;
use iced::{
    Element, Length,
    widget::{
        Button, Column, Row, Text, button, column, horizontal_rule, row, scrollable,
        text::Wrapping, text_input,
    },
};

use iced_aw::{
    DropDown,
    drop_down::{self, Offset},
};

use crate::Message;
use crate::data::TemplateWorkspace;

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
        workspaces: &'a [TemplateWorkspace],
        new_ws_buffer: &'a str,
    ) -> Element<'a, Message> {
        let underlay = Row::new().push(
            Button::new(Text::new("Workspace"))
                .on_press(Message::WorkspaceMenu(WorkspaceMenuMessage::Expand)),
        );

        let options = Column::new()
            .push(column![text("Add"), horizontal_rule(8)].padding(Padding::ZERO.bottom(1)))
            .push(
                row![
                    text_input("Workspace name", new_ws_buffer)
                        .width(Length::FillPortion(11))
                        .on_input(Message::NewWsBufferContentChange),
                    button(text("+").center())
                        .width(Length::Fill)
                        .on_press(Message::AddWorkspace),
                ]
                .padding(Padding::ZERO.bottom(4)),
            )
            .push(column![text("Select"), horizontal_rule(8)].padding(Padding::ZERO.bottom(1)))
            .extend(self.choices.iter().map(|choice| {
                button(text(workspaces[*choice].name.clone()).wrapping(Wrapping::None))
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
