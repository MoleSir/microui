mod window;
mod panel;
mod treenode;
mod layout;
mod popup;
pub use window::*;
pub use panel::*;
pub use treenode::*;
pub use layout::*;
pub use popup::*;

use crate::{Context, FontMetrics, Icon, Id, Opt, Real, Rect, Res, Result};
use std::ops::{Deref, DerefMut};

// ============================================================================
// Ui — high-level wrapper around Context
// ============================================================================

/// High-level UI wrapper that provides a Rust-idiomatic callback-based API.
///
/// `Ui` owns a [`Context`] and provides a [`begin`](Ui::begin) method that
/// automatically calls `begin()` / `end()` around a user-supplied closure.
/// Inside the closure you receive a [`Frame`] handle, which offers
/// [`window`](Frame::window), [`panel`](Frame::panel),
/// [`treenode`](Frame::treenode), and [`popup`](Frame::popup) methods.
/// Each takes a callback and handles the `begin_*` / `end_*` pair internally —
/// you never need to manually close anything.
pub struct Ui {
    pub ctx: Context,
}

impl Ui {
    /// Wrap an existing [`Context`].
    pub fn new(fonts: Box<dyn FontMetrics>) -> Self {
        Self { ctx: Context::new(fonts) }
    }

    /// Run one Ui begin.
    ///
    /// Calls [`Context::begin`] before the closure and [`Context::end`] after it.
    ///
    /// ```ignore
    /// app.begin(|ui| {
    ///     ui.window("Demo", Rect::new(40, 40, 300, 200), |ui| {
    ///         ui.layout_row(2, &[200, -1], 0)?;
    ///         ui.label("Hello")?;
    ///         ui.label("Hello")?;
    ///         Ok(())
    ///     })?;
    ///     Ok(())
    /// })?;
    /// ```
    pub fn begin<F, T>(&mut self, f: F) -> Result<T>
    where
        F: FnOnce(&mut Frame) -> Result<T>,
    {
        self.ctx.begin();
        let mut ui = Frame { ctx: &mut self.ctx };
        let result = f(&mut ui);
        self.ctx.end()?;
        result
    }

    /// Open a popup by name. Call this *before* [`Frame::popup`] — typically
    /// in response to a button click during the same begin, via a shared flag.
    pub fn open_popup(&mut self, name: &str) -> Result<()> {
        self.ctx.open_popup(name)
    }
}

impl Deref for Ui {
    type Target = Context;
    fn deref(&self) -> &Context {
        &self.ctx
    }
}

impl DerefMut for Ui {
    fn deref_mut(&mut self) -> &mut Context {
        &mut self.ctx
    }
}

// ============================================================================
// Frame — the handle passed to every closure
// ============================================================================

/// Handle passed to [`Ui::begin`] closures and every nested container callback.
///
/// Derefs to [`Context`] so all widget methods (`button`, `label`, `slider`,
/// `checkbox`, `textbox`, `number`, `text`, `header`, `layout_row`, …) are
/// available directly.  Use the methods defined on `Frame` itself to open
/// containers — they take callbacks and handle `begin_*`/`end_*` internally.
pub struct Frame<'a> {
    ctx: &'a mut Context,
}

impl<'a> WithFrame for Frame<'a> {
    fn context(&mut self) -> &mut Context {
        &mut self.ctx
    }
}

pub trait WithFrame {
    fn context(&mut self) -> &mut Context;

    // ========================================================================
    // Window
    // ========================================================================

    /// Open a window. The callback runs only if the window is open (active).
    /// `end_window()` is always called, even if the callback is skipped or fails.
    fn window<F>(&mut self, title: &str, rect: Rect, f: F) -> Result<()>
    where
        F: FnOnce(&mut Window) -> Result<()>,
    {
        let res = self.context().begin_window(title, rect)?;
        if res.contains(Res::ACTIVE) {
            f(&mut Window::new(self.context()))?;
        }
        self.context().end_window()?;
        Ok(())
    }

    /// Open a window with extra [`Opt`] flags.
    fn window_ex<F>(&mut self, title: &str, rect: Rect, opt: Opt, f: F) -> Result<()>
    where
        F: FnOnce(&mut Window) -> Result<()>,
    {
        let res = self.context().begin_window_ex(title, rect, opt)?;
        if res.contains(Res::ACTIVE) {
            f(&mut Window::new(self.context()))?;
        }
        self.context().end_window()?;
        Ok(())
    }

    // ========================================================================
    // Panel
    // ========================================================================

    /// Open a panel. The callback always runs.
    /// `end_panel()` is always called.
    fn panel<F>(&mut self, name: &str, f: F) -> Result<()>
    where
        F: FnOnce(&mut Panel) -> Result<()>,
    {
        self.context().begin_panel(name)?;
        f(&mut Panel::new(self.context()))?;
        self.context().end_panel()?;
        Ok(())
    }

    /// Open a panel with extra [`Opt`] flags.
    fn panel_ex<F>(&mut self, name: &str, opt: Opt, f: F) -> Result<()>
    where
        F: FnOnce(&mut Panel) -> Result<()>,
    {
        self.context().begin_panel_ex(name, opt)?;
        f(&mut Panel::new(self.context()))?;
        self.context().end_panel()?;
        Ok(())
    }

    // ========================================================================
    // TreeNode
    // ========================================================================

    /// Open a tree-node. The callback runs only when the node is expanded.
    /// `end_treenode()` is always called, even if the node is collapsed.
    fn treenode<F>(&mut self, label: &str, f: F) -> Result<()>
    where
        F: FnOnce(&mut TreeNode) -> Result<()>,
    {
        let res = self.context().begin_treenode(label)?;
        if res.contains(Res::ACTIVE) {
            f(&mut TreeNode::new(self.context()))?;
        }
        self.context().end_treenode()?;
        Ok(())
    }

    /// Open a tree-node with extra [`Opt`] flags.
    fn treenode_ex<F>(&mut self, label: &str, opt: Opt, f: F) -> Result<()>
    where
        F: FnOnce(&mut TreeNode) -> Result<()>,
    {
        let res = self.context().begin_treenode_ex(label, opt)?;
        if res.contains(Res::ACTIVE) {
            f(&mut TreeNode::new(self.context()))?;
        }
        self.context().end_treenode()?;
        Ok(())
    }

    fn column_layout<F>(&mut self, f: F) -> Result<()> 
    where
        F: FnOnce(&mut ColumnLayout) -> Result<()>,
    {
        self.context().layout_begin_column()?;
        f(&mut ColumnLayout::new(self.context()))?;
        self.context().layout_end_column()?;
        Ok(())
    }

    #[inline]
    fn row_layout<const N: usize, F>(&mut self, widths: &[i32; N], height: i32, f: F) -> Result<()> 
    where
        F: FnOnce(&mut RowLayout) -> Result<()>,
    {
        self.context().layout_rown(widths, height)?;
        f(&mut RowLayout::new(self.context()))?;
        Ok(())
    }
}

pub trait WithWidget {
    fn context(&mut self) -> &mut Context;

    #[inline]
    fn label(&mut self, text: &str) -> Result<()> {
        self.context().label(text)
    }

    #[inline]
    fn button_ex(&mut self, label: &str, icon: Option<Icon>, opt: Opt) -> Result<Res> {
        self.context().button_ex(label, icon, opt)
    }

    #[inline]
    fn button(&mut self, label: &str) -> Result<Res> {
        self.context().button(label)
    }

    #[inline]
    fn slider_ex(&mut self, value: &mut Real, low: Real, high: Real, step: Real, fmt: &str, opt: Opt) -> Result<Res> {
        self.context().slider_ex(value, low, high, step, fmt, opt)
    }

    #[inline]
    fn slider(&mut self, value: &mut Real, low: Real, high: Real) -> Result<Res> {
        self.context().slider(value, low, high)
    }

    #[inline]
    fn number_ex(&mut self, value: &mut Real, step: Real, fmt: &str, opt: Opt) -> Result<Res> {
        self.context().number_ex(value, step, fmt, opt)
    }

    #[inline]
    fn number(&mut self, value: &mut Real, step: Real) -> Result<Res> {
        self.context().number(value, step)
    }

    #[inline]
    fn textbox_raw(&mut self, buf: &mut String, id: Id, r: Rect, opt: Opt) -> Result<Res> {
        self.context().textbox_raw(buf, id, r, opt)
    }

    #[inline]
    fn textbox_ex(&mut self, buf: &mut String, opt: Opt) -> Result<Res> {
        self.context().textbox_ex(buf, opt)
    }

    #[inline]
    fn textbox(&mut self, buf: &mut String) -> Result<Res> {
        self.context().textbox(buf)
    }

    #[inline]
    fn header_ex(&mut self, label: &str, opt: Opt) -> Result<Res> {
        self.context().header_ex(label, opt)
    }

    #[inline]
    fn header(&mut self, label: &str) -> Result<Res> {
        self.context().header(label)
    }

    #[inline]
    fn set_focus(&mut self, id: Id) {
        self.context().set_focus(id)
    }

    #[inline]
    fn layout_row(&mut self, items: i32, widths: &[i32], height: i32) -> Result<()> {
        self.context().layout_row(items, widths, height)
    }

    #[inline]
    fn text(&mut self, text: &str) -> Result<()> {
        self.context().text(text)
    }

    #[inline]
    fn checkbox(&mut self, label: &str, state: &mut bool) -> Result<Res> {
        self.context().checkbox(label, state)
    }

    #[inline]
    fn open_popup(&mut self, name: &str) -> Result<()> {
        self.context().open_popup(name)
    }
}
