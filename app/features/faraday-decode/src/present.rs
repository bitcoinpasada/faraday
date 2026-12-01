use faraday_kernel::{Line, Refused as Refused_, Show, View, Worded};
use faraday_present::Present;

use crate::{Decode, Model, Refusal, Refused, Said, State, Why};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match *self {}
    }
}

impl Refused_ for Refusal {}

impl Worded for Said {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Said::Refused(Refused::OutputsOverMaxMoney) => {
                Line::Fixed(s.decode_outputs_over_max_money)
            }
            Said::Refused(Refused::InputsOverMaxMoney) => {
                Line::Fixed(s.decode_inputs_over_max_money)
            }
            Said::Why(Why::PastedNothing) => Line::Fixed(s.pasted_nothing),
            Said::Why(Why::TooLarge) => Line::Fixed(s.decode_typed_too_large),
            Said::Why(Why::NotATransaction) | Said::NotATransaction => {
                Line::Fixed(s.compare_not_a_transaction)
            }
            Said::NoSuchFile => Line::Fixed(s.compare_not_a_transaction),
        }
    }
}

impl Present for Decode {
    type Model<'s> = Model<'s>;

    fn present<'s>(_state: &'s State, _view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
        todo!()
    }
}
