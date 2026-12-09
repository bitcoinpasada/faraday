//! Faraday Demo's published samples asked for by a page: the strip answers Load sample PSBT in
//! Practice, and refuses every sample off Practice.

use faraday_app_test::{TestView, changed, seen};
use faraday_kernel::{AnyChange, Carried, Feature, PracticeSamples, SampleAsk, route, session};
use faraday_strip::{Msg, Strip};

/// What Practice takes is the session's to check; the strip is given the set and nothing in it.
static TAKEN: PracticeSamples = PracticeSamples {
    handouts: &[],
    public: &[],
    nodes: &[],
    signer: None,
    texts: &[],
};

/// Invariant: In Practice, Load sample PSBT puts a published sample spend in the Inbox, under the sample's file name, once; nothing else is asked of the session.
/// Regression: The sample asked for is dropped on its way to the strip, or the strip loads nothing, so the button does nothing when pressed.
/// Owner: app
#[test]
fn in_practice_the_sample_spend_is_put_in_the_inbox() {
    let view = TestView::demo().with_samples(&TAKEN);
    let mut state = <Strip as Feature>::start(&mut Carried::empty(), &view.ctx()).0;
    let fx = route::<Strip>(&mut state, Msg::Ask(SampleAsk::Spend), &view.ctx());
    let mut fx = seen(fx);
    assert!(fx.refused.is_empty());
    assert_eq!(fx.changes.len(), 1);
    let (any, _) = changed(fx.changes.remove(0));
    let AnyChange::Session(session::Change::PutInbox(put)) = any else {
        panic!("the Inbox was not asked");
    };
    let spend = faraday_samples::SAMPLES
        .wallets
        .iter()
        .find(|w| !w.spend.is_empty())
        .map(|w| w.spend)
        .expect("a sample wallet has a spend");
    assert_eq!(put.name.as_str(), faraday_strings::EN.sample_spend_file);
    assert_eq!(put.bytes.expose().as_slice(), spend);
}

/// Invariant: Off Practice (Mainnet included) a sample asked for is refused and nothing is put in the Inbox.
/// Regression: The strip answers an ask without its Practice check, so a public sample reaches a session that keeps real keys.
/// Owner: app
#[test]
fn off_practice_a_sample_asked_for_is_refused() {
    for view in [
        TestView::device_on(faraday_bip::keys::Network::Mainnet).with_samples(&TAKEN),
        TestView::device_on(faraday_bip::keys::Network::Testnet).with_samples(&TAKEN),
    ] {
        let mut state = <Strip as Feature>::start(&mut Carried::empty(), &view.ctx()).0;
        let fx = route::<Strip>(&mut state, Msg::Ask(SampleAsk::Spend), &view.ctx());
        let fx = seen(fx);
        assert!(fx.changes.is_empty());
        assert!(!fx.refused.is_empty());
    }
}
