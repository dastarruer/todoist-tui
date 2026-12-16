use chrono::{Datelike, Local, NaiveDate};
use crossterm::event::{KeyCode, KeyEvent};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd, TextMergeStream};
use ratatui::{
    Frame,
    buffer::CellWidth,
    layout::Rect,
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span, Text},
    widgets::{Block, List, ListItem, ListState},
};
use todoist_sdk::types::{
    Id, Priority,
    label::Label,
    task::{Deadline, DueDate, DueDateType, Task, TaskDuration, TaskDurationUnit},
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
    state: ListState,
}

impl TaskList {
    pub fn new(tasks: Vec<Task>, filter: Filter, labels: Vec<Label>) -> Self {
        let state = ListState::default().with_selected(Some(0));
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
}

impl Component for TaskList {
    fn draw(&self, frame: &mut Frame, area: Rect) {
        let inner_width = usize::from(area.width).saturating_sub(3); // minus borders + some left padding

        let items = self.visible_tasks().into_iter().map(|t| {
            let priority_color = match t.priority {
                Priority::P1 => Color::Red,
                Priority::P2 => Color::Blue,
                Priority::P3 => Color::Yellow,
                Priority::NoPriority => Color::Gray,
            };

            let checkbox = Span::from("[ ] ").fg(priority_color);
            let indent = Span::raw(" ".repeat(checkbox.width()));

            // Titles are one line, so keep only the first Line
            let title = format_md(&t.content)
                .lines
                .into_iter()
                .next()
                .unwrap_or_default();

            let right = t
                .due
                .as_ref()
                .and_then(|d| right_line(d, t.duration, t.deadline.as_ref()).ok());
            let right_width = right.as_ref().map_or(0, Line::width);

            let used = checkbox
                .width()
                .saturating_add(title.width().saturating_add(right_width));
            let pad = inner_width.saturating_sub(used);

            let mut spans = vec![checkbox];
            spans.extend(
                title
                    .spans
                    .into_iter()
                    .map(|s| s.patch_style(priority_color)),
            );
            spans.push(Span::raw(" ".repeat(pad)));
            spans.extend(right.map(|line| line.spans).unwrap_or_default());

            let mut lines = vec![Line::from(spans)];

            if !t.description.is_empty() {
                for line in format_md(&t.description).lines {
                    let mut spans = vec![indent.clone()];
                    spans.extend(
                        line.spans
                            .into_iter()
                            .map(|s| s.style(Style::default().dark_gray().bold().italic())),
                    );
                    lines.push(Line::from(spans));
                }
            }

            if !t.labels.is_empty() {
                let mut labels = t
                    .labels
                    .iter()
                    .map(|l| {
                        self.labels
                            .iter()
                            .find(|label| l == &label.name)
                            .expect("task label should exist")
                    })
                    .collect::<Vec<&Label>>();
                labels.sort_by_key(|l| l.order_key.as_ref());

                let mut spans = vec![indent.clone()];
                let mut first = true;
                for label in labels {
                    if first {
                        first = false;
                    } else {
                        spans.push(Span::raw(", ").dark_gray());
                    }

                    spans.push(
                        Span::from(format!("@{}", label.name))
                            .fg(to_tui_color(&label.color))
                            .add_modifier(Modifier::ITALIC),
                    );
                }

                lines.push(Line::from(spans).dark_gray());
            }

            ListItem::new(Text::from(lines))
        });

        let highlight = if self.focused {
            Style::new().bg(Color::DarkGray)
        } else {
            Style::default()
        };

        let list = List::new(items)
            .block(Block::bordered().gray())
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

fn right_line(
    due: &DueDate,
    duration: Option<TaskDuration>,
    deadline: Option<&Deadline>,
) -> color_eyre::Result<Line<'static>> {
    // '▦ Yesterday' is the longest possible date string that can be returned
    let max_date_width = "Yesterday".cell_width();

    let due = match due.to_datetime()? {
        DueDateType::FullDay(d) => d,
        DueDateType::FloatingDateTime(dt) => dt.date(),
        DueDateType::DateTimeTimezone(dt) => dt.with_timezone(&Local).date_naive(),
    };
    let (due, due_color) = to_nl_date_span(due);
    let due = format!(" {due}"); // leading space for deadline

    let taken = due.cell_width();
    let duration = duration.map_or_else(String::new, |d| {
        let unit = match d.unit {
            TaskDurationUnit::Minute => "m",
            TaskDurationUnit::Day => "d",
        };
        format!(
            "{}{unit} ·{}",
            d.amount,
            " ".repeat(usize::from(max_date_width.saturating_sub(taken)))
        )
    });

    let taken = due.cell_width();
    let (deadline, deadline_color) = deadline.map_or_else(
        || (String::new(), Color::Black),
        |d| {
            let (deadline, color) = to_nl_date_span(d.date);
            let deadline = format!(
                "deadline {deadline} ·{}",
                " ".repeat(usize::from(max_date_width.saturating_sub(taken)))
            );
            (deadline, color)
        },
    );

    Ok(Line::from(vec![
        Span::styled(
            deadline,
            Style::default()
                .fg(deadline_color)
                .add_modifier(Modifier::ITALIC),
        ),
        Span::styled(
            format!(" {duration}{due}"),
            Style::default()
                .fg(due_color)
                .add_modifier(Modifier::ITALIC),
        ),
    ]))
}

fn to_nl_date_span(date: NaiveDate) -> (String, Color) {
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
        _ => (date.format("%b %-d").to_string(), Color::Gray),
    }
}
