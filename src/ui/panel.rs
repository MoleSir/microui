use crate::Context;

#[derive(derive_new::new)]
pub struct Panel<'a> {
    _ctx: &'a mut Context,
}