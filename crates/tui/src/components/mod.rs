use crossterm::event::KeyEvent;
use ratatui::{Frame, layout::Rect, style::Color};
use todoist_sdk::types::Color as TodoistColor;

use crate::action::Action;

pub mod keybind_hints;
pub mod sidebar;
pub mod task_list;

#[derive(Debug)]
pub struct KeyHint {
    key: &'static str,
    action: &'static str,
}

impl KeyHint {
    pub const fn new(key: &'static str, action: &'static str) -> Self {
        Self { key, action }
    }
}

pub trait Component {
    type Props<'a>;

    /// Either internally updates the component or returns an `Action` to be performed in an external piece of code.
    fn handle_key(&mut self, event: KeyEvent) -> Option<Action>;
    fn draw(&mut self, frame: &mut Frame, area: Rect, extra: Self::Props<'_>);
    /// Exposes the keybinds that each component displays in the
    /// `keybind_hints` component.
    fn keybinds(&self) -> Vec<KeyHint>;
}

pub enum ScrollStep {
    Forward,
    Backward,
}

pub trait ScrollableList: Component {
    fn item_count(&self) -> usize;
    fn selected(&self) -> Option<usize>;
    fn select(&mut self, index: Option<usize>);

    fn scroll_up(&mut self) {
        let len = self.item_count();
        if len == 0 {
            return;
        }

        let i = self.step(self.selected(), ScrollStep::Backward, len);
        self.select(Some(i));
    }

    fn scroll_down(&mut self) {
        let len = self.item_count();
        if len == 0 {
            return;
        }

        let i = self.step(self.selected(), ScrollStep::Forward, len);
        self.select(Some(i));
    }

    fn step(&self, from: Option<usize>, step: ScrollStep, len: usize) -> usize {
        match step {
            ScrollStep::Forward => match from {
                Some(i) if i.saturating_add(1) >= len => 0, // wrap to top
                Some(i) => i.saturating_add(1),
                None => 0,
            },
            ScrollStep::Backward => match from {
                Some(0) => len.saturating_sub(1), // wrap to bottom
                Some(i) => i.saturating_sub(1),
                None => 0,
            },
        }
    }
}

pub trait Focusable: Component {
    fn focus(&mut self);
    fn unfocus(&mut self);
    fn is_focused(&self) -> bool;
}

pub fn to_tui_color(c: TodoistColor) -> Color {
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
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use ratatui::widgets::ListState;
    use todoist_sdk::types::task::Task;

    use super::*;

    // Helper to create a dummy Task for testing purposes
    fn create_dummy_task(content: &str) -> Task {
        Task {
            content: content.to_string(),
            ..Default::default()
        }
    }

    struct TestList {
        items: Vec<Task>,
        state: ListState,
    }

    impl TestList {
        fn new(items: Vec<Task>) -> Self {
            Self {
                items,
                state: ListState::default(),
            }
        }
    }

    #[allow(unused_variables)]
    impl Component for TestList {
        type Props<'a> = ();
        fn draw(&mut self, frame: &mut Frame, area: Rect, extra: Self::Props<'_>) {}
        fn handle_key(&mut self, event: KeyEvent) -> Option<Action> {
            None
        }
        fn keybinds(&self) -> Vec<KeyHint> {
            Vec::new()
        }
    }

    impl ScrollableList for TestList {
        fn item_count(&self) -> usize {
            self.items.len()
        }

        fn selected(&self) -> Option<usize> {
            self.state.selected()
        }

        fn select(&mut self, index: Option<usize>) {
            self.state.select(index);
        }
    }

    #[test]
    fn test_empty_list_scrolling() {
        let mut list = TestList::new(vec![]);

        list.scroll_down();
        pretty_assertions::assert_eq!(list.state.selected(), None);

        list.scroll_up();
        pretty_assertions::assert_eq!(list.state.selected(), None);
    }

    #[test]
    fn test_single_item_wrapping() {
        let tasks = vec![create_dummy_task("Only task")];
        let mut list = TestList::new(tasks);

        pretty_assertions::assert_eq!(list.state.selected(), None);

        list.scroll_down();
        pretty_assertions::assert_eq!(list.state.selected(), Some(0));

        // Scrolling down on a single item should wrap to itself (0 -> 0)
        list.scroll_down();
        pretty_assertions::assert_eq!(list.state.selected(), Some(0));

        // Scrolling up on a single item should wrap to itself (0 -> 0)
        list.scroll_up();
        pretty_assertions::assert_eq!(list.state.selected(), Some(0));
    }

    #[test]
    fn test_scroll_down() {
        let tasks = vec![
            create_dummy_task("Task 1"),
            create_dummy_task("Task 2"),
            create_dummy_task("Task 3"),
        ];
        let mut list = TestList::new(tasks);

        pretty_assertions::assert_eq!(list.state.selected(), None);

        list.scroll_down();
        pretty_assertions::assert_eq!(list.state.selected(), Some(0));

        // Normal scroll down: 0 -> 1
        list.scroll_down();
        pretty_assertions::assert_eq!(list.state.selected(), Some(1));

        // Normal scroll down: 1 -> 2
        list.scroll_down();
        pretty_assertions::assert_eq!(list.state.selected(), Some(2));

        // Edge case: Wrap from last item (2) back to top (0)
        list.scroll_down();
        pretty_assertions::assert_eq!(list.state.selected(), Some(0));
    }

    #[test]
    fn test_scroll_up() {
        let tasks = vec![
            create_dummy_task("Task 1"),
            create_dummy_task("Task 2"),
            create_dummy_task("Task 3"),
        ];
        let mut list = TestList::new(tasks);

        pretty_assertions::assert_eq!(list.state.selected(), None);

        list.scroll_up();
        pretty_assertions::assert_eq!(list.state.selected(), Some(0));

        // Edge case: Wrap from top item (0) to the bottom item (2)
        list.scroll_up();
        pretty_assertions::assert_eq!(list.state.selected(), Some(2));

        // Normal scroll up: 2 -> 1
        list.scroll_up();
        pretty_assertions::assert_eq!(list.state.selected(), Some(1));

        // Normal scroll up: 1 -> 0
        list.scroll_up();
        pretty_assertions::assert_eq!(list.state.selected(), Some(0));
    }

    #[test]
    fn test_uninitialized_state_fallback() {
        let tasks = vec![create_dummy_task("Task 1"), create_dummy_task("Task 2")];
        let mut list = TestList::new(tasks);
        // Force state selection to None
        list.state.select(None);

        // Scrolling down from None should default safely to index 0
        list.scroll_down();
        pretty_assertions::assert_eq!(list.state.selected(), Some(0));
    }
}
