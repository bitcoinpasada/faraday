use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_port::values::Anchor;
use faraday_present::Present;

use crate::{Body, Over, Page, Refusal, State};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Refusal::Decode(r) => r.words(show),
        }
    }
}

impl Refused for Refusal {}

/// What `present` works out for the page the frame's navigation shows.
pub fn body<'s>(state: &'s State, page: Page, view: &View<'s>, show: &Show<'s>) -> Body<'s> {
    let decode = || <faraday_decode::Decode as Present>::present(&state.decode, view, show);
    match page {
        Page::Spend | Page::Message | Page::CheckMessage => todo!(),
        Page::Decode => Body::Decode(decode()),
        Page::NonceCheck => Body::NonceCheck(decode()),
        Page::SignerCheck => Body::SignerCheck(decode()),
    }
}

/// The sheets over the page, each with its anchor, the lowest first.
pub fn over<'s>(_state: &'s State, _view: &View<'s>, _show: &Show<'s>) -> Vec<(Anchor, Over<'s>)> {
    Vec::new()
}
