use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style, Stylize},
    text::{Line, Span, Text},
    widgets::{Block, List, ListItem, ListState},
};
use todoist_sdk::types::{
    Id,
    task::{DueDate, Task},
};

use crate::{
    action::Action,
    components::{Component, Focusable, KeyHint, ScrollableList},
};

#[derive(Debug, Clone)]
pub enum Filter {
    Today,
    Project(Id),
}

impl Filter {
    fn matches(&self, task: &Task) -> bool {
        let today = DueDate::from_date(chrono::Local::now().date_naive());
        match self {
            Self::Today => task.due == Some(today),
            Self::Project(id) => task.project_id == *id,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TaskList {
    pub focused: bool,
    pub tasks: Vec<Task>,
    pub filter: Filter,
    state: ListState,
}

impl TaskList {
    pub fn new(tasks: Vec<Task>, filter: Filter) -> Self {
        let state = ListState::default().with_selected(Some(0));
        let focused = true;
        Self {
            focused,
            tasks,
            filter,
            state,
        }
    }

    pub fn focused_task(&self) -> Option<&Task> {
        self.visible_tasks().get(self.state.selected()?).copied()
    }

    fn visible_tasks(&self) -> Vec<&Task> {
        self.tasks
            .iter()
            .filter(|t| self.filter.matches(t))
            .collect()
    }
}

impl Component for TaskList {
    fn draw(&self, frame: &mut Frame, area: Rect) {
        let items = self.visible_tasks().into_iter().map(|t| {
            let checkbox = Span::from("[ ] ");
            let indent = " ".repeat(checkbox.width());

            let mut lines = vec![Line::from(vec![checkbox, Span::from(&t.content)])];
            if !t.description.is_empty() {
                let desc = Line::from(format!("{indent}{}", t.description)).dark_gray();
                lines.push(desc);
            }

            ListItem::new(Text::from(lines))
        });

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
        self.visible_tasks().len()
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
