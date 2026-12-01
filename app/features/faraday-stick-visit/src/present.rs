use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_present::Present;
use faraday_strings::EN;

use crate::{Model, Refusal, State, StickVisit};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        Line::Fixed(match self {
            Refusal::NoStick => EN.stick_visit_no_stick,
            Refusal::SecretHeld => EN.stick_visit_secret_held,
        })
    }
}

impl Refused for Refusal {}

impl Present for StickVisit {
    type Model<'s> = Model<'s>;

    fn present<'s>(_state: &'s State, _view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
        todo!()
    }
}
