use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_present::Present;

use crate::{CodexShares, Model, Refusal, State};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::NotReady => Line::Fixed(s.keygen_not_made_yet),
            Refusal::SelfTest => Line::Fixed(s.keygen_not_yet),
            Refusal::Stick => Line::Filled(faraday_text::Text::fill(
                s.stick_keys_keys_load,
                &[s.medium_stick_inline],
            )),
        }
    }
}

impl Refused for Refusal {}

impl Present for CodexShares {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, _view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
        Model { make: state.make() }
    }
}
