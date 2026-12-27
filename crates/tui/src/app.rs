use color_eyre::eyre::OptionExt;
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
};
use todoist_sdk::{
    APIClient, ResourceType,
    types::{Id, label::Label, project::Project, task::Task},
};

use crate::{
    action::Action,
    components::{
        Component, Focusable, KeyHint,
        keybind_hints::KeybindHints,
        sidebar::{Sidebar, SidebarItem, SidebarProps},
        task_list::{Filter, TaskList, TaskListProps},
    },
};

#[derive(Debug, PartialEq, Eq)]
pub enum Focus {
    TaskList,
    Sidebar,
}

#[derive(Debug)]
pub struct App<'a> {
    pub focus: Focus,
    pub should_quit: bool,
    hints: KeybindHints,
    inbox_id: Id,
    tasks: Vec<Task>,
    labels: Vec<Label>,
    projects: Vec<Project>,
    task_list: TaskList<'a>,
    sidebar: Sidebar,
}

impl App<'_> {
    pub async fn new(mut client: APIClient) -> color_eyre::Result<Self> {
        let resp = client
            .sync(vec![
                ResourceType::Items,
                ResourceType::Projects,
                ResourceType::User,
                ResourceType::Labels,
            ])
            .await?;

        let user = resp
            .user
            .ok_or_eyre("user not available on Todoist backend")?;
        let inbox_id = user.inbox_project_id;
        let tasks = resp.items.unwrap_or_default();
        let labels = resp.labels.unwrap_or_default();
        let projects = resp
            .projects
            .expect("projects should contain at least an Inbox project");

        let hints = KeybindHints::new();
        let sidebar = Sidebar::new();
        let task_list = TaskList::new(Filter::Project(inbox_id.clone()));

        let mut app = Self {
            focus: Focus::TaskList,
            should_quit: false,
            hints,
            inbox_id,
            tasks,
            projects,
            labels,
            task_list,
            sidebar,
        };
        app.refresh_keybinds();

        Ok(app)
    }

    pub fn tick(&mut self, event: KeyEvent) {
        match self.handle_key(event) {
            Some(Action::FocusSidebar) => {
                self.task_list.unfocus();
                self.sidebar.focus();
                self.focus = Focus::Sidebar;
            }
            Some(Action::FocusTaskList) => {
                self.sidebar.unfocus();
                self.task_list.focus();
                self.focus = Focus::TaskList;
            }
            Some(Action::OpenProject(item)) => {
                let filter = match item {
                    SidebarItem::Today => Filter::Today,
                    SidebarItem::Inbox => Filter::Project(self.inbox_id.clone()),
                    SidebarItem::Project(id) => Filter::Project(id),
                    SidebarItem::Divider => unreachable!(),
                };
                self.task_list.set_filter(filter);
            }
            Some(Action::Quit) => self.should_quit = true,
            None => {}
        }
        self.refresh_keybinds();
    }

    fn refresh_keybinds(&mut self) {
        let mut hints = match self.focus {
            Focus::Sidebar => self.sidebar.keybinds(),
            Focus::TaskList => self.task_list.keybinds(),
        };
        hints.push(KeyHint::new("q", "quit"));
        self.hints.replace(hints);
    }
}

impl Component for App<'_> {
    type Props<'a> = ();

    fn handle_key(&mut self, event: KeyEvent) -> Option<Action> {
        match event.code {
            KeyCode::Char('q') | KeyCode::Esc => return Some(Action::Quit),
            _ => {}
        }

        match self.focus {
            Focus::TaskList => self.task_list.handle_key(event),
            Focus::Sidebar => self.sidebar.handle_key(event),
        }
    }

    #[allow(unused_variables)]
    fn draw(&mut self, frame: &mut Frame, area: Rect, extra: Self::Props<'_>) {
        let [view_area, bind_hints_area] = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(95), Constraint::Max(10)])
            .areas(area);

        // Sidebar and tasks
        let [sidebar_area, tasks_area] = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(30), Constraint::Percentage(100)])
            .areas(view_area);

        let task_list_props = TaskListProps {
            tasks: &self.tasks,
            labels: &self.labels,
        };
        let sidebar_props = SidebarProps {
            projects: &self.projects,
        };

        self.task_list.draw(frame, tasks_area, task_list_props);
        self.sidebar.draw(frame, sidebar_area, sidebar_props);
        self.hints.draw(frame, bind_hints_area, ());
    }

    fn keybinds(&self) -> Vec<crate::components::KeyHint> {
        Vec::new()
    }
}
