use crossterm::event::KeyCode;
use ratatui::{
    style::{Color, Style},
    widgets::{Block, List, ListItem, ListState},
};
use todoist_sdk::types::project::Project;
use todoist_sdk::types::{Color as TodoistColor, Id};

use crate::{
    action::Action,
    app::TODAY_PROJECT,
    components::{Component, Focusable, ScrollStep, ScrollableList},
};

#[derive(Debug, PartialEq, Eq)]
pub enum SidebarItem {
    Inbox(Project),
    Today(Project),
    UserProject(Project),
    Divider,
}

impl SidebarItem {
    fn from_project(value: Project, inbox_project_id: &Id) -> Self {
        if value.id == *inbox_project_id {
            Self::Inbox(value)
        } else if value.id == TODAY_PROJECT.id {
            Self::Today(value)
        } else {
            Self::UserProject(value)
        }
    }
}

#[derive(Debug)]
pub struct Sidebar {
    pub focused: bool,
    selected_index: usize,
    items: Vec<SidebarItem>,
    state: ListState,
}

impl Sidebar {
    pub fn new(projects: Vec<Project>, inbox_project_id: &Id) -> Self {
        let selected_index = 0;
        let state = ListState::default().with_selected(Some(selected_index));

        let mut items: Vec<SidebarItem> = projects
            .into_iter()
            .map(|p| SidebarItem::from_project(p, inbox_project_id))
            .collect();
        items.push(SidebarItem::Divider);

        items.sort_by_key(|i| match i {
            SidebarItem::Inbox(_) => 0,
            SidebarItem::Today(_) => 1,
            SidebarItem::Divider => 2,
            SidebarItem::UserProject(_) => 3,
        });

        let focused = false;
        Self {
            focused,
            selected_index,
            items,
            state,
        }
    }

    pub const fn select_item(&mut self, index: usize) {
        self.selected_index = index;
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
                    SidebarItem::Inbox(p) | SidebarItem::Today(p) | SidebarItem::UserProject(p) => {
                        (p.name.clone(), Style::default().fg(to_tui_color(&p.color)))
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
