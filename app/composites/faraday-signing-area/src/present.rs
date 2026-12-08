use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_port::values::Anchor;
use faraday_present::Present;
use faraday_present::aids::{Aids, Hands};

use crate::{Body, Over, Page, Press, Refusal, State};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Refusal::Spend(r) => r.words(show),
            Refusal::Decode(r) => r.words(show),
        }
    }
}

impl Refused for Refusal {}

/// What `present` works out for the page the frame's navigation shows.
pub fn body<'s>(state: &'s State, page: Page, view: &View<'s>, show: &Show<'s>) -> Body<'s> {
    let decode = || <faraday_decode::Decode as Present>::present(&state.decode, view, show);
    let messages =
        |page| faraday_messages::Messages::present_page(&state.messages, page, view, show);
    match page {
        Page::Spend => Body::Spend(Box::new(<faraday_spend::Spend as Present>::present(
            &state.spend,
            view,
            show,
        ))),
        Page::Message => Body::Message(messages(faraday_messages::Page::Message)),
        Page::CheckMessage => Body::CheckMessage(messages(faraday_messages::Page::CheckMessage)),
        Page::Decode => Body::Decode(decode()),
        Page::NonceCheck => Body::NonceCheck(faraday_decode::Decode::present_nonce(
            &state.decode,
            view,
            show,
        )),
        Page::SignerCheck => Body::SignerCheck(faraday_decode::Decode::present_signer(
            &state.decode,
            view,
            show,
        )),
    }
}

/// The sheets over the page, each with its anchor, the lowest first.
pub fn over<'s>(_state: &'s State, _view: &View<'s>, _show: &Show<'s>) -> Vec<(Anchor, Over<'s>)> {
    Vec::new()
}

impl<'s> Hands<'s, Press> for Body<'s> {
    fn aids(&self, _view: &View<'s>, _show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Body::Decode(_)
            | Body::NonceCheck(_)
            | Body::SignerCheck(_)
            | Body::Spend(_)
            | Body::Message(_)
            | Body::CheckMessage(_) => Aids::none(),
        }
    }
}

impl<'s> Hands<'s, Press> for Over<'s> {
    fn aids(&self, _view: &View<'s>, _show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Over::None(never, _) => match *never {},
        }
    }
}
