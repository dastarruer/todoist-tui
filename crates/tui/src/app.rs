use color_eyre::eyre::{OptionExt, bail};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
};
use todoist_sdk::{
    APIClient, ResourceType,
    command::{
        Command, CommandArgs,
        task::{AddTask, CompleteTask, UpdateTask},
    },
    types::{
        Id,
        task::{DueDate, Task},
        user::User,
    },
};

use crate::{
    action::Action,
    components::{
        Component, Focusable, KeyHint,
        keybind_hints::KeybindHints,
        popup::{Popup, add_task_popup::AddTaskPopup, edit_task_popup::EditTaskPopup},
        sidebar::{Sidebar, SidebarItem},
        task_list::TaskList,
    },
};

#[derive(Debug, PartialEq, Eq)]
pub enum Focus {
    TaskList,
    Sidebar,
    Popup,
}

#[derive(Debug)]
pub struct App<'a> {
    pub focus: Focus,
    pub should_quit: bool,
    hints: KeybindHints,
    tasks: Vec<Task>,
    inbox_id: Id,
    user: User,
    client: APIClient,
    task_list: TaskList,
    popup: Option<Popup<'a>>,
    sidebar: Sidebar,
}

impl App<'_> {
    pub async fn new(mut client: APIClient) -> color_eyre::Result<Self> {
        let resp = client
            .sync(vec![
                ResourceType::Items,
                ResourceType::Projects,
                ResourceType::User,
            ])
            .await?;

        let user = resp
            .user
            .ok_or_eyre("user not available on Todoist backend")?;
        let tasks = resp.items.unwrap_or_default();
        let projects = resp
            .projects
            .expect("projects should contain at least an Inbox project");

        let inbox_id = projects
            .iter()
            .find(|p| p.inbox_project)
            .expect("Inbox project should exist")
            .id
            .clone();

        let hints = KeybindHints::new();
        let sidebar = Sidebar::new(projects);
        let task_list = TaskList::new(tasks.clone());

        let mut app = Self {
            focus: Focus::TaskList,
            should_quit: false,
            hints,
            tasks,
            inbox_id,
            user,
            client,
            task_list,
            sidebar,
            popup: None,
        };
        app.refresh_keybinds();

        Ok(app)
    }

    pub async fn tick(&mut self, event: KeyEvent) -> color_eyre::Result<()> {
        match self.handle_key(event) {
            Some(Action::OpenAddTaskPopup) => self.start_adding_task(),
            Some(Action::ClosePopup) => self.close_popup(),
            Some(Action::OpenEditTaskPopup) => self.start_editing_task(
                self.task_list
                    .focused_task()
                    .expect("task should be highlighted to be able to edit")
                    .to_owned(),
            ),
            Some(Action::CompleteTask) => {
                if let Some(task) = self.task_list.focused_task() {
                    self.complete_task(task.clone()).await?;
                }
            }
            Some(Action::AddTask) => {
                let Some(Popup::AddTask(popup)) = self.popup.as_ref() else {
                    bail!("add task popup does not exist despite receiving `AddTask` action")
                };
                self.add_task(popup.content(), popup.desc(), popup.date_string())
                    .await?;
            }
            Some(Action::CompleteEditTask) => {
                let Some(Popup::EditTask(popup)) = self.popup.as_ref() else {
                    bail!(
                        "add task popup does not exist despite receiving `CompleteEditTask` action"
                    )
                };
                self.edit_task(
                    popup.id().clone(),
                    popup.content(),
                    popup.desc(),
                    popup.date_string(),
                )
                .await?;
            }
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
            Some(Action::OpenProject) => {
                self.task_list.tasks = match self
                    .sidebar
                    .focused()
                    .expect("project should be highighted to open")
                {
                    SidebarItem::Inbox => self
                        .tasks
                        .iter()
                        .filter(|t| t.project_id == self.inbox_id)
                        .cloned()
                        .collect(),
                    SidebarItem::Project((p, _)) => self
                        .tasks
                        .iter()
                        .filter(|t| t.project_id == self.sidebar.project(p).id)
                        .cloned()
                        .collect(),
                    SidebarItem::Today => {
                        let today = DueDate::from_date(chrono::Local::now().date_naive());
                        self.tasks
                            .iter()
                            .filter(|t| t.due.as_ref() == Some(&today))
                            .cloned()
                            .collect()
                    }
                    SidebarItem::Divider => unreachable!(),
                };

                let index = self
                    .sidebar
                    .focused_index()
                    .expect("project should be highlighted to open");
                self.sidebar.select_item(index);
            }
            Some(Action::Quit) => self.should_quit = true,
            None => {}
        }
        self.refresh_keybinds();
        Ok(())
    }

    fn refresh_keybinds(&mut self) {
        let mut hints = match self.focus {
            Focus::Sidebar => self.sidebar.keybinds(),
            Focus::TaskList => self.task_list.keybinds(),
            Focus::Popup => self.popup.as_ref().expect("popup should exist").keybinds(),
        };
        hints.push(KeyHint::new("q", "quit"));
        self.hints.replace(hints);
    }

    fn start_adding_task(&mut self) {
        self.hints.hide();
        self.focus = Focus::Popup;
        self.popup = Some(Popup::AddTask(AddTaskPopup::new()));
    }

    async fn add_task(
        &mut self,
        content: String,
        description: Option<String>,
        date_str: Option<String>,
    ) -> color_eyre::Result<()> {
        let due = date_str.map(DueDate::from_natural_language_string);
        let description = description.unwrap_or_default();
        let task = Task::builder()
            .content(content)
            .description(description)
            .project_id(self.inbox_id.clone())
            .user_id(self.user.id.clone())
            .maybe_due(due)
            .build();
        self.task_list.tasks.push(task.clone());

        let cmd = Command::<Box<dyn CommandArgs>>::new(Box::new(AddTask::from(task)));
        let resp = self.client.send(&[cmd]).await?;
        log::debug!("add task resp: {resp:#?}");

        self.close_popup();
        Ok(())
    }

    async fn edit_task(
        &mut self,
        id: Id,
        content: String,
        description: Option<String>,
        date_str: Option<String>,
    ) -> color_eyre::Result<()> {
        let due = date_str.map(DueDate::from_natural_language_string);
        let description = description.unwrap_or_default();
        let task = Task::builder()
            .id(id)
            .content(content)
            .description(description)
            .project_id(self.inbox_id.clone())
            .user_id(self.user.id.clone())
            .maybe_due(due)
            .build();

        let cmd = Command::<Box<dyn CommandArgs>>::new(Box::new(UpdateTask::from(task.clone())));
        let resp = self.client.send(&[cmd]).await?;
        log::debug!("add task resp: {resp:#?}");

        self.close_popup();
        self.update_tasklist(task);
        Ok(())
    }

    fn update_tasklist(&mut self, task: Task) {
        if let Some(t) = self.task_list.tasks.iter_mut().find(|t| t.id == task.id) {
            *t = task;
        }
    }

    async fn complete_task(&mut self, task: Task) -> color_eyre::Result<()> {
        self.task_list.tasks = self
            .tasks
            .iter()
            .filter(|t| t.id != task.id)
            .cloned()
            .collect();
        let cmd = Command::<Box<dyn CommandArgs>>::new(Box::new(CompleteTask::from(task)));
        let resp = self.client.send(&[cmd]).await?;
        log::debug!("add task resp: {resp:#?}");

        Ok(())
    }

    fn close_popup(&mut self) {
        self.hints.show();
        self.focus = Focus::TaskList;
        self.popup = None;
    }

    fn start_editing_task(&mut self, task: Task) {
        self.hints.hide();
        self.focus = Focus::Popup;
        self.popup = Some(Popup::EditTask(EditTaskPopup::new(task)));
    }
}

impl Component for App<'_> {
    fn handle_key(&mut self, event: KeyEvent) -> Option<Action> {
        if self.focus != Focus::Popup {
            match event.code {
                KeyCode::Char('q') | KeyCode::Esc => return Some(Action::Quit),
                _ => {}
            }
        }
        match self.focus {
            Focus::TaskList => self.task_list.handle_key(event),
            Focus::Sidebar => self.sidebar.handle_key(event),
            Focus::Popup => self.popup.as_mut()?.handle_key(event),
        }
    }

    #[allow(clippy::indexing_slicing)]
    fn draw(&self, frame: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(95), Constraint::Max(10)])
            .split(area);
        let bind_hints_area = chunks[1];
        let view_area = chunks[0];

        // Sidebar and tasks
        let view = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(30), Constraint::Percentage(100)])
            .split(view_area);
        let sidebar_area = view[0];
        let tasks_area = view[1];

        self.task_list.draw(frame, tasks_area);
        self.sidebar.draw(frame, sidebar_area);
        self.hints.draw(frame, bind_hints_area);

        if let Some(popup) = self.popup.as_ref() {
            popup.draw(frame, area);
        }
    }

    fn keybinds(&self) -> Vec<crate::components::KeyHint> {
        Vec::new()
    }
}
