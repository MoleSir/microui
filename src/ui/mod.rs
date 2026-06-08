use crate::{Context, FontMetrics, Opt, Rect, Res, Result};
use std::ops::{Deref, DerefMut};

// ============================================================================
// App — high-level wrapper around Context
// ============================================================================

/// High-level UI wrapper that provides a Rust-idiomatic callback-based API.
///
/// `App` owns a [`Context`] and provides a [`begin`](App::begin) method that
/// automatically calls `begin()` / `end()` around a user-supplied closure.
/// Inside the closure you receive a [`Ui`] handle, which offers
/// [`window`](Ui::window), [`panel`](Ui::panel),
/// [`treenode`](Ui::treenode), and [`popup`](Ui::popup) methods.
/// Each takes a callback and handles the `begin_*` / `end_*` pair internally —
/// you never need to manually close anything.
pub struct App {
    pub ctx: Context,
}

impl App {
    /// Wrap an existing [`Context`].
    pub fn new(fonts: Box<dyn FontMetrics>) -> Self {
        Self { ctx: Context::new(fonts) }
    }

    /// Run one App begin.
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
        F: FnOnce(&mut Ui) -> Result<T>,
    {
        self.ctx.begin();
        let mut ui = Ui { ctx: &mut self.ctx };
        let result = f(&mut ui);
        self.ctx.end()?;
        result
    }

    /// Open a popup by name. Call this *before* [`Ui::popup`] — typically
    /// in response to a button click during the same begin, via a shared flag.
    pub fn open_popup(&mut self, name: &str) -> Result<()> {
        self.ctx.open_popup(name)
    }
}

impl Deref for App {
    type Target = Context;
    fn deref(&self) -> &Context {
        &self.ctx
    }
}

impl DerefMut for App {
    fn deref_mut(&mut self) -> &mut Context {
        &mut self.ctx
    }
}

// ============================================================================
// Ui — the handle passed to every closure
// ============================================================================

/// Handle passed to [`App::begin`] closures and every nested container callback.
///
/// Derefs to [`Context`] so all widget methods (`button`, `label`, `slider`,
/// `checkbox`, `textbox`, `number`, `text`, `header`, `layout_row`, …) are
/// available directly.  Use the methods defined on `Ui` itself to open
/// containers — they take callbacks and handle `begin_*`/`end_*` internally.
pub struct Ui<'a> {
    ctx: &'a mut Context,
}

impl<'a> Deref for Ui<'a> {
    type Target = Context;
    fn deref(&self) -> &Context {
        self.ctx
    }
}

impl<'a> DerefMut for Ui<'a> {
    fn deref_mut(&mut self) -> &mut Context {
        self.ctx
    }
}

impl<'a> Ui<'a> {
    // ========================================================================
    // Window
    // ========================================================================

    /// Open a window. The callback runs only if the window is open (active).
    /// `end_window()` is always called, even if the callback is skipped or fails.
    pub fn window<F>(&mut self, title: &str, rect: Rect, f: F) -> Result<()>
    where
        F: FnOnce(&mut Ui) -> Result<()>,
    {
        let res = self.ctx.begin_window(title, rect)?;
        if res.contains(Res::ACTIVE) {
            f(&mut Ui { ctx: &mut *self.ctx })?;
        }
        self.ctx.end_window()?;
        Ok(())
    }

    /// Open a window with extra [`Opt`] flags.
    pub fn window_ex<F>(&mut self, title: &str, rect: Rect, opt: Opt, f: F) -> Result<()>
    where
        F: FnOnce(&mut Ui) -> Result<()>,
    {
        let res = self.ctx.begin_window_ex(title, rect, opt)?;
        if res.contains(Res::ACTIVE) {
            f(&mut Ui {
                ctx: &mut *self.ctx,
            })?;
        }
        self.ctx.end_window()?;
        Ok(())
    }

    // ========================================================================
    // Panel
    // ========================================================================

    /// Open a panel. The callback always runs.
    /// `end_panel()` is always called.
    pub fn panel<F>(&mut self, name: &str, f: F) -> Result<()>
    where
        F: FnOnce(&mut Ui) -> Result<()>,
    {
        self.ctx.begin_panel(name)?;
        f(&mut Ui {
            ctx: &mut *self.ctx,
        })?;
        self.ctx.end_panel()?;
        Ok(())
    }

    /// Open a panel with extra [`Opt`] flags.
    pub fn panel_ex<F>(&mut self, name: &str, opt: Opt, f: F) -> Result<()>
    where
        F: FnOnce(&mut Ui) -> Result<()>,
    {
        self.ctx.begin_panel_ex(name, opt)?;
        f(&mut Ui {
            ctx: &mut *self.ctx,
        })?;
        self.ctx.end_panel()?;
        Ok(())
    }

    // ========================================================================
    // TreeNode
    // ========================================================================

    /// Open a tree-node. The callback runs only when the node is expanded.
    /// `end_treenode()` is always called, even if the node is collapsed.
    pub fn treenode<F>(&mut self, label: &str, f: F) -> Result<()>
    where
        F: FnOnce(&mut Ui) -> Result<()>,
    {
        let res = self.ctx.begin_treenode(label)?;
        if res.contains(Res::ACTIVE) {
            f(&mut Ui {
                ctx: &mut *self.ctx,
            })?;
        }
        self.ctx.end_treenode()?;
        Ok(())
    }

    /// Open a tree-node with extra [`Opt`] flags.
    pub fn treenode_ex<F>(&mut self, label: &str, opt: Opt, f: F) -> Result<()>
    where
        F: FnOnce(&mut Ui) -> Result<()>,
    {
        let res = self.ctx.begin_treenode_ex(label, opt)?;
        if res.contains(Res::ACTIVE) {
            f(&mut Ui {
                ctx: &mut *self.ctx,
            })?;
        }
        self.ctx.end_treenode()?;
        Ok(())
    }

    // ========================================================================
    // Popup
    // ========================================================================

    /// Open a popup. The callback runs only when the popup is open.
    ///
    /// `open_popup(name)` must have been called earlier (typically via
    /// [`Context::open_popup`] or [`Ui::open_popup`]) for the popup to appear.
    /// `end_popup()` is always called.
    pub fn popup<F>(&mut self, name: &str, f: F) -> Result<()>
    where
        F: FnOnce(&mut Ui) -> Result<()>,
    {
        let res = self.ctx.begin_popup(name)?;
        if res.contains(Res::ACTIVE) {
            f(&mut Ui {
                ctx: &mut *self.ctx,
            })?;
        }
        self.ctx.end_popup()?;
        Ok(())
    }
}
