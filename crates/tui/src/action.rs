use crate::components::sidebar::SidebarItem;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Quit,
    FocusSidebar,
    FocusTaskList,
    OpenProject(SidebarItem),
}
