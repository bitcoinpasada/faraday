//! A key's details in the session pane, as a person uses them: each offer opens its page with the
//! key the details are of picked, not the first key held.

use faraday_present::SessionPress as S;

use super::electrum_words::{SEGWIT, add, on_the_electrum_form};
use super::{ORDINARY, ORDINARY_TOO, Run, has, key_typed_on, session_press, with_typed_at};
use crate::{AppPress, Page, Press};

const WIDE: (u16, u16, u16) = (1280, 800, 96);

/// Two keys held on a wide window, its text watched.
fn two_keys() -> Run {
    let mut run = key_typed_on(with_typed_at(WIDE, ORDINARY), ORDINARY_TOO);
    run.watch_text();
    run
}

/// The fingerprint of the key whose details are open: the one its Make a wallet names.
fn open_key(run: &Run) -> Option<[u8; 4]> {
    run.runtime
        .hits()
        .iter()
        .find_map(|h| match session_press(&h.press) {
            Some(S::MakeWallet(fp)) => Some(*fp),
            _ => None,
        })
}

/// Home's pane's Key rows, each once, in the order drawn.
fn key_rows(run: &Run) -> Vec<Press> {
    let mut rows: Vec<Press> = Vec::new();
    for h in run.runtime.hits() {
        if matches!(session_press(&h.press), Some(S::Key(_))) && !rows.contains(&h.press) {
            rows.push(h.press.clone());
        }
    }
    rows
}

/// The details of key `n` (from 0) open on Home's pane: its row pressed, and pressed once more
/// where that closed details already open. Its fingerprint.
fn open(run: &mut Run, n: usize) -> [u8; 4] {
    let home = Press::App(AppPress::Open(Page::Device(faraday_device::Page::Home)));
    if has(run, &home) {
        run.touch(&home);
        run.rest();
    }
    let row = key_rows(run).swap_remove(n);
    run.touch(&row);
    run.rest();
    if open_key(run).is_none() {
        run.touch(&row);
        run.rest();
    }
    open_key(run).expect("the key's details are open")
}

/// Presses the offer of the open details that `is`.
fn offer(run: &mut Run, is: impl Fn(&S) -> bool) {
    run.touch_where(|p| session_press(p).is_some_and(&is));
    run.rest();
}

/// What the page reads once offer `is` of key `n`'s details is pressed, on a session of two keys:
/// the page reached, and its texts.
fn after(n: usize, is: fn(&S) -> bool) -> ((&'static str, u32), Vec<String>) {
    let mut run = two_keys();
    open(&mut run, n);
    offer(&mut run, is);
    (run.page(), run.texts())
}

/// Whether offer `is` opens the page `page` on the key whose details are open: pressed from each
/// of the two keys' details it reaches `page`, and reads differently, as a page works on the key
/// picked and on none other.
fn opens_on_the_key(is: fn(&S) -> bool, page: (&'static str, u32)) -> bool {
    let (first, one) = after(0, is);
    let (second, other) = after(1, is);
    first == page && second == page && one != other
}

/// The page the Home place `page` leads to, as the anchor says.
fn at(page: faraday_device::Page) -> (&'static str, u32) {
    let a = faraday_device::anchor(page);
    (a.scope, a.n)
}

/// Explore's address as it reads out for the key it is on.
fn address(run: &mut Run) -> Vec<String> {
    let code = Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Addresses(faraday_addresses::Press::Explore(
            faraday_addresses::ExplorePress::Code(faraday_kernel::CodeOf::Address),
        )),
    )));
    run.scroll_to(&code);
    run.rest();
    run.texts()
        .into_iter()
        .filter(|t| t.starts_with("bc1"))
        .collect()
}

/// Invariant: Each tool a key's details offer opens its page on the key whose details were open, the second key held and not the first: Explore reads out that key's address, Child seeds, Krux code, Silent payments and the node key name it.
/// Regression: A key's details offered three of main's fifteen tools, and the tools it did offer opened with the first key picked, whichever key's details they were.
/// Owner: app
#[test]
fn the_tools_in_a_keys_details_open_on_that_key() {
    use faraday_kernel::Tool;
    let mut run = two_keys();
    let first = open(&mut run, 0);
    offer(&mut run, |s| matches!(s, S::Use(Tool::Explore, _)));
    assert_eq!(
        run.page(),
        at(faraday_device::Page::Wallets(
            faraday_wallets_area::Page::Explore
        ))
    );
    let one = address(&mut run);
    let second = open(&mut run, 1);
    assert_ne!(first, second);
    offer(&mut run, |s| matches!(s, S::Use(Tool::Explore, _)));
    let other = address(&mut run);
    assert!(
        !one.is_empty() && !other.is_empty() && one != other,
        "Explore is on the second key"
    );

    let krux = at(faraday_device::Page::Keys(faraday_keys_area::Page::KefTool));
    assert!(opens_on_the_key(
        |s| matches!(s, S::Use(Tool::KruxCode, _)),
        krux
    ));
    let silent = at(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::Silent,
    ));
    assert!(opens_on_the_key(
        |s| matches!(s, S::Use(Tool::Silent, _)),
        silent
    ));
    let node = at(faraday_device::Page::Tools(
        faraday_tools_area::Page::Lightning,
    ));
    assert!(opens_on_the_key(
        |s| matches!(s, S::Use(Tool::LightningNode, _)),
        node
    ));
}

/// Invariant: A key's Make a wallet, Start a multisig with it and Restore with it each open their flow with that key (the second held) in the first slot; a multisig starts as 2 of 2.
/// Regression: The details offered Make a wallet only, and it began on the first key held or on none.
/// Owner: app
#[test]
fn a_keys_wallet_offers_begin_on_that_key() {
    let create = at(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::Create,
    ));
    let restore = at(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::Restore,
    ));
    assert!(opens_on_the_key(|s| matches!(s, S::MakeWallet(_)), create));
    assert!(opens_on_the_key(
        |s| matches!(s, S::MultisigWith(_)),
        create
    ));
    assert!(opens_on_the_key(
        |s| matches!(s, S::RestoreWith(_)),
        restore
    ));
}

/// Invariant: Sign a message is offered in a key's details only once a wallet of the key alone is loaded, and opens that page.
/// Regression: The details offered no way from a key to Sign a message.
/// Owner: app
#[test]
fn sign_a_message_is_offered_once_the_key_has_a_wallet_and_opens_its_page() {
    let mut run = on_the_electrum_form(Run::start_at(WIDE.0, WIDE.1, WIDE.2));
    add(&mut run, SEGWIT, "");
    run.watch_text();
    let sign = |s: &S| matches!(s, S::Use(faraday_kernel::Tool::SignMessage, _));
    open(&mut run, 0);
    assert!(!run.draws_where(|p| session_press(p).is_some_and(sign)));
    offer(&mut run, |s| matches!(s, S::ElectrumWallet(_)));
    open(&mut run, 0);
    offer(&mut run, sign);
    assert_eq!(
        run.page(),
        at(faraday_device::Page::Signing(
            faraday_signing_area::Page::Message
        ))
    );
}
