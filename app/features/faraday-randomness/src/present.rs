use core::marker::PhantomData;

use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_present::Present;
use faraday_strings::EN;

use crate::own::Note;
use crate::{Model, Randomness, Refusal, State};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        Line::Fixed(match self {
            Refusal::NoCamera => EN.own_no_camera,
            Refusal::NoPointerKeys => EN.own_no_pointer_keys,
            Refusal::NoRoller => EN.own_no_roller,
        })
    }
}

impl Refused for Refusal {}

impl Present for Randomness {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
        let page = &state.page;
        Model {
            chosen: page.chosen(),
            source: page.source(),
            typing: page.typing(),
            rank: page.rank(),
            last_frame: page.last_frame(),
            note: page.note().map(Note::words),
            batch_len: page.batch_len(),
            can_add: page.can_add(),
            done: state.done,
            pointer_keys_offered: state.offers.pointer_keys,
            counts: view.session.own_counts(),
            shown: PhantomData,
        }
    }
}
