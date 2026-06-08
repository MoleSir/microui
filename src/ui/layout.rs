
use crate::{Context, Res, Result};
use super::{WithFrame, WithWidget};

#[derive(derive_new::new)]
pub struct ColumnLayout<'a> {
    ctx: &'a mut Context,
}

impl<'a> WithWidget for ColumnLayout<'a> {
    fn context(&mut self) -> &mut Context {
        &mut self.ctx
    }
}

impl<'a> WithFrame for ColumnLayout<'a> {
    fn context(&mut self) -> &mut Context {
        &mut self.ctx
    }
}

#[derive(derive_new::new)]
pub struct RowLayout<'a> {
    ctx: &'a mut Context,
}

impl<'a> WithWidget for RowLayout<'a> {
    fn context(&mut self) -> &mut Context {
        &mut self.ctx
    }
}

impl<'a> WithFrame for RowLayout<'a> {
    fn context(&mut self) -> &mut Context {
        &mut self.ctx
    }
}

impl<'a> RowLayout<'a> {
    /// Open a popup. The callback runs only when the popup is open.
    ///
    /// `open_popup(name)` must have been called earlier (typically via
    /// [`Context::open_popup`] or [`Frame::open_popup`]) for the popup to appear.
    /// `end_popup()` is always called.
    pub fn popup<F>(&mut self, name: &str, f: F) -> Result<()>
    where
        F: FnOnce(&mut RowLayout) -> Result<()>,
    {
        let res = self.ctx.begin_popup(name)?;
        if res.contains(Res::ACTIVE) {
            f(&mut RowLayout {
                ctx: &mut *self.ctx,
            })?;
        }
        self.ctx.end_popup()?;
        Ok(())
    }
}
