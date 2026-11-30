use core::marker::PhantomData;

/// What `present` works out for the screen (04 §2): nothing, the seal draws no page.
pub struct Model<'s>(pub(crate) PhantomData<&'s ()>);
