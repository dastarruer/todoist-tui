use crate::components::{Component, KeyHint};
use ratatui::{
    style::Stylize,
    text::{Line, Span},
    widgets::Paragraph,
};

#[derive(Debug)]
pub struct KeybindHints {
    hints: Vec<KeyHint>,
    hidden: bool,
}

impl KeybindHints {
    pub const fn new() -> Self {
        Self {
            hints: Vec::new(),
            hidden: false,
        }
    }

    pub fn replace(&mut self, hints: Vec<KeyHint>) {
        self.hints = hints;
    }

    /// Show keybind hints.
    pub const fn hide(&mut self) {
        self.hidden = true;
    }

    /// Show keybind hints.
    pub const fn show(&mut self) {
        self.hidden = false;
    }

    /// Return all keybind hints as a `Vec<Span>` to be used in ratatui
    /// components.
    fn spans(&self) -> Vec<Span<'_>> {
        let mut spans = self
            .hints
            .iter()
            .flat_map(|k| {
                [
                    Span::from(format!("{}: ", k.action)).blue(),
                    Span::from(format!("<{}>", k.key)).blue(),
                    Span::from(String::from(" | ")).dark_gray(),
                ]
            })
            .collect::<Vec<Span>>();
        spans.pop(); // remove last separator
        spans
    }
}

impl Component for KeybindHints {
    fn draw(&mut self, frame: &mut ratatui::prelude::Frame, area: ratatui::prelude::Rect) {
        if self.hidden {
            return;
        }

        let hints = Paragraph::new(Line::from(self.spans()));
        frame.render_widget(hints, area);
    }

    // no keybinds to be handled!
    #[allow(unused_variables)]
    fn handle_key(&mut self, event: crossterm::event::KeyEvent) -> Option<crate::action::Action> {
        None
    }

    fn keybinds(&self) -> Vec<KeyHint> {
        Vec::new()
    }
}
