//! A part of a key Spend from a backup's scanner read goes to Add a key's form for it.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{Carried, Feature};
use faraday_port::bytes::Bytes;

use crate::{Msg, Out, Wallets};

const SLIP39: &str = "duckling enlarge academic academic agency result length solution fridge kidney coal piece deal husband erode duke ajar critical decision keyboard";
const CODEX32: &str = "ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw";

/// Invariant: A SLIP-39 share and a codex32 string read by the tab's scanner go to Add a key, each with its own form and as read; while keys may not load neither goes and the tab says why, and a text that is no part never does.
/// Regression: The scanner took a share and did nothing with it, or sent one to the key store before the self-test passed.
/// Owner: app
#[test]
fn a_part_of_a_key_goes_to_its_form_once_keys_may_load() {
    let parts = |view: &TestView, code: &str| -> Vec<(u8, String)> {
        let cx = view.ctx();
        let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
        let msg = Msg::SpendPart(Bytes::new(code.as_bytes().to_vec()));
        let outs = seen(Wallets::update(&mut state, msg, &cx)).outs;
        outs.iter()
            .filter_map(|o| match o {
                Out::SpendPart(form, text) => Some((*form, text.as_str().to_owned())),
                _ => None,
            })
            .collect()
    };
    let free = TestView::device().with_selftest_passed();
    let slip = parts(&free, SLIP39);
    let codex = parts(&free, CODEX32);
    assert_eq!((slip.len(), codex.len()), (1, 1));
    assert_eq!((slip[0].1.as_str(), codex[0].1.as_str()), (SLIP39, CODEX32));
    assert_ne!(slip[0].0, codex[0].0, "each has its own form");
    assert!(parts(&free, "no part of a key").is_empty());

    let blocked = TestView::device();
    assert!(parts(&blocked, SLIP39).is_empty());
    assert!(parts(&blocked, CODEX32).is_empty());
    let cx = blocked.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let msg = Msg::SpendPart(Bytes::new(SLIP39.as_bytes().to_vec()));
    let _ = Wallets::update(&mut state, msg, &cx);
    assert!(matches!(
        state.spend_backup.inner().error(),
        Some(faraday_spend_backup::Refusal::KeysMayNotLoad)
    ));
}
