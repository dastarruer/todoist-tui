use crossterm::event::KeyCode;
use ratatui::{
    style::{Color, Style},
    widgets::{Block, List, ListItem, ListState},
};
use todoist_sdk::types::Color as TodoistColor;
use todoist_sdk::types::project::Project;

use crate::{
    action::Action,
    components::{Component, Focusable, KeyHint, ScrollStep, ScrollableList},
};

#[derive(Debug, PartialEq, Eq)]
pub enum SidebarItem {
    Inbox(Project),
    Today,
    UserProject(Project),
    Divider,
}

impl From<Project> for SidebarItem {
    fn from(value: Project) -> Self {
        if value.inbox_project {
            Self::Inbox(value)
        } else {
            Self::UserProject(value)
        }
    }
}

#[derive(Debug)]
pub struct Sidebar {
    pub focused: bool,
    items: Vec<SidebarItem>,
    state: ListState,
}

impl Sidebar {
    pub fn new(projects: Vec<Project>) -> Self {
        let selected_index = 0;
        let state = ListState::default().with_selected(Some(selected_index));

        let mut projects = projects;
        let inbox_pos = projects
            .iter()
            .position(|p| p.inbox_project)
            .expect("inbox project should exist");
        let inbox_project = projects.remove(inbox_pos);
        let mut items: Vec<SidebarItem> = vec![
            SidebarItem::Inbox(inbox_project),
            SidebarItem::Today,
            SidebarItem::Divider,
        ];
        items.extend(projects.into_iter().map(SidebarItem::UserProject));

        let focused = false;
        Self {
            focused,
            items,
            state,
        }
    }

    pub const fn select_item(&mut self, index: usize) {
        self.state.select(Some(index));
    }

    /// Note that this should never return `SidebarItem::Divider`, because
    /// dividers cannot be focused.
    pub fn focused(&self) -> Option<&SidebarItem> {
        self.items.get(self.state.selected()?)
    }

    pub const fn focused_index(&self) -> Option<usize> {
        self.state.selected()
    }
}

impl Component for Sidebar {
    fn draw(&self, frame: &mut ratatui::prelude::Frame, area: ratatui::prelude::Rect) {
        let selected = self.state.selected();
        let items: Vec<ListItem> = self
            .items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let (content, mut style) = match item {
                    SidebarItem::Inbox(p) | SidebarItem::UserProject(p) => {
                        (p.name.clone(), Style::default().fg(to_tui_color(&p.color)))
                    }
                    SidebarItem::Today => {
                        (String::from("Today"), Style::default().fg(Color::Green))
                    }
                    SidebarItem::Divider => ("-".repeat(20), Style::default().fg(Color::DarkGray)),
                };
                if Some(i) == selected {
                    style = style.bg(Color::DarkGray);
                }
                ListItem::new(content).style(style)
            })
            .collect();

        let highlight = if self.focused {
            Style::new().black().bg(Color::Yellow)
        } else {
            Style::default()
        };

        let sidebar = List::new(items)
            .block(Block::bordered())
            .highlight_style(highlight)
            .scroll_padding(1);

        frame.render_stateful_widget(sidebar, area, &mut self.state.clone());
    }

    fn handle_key(&mut self, event: crossterm::event::KeyEvent) -> Option<crate::action::Action> {
        match event.code {
            KeyCode::Char('k') => {
                self.scroll_up();
                None
            }
            KeyCode::Char('j') => {
                self.scroll_down();
                None
            }
            KeyCode::Char('l') => Some(Action::FocusTaskList),
            KeyCode::Enter => Some(Action::OpenProject),
            _ => None,
        }
    }

    fn keybinds(&self) -> Vec<KeyHint> {
        vec![KeyHint::new("j/k", "move")]
    }
}

impl ScrollableList for Sidebar {
    fn item_count(&self) -> usize {
        self.items.len()
    }

    fn list_state(&mut self) -> &mut ListState {
        &mut self.state
    }

    fn step(&self, from: Option<usize>, step: ScrollStep, len: usize) -> usize {
        match step {
            ScrollStep::Forward => {
                let mut i = match from {
                    Some(i) if i.saturating_add(1) >= len => 0, // wrap to top
                    Some(i) => i.saturating_add(1),
                    None => 0,
                };
                if self.items.get(i) == Some(&SidebarItem::Divider) {
                    i = i.saturating_add(1); // skip dividers
                }
                i
            }
            ScrollStep::Backward => {
                let mut i = match from {
                    Some(0) => len.saturating_sub(1), // wrap to bottom
                    Some(i) => i.saturating_sub(1),
                    None => 0,
                };
                if self.items.get(i) == Some(&SidebarItem::Divider) {
                    i = i.saturating_sub(1); // skip dividers
                }
                i
            }
        }
    }
}

impl Focusable for Sidebar {
    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

fn to_tui_color(c: &TodoistColor) -> Color {
    match c {
        TodoistColor::BerryRed => Color::Red,
        TodoistColor::Red | TodoistColor::Salmon | TodoistColor::Taupe => Color::LightRed,
        TodoistColor::Orange => Color::LightYellow,
        TodoistColor::Yellow => Color::Yellow,
        TodoistColor::OliveGreen | TodoistColor::Green => Color::Green,
        TodoistColor::LimeGreen => Color::LightGreen,
        TodoistColor::MintGreen => Color::LightCyan,
        TodoistColor::Teal => Color::Cyan,
        TodoistColor::SkyBlue | TodoistColor::LightBlue => Color::LightBlue,
        TodoistColor::Blue => Color::Blue,
        TodoistColor::Grape | TodoistColor::Violet => Color::Magenta,
        TodoistColor::Lavender | TodoistColor::Magenta => Color::LightMagenta,
        TodoistColor::Charcoal => Color::DarkGray,
        TodoistColor::Grey => Color::Gray,
        &_ => unreachable!(),
    }
}
