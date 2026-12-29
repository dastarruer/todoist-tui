use std::collections::HashSet;

use crossterm::event::KeyCode;
use ratatui::{
    buffer::CellWidth,
    style::{Color, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, List, ListItem, ListState},
};
use todoist_sdk::types::{Id, project::Project};

use crate::{
    action::Action,
    components::{Component, Focusable, KeyHint, ScrollStep, ScrollableList, to_tui_color},
};

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum SidebarItem {
    Inbox,
    Today,
    Project(Id),
    Divider,
}

#[derive(Debug, Clone)]
struct Row {
    item: SidebarItem,
    has_children: bool,
}

impl Row {
    const fn new(item: SidebarItem, has_children: bool) -> Self {
        Self { item, has_children }
    }

    fn to_list_item(
        &self,
        projects: &[Project],
        collapsed: &HashSet<Id>,
        width: usize,
    ) -> ListItem<'static> {
        match &self.item {
            SidebarItem::Inbox => {
                ListItem::new(Span::from("Inbox").style(Style::default().fg(Color::Gray)))
            }
            SidebarItem::Today => {
                ListItem::new(Span::from("Today").style(Style::default().fg(Color::Green)))
            }
            SidebarItem::Divider => ListItem::new(
                Span::from("-".repeat(20)).style(Style::default().fg(Color::DarkGray)),
            ),
            SidebarItem::Project(id) => {
                let project = projects
                    .iter()
                    .find(|p| &p.id == id)
                    .expect("project should exist");

                let indent = Span::styled(
                    "| ".repeat(depth(project, projects)),
                    Style::default().fg(Color::DarkGray),
                );

                let caret = if collapsed.contains(id) {
                    ">"
                } else if self.has_children {
                    "v"
                } else {
                    " "
                };

                let caret = Span::styled(caret, Style::default().fg(Color::DarkGray));

                let used = indent
                    .width()
                    .saturating_add(usize::from(project.name.cell_width()));
                let pad = width.saturating_sub(used.saturating_add(caret.width()));

                let spans = vec![
                    indent,
                    Span::from(project.name.clone()).fg(to_tui_color(project.color)),
                    Span::raw(" ".repeat(pad)),
                    caret,
                ];

                ListItem::new(Line::from(spans))
            }
        }
    }
}

pub struct SidebarProps<'a> {
    pub projects: &'a [Project],
}

#[derive(Debug)]
pub struct Sidebar {
    focused: bool,
    /// All projects that are collapsed. Child projects whose parents are
    /// collapsed are hidden.
    collapsed: HashSet<Id>,
    state: ListState,
    visible: Vec<Row>,
}

impl Sidebar {
    pub fn new() -> Self {
        let state = ListState::default().with_selected(Some(0));
        let focused = false;
        let collapsed = HashSet::new();

        Self {
            focused,
            collapsed,
            state,
            visible: Vec::new(),
        }
    }

    /// Checks if a project should be visible based on the sidebar's collapse
    /// state.
    fn is_visible(&self, project: &Project, projects: &[Project]) -> bool {
        let mut current = project.parent_id.as_ref();
        while let Some(parent_id) = current {
            if self.collapsed.contains(parent_id) {
                return false;
            }
            current = projects
                .iter()
                .find(|p| &p.id == parent_id)
                .and_then(|p| p.parent_id.as_ref());
        }
        true
    }

    fn rows(&self, projects: &[Project]) -> Vec<Row> {
        let mut rows = vec![
            Row::new(SidebarItem::Inbox, false),
            Row::new(SidebarItem::Today, false),
            Row::new(SidebarItem::Divider, false),
        ];
        rows.extend(
            projects
                .iter()
                .filter(|p| self.is_visible(p, projects) && &p.name != "Inbox")
                .map(|p| {
                    let has_children = projects.iter().any(|c| c.parent_id.as_ref() == Some(&p.id));
                    Row::new(SidebarItem::Project(p.id.clone()), has_children)
                }),
        );
        rows
    }

    fn toggle(&mut self, project_id: Id) {
        if !self.collapsed.remove(&project_id) {
            self.collapsed.insert(project_id);
        }
    }
}

impl Component for Sidebar {
    type Props<'a> = SidebarProps<'a>;

    fn draw(
        &mut self,
        frame: &mut ratatui::prelude::Frame,
        area: ratatui::prelude::Rect,
        extra: Self::Props<'_>,
    ) {
        let selected = self.state.selected();
        let item_width = area.width.saturating_sub(2).into(); // remove 2 chars to take into account the borders

        let visible = self.rows(extra.projects);
        self.visible.clone_from(&visible);

        let items: Vec<ListItem> = visible
            .into_iter()
            .map(|r| r.to_list_item(extra.projects, &self.collapsed, item_width))
            .enumerate()
            .map(|(i, mut item)| {
                if Some(i) == selected {
                    item = item.style(Style::default().bg(Color::DarkGray));
                }
                item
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

        frame.render_stateful_widget(sidebar, area, &mut self.state);
    }

    fn handle_key(&mut self, event: crossterm::event::KeyEvent) -> Option<crate::action::Action> {
        let item = self.visible.get(self.selected()?)?.item.clone();

        match event.code {
            KeyCode::Char('k') => {
                self.scroll_up();
                Some(Action::OpenProject(item))
            }
            KeyCode::Char('j') => {
                self.scroll_down();
                Some(Action::OpenProject(item))
            }
            KeyCode::Char('l') => Some(Action::FocusTaskList),
            KeyCode::Char(' ') => {
                if let SidebarItem::Project(id) = item {
                    self.toggle(id);
                }
                None
            }
            _ => None,
        }
    }

    fn keybinds(&self) -> Vec<KeyHint> {
        let mut binds = vec![KeyHint::new("j/k", "move")];

        if let Some(selected) = self.selected()
            && let Some(focused) = self.visible.get(selected)
            && let SidebarItem::Project(id) = &focused.item
        {
            if self.collapsed.contains(id) {
                binds.push(KeyHint::new("space", "reveal"));
            } else if focused.has_children {
                binds.push(KeyHint::new("space", "collapse"));
            }
        }
        binds
    }
}

impl ScrollableList for Sidebar {
    fn item_count(&self) -> usize {
        self.visible.len()
    }

    fn selected(&self) -> Option<usize> {
        self.state.selected()
    }

    fn select(&mut self, index: Option<usize>) {
        self.state.select(index);
    }

    fn step(&self, from: Option<usize>, step: ScrollStep, len: usize) -> usize {
        if len == 0 {
            return 0;
        }
        let mut i = from.unwrap_or(0);

        loop {
            i = match step {
                ScrollStep::Forward => (i.saturating_add(1)).rem_euclid(len),
                ScrollStep::Backward => (i.saturating_add(len.saturating_sub(1))).rem_euclid(len),
            };
            if self
                .visible
                .get(i)
                .is_some_and(|r| !matches!(r.item, SidebarItem::Divider))
            {
                return i;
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

    fn is_focused(&self) -> bool {
        self.focused
    }
}

fn depth(project: &Project, projects: &[Project]) -> usize {
    let mut depth: usize = 0;
    let mut current = project.parent_id.as_ref();
    while let Some(parent_id) = current {
        depth = depth.saturating_add(1);
        current = projects
            .iter()
            .find(|p| &p.id == parent_id)
            .and_then(|p| p.parent_id.as_ref());
    }
    depth
}
