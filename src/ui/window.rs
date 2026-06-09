use crate::{Context, Res, Result};
use super::{PopupCtx, WithWidget, WithFrame};

#[derive(derive_new::new)]
pub struct Window<'a> {
    ctx: &'a mut Context,
}

impl<'a> WithWidget for Window<'a> {
    fn context(&mut self) -> &mut Context {
        &mut self.ctx
    }
}

impl<'a> WithFrame for Window<'a> {
    fn context(&mut self) -> &mut Context {
        &mut self.ctx
    }
}

impl<'a> Window<'a> {
    /// Open a popup. The callback runs only when the popup is open.
    ///
    /// `open_popup(name)` must have been called earlier (typically via
    /// [`Context::open_popup`] or [`Frame::open_popup`]) for the popup to appear.
    /// `end_popup()` is called only when the popup was active.
    pub fn popup<F>(&mut self, name: &str, f: F) -> Result<()>
    where
        F: FnOnce(&mut PopupCtx) -> Result<()>,
    {
        let res = self.ctx.begin_popup(name)?;
        if res.contains(Res::ACTIVE) {
            f(&mut PopupCtx::new(&mut *self.ctx))?;
            self.ctx.end_popup()?;
        }
        Ok(())
    }
}
