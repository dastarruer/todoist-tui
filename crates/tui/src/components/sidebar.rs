use std::collections::HashMap;

use crossterm::event::KeyCode;
use indextree::{Arena, NodeId};
use ratatui::{
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, List, ListItem, ListState},
};
use todoist_sdk::types::Color as TodoistColor;
use todoist_sdk::types::project::Project;

use crate::{
    action::Action,
    components::{Component, Focusable, KeyHint, ScrollStep, ScrollableList},
};

#[derive(Debug, PartialEq, Eq)]
struct Roots(Vec<NodeId>);

impl Roots {
    fn new(mut roots: Vec<NodeId>, arena: &Arena<ProjectNode>) -> Self {
        roots.sort_by_key(|r| {
            let project = &arena.get(*r).expect("root should exist").get().project;
            &project.order_key
        });
        Self(roots)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ProjectTree {
    tree: Arena<ProjectNode>,
    roots: Roots,
    selected: Option<NodeId>,
}

impl ProjectTree {
    fn new(mut projects: Vec<Project>) -> Self {
        let mut tree = Arena::new();
        let mut roots = Vec::new();
        let mut by_id: HashMap<todoist_sdk::types::Id, NodeId> = HashMap::new();

        projects.sort_by_key(|p| p.child_order);

        for project in projects.clone() {
            let id = project.id.clone();
            let node = tree.new_node(ProjectNode::new(project));
            by_id.insert(id, node);
        }

        for project in projects {
            let node = by_id.get(&project.id).expect("project should exist");
            if let Some(parent_id) = project.parent_id {
                let parent = by_id.get(&parent_id).expect("parent project should exist");
                parent.append(*node, &mut tree);

                let parent = tree
                    .get_data_mut(*parent)
                    .expect("parent project should exist");
                parent.kind = NodeKind::Expanded;
            } else {
                roots.push(*node);
            }
        }

        let roots = Roots::new(roots, &tree);
        Self {
            tree,
            roots,
            selected: None,
        }
    }

    /// Returns a flattened list version of the project tree, along with their
    /// depth.
    fn flatten(&self) -> Vec<(NodeId, usize)> {
        fn walk(
            arena: &Arena<ProjectNode>,
            id: NodeId,
            depth: usize,
            out: &mut Vec<(NodeId, usize)>,
        ) {
            out.push((id, depth));

            for child in id.children(arena) {
                walk(arena, child, depth.saturating_add(1), out);
            }
        }

        let mut out = Vec::new();
        for &root in &self.roots.0 {
            walk(&self.tree, root, 0, &mut out);
        }
        out
    }

    /// Checks if a node should be visible based on its ancestors.
    fn is_visible(&self, node_id: NodeId) -> bool {
        // A node is visible when every ancestor is expanded.
        node_id
            .ancestors(&self.tree)
            .skip(1)
            .all(|ancestor| self.tree[ancestor].get().kind == NodeKind::Expanded)
    }

    /// Returns a flattened list of all visible nodes.
    fn visible(&self) -> Vec<(NodeId, usize)> {
        self.flatten()
            .into_iter()
            .filter(|(n, _)| self.is_visible(*n))
            .collect()
    }

    fn toggle(&mut self, node_id: NodeId) {
        let node = self
            .tree
            .get_data_mut(node_id)
            .expect("project should exist");
        node.kind = match node.kind {
            NodeKind::Collapsed => NodeKind::Expanded,
            NodeKind::Expanded => NodeKind::Collapsed,
            NodeKind::Leaf => NodeKind::Leaf,
        };
    }
}

#[derive(Debug, PartialEq, Eq, Clone)]
enum NodeKind {
    /// No children.
    Leaf,
    /// Has children, which are hidden.
    Collapsed,
    /// Has children, which are shown.
    Expanded,
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct ProjectNode {
    pub project: Project,
    selected: bool,
    kind: NodeKind,
}

impl ProjectNode {
    const fn new(project: Project) -> Self {
        Self {
            project,
            selected: false,
            kind: NodeKind::Leaf,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum SidebarItem {
    Inbox,
    Today,
    Project((NodeId, usize)),
    Divider,
}

#[derive(Debug)]
struct Row {
    item: SidebarItem,
}

impl Row {
    const fn new(item: SidebarItem) -> Self {
        Self { item }
    }

    fn to_list_item(&self, tree: &ProjectTree, width: usize) -> ListItem<'static> {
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
            SidebarItem::Project((node, depth)) => {
                let indent = "| ".repeat(*depth);

                let node = tree.tree.get_data(*node).expect("project should exist");
                let name = node.project.name.clone();

                let caret = match node.kind {
                    NodeKind::Collapsed => ">",
                    NodeKind::Expanded => "v",
                    NodeKind::Leaf => "",
                };

                let used = indent.chars().count().saturating_add(name.chars().count());
                let pad = width.saturating_sub(used.saturating_add(caret.chars().count()));

                let spans = vec![
                    Span::styled(indent, Style::default().fg(Color::DarkGray)),
                    Span::styled(name, Style::default().fg(to_tui_color(&node.project.color))),
                    Span::raw(" ".repeat(pad)),
                    Span::styled(caret, Style::default().fg(Color::DarkGray)),
                ];

                ListItem::new(Line::from(spans))
            }
        }
    }
}

#[derive(Debug)]
pub struct Sidebar {
    pub focused: bool,
    /// All items, whether they are visible or not.
    tree: ProjectTree,
    state: ListState,
}

impl Sidebar {
    pub fn new(mut projects: Vec<Project>) -> Self {
        let selected_index = 0;
        let state = ListState::default().with_selected(Some(selected_index));

        projects.retain(|p| !p.inbox_project);
        let tree = ProjectTree::new(projects);

        let focused = false;
        Self {
            focused,
            tree,
            state,
        }
    }

    pub const fn select_item(&mut self, index: usize) {
        self.state.select(Some(index));
    }

    /// Note that this should never return `SidebarItem::Divider`, because
    /// dividers cannot be focused.
    pub fn focused(&self) -> Option<SidebarItem> {
        self.rows()
            .into_iter()
            .map(|r| r.item)
            .nth(self.state.selected()?)
    }

    pub fn project(&self, node_id: NodeId) -> &Project {
        &self
            .tree
            .tree
            .get_data(node_id)
            .expect("project should exist")
            .project
    }

    pub const fn focused_index(&self) -> Option<usize> {
        self.state.selected()
    }

    fn rows(&self) -> Vec<Row> {
        let mut rows = vec![
            Row::new(SidebarItem::Inbox),
            Row::new(SidebarItem::Today),
            Row::new(SidebarItem::Divider),
        ];
        rows.extend(
            self.tree
                .visible()
                .into_iter()
                .map(|(id, depth)| Row::new(SidebarItem::Project((id, depth)))),
        );
        rows
    }

    fn toggle(&mut self) {
        // Discard the first three non-project rows
        let Some(index) = self.focused_index().and_then(|i| i.checked_sub(3)) else {
            return;
        };

        let Some(&(id, _)) = self.tree.flatten().get(index) else {
            return;
        };

        self.tree.toggle(id);
    }
}

impl Component for Sidebar {
    fn draw(&self, frame: &mut ratatui::prelude::Frame, area: ratatui::prelude::Rect) {
        let selected = self.state.selected();
        let item_width = area.width.saturating_sub(2).into(); // remove 2 chars to take into account the borders
        let items: Vec<ListItem> = self
            .rows()
            .iter()
            .map(|r| r.to_list_item(&self.tree, item_width))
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

        frame.render_stateful_widget(sidebar, area, &mut self.state.clone());
    }

    fn handle_key(&mut self, event: crossterm::event::KeyEvent) -> Option<crate::action::Action> {
        match event.code {
            KeyCode::Char('k') => {
                self.scroll_up();
                Some(Action::OpenProject)
            }
            KeyCode::Char('j') => {
                self.scroll_down();
                Some(Action::OpenProject)
            }
            KeyCode::Char('l') => Some(Action::FocusTaskList),
            KeyCode::Char(' ') => {
                self.toggle();
                None
            }
            _ => None,
        }
    }

    fn keybinds(&self) -> Vec<KeyHint> {
        let mut binds = vec![KeyHint::new("j/k", "move")];

        if let Some(SidebarItem::Project((project, _))) = self.focused() {
            let node = self
                .tree
                .tree
                .get_data(project)
                .expect("project should exist");
            match node.kind {
                NodeKind::Collapsed => binds.push(KeyHint::new("space", "reveal")),
                NodeKind::Expanded => binds.push(KeyHint::new("space", "collapse")),
                NodeKind::Leaf => {}
            }
        }
        binds
    }
}

impl ScrollableList for Sidebar {
    fn item_count(&self) -> usize {
        self.rows().len()
    }

    fn list_state(&mut self) -> &mut ListState {
        &mut self.state
    }

    fn step(&self, from: Option<usize>, step: ScrollStep, len: usize) -> usize {
        if len == 0 {
            return 0;
        }
        let rows = self.rows();
        let mut i = from.unwrap_or(0);

        loop {
            i = match step {
                ScrollStep::Forward => (i.saturating_add(1)).rem_euclid(len),
                ScrollStep::Backward => (i.saturating_add(len.saturating_sub(1))).rem_euclid(len),
            };
            if rows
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
