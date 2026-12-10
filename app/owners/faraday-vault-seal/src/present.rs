use faraday_kernel::{Show, View};
use faraday_present::Present;

use crate::{Model, State, VaultSeal};

impl Present for VaultSeal {
    type Model<'s> = Model<'s>;

    /// The seal has no page of its own: the Lock sheet and the Locked sheet are the lock
    /// feature's, and read what the seal carried.
    fn present<'s>(_state: &'s State, _view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
        Model(core::marker::PhantomData)
    }
}
