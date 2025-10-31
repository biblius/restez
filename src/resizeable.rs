use std::f32::consts::PI;

use iced::{
    Element, Event, Length, Subscription, mouse,
    widget::{column, container, row, text},
};

use crate::Message;

pub struct Resizable {
    panel_width: f32,
    hover_border: bool,
    dragging: bool,

    /// constraints
    min_width: f32,
    max_width: f32,

    /// last known mouse position (used while dragging)
    last_mouse_x: f32,
}

impl Resizable {
    pub fn new(initial_width: f32, min_width: f32, max_width: f32) -> Self {
        Self {
            panel_width: initial_width,
            hover_border: false,
            dragging: false,
            min_width,
            max_width,
            last_mouse_x: 0.0,
        }
    }

    pub fn subscribe() -> Subscription<Message> {
        // Subscribe to all native events so we can inspect mouse movement and buttons.
        iced::event::listen().map(|e| Message::Resizable(ResizeableMessage::EventOccurred(e)))
    }

    pub fn update(&mut self, message: ResizeableMessage) {
        match message {
            ResizeableMessage::EventOccurred(event) => {
                // We're only interested in mouse events here
                if let Event::Mouse(mouse_event) = event {
                    match mouse_event {
                        mouse::Event::CursorMoved { position } => {
                            let x = position.x;
                            self.last_mouse_x = x;
                            // hover region: within 6 px of the current right border
                            let near_border = (x - self.panel_width).abs() <= 6.0;

                            // if already dragging, update width according to cursor x
                            if self.dragging {
                                // clamp width between min and max
                                let new_w = x.clamp(self.min_width as f32, self.max_width as f32);
                                self.panel_width = new_w.round();
                                self.last_mouse_x = x;
                                // keep hover true while dragging to show consistent cursor feedback
                                self.hover_border = true;
                            } else {
                                // only update hover when not dragging
                                self.hover_border = near_border;
                            }
                        }
                        mouse::Event::ButtonPressed(mouse::Button::Left) => {
                            // Start dragging if the left mouse button pressed while cursor near border
                            // Note: We rely on last cursor position reported in CursorMoved events.
                            // If there was no previous CursorMoved, last_mouse_x might be 0; that's fine.
                            let x = self.last_mouse_x;
                            if (x - (self.panel_width as f32)).abs() <= 6.0 {
                                self.dragging = true;
                            } else {
                                // If clicking inside the panel area but not on border, nothing special
                            }
                        }
                        mouse::Event::ButtonReleased(mouse::Button::Left) => {
                            // stop dragging
                            if self.dragging {
                                self.dragging = false;
                            }
                        }
                        _ => {}
                    }
                }
            }
            ResizeableMessage::UpdateHover(b) => {
                self.hover_border = b;
            }
        }
    }

    pub fn view<'a, L, R, M>(&'a self, left: L, right: R) -> Element<'a, M>
    where
        L: Into<Element<'a, M>>,
        R: Into<Element<'a, M>>,
        M: 'a,
    {
        let handle_width = 6_f32;

        // handle visuals: when hovering or dragging, show thicker line
        let handle: Element<'a, M> = {
            let lines = if self.dragging {
                column![text(" ").height(Length::Fixed(80.))]
            } else if self.hover_border {
                column![text(" ").height(Length::Fixed(80.))]
            } else {
                column![text(" ").height(Length::Fixed(80.))]
            };
            container(lines)
                .width(Length::Fixed(handle_width))
                .height(Length::Fill)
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
        }
        .into();

        let left: Element<'a, M> = left.into();
        let right: Element<'a, M> = right.into();

        let left: Element<'a, M> = row![left, handle]
            .width(Length::Fixed(self.panel_width))
            .height(Length::Fill)
            .spacing(0)
            .into();

        let content = row![left, right].width(Length::Fill).height(Length::Fill);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

#[derive(Debug, Clone)]
pub enum ResizeableMessage {
    /// A raw iced-native event so we can inspect mouse move/press/release
    EventOccurred(iced::Event),

    /// TODO: update hover state when hovering sidebar with mouse
    UpdateHover(bool),
}
