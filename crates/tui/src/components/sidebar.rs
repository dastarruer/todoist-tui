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
    components::{Component, Focusable, ScrollableList},
};

#[derive(Debug)]
pub enum SidebarProject {
    Inbox(Project),
    Today(Project),
    UserProject(Project),
}

impl SidebarProject {
    fn from_project(value: Project, inbox_project_id: &Id) -> Self {
        if value.id == *inbox_project_id {
            Self::Inbox(value)
        } else if value.id == TODAY_PROJECT.id {
            Self::Today(value)
        } else {
            Self::UserProject(value)
        }
    }

    const fn project(&self) -> &Project {
        match self {
            Self::Inbox(p) | Self::Today(p) | Self::UserProject(p) => p,
        }
    }
}

#[derive(Debug)]
pub struct Sidebar {
    pub focused: bool,
    selected_index: usize,
    projects: Vec<SidebarProject>,
    state: ListState,
}

impl Sidebar {
    pub fn new(projects: Vec<Project>, inbox_project_id: &Id) -> Self {
        let selected_index = 0;
        let state = ListState::default().with_selected(Some(selected_index));
        let projects = projects
            .into_iter()
            .map(|p| SidebarProject::from_project(p, inbox_project_id))
            .collect();

        let focused = false;
        Self {
            focused,
            selected_index,
            projects,
            state,
        }
    }

    pub const fn select_item(&mut self, index: usize) {
        self.selected_index = index;
    }

    pub fn focused(&self) -> Option<&Project> {
        self.projects
            .get(self.state.selected()?)
            .map(SidebarProject::project)
    }

    pub const fn focused_index(&self) -> Option<usize> {
        self.state.selected()
    }
}

impl Component for Sidebar {
    fn draw(&self, frame: &mut ratatui::prelude::Frame, area: ratatui::prelude::Rect) {
        let mut project_items = Vec::with_capacity(self.projects.len());
        for (i, p) in self.projects.iter().enumerate() {
            let mut style = Style::default().fg(to_tui_color(&p.project().color));
            if i == self.selected_index {
                style = style.bg(Color::DarkGray);
            }

            // Dictate the order that projects are displayed in
            let project = ListItem::new(p.project().name.clone()).style(style);
            match p {
                SidebarProject::Inbox(_) => project_items.insert(0, project),
                SidebarProject::Today(_) => project_items.insert(1, project),
                SidebarProject::UserProject(_) => project_items.push(project),
            }
        }

        let highlight = if self.focused {
            Style::new().black().bg(Color::Yellow)
        } else {
            Style::default()
        };

        let sidebar = List::new(project_items)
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
        self.projects.len()
    }

    fn list_state(&mut self) -> &mut ListState {
        &mut self.state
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
