use std::collections::HashMap;

use chrono::{Datelike, Local, NaiveDate};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd, TextMergeStream};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span, Text},
    widgets::{Block, Cell, Paragraph, Row, Table, TableState, Tabs, Wrap},
};
use todoist_sdk::types::{
    Id, Priority,
    label::Label,
    task::{DueDate, Task, TaskDurationUnit},
};

use crate::{
    action::Action,
    components::{Component, Focusable, KeyHint, ScrollStep, ScrollableList, to_tui_color},
};

#[derive(Debug, Clone, Hash, PartialEq, Eq)]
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
    pub tasks: Vec<Task>,
    filter: Filter,
    labels: Vec<Label>,
    state: HashMap<Filter, TableState>,
    focused: bool,
    info_pane: Option<TaskInfo>,
}

impl TaskList {
    pub fn new(tasks: Vec<Task>, filter: Filter, labels: Vec<Label>) -> Self {
        let state = HashMap::new();
        let focused = true;
        let info_pane = tasks.first().map(|t| TaskInfo::new(t.clone()));

        let mut list = Self {
            focused,
            tasks,
            filter: filter.clone(),
            labels,
            state,
            info_pane,
        };

        list.set_filter(filter);
        list
    }

    pub fn set_filter(&mut self, filter: Filter) {
        self.state
            .entry(filter.clone())
            .or_insert_with(|| TableState::default().with_selected(Some(0)));
        self.filter = filter;
    }

    pub fn focused_task(&self) -> Option<&Task> {
        self.visible_tasks().get(self.selected()?).copied()
    }

    fn visible_tasks(&self) -> Vec<&Task> {
        self.tasks
            .iter()
            .filter(|t| self.filter.matches(t))
            .collect()
    }

    fn state(&mut self) -> &mut TableState {
        self.state
            .get_mut(&self.filter)
            .expect("at least one list should be visible at all times")
    }
}

impl Component for TaskList {
    fn draw(&mut self, frame: &mut Frame, area: Rect) {
        let [list_area, details_area] =
            Layout::vertical([Constraint::Percentage(60), Constraint::Fill(1)]).areas(area);

        let rows = self
            .visible_tasks()
            .into_iter()
            .map(|t| convert_task_to_row(t, &self.labels));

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

        let is_focused = self.focused;
        if let Some(info_pane) = self.info_pane.as_mut()
            && is_focused
        {
            info_pane.draw(frame, details_area);
            frame.render_stateful_widget(table, list_area, self.state());
        } else {
            frame.render_stateful_widget(table, area, self.state());
        }
    }

    fn handle_key(&mut self, event: KeyEvent) -> Option<Action> {
        if let Some(info_pane) = self.info_pane.as_mut()
            && info_pane.is_focused()
        {
            match info_pane.handle_key(event) {
                Some(Action::FocusTaskList) => info_pane.unfocus(),
                Some(action) => return Some(action),
                None => {}
            }
            return None;
        }

        match event.code {
            KeyCode::Char('k') => {
                self.scroll_up();
                None
            }
            KeyCode::Char('d') if event.modifiers.contains(KeyModifiers::CONTROL) => {
                self.info_pane
                    .as_mut()
                    .expect("info pane should exist")
                    .focus();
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
        let mut binds = vec![
            KeyHint::new("j/k", "move"),
            KeyHint::new("a", "add"),
            KeyHint::new("ctrl+d", "view details"),
        ];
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
        self.state
            .get(&self.filter)
            .expect("at least one list should be visible at all times")
            .selected()
    }

    fn select(&mut self, index: Option<usize>) {
        self.state
            .get_mut(&self.filter)
            .expect("at least one list should be visible at all times")
            .select(index);
        let selected = self
            .tasks
            .get(
                self.selected()
                    .expect("at least something should be selected"),
            )
            .expect("task should exist");

        if let Some(info_pane) = self.info_pane.as_mut() {
            info_pane.display_task(selected.clone());
        }
    }
}

impl Focusable for TaskList {
    fn focus(&mut self) {
        self.info_pane = self.focused_task().map(|t| TaskInfo::new(t.clone()));
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.info_pane = None;
        self.focused = false;
    }

    fn is_focused(&self) -> bool {
        self.focused
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum InfoTab {
    #[default]
    Description,
    Comments,
}

impl InfoTab {
    const fn toggle(&mut self) {
        *self = match self {
            Self::Description => Self::Comments,
            Self::Comments => Self::Description,
        };
    }

    const fn index(self) -> usize {
        match self {
            Self::Description => 0,
            Self::Comments => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum FocusedArea {
    Details(TableState),
    DescComments,
}

#[derive(Debug, Clone, Default)]
struct TaskInfo {
    task: Task,
    tab: InfoTab,
    state: HashMap<Task, FocusedArea>,
    focused: bool,
}

impl TaskInfo {
    fn new(task: Task) -> Self {
        let mut task_info = Self {
            task: task.clone(),
            ..Default::default()
        };
        task_info.display_task(task);

        task_info
    }

    fn detail_state(&mut self) -> Option<&mut TableState> {
        match self.state.get_mut(&self.task)? {
            FocusedArea::Details(state) => Some(state),
            FocusedArea::DescComments => None,
        }
    }

    fn display_task(&mut self, task: Task) {
        self.task = task.clone();
        self.state.entry(task).or_insert_with(|| {
            FocusedArea::Details(TableState::default().with_selected_cell(Some((0, 1))))
        }); // only highlight the righthand cells with values in them
    }
}

impl Component for TaskInfo {
    fn draw(&mut self, frame: &mut Frame, area: Rect) {
        // TODO: Show the actual names of these
        let project = Span::from(self.task.project_id.to_string());
        let section = self
            .task
            .section_id
            .as_ref()
            .map_or_else(Span::default, |i| Span::from(i.to_string()));
        let due = self.task.due.as_ref().map_or_else(Span::default, |d| {
            let (string, color) = to_natural_language_string(
                d.to_datetime()
                    .expect("due should be a valid date")
                    .to_naive_date(),
            );
            Span::from(string).fg(color)
        });
        let priority = match self.task.priority {
            Priority::P1 => "P1",
            Priority::P2 => "P2",
            Priority::P3 => "P3",
            Priority::NoPriority => "P4",
        };
        let priority = Span::from(priority).fg(priority_color(self.task.priority));

        // TODO: Apply configured label colors as well
        let labels = Line::from(
            self.task
                .labels
                .iter()
                .map(|name| Span::from(name.clone()))
                .collect::<Vec<Span<'static>>>(),
        );

        let detail_rows = [
            Row::new(vec![Cell::from(Span::from("Project")), Cell::from(project)]),
            Row::new(vec![Cell::from(Span::from("Section")), Cell::from(section)]),
            Row::new(vec![Cell::from(Span::from("Due")), Cell::from(due)]),
            Row::new(vec![
                Cell::from(Span::from("Priority")),
                Cell::from(priority),
            ]),
            Row::new(vec![Cell::from(Span::from("Labels")), Cell::from(labels)]),
        ];

        let block = Block::bordered();
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let [title_area, details_area] =
            Layout::vertical([Constraint::Length(2), Constraint::Fill(1)]).areas(inner);

        let [details_area, _spacer, desc_comments_area] = Layout::vertical([
            Constraint::Length(
                u16::try_from(detail_rows.len())
                    .expect("number of detail rows should be a valid u16"),
            ),
            Constraint::Length(1),
            Constraint::Fill(1),
        ])
        .areas(details_area);

        let title = Paragraph::new(format_md(&self.task.content).add_modifier(Modifier::BOLD))
            .wrap(Wrap { trim: false });
        frame.render_widget(title, title_area);

        let [tabs_area, content_area] =
            Layout::vertical([Constraint::Length(1), Constraint::Fill(1)])
                .areas(desc_comments_area);

        let tabs = Tabs::new(vec!["Description", "Comments"])
            .select(self.tab.index())
            .highlight_style(Style::new().add_modifier(Modifier::REVERSED));
        frame.render_widget(tabs, tabs_area);

        match self.tab {
            InfoTab::Description => {
                let mut desc =
                    Paragraph::new(format_md(&self.task.description)).wrap(Wrap { trim: false });
                if self.detail_state().is_none() {
                    desc = desc.style(Style::default().bg(Color::DarkGray));
                }

                frame.render_widget(desc, content_area);
            }
            InfoTab::Comments => {
                // comment support is not part of the sdk as of now
                todo!()
            }
        }

        let table = Table::new(
            detail_rows,
            [Constraint::Percentage(50), Constraint::Percentage(50)],
        )
        .cell_highlight_style(Style::default().bg(Color::DarkGray));

        let mut unfocused = TableState::default();
        let state = if self.is_focused() {
            self.detail_state().unwrap_or(&mut unfocused)
        } else {
            &mut unfocused
        };

        frame.render_stateful_widget(table, details_area, state);
    }

    fn handle_key(&mut self, event: KeyEvent) -> Option<Action> {
        match event.code {
            KeyCode::Char('j') => {
                self.scroll_down();
                None
            }
            KeyCode::Char('k') => {
                self.scroll_up();
                None
            }
            KeyCode::Char('d') if event.modifiers.contains(KeyModifiers::CONTROL) => {
                Some(Action::FocusTaskList)
            }
            _ => None,
        }
    }

    fn keybinds(&self) -> Vec<KeyHint> {
        Vec::new()
    }
}

impl ScrollableList for TaskInfo {
    fn item_count(&self) -> usize {
        // hardcoded because why bother
        5
    }

    fn selected(&self) -> Option<usize> {
        match self.state.get(&self.task)? {
            FocusedArea::Details(state) => state.selected(),
            FocusedArea::DescComments => None,
        }
    }

    fn select(&mut self, index: Option<usize>) {
        self.detail_state()
            .expect("task should have scroll state")
            .select(index);
    }

    fn scroll_up(&mut self) {
        let len = self.item_count();
        if len == 0 {
            return;
        }

        let i = self.step(self.selected(), ScrollStep::Backward, len);

        if i == len.saturating_sub(1) {
            self.state
                .insert(self.task.clone(), FocusedArea::DescComments);
        } else if self.state.get(&self.task) == Some(&FocusedArea::DescComments) {
            self.state.insert(
                self.task.clone(),
                FocusedArea::Details(
                    TableState::default().with_selected_cell(Some((len.saturating_sub(1), 1))),
                ),
            );
        } else {
            self.select(Some(i));
        }
    }

    fn scroll_down(&mut self) {
        let len = self.item_count();
        if len == 0 {
            return;
        }

        let i = self.step(self.selected(), ScrollStep::Forward, len);

        if i == len.saturating_sub(1) {
            self.state
                .insert(self.task.clone(), FocusedArea::DescComments);
        } else if self.state.get(&self.task) == Some(&FocusedArea::DescComments) {
            self.state.insert(
                self.task.clone(),
                FocusedArea::Details(TableState::default().with_selected_cell(Some((0, 1)))),
            );
        } else {
            self.select(Some(i));
        }
    }
}

impl Focusable for TaskInfo {
    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }

    fn is_focused(&self) -> bool {
        self.focused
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

const fn priority_color(priority: Priority) -> Color {
    match priority {
        Priority::P1 => Color::Red,
        Priority::P2 => Color::Yellow,
        Priority::P3 => Color::Blue,
        Priority::NoPriority => Color::Gray,
    }
}

fn convert_task_to_row(t: &Task, labels: &[Label]) -> Row<'static> {
    let priority_color = priority_color(t.priority);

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
            labels
                .iter()
                .find(|label| label.name == *l)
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

        Span::from(format!("@{}{sep}", l.name)).style(Style::default().fg(to_tui_color(l.color)))
    });

    let mut first_cell = Line::from(vec![checkbox, Span::raw(" ")]);
    first_cell.extend(title.spans);
    first_cell.push_span(Span::raw(" "));
    first_cell.extend(labels);

    let due_cell = t.due.as_ref().map_or_else(Span::default, |d: &DueDate| {
        let due = d
            .to_datetime()
            .expect("due should be a valid date")
            .to_naive_date();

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
