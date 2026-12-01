use faraday_add_key::AddKey;
use faraday_bip85::Bip85;
use faraday_convert::Convert;
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_keygen::KeyGen;
use faraday_krux::Krux;
use faraday_port::values::Anchor;
use faraday_present::Present;
use faraday_randomness::Randomness;
use faraday_vanity::Vanity;

use crate::{Body, Over, Page, Refusal, State};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Refusal::KeyGen(r) => r.words(show),
            Refusal::Randomness(r) => r.words(show),
            Refusal::CodexShares(r) => r.words(show),
            Refusal::AddKey(r) => r.words(show),
            Refusal::Krux(r) => r.words(show),
            Refusal::Bip85(r) => r.words(show),
            Refusal::Convert(r) => r.words(show),
            Refusal::Vanity(r) => r.words(show),
            Refusal::SecureBoot(r) => r.words(show),
        }
    }
}

impl Refused for Refusal {}

/// What `present` works out for the page the frame's navigation shows: the child that owns it.
pub fn body<'s>(state: &'s State, page: Page, view: &View<'s>, show: &Show<'s>) -> Body<'s> {
    match page {
        Page::KeyGen => Body::KeyGen(KeyGen::present(&state.keygen, view, show)),
        Page::Randomness => Body::Randomness(Randomness::present(&state.randomness, view, show)),
        Page::Entry => Body::Entry(AddKey::present(&state.add_key, view, show)),
        Page::KefTool => Body::KefTool(Krux::present(&state.krux, view, show)),
        Page::Bip85 => Body::Bip85(Bip85::present(&state.bip85, view, show)),
        Page::Convert => Body::Convert(Convert::present(&state.convert, view, show)),
        Page::Vanity => Body::Vanity(Vanity::present(&state.vanity, view, show)),
    }
}

/// The page's anchor: its child's.
#[must_use]
pub fn anchor(page: Page) -> Anchor {
    match page {
        Page::KeyGen => faraday_keygen::ANCHORS[0],
        Page::Randomness => faraday_randomness::ANCHORS[0],
        Page::Entry => faraday_add_key::ANCHORS[0],
        Page::KefTool => faraday_krux::ANCHORS[0],
        Page::Bip85 => faraday_bip85::ANCHORS[0],
        Page::Convert => faraday_convert::ANCHORS[0],
        Page::Vanity => faraday_vanity::ANCHORS[0],
    }
}

/// The sheets over the page, each with its anchor, the lowest first. The worksheet and the Secure
/// Boot keys flow are sheets of children that name no anchor and no way to tell they are up, so
/// none comes up until they do.
pub fn over<'s>(_state: &'s State, _view: &View<'s>, _show: &Show<'s>) -> Vec<(Anchor, Over<'s>)> {
    Vec::new()
}
