use iced::{
    Alignment::Center,
    Color, Element,
    Length::Fill,
    widget::{PaneGrid, button, container, pane_grid, row, text},
};

use crate::{
    AppState, Message,
    request::WorkspaceRequest,
    resizable::{Resizable, ResizableDirection},
};

const PANE_ID_COLOR_UNFOCUSED: Color = Color::from_rgb(0.7, 0.2, 0.2);
const PANE_ID_COLOR_FOCUSED: Color = Color::from_rgb(0.2, 0.2, 0.2);

/// A pane representing a request buffer.
#[derive(Clone, Copy)]
pub struct Pane {
    /// The ID of the Pane and the request it represents
    pub id: i64,
    pub is_pinned: bool,
}

impl Pane {
    fn new(id: i64) -> Self {
        Self {
            id,
            is_pinned: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum PaneMessage {
    Split(pane_grid::Axis, pane_grid::Pane, i64),
    SplitFocused(pane_grid::Axis, i64),
    FocusAdjacent(pane_grid::Direction),
    Clicked(pane_grid::Pane),
    Dragged(pane_grid::DragEvent),
    Resized(pane_grid::ResizeEvent),
    TogglePin(pane_grid::Pane),
    Maximize(pane_grid::Pane),
    Restore,
    Close(pane_grid::Pane),
    CloseFocused,
}

impl AppState {
    pub fn update_panes(&mut self, message: PaneMessage) {
        let panes = self.panes.as_mut().unwrap();

        match message {
            PaneMessage::Split(axis, pane, id) => {
                let result = panes.split(axis, pane, Pane::new(id));

                if let Some((pane, _)) = result {
                    self.focus = Some(pane);
                }
            }
            PaneMessage::SplitFocused(axis, id) => {
                if let Some(pane) = self.focus {
                    let result = panes.split(axis, pane, Pane::new(id));

                    if let Some((pane, _)) = result {
                        self.focus = Some(pane);
                    }
                }
            }
            PaneMessage::FocusAdjacent(direction) => {
                if let Some(pane) = self.focus {
                    if let Some(adjacent) = panes.adjacent(pane, direction) {
                        self.focus = Some(adjacent);
                    }
                }
            }
            PaneMessage::Clicked(pane) => {
                self.focus = Some(pane);
            }
            PaneMessage::Resized(pane_grid::ResizeEvent { split, ratio }) => {
                panes.resize(split, ratio);
            }
            PaneMessage::Dragged(pane_grid::DragEvent::Dropped { pane, target }) => {
                panes.drop(pane, target);
            }
            PaneMessage::Dragged(_) => {}
            PaneMessage::TogglePin(pane) => {
                if let Some(Pane { is_pinned, .. }) = panes.get_mut(pane) {
                    *is_pinned = !*is_pinned;
                }
            }
            PaneMessage::Maximize(pane) => panes.maximize(pane),
            PaneMessage::Restore => {
                panes.restore();
            }
            PaneMessage::Close(pane) => {
                if let Some((_, sibling)) = panes.close(pane) {
                    self.focus = Some(sibling);
                }
            }
            PaneMessage::CloseFocused => {
                if let Some(pane) = self.focus {
                    if let Some(Pane { is_pinned, .. }) = panes.get(pane) {
                        if !is_pinned {
                            if let Some((_, sibling)) = panes.close(pane) {
                                self.focus = Some(sibling);
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn view_pane_content<'a>(
        &'a self,
        request: &'a WorkspaceRequest,
        panes: &'a pane_grid::State<Pane>,
    ) -> Element<'a, Message> {
        let focus = self.focus;

        let total_panes = panes.len();

        let pane_grid = PaneGrid::new(&panes, |id, pane, is_maximized| {
            let is_focused = focus == Some(id);

            let pin_button = button(text(if pane.is_pinned { "Unpin" } else { "Pin" }).size(14))
                .on_press(Message::Pane(PaneMessage::TogglePin(id)))
                .padding(3);

            let title = row![
                pin_button,
                text(if request.entry.name.is_empty() {
                    "Unnamed request"
                } else {
                    request.entry.name.as_str()
                })
                .color(if is_focused {
                    PANE_ID_COLOR_FOCUSED
                } else {
                    PANE_ID_COLOR_UNFOCUSED
                }),
            ]
            .spacing(5)
            .align_y(Center);

            let title_bar = pane_grid::TitleBar::new(title)
                .controls(pane_grid::Controls::dynamic(
                    view_controls(id, total_panes, pane.is_pinned, is_maximized, pane.id),
                    button(text("X").size(14))
                        .style(button::danger)
                        .padding(3)
                        .on_press_maybe(if total_panes > 1 && !pane.is_pinned {
                            Some(Message::Pane(PaneMessage::Close(id)))
                        } else {
                            None
                        }),
                ))
                .style(if is_focused {
                    style::title_bar_focused
                } else {
                    style::title_bar_active
                });

            pane_grid::Content::new(iced::widget::responsive(move |_| {
                let req = request.view_req();
                let res = request.view_res(
                    self.responses.get(&request.entry.id),
                    self.req_running.contains(&request.entry.id),
                );

                Resizable::new(req, res, ResizableDirection::Vertical).into() // .explain(Color::from_rgb(1., 0., 0.))
            }))
            .title_bar(title_bar)
            .style(if is_focused {
                style::pane_focused
            } else {
                style::pane_active
            })
        })
        .width(Fill)
        .height(Fill)
        .spacing(10)
        .on_click(|p| Message::Pane(PaneMessage::Clicked(p)))
        .on_drag(|p| Message::Pane(PaneMessage::Dragged(p)))
        .on_resize(10, |p| Message::Pane(PaneMessage::Resized(p)));

        container(pane_grid)
            .width(Fill)
            .height(Fill)
            .padding(10)
            .into()
    }
}

fn view_controls<'a>(
    pane: pane_grid::Pane,
    total_panes: usize,
    is_pinned: bool,
    is_maximized: bool,
    req_id: i64,
) -> Element<'a, Message> {
    let b = |label, message| {
        button(text(label).width(Fill).align_x(Center).size(16))
            .width(30)
            .on_press(message)
    };
    row![
        b(
            "—",
            Message::Pane(PaneMessage::Split(
                pane_grid::Axis::Horizontal,
                pane,
                req_id
            )),
        ),
        b(
            "|",
            Message::Pane(PaneMessage::Split(pane_grid::Axis::Vertical, pane, req_id)),
        )
    ]
    .spacing(5)
    .push(if total_panes > 1 {
        let (content, message) = if is_maximized {
            ("Restore", Message::Pane(PaneMessage::Restore))
        } else {
            ("Maximize", Message::Pane(PaneMessage::Maximize(pane)))
        };

        Some(
            button(text(content).size(14))
                .style(button::secondary)
                .padding(3)
                .on_press(message),
        )
    } else {
        None
    })
    .push(
        button(text("X").size(14))
            .style(button::danger)
            .width(30)
            .on_press_maybe(if total_panes > 1 && !is_pinned {
                Some(Message::Pane(PaneMessage::Close(pane)))
            } else {
                None
            }),
    )
    .align_y(Center)
    .into()
}

mod style {
    use iced::widget::container;
    use iced::{Border, Theme};

    pub fn title_bar_active(theme: &Theme) -> container::Style {
        let palette = theme.extended_palette();

        container::Style {
            text_color: Some(palette.background.strong.text),
            background: Some(palette.background.strong.color.into()),
            ..Default::default()
        }
    }

    pub fn title_bar_focused(theme: &Theme) -> container::Style {
        let palette = theme.extended_palette();

        container::Style {
            text_color: Some(palette.primary.strong.text),
            background: Some(palette.primary.strong.color.into()),
            ..Default::default()
        }
    }

    pub fn pane_active(theme: &Theme) -> container::Style {
        let palette = theme.extended_palette();

        container::Style {
            background: Some(palette.background.weak.color.into()),
            border: Border {
                width: 2.0,
                color: palette.background.strong.color,
                ..Border::default()
            },
            ..Default::default()
        }
    }

    pub fn pane_focused(theme: &Theme) -> container::Style {
        let palette = theme.extended_palette();

        container::Style {
            background: Some(palette.background.weak.color.into()),
            border: Border {
                width: 2.0,
                color: palette.primary.strong.color,
                ..Border::default()
            },
            ..Default::default()
        }
    }
}
