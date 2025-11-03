use iced::{
    Color, Element, Event,
    Length::{self, Fill},
    Point, Rectangle, Size,
    advanced::{
        Layout, Widget,
        layout::Node,
        renderer,
        widget::{Tree, tree},
    },
    border,
    mouse::{self, Button, Interaction},
};

pub struct Resizable<'a, Message, Theme, Renderer> {
    // width: Length,
    // height: Length,
    direction: ResizableDirection,
    divider_size: f32,
    a: Element<'a, Message, Theme, Renderer>,
    b: Element<'a, Message, Theme, Renderer>,
}

#[derive(Debug, Clone, Copy)]
pub enum ResizableDirection {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, Default)]
struct ResizableState {
    /// The x/y offset of the divider from the left/top of the widget.
    /// Always Some after resize.
    divider_offset: Option<f32>,
    dragging: bool,
}

impl<'a, Message, Theme, Renderer> From<Resizable<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(value: Resizable<'a, Message, Theme, Renderer>) -> Self {
        Self::new(value)
    }
}

const DEFAULT_DIVIDER_SIZE: f32 = 10.;

impl<'a, Message, Theme, Renderer> Resizable<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    pub fn new(
        up: impl Into<Element<'a, Message, Theme, Renderer>>,
        down: impl Into<Element<'a, Message, Theme, Renderer>>,
        direction: ResizableDirection,
    ) -> Self {
        let up: Element<'a, Message, Theme, Renderer> = up.into();
        let down: Element<'a, Message, Theme, Renderer> = down.into();

        Self {
            // height: Length::Fill,
            // width: Length::Fill,
            divider_size: DEFAULT_DIVIDER_SIZE,
            a: up,
            b: down,
            direction,
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Resizable<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn size(&self) -> iced::Size<Length> {
        iced::Size::new(Fill, Fill)
    }

    fn size_hint(&self) -> Size<Length> {
        self.size()
    }

    fn layout(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        renderer: &Renderer,
        limits: &iced::advanced::layout::Limits,
    ) -> iced::advanced::layout::Node {
        let max_size = limits.max();
        let state: &ResizableState = tree.state.downcast_ref();

        dbg!(&state);

        match self.direction {
            ResizableDirection::Horizontal => {
                let a_node = self.a.as_widget_mut().layout(
                    &mut tree.children[0],
                    renderer,
                    &limits.max_width(
                        match state.divider_offset {
                            Some(offset) => offset,
                            None => max_size.width / 2.0,
                        } - self.divider_size,
                    ),
                );

                let a_bounds = a_node.bounds();

                let a_total_x = a_bounds.x + a_bounds.width;

                let divider_node = Node::new(Size::new(self.divider_size, max_size.height))
                    .move_to(Point::new(a_total_x, a_bounds.y));

                let b_node = self
                    .b
                    .as_widget_mut()
                    .layout(
                        &mut tree.children[1],
                        renderer,
                        &limits.max_width(max_size.width - a_total_x - self.divider_size),
                    )
                    .move_to(Point::new(a_total_x + self.divider_size, a_bounds.y));

                let node = Node::with_children(max_size, vec![a_node, divider_node, b_node]);

                node
            }

            ResizableDirection::Vertical => {
                let a_node = self.a.as_widget_mut().layout(
                    &mut tree.children[0],
                    renderer,
                    &limits.max_height(
                        match state.divider_offset {
                            Some(offset) => offset,
                            None => max_size.height / 2.0,
                        } - self.divider_size,
                    ),
                );

                let a_bounds = a_node.bounds();

                let a_total_y = a_bounds.y + a_bounds.height;

                let divider_node = Node::new(Size::new(max_size.width, self.divider_size))
                    .move_to(Point::new(a_bounds.x, a_total_y));

                let b_node = self
                    .b
                    .as_widget_mut()
                    .layout(
                        &mut tree.children[1],
                        renderer,
                        &limits.max_height(max_size.height - a_total_y - self.divider_size),
                    )
                    .move_to(Point::new(a_bounds.x, a_total_y + self.divider_size));

                let node = Node::with_children(max_size, vec![a_node, divider_node, b_node]);

                node
            }
        }
    }

    fn draw(
        &self,
        tree: &iced::advanced::widget::Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::advanced::mouse::Cursor,
        viewport: &iced::Rectangle,
    ) {
        let mut children = layout.children();
        let a_node = children.next().unwrap();
        let divider = children.next().unwrap();
        let b_node = children.next().unwrap();

        self.a.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            a_node,
            cursor,
            viewport,
        );

        renderer.fill_quad(
            renderer::Quad {
                bounds: divider.bounds(),
                border: border::rounded(0.7),
                ..Default::default()
            },
            Color::from_rgba(0.5, 0.2, 0.5, 0.7),
        );

        self.b.as_widget().draw(
            &tree.children[1],
            renderer,
            theme,
            style,
            b_node,
            cursor,
            viewport,
        );
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ResizableState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ResizableState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.a), Tree::new(&self.b)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.a, &self.b]);
    }

    fn update(
        &mut self,
        state: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: iced::advanced::mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut iced::advanced::Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let mut children = layout.children();
        let a_layout = children.next().unwrap();
        let divider = children.next().unwrap();
        let b_layout = children.next().unwrap();

        let widget_state: &mut ResizableState = state.state.downcast_mut();

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(Button::Left)) => {
                if cursor.is_over(divider.bounds()) {
                    widget_state.dragging = true;
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(Button::Left)) => {
                if widget_state.dragging {
                    widget_state.dragging = false;
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position: _ }) => {
                if widget_state.dragging {
                    match self.direction {
                        ResizableDirection::Horizontal => {
                            widget_state.divider_offset = cursor
                                .position_in(layout.bounds())
                                .map(|point| point.x)
                                .or(widget_state.divider_offset);
                        }
                        ResizableDirection::Vertical => {
                            widget_state.divider_offset = cursor
                                .position_in(layout.bounds())
                                .map(|point| point.y)
                                .or(widget_state.divider_offset);
                        }
                    }
                    shell.invalidate_layout();
                    shell.request_redraw();
                }
            }
            _ => {} // Event::Keyboard(event) => todo!(),
                    // Event::Window(event) => todo!(),
                    // Event::Touch(event) => todo!(),
                    // Event::InputMethod(event) => todo!(),
        }

        self.a.as_widget_mut().update(
            &mut state.children[0],
            event,
            a_layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        self.b.as_widget_mut().update(
            &mut state.children[1],
            event,
            b_layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let mut children = layout.children();

        let up = self.a.as_widget().mouse_interaction(
            &tree.children[0],
            children.next().unwrap(),
            cursor,
            viewport,
            renderer,
        );

        match up {
            Interaction::None => {}
            _ => return up,
        }

        let divider = children.next().unwrap();

        if cursor.is_over(divider.bounds()) || tree.state.downcast_ref::<ResizableState>().dragging
        {
            return match self.direction {
                ResizableDirection::Horizontal => Interaction::ResizingHorizontally,
                ResizableDirection::Vertical => Interaction::ResizingVertically,
            };
        }

        let down = self.b.as_widget().mouse_interaction(
            &tree.children[1],
            children.next().unwrap(),
            cursor,
            viewport,
            renderer,
        );

        match down {
            Interaction::None => {}
            _ => return down,
        }

        mouse::Interaction::default()
    }

    fn operate(
        &mut self,
        state: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
        let mut children = layout.children();
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            self.a.as_widget_mut().operate(
                &mut state.children[0],
                children.next().unwrap(),
                renderer,
                operation,
            );
            children.next().unwrap();
            self.b.as_widget_mut().operate(
                &mut state.children[1],
                children.next().unwrap(),
                renderer,
                operation,
            );
        });
    }
}
