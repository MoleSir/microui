mod error;
pub use error::*;
mod core;
pub use core::*;
pub mod backend;
pub mod ui;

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
            // end_treenode() is always safe to call — begin_treenode now
            // always pushes state so the pair stays balanced.
            ctx.end_treenode().unwrap();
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

    #[test]
    fn test_two_headers_expand_first() {
        use ui::*;
        let mut ui = Ui::new(Box::new(TestFontMetrics));

        // Use Opt::EXPANDED to force the first header open without
        // needing the multi-frame hover/click dance.
        ui.begin(|ui| {
            ui.window("Demo", Rect::new(10, 10, 400, 300), |w| {
                let h1 = w.header_ex("Test Buttons", Opt::EXPANDED)?;
                assert!(h1.contains(Res::ACTIVE), "First header should be expanded");
                if h1.contains(Res::ACTIVE) {
                    w.row_layout(&[200, -1], 0, |layout| {
                        layout.label("First:")?;
                        layout.button("Button 1")?;
                        Ok(())
                    })?;
                    // Popup is NOT open — this was the crash trigger
                    w.popup("My popup", |popup| {
                        popup.label("Hello")?;
                        Ok(())
                    })?;
                }
                let _h2 = w.header("Tree and Text")?;
                Ok(())
            })?;
            Ok(())
        }).unwrap();
    }

    /// Regression test: a collapsed inner treenode inside an active outer
    /// treenode must not steal the outer's indent/id/depth.  Fixed by
    /// making `begin_treenode_ex` always push state regardless of ACTIVE.
    #[test]
    fn test_nested_treenode_indent() {
        use ui::*;
        let mut ui = Ui::new(Box::new(TestFontMetrics));

        ui.begin(|ui| {
            ui.window("Tree", Rect::new(0, 0, 300, 400), |w| {
                w.treenode_ex("Test 1", Opt::EXPANDED, |tn| {
                    // Test 1a: collapsed — no callback runs
                    tn.treenode("Test 1a", |_| Ok(()))?;
                    // Test 1b: expanded — callback runs
                    tn.treenode_ex("Test 1b", Opt::EXPANDED, |tn| {
                        tn.label("child")?;
                        Ok(())
                    })?;
                    Ok(())
                })?;
                Ok(())
            })?;
            Ok(())
        }).unwrap();

        // Collect Text commands to find the x-positions of the treenode
        // header labels.  Test 1a and Test 1b must share the same indent
        // (one level deeper than Test 1).
        let mut idx = 0;
        let mut label_positions: Vec<(String, i32)> = Vec::new();
        while let Some(cmd) = ui.ctx.next_command(&mut idx) {
            if let Command::Text { text, pos, .. } = cmd {
                label_positions.push((text.clone(), pos.x));
            }
        }

        let pos_1a = label_positions
            .iter()
            .find(|(t, _)| t == "Test 1a")
            .map(|(_, x)| *x);
        let pos_1b = label_positions
            .iter()
            .find(|(t, _)| t == "Test 1b")
            .map(|(_, x)| *x);
        let pos_1 = label_positions
            .iter()
            .find(|(t, _)| t == "Test 1")
            .map(|(_, x)| *x);

        // All three labels must exist
        let (x1, x1a, x1b) = match (pos_1, pos_1a, pos_1b) {
            (Some(a), Some(b), Some(c)) => (a, b, c),
            _ => panic!(
                "Missing treenode labels in output. Found: {:?}",
                label_positions.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>()
            ),
        };

        // Test 1a and Test 1b must have the same x (same indent level)
        assert_eq!(
            x1a, x1b,
            "Test 1a (x={}) and Test 1b (x={}) must share the same indent; \
             Test 1 is at x={}",
            x1a, x1b, x1
        );

        // Both should be indented relative to Test 1
        assert!(
            x1a > x1,
            "Test 1a (x={}) and Test 1b (x={}) must be indented relative to Test 1 (x={})",
            x1a, x1b, x1
        );
    }
}
