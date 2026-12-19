use chrono::{Datelike, Local, NaiveDate};
use crossterm::event::{KeyCode, KeyEvent};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd, TextMergeStream};
use ratatui::{
    Frame,
    layout::{Constraint, Rect},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span, Text},
    widgets::{Block, Cell, Row, Table, TableState},
};
use todoist_sdk::types::{
    Id, Priority,
    label::Label,
    task::{DueDate, DueDateType, Task, TaskDurationUnit},
};

use crate::{
    action::Action,
    components::{Component, Focusable, KeyHint, ScrollableList, to_tui_color},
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
    labels: Vec<Label>,
    state: TableState,
}

impl TaskList {
    pub fn new(tasks: Vec<Task>, filter: Filter, labels: Vec<Label>) -> Self {
        let state = TableState::default().with_selected(Some(0));
        let focused = true;
        Self {
            focused,
            tasks,
            filter,
            labels,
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

    fn convert_task_to_row(&self, t: &Task) -> Row<'_> {
        let priority_color = match &t.priority {
            Priority::P1 => Color::Red,
            Priority::P2 => Color::Yellow,
            Priority::P3 => Color::Blue,
            Priority::NoPriority => Color::Gray,
        };

        let checkbox = Span::from("☐").fg(priority_color);
        let title = format_md(&t.content)
            .lines
            .into_iter()
            .next()
            .expect("title should have at least one line");

        let mut labels: Vec<&Label> = t
            .labels
            .iter()
            .map(|l| {
                self.labels
                    .iter()
                    .find(|label| &label.name == l)
                    .expect("list of user labels should contain label from task")
            })
            .collect();
        labels.sort_by_key(|label| label.order_key.as_ref());
        let labels = labels.into_iter().enumerate().map(|(i, l)| {
            let sep = if i < t.labels.len().saturating_sub(1) {
                ", "
            } else {
                ""
            };

            Span::from(format!("@{}{sep}", l.name))
                .style(Style::default().fg(to_tui_color(&l.color)))
        });

        let mut first_cell = Line::from(vec![checkbox, Span::raw(" ")]);
        first_cell.extend(title.spans);
        first_cell.push_span(Span::raw(" "));
        first_cell.extend(labels);

        let due_cell = t.due.as_ref().map_or_else(Span::default, |d: &DueDate| {
            let due = match d.to_datetime().expect("due should be a valid date") {
                DueDateType::FullDay(d) => d,
                DueDateType::FloatingDateTime(dt) => dt.date(),
                DueDateType::DateTimeTimezone(dt) => dt.with_timezone(&Local).date_naive(),
            };

            let (due, color) = to_natural_language_string(due);
            Span::from(format!("◷ {due}")).fg(color)
        });

        let duration_cell = t.duration.map_or_else(Span::default, |d| {
            let unit = match d.unit {
                TaskDurationUnit::Minute => "m",
                TaskDurationUnit::Day => "d",
            };
            let string = format!("⧗ {}{unit}", d.amount);

            if let Some(color) = due_cell.style.fg {
                Span::from(string).fg(color)
            } else {
                Span::from(string)
            }
        });

        Row::new([
            Cell::from(first_cell),
            Cell::from(due_cell),
            Cell::from(duration_cell),
        ])
    }
}

impl Component for TaskList {
    fn draw(&self, frame: &mut Frame, area: Rect) {
        let rows = self
            .visible_tasks()
            .into_iter()
            .map(|t| self.convert_task_to_row(t));

        let highlight = if self.focused {
            Style::new().bg(Color::DarkGray)
        } else {
            Style::default()
        };

        let table = Table::new(
            rows,
            [
                Constraint::Percentage(85),
                Constraint::Fill(2),
                Constraint::Fill(1), // duration cell should be shorter than due
            ],
        )
        .block(Block::bordered())
        .highlight_symbol("> ")
        .row_highlight_style(highlight);

        frame.render_stateful_widget(table, area, &mut self.state.clone());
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

    fn selected(&self) -> Option<usize> {
        self.state.selected()
    }

    fn select(&mut self, index: Option<usize>) {
        self.state.select(index);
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

fn format_md(markdown: &str) -> Text<'static> {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_STRIKETHROUGH);

    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut current: Vec<Span<'static>> = Vec::new();
    let mut styles: Vec<Style> = vec![Style::default()];
    // None marks a bullet list, Some(n) is an ordered list with its next number
    let mut lists: Vec<Option<u64>> = Vec::new();
    let mut quote_depth: usize = 0;
    let mut in_code_block = false;

    for event in TextMergeStream::new(Parser::new_ext(markdown, options)) {
        match event {
            Event::Start(tag) => {
                let base = current_style(&styles);
                let style = match &tag {
                    Tag::Heading { .. } => base.add_modifier(Modifier::BOLD).fg(Color::Cyan),
                    Tag::Emphasis => base.add_modifier(Modifier::ITALIC),
                    Tag::Strong => base.add_modifier(Modifier::BOLD),
                    Tag::Strikethrough => base.add_modifier(Modifier::CROSSED_OUT),
                    Tag::Link { .. } => base.fg(Color::Blue).add_modifier(Modifier::UNDERLINED),
                    Tag::CodeBlock(_) => {
                        in_code_block = true;
                        base.fg(Color::Green)
                    }
                    _ => base,
                };
                styles.push(style);

                match tag {
                    Tag::BlockQuote(_) => quote_depth = quote_depth.saturating_add(1),
                    Tag::List(start) => lists.push(start),
                    Tag::Item => {
                        let indent = "  ".repeat(lists.len().saturating_sub(1));
                        let marker = match lists.last_mut() {
                            Some(Some(n)) => {
                                let marker = format!("{n}. ");
                                *n = n.saturating_add(1);
                                marker
                            }
                            _ => "• ".to_string(),
                        };
                        current.push(Span::styled(format!("{indent}{marker}"), base));
                    }
                    _ => {}
                }
            }

            Event::End(end) => {
                styles.pop();
                match end {
                    TagEnd::Paragraph | TagEnd::Heading(_) => {
                        flush(&mut current, &mut lines, quote_depth);
                        lines.push(Line::default());
                    }
                    TagEnd::CodeBlock => {
                        in_code_block = false;
                        flush(&mut current, &mut lines, quote_depth);
                        lines.push(Line::default());
                    }
                    TagEnd::Item => flush(&mut current, &mut lines, quote_depth),
                    TagEnd::BlockQuote(_) => {
                        flush(&mut current, &mut lines, quote_depth);
                        quote_depth = quote_depth.saturating_sub(1);
                    }
                    TagEnd::List(_) => {
                        lists.pop();
                    }
                    _ => {}
                }
            }

            Event::Text(text) => {
                let style = current_style(&styles);
                if in_code_block {
                    // Each source line gets its own row
                    for line in text.lines() {
                        current.push(Span::styled(line.to_string(), style));
                        flush(&mut current, &mut lines, quote_depth);
                    }
                } else {
                    current.push(Span::styled(text.to_string(), style));
                }
            }

            Event::Code(code) => {
                let style = current_style(&styles).fg(Color::Yellow);
                current.push(Span::styled(code.to_string(), style));
            }

            Event::SoftBreak => current.push(Span::raw(" ")),
            Event::HardBreak => flush(&mut current, &mut lines, quote_depth),

            Event::Rule => lines.push(Line::from(Span::styled(
                "─".repeat(20),
                Style::default().fg(Color::DarkGray),
            ))),

            _ => {}
        }
    }

    flush(&mut current, &mut lines, quote_depth);
    while lines.last().is_some_and(|l| l.spans.is_empty()) {
        lines.pop();
    }

    Text::from(lines)
}

fn current_style(styles: &[Style]) -> Style {
    styles.last().copied().unwrap_or_default()
}

fn flush(current: &mut Vec<Span<'static>>, lines: &mut Vec<Line<'static>>, quote_depth: usize) {
    if current.is_empty() {
        return;
    }
    let mut spans = Vec::with_capacity(current.len().saturating_add(1));
    if quote_depth > 0 {
        spans.push(Span::styled(
            "│ ".repeat(quote_depth),
            Style::default().fg(Color::DarkGray),
        ));
    }
    spans.append(current);
    lines.push(Line::from(spans));
}

fn to_natural_language_string(date: NaiveDate) -> (String, Color) {
    let today = Local::now().date_naive();
    let days = date
        .num_days_from_ce()
        .saturating_sub(today.num_days_from_ce());

    match days {
        0 => (String::from("Today"), Color::Green),
        1 => (String::from("Tomorrow"), Color::Yellow),
        -1 => (String::from("Yesterday"), Color::Red),
        d if d < -1 => (date.format("%b %-d").to_string(), Color::Red), // overdue
        2..=6 => (date.format("%A").to_string(), Color::LightMagenta),
        _ => (format_month_day(date, today), Color::Gray),
    }
}

fn format_month_day(date: NaiveDate, today: NaiveDate) -> String {
    if date.year() == today.year() {
        date.format("%b %-d").to_string()
    } else {
        date.format("%b %-d, %Y").to_string()
    }
}
