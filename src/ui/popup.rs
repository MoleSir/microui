use crate::Context;
use super::{WithFrame, WithWidget};

/// Context passed to popup callbacks.
///
/// A popup is a root-level container — it is not semantically nested inside
/// the window or tree-node that triggered it.  `PopupCtx` carries its own
/// identity rather than reusing the parent's callback type.
#[derive(derive_new::new)]
pub struct PopupCtx<'a> {
    ctx: &'a mut Context,
}

impl<'a> WithWidget for PopupCtx<'a> {
    fn context(&mut self) -> &mut Context {
        &mut self.ctx
    }
}

impl<'a> WithFrame for PopupCtx<'a> {
    fn context(&mut self) -> &mut Context {
        &mut self.ctx
    }
}
