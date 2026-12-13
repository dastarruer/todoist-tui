use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style, Stylize},
    widgets::{Block, List, ListItem, ListState},
};
use todoist_sdk::types::task::Task;

use crate::{
    action::Action,
    components::{Component, Focusable, KeyHint, ScrollableList},
};

#[derive(Debug, Clone, Default)]
pub struct TaskList {
    pub focused: bool,
    pub tasks: Vec<Task>,
    state: ListState,
}

impl TaskList {
    pub fn new(tasks: Vec<Task>) -> Self {
        let state = ListState::default().with_selected(Some(0));
        let focused = true;
        Self {
            focused,
            tasks,
            state,
        }
    }

    pub fn focused_task(&self) -> Option<&Task> {
        // `.get()` here is more convenient
        self.tasks.get(self.state.selected()?)
    }
}

impl Component for TaskList {
    fn draw(&self, frame: &mut Frame, area: Rect) {
        let items = self
            .tasks
            .iter()
            .map(|t| ListItem::new(format!("[ ] {}", t.content.clone())));

        let highlight = if self.focused {
            Style::new().black().bg(Color::Yellow)
        } else {
            Style::default()
        };

        let list = List::new(items)
            .block(Block::bordered().gray())
            .style(Color::White)
            .highlight_style(highlight)
            .scroll_padding(1);

        frame.render_stateful_widget(list, area, &mut self.state.clone());
    }

    fn handle_key(&mut self, event: KeyEvent) -> Option<Action> {
        match event.code {
            KeyCode::Char('k') => {
                self.scroll_up();
                None
            }
            KeyCode::Char('j') => {
                self.scroll_down();
                None
            }
            KeyCode::Char('e') => Some(Action::OpenEditTaskPopup),
            KeyCode::Char('h') => Some(Action::FocusSidebar),
            KeyCode::Char('a') => Some(Action::OpenAddTaskPopup),
            KeyCode::Enter => Some(Action::CompleteTask),
            _ => None,
        }
    }

    fn keybinds(&self) -> Vec<KeyHint> {
        let mut binds = vec![KeyHint::new("j/k", "move"), KeyHint::new("a", "add")];
        if self.focused_task().is_some() {
            binds.push(KeyHint::new("e", "edit"));
        }
        binds
    }
}

impl ScrollableList for TaskList {
    fn item_count(&self) -> usize {
        self.tasks.len()
    }

    fn list_state(&mut self) -> &mut ListState {
        &mut self.state
    }
}

impl Focusable for TaskList {
    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}
