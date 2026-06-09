
use crate::Context;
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
