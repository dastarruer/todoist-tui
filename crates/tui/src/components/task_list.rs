use chrono::{Datelike, Local};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    buffer::CellWidth,
    layout::Rect,
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span, Text},
    widgets::{Block, List, ListItem, ListState},
};
use todoist_sdk::types::{
    Id,
    task::{DueDate, DueDateType, Task, TaskDuration, TaskDurationUnit},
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

    fn due_date_span(
        due: &DueDate,
        duration: Option<TaskDuration>,
    ) -> color_eyre::Result<Span<'static>> {
        // 'Yesterday' is the longest possible date string that can be returned
        let max_width = "Yesterday".cell_width();

        let date = match due.to_datetime()? {
            DueDateType::FullDay(d) => d,
            DueDateType::FloatingDateTime(dt) => dt.date(),
            DueDateType::DateTimeTimezone(dt) => dt.with_timezone(&Local).date_naive(),
        };
        let today = Local::now().date_naive();
        let days = date
            .num_days_from_ce()
            .saturating_sub(today.num_days_from_ce());

        let (due, color) = match days {
            0 => (String::from("Today"), Color::Green),
            1 => (String::from("Tomorrow"), Color::Yellow),
            -1 => (String::from("Yesterday"), Color::Red),
            d if d < -1 => (date.format("%b %-d").to_string(), Color::Red), // overdue
            2..=6 => (date.format("%A").to_string(), Color::LightMagenta),
            _ => (date.format("%b %-d").to_string(), Color::Gray),
        };

        let duration = duration.map_or_else(String::new, |d| {
            let unit = match d.unit {
                TaskDurationUnit::Minute => "m",
                TaskDurationUnit::Day => "d",
            };
            format!(
                "{}{unit} ·{}",
                d.amount,
                " ".repeat(usize::from(max_width.saturating_sub(due.cell_width())))
            )
        });

        Ok(Span::styled(
            format!("{duration}{due}"),
            Style::default().fg(color).add_modifier(Modifier::ITALIC),
        ))
    }
}

impl Component for TaskList {
    fn draw(&self, frame: &mut Frame, area: Rect) {
        let items = self.visible_tasks().into_iter().map(|t| {
            let checkbox = Span::from("[ ] ");
            let indent = " ".repeat(checkbox.width());

            let content = Span::from(&t.content);
            let right = t.due.as_ref().map_or_else(
                || Some(Span::raw("")),
                |d| Self::due_date_span(d, t.duration).ok(),
            );

            let right_width: usize = right.iter().map(Span::width).sum();
            let border_width_plus_padding = 2 + 1;
            let used = checkbox.width().saturating_add(
                content
                    .width()
                    .saturating_add(right_width.saturating_add(border_width_plus_padding)),
            );
            let pad = usize::from(area.width).saturating_sub(used);

            let mut lines = vec![checkbox, content, Span::raw(" ".repeat(pad))];
            lines.extend(right);
            let mut lines = vec![Line::from(lines)];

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
