use crate::{Context, Opt, Res, Result};
use super::{WithWidget, WithFrame};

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
    #[inline]
    pub fn header(&mut self, label: &str) -> Result<Res> {
        self.ctx.header(label)
    }

    #[inline]
    pub fn header_ex(&mut self, label: &str, opt: Opt) -> Result<Res> {
        self.ctx.header_ex(label, opt)
    }
}

impl<'a> Window<'a> {
    /// Open a popup. The callback runs only when the popup is open.
    ///
    /// `open_popup(name)` must have been called earlier (typically via
    /// [`Context::open_popup`] or [`Frame::open_popup`]) for the popup to appear.
    /// `end_popup()` is always called.
    pub fn popup<F>(&mut self, name: &str, f: F) -> Result<()>
    where
        F: FnOnce(&mut Window) -> Result<()>,
    {
        let res = self.ctx.begin_popup(name)?;
        if res.contains(Res::ACTIVE) {
            f(&mut Window {
                ctx: &mut *self.ctx,
            })?;
        }
        self.ctx.end_popup()?;
        Ok(())
    }
}
