use crate::Context;
use super::{WithFrame, WithWidget};

#[derive(derive_new::new)]
pub struct Panel<'a> {
    ctx: &'a mut Context,
}

impl<'a> WithWidget for Panel<'a> {
    fn context(&mut self) -> &mut Context {
        &mut self.ctx
    }
}

impl<'a> WithFrame for Panel<'a> {
    fn context(&mut self) -> &mut Context {
        &mut self.ctx
    }
}