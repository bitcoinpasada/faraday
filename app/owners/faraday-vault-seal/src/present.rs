use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_present::Present;

use crate::{Model, Refusal, State, VaultSeal};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match *self {}
    }
}

impl Refused for Refusal {}

impl Present for VaultSeal {
    type Model<'s> = Model<'s>;

    /// The seal has no page of its own: the Lock sheet and the Locked sheet are the lock
    /// feature's, and read what the seal carried.
    fn present<'s>(_state: &'s State, _view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
        Model(core::marker::PhantomData)
    }
}
