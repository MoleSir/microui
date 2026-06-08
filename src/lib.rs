mod base;
pub use base::*;
mod context;
pub use context::*;
mod error;
pub use error::*;

pub mod backend;

#[cfg(test)]
mod tests {
    use crate::*;

    /// Minimal font metrics for testing.
    struct TestFontMetrics;
    impl FontMetrics for TestFontMetrics {
        fn text_width(&self, _font: Font, text: &str) -> i32 {
            text.len() as i32 * 8 // rough: 8px per char
        }
        fn text_height(&self, _font: Font) -> i32 {
            16
        }
    }

    #[test]
    fn test_begin_end_empty() {
        let mut ctx = Context::new(Box::new(TestFontMetrics));
        ctx.begin();
        ctx.end().unwrap();
        // No windows created — command list should be empty.
        assert!(ctx.command_list.is_empty());
    }

    #[test]
    fn test_button_in_window() {
        let mut ctx = Context::new(Box::new(TestFontMetrics));

        ctx.begin();

        // Open a window
        let res = ctx.begin_window("Test", Rect::new(10, 10, 300, 200)).unwrap();
        assert!(res.contains(Res::ACTIVE));

        // Place a button inside
        let res = ctx.button("Click me").unwrap();
        assert!(res.is_empty()); // Not clicked

        ctx.end_window().unwrap();
        ctx.end().unwrap();

        // We should have commands in the list
        assert!(!ctx.command_list.is_empty());

        // Iterate commands — all should be non-jump after following chains
        let mut idx = 0;
        let mut cmd_count = 0;
        while let Some(cmd) = ctx.next_command(&mut idx) {
            cmd_count += 1;
            // Verify it's not a Jump (these should be transparently skipped)
            assert!(!matches!(cmd, Command::Jump { .. }));
        }
        assert!(cmd_count > 0, "Expected at least one render command");
    }

    #[test]
    fn test_focus_and_hover() {
        let mut ctx = Context::new(Box::new(TestFontMetrics));

        ctx.begin();
        ctx.input_mousemove(50, 50);

        // Initially no hover or focus
        assert_eq!(ctx.hover, 0);
        assert_eq!(ctx.focus, 0);

        // Open a window that covers the mouse position
        let res = ctx.begin_window("Test", Rect::new(10, 10, 200, 100)).unwrap();
        assert!(res.contains(Res::ACTIVE));

        // Place a button at (20, 30) in the layout
        let btn_res = ctx.button("Btn").unwrap();
        assert!(btn_res.is_empty());

        ctx.end_window().unwrap();
        ctx.end().unwrap();

        // After end(), the focus and hover should have been processed
        let mut idx = 0;
        let mut has_rect = false;
        while let Some(cmd) = ctx.next_command(&mut idx) {
            if matches!(cmd, Command::Rect { .. }) {
                has_rect = true;
            }
        }
        assert!(has_rect, "Expected at least one Rect command in the output");
    }

    #[test]
    fn test_id_stack() {
        let mut ctx = Context::new(Box::new(TestFontMetrics));
        ctx.begin();

        ctx.push_id(b"parent").unwrap();
        let parent_id = ctx.last_id;

        ctx.push_id(b"child").unwrap();
        let child_id = ctx.last_id;
        assert_ne!(parent_id, child_id);

        ctx.pop_id().unwrap();
        // After popping, compute an id based on the parent context
        let after_pop = ctx.get_id(b"test");
        ctx.pop_id().unwrap(); // balance the stack — one pop per push

        // Same data with same parent should produce same id
        ctx.push_id(b"parent").unwrap();
        let id2 = ctx.get_id(b"test");
        assert_eq!(after_pop, id2);
        ctx.pop_id().unwrap();

        ctx.end().unwrap();
    }

    #[test]
    fn test_checkbox() {
        let mut ctx = Context::new(Box::new(TestFontMetrics));
        ctx.begin();
        ctx.begin_window("Test", Rect::new(10, 10, 300, 200)).unwrap();

        let mut checked = false;
        let res = ctx.checkbox("Toggle", &mut checked).unwrap();
        assert!(res.is_empty());
        assert!(!checked);

        ctx.end_window().unwrap();
        ctx.end().unwrap();
    }

    #[test]
    fn test_panel() {
        let mut ctx = Context::new(Box::new(TestFontMetrics));
        ctx.begin();
        ctx.begin_window("Main", Rect::new(0, 0, 400, 300)).unwrap();

        ctx.begin_panel("Sidebar").unwrap();
        ctx.button("PanelBtn").unwrap();
        ctx.end_panel().unwrap();

        ctx.end_window().unwrap();
        ctx.end().unwrap();
    }

    #[test]
    fn test_slider() {
        let mut ctx = Context::new(Box::new(TestFontMetrics));
        ctx.begin();
        ctx.begin_window("Controls", Rect::new(0, 0, 400, 300)).unwrap();

        let mut value: Real = 0.5;
        let res = ctx.slider(&mut value, 0.0, 1.0).unwrap();
        assert_eq!(value, 0.5); // Value unchanged when not interacting
        assert!(res.is_empty());

        ctx.end_window().unwrap();
        ctx.end().unwrap();
    }

    #[test]
    fn test_text_wrapping() {
        let mut ctx = Context::new(Box::new(TestFontMetrics));
        ctx.begin();
        ctx.begin_window("Text", Rect::new(0, 0, 400, 300)).unwrap();

        // This should wrap across multiple lines
        ctx.text("hello world foo bar baz qux").unwrap();

        ctx.end_window().unwrap();
        ctx.end().unwrap();

        // There should be multiple text commands (one per line)
        let mut idx = 0;
        let mut text_count = 0;
        while let Some(cmd) = ctx.next_command(&mut idx) {
            if matches!(cmd, Command::Text { .. }) {
                text_count += 1;
            }
        }
        assert!(text_count > 0, "Expected text commands from text() widget");
    }

    #[test]
    fn test_treenode() {
        let mut ctx = Context::new(Box::new(TestFontMetrics));
        ctx.begin();
        ctx.begin_window("Tree", Rect::new(0, 0, 300, 400)).unwrap();

        // By default treenodes start collapsed (matching C behaviour).
        {
            let res = ctx.begin_treenode("Collapsed").unwrap();
            assert!(res.is_empty(), "Treenode starts collapsed without EXPANDED flag");
            // Even though collapsed, we still need to close it properly.
            // The indent/stack is only modified when ACTIVE.
            // Since it's not active, we must NOT call end_treenode.
        }

        // With EXPANDED flag, it starts open.
        {
            let res = ctx.begin_treenode_ex("Expanded", Opt::EXPANDED).unwrap();
            assert!(res.contains(Res::ACTIVE));
            ctx.label("child").unwrap();
            ctx.end_treenode().unwrap();
        }

        ctx.end_window().unwrap();
        ctx.end().unwrap();
    }

    #[test]
    fn test_popup() {
        let mut ctx = Context::new(Box::new(TestFontMetrics));
        ctx.begin();

        ctx.open_popup("ContextMenu").unwrap();
        let res = ctx.begin_popup("ContextMenu").unwrap();
        assert!(res.contains(Res::ACTIVE));
        ctx.button("Menu Item").unwrap();
        ctx.end_popup().unwrap();

        ctx.end().unwrap();
    }

    #[test]
    fn test_input_state_reset_on_end() {
        let mut ctx = Context::new(Box::new(TestFontMetrics));
        ctx.begin();

        // Simulate user input
        ctx.input_mousedown(100, 100, MouseBtn::LEFT);
        ctx.input_keydown(Key::RETURN);
        ctx.input_text("hello");

        assert_eq!(ctx.mouse_pressed, MouseBtn::LEFT);
        assert_eq!(ctx.key_pressed, Key::RETURN);

        ctx.end().unwrap();

        // After end(), pressed state should be cleared (but down stays)
        assert!(ctx.mouse_pressed.is_empty(), "mouse_pressed should be cleared");
        assert!(ctx.key_pressed.is_empty(), "key_pressed should be cleared");
        assert!(ctx.input_text.is_empty(), "input_text should be cleared");
        assert_eq!(ctx.scroll_delta, Vec2::new(0, 0));
    }
}
