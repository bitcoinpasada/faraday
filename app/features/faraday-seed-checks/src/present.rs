use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_present::Present;

use crate::{Model, Refusal, SeedChecks, State};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match self {
            Refusal::Stick(card) => {
                let s = _show.strings();
                let noun = if *card {
                    s.medium_card_or_stick_inline
                } else {
                    s.medium_stick_inline
                };
                Line::Filled(faraday_text::Text::fill(s.stick_keys_keys_load, &[noun]))
            }
        }
    }
}

impl Refused for Refusal {}

impl Present for SeedChecks {
    type Model<'s> = Model<'s>;

    fn present<'s>(_state: &'s State, _view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
        todo!()
    }
}
