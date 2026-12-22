//! The card's First receive address: what it shows, what its press sends, and what is held back
//! while a key waits for its backup.

use faraday_kernel::CodeOf;
use faraday_organisms::content::Block;
use faraday_templates::menu_page::Body;

use super::*;

/// BIP84's published test vector: the account key of its words, and its first receive address.
const BIP84: &str = "wpkh([73c5da0a/84h/0h/0h]xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/<0;1>/*)";
const FIRST: &str = "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu";

/// The wallet of [`BIP84`] held, on mainnet.
fn bip84_held() -> (Held, State, WalletId) {
    let (mut held, _, id) = savings_held();
    let p = policy(BIP84);
    held.wallets[0].policy = p.clone();
    held.wallets[0].network = Network::Mainnet;
    let mut state = State::new();
    state.came(id, (&p, Network::Mainnet), &held.keys, test_compute());
    (held, state, id)
}

/// What the wallet's page says under its card and chart: each address with whether it takes a
/// press, and each other line.
fn said(state: &State, held: &Held) -> (Vec<(String, Option<Press>)>, Vec<String>) {
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = held;
    let (mut addresses, mut lines) = (Vec::new(), Vec::new());
    faraday_app_test::with_show(|show| {
        let page = crate::page(state, crate::Page::Wallets, every_way(), &cx.view, show);
        let Body::Block(content) = &page.page.sections()[0].body else {
            panic!("the card is a block");
        };
        for block in &content.0 {
            match block {
                Block::Address(m, offered) => {
                    let press = match offered {
                        faraday_organisms::Offered::Yes(p) => Some(p.clone()),
                        _ => None,
                    };
                    addresses.push((m.address.as_str().to_owned(), press));
                }
                Block::Caution(m) => lines.push(m.text.as_str().to_owned()),
                Block::Heading(t) => lines.push(t.as_str().to_owned()),
                _ => {}
            }
        }
    });
    (addresses, lines)
}

fn pressed(state: &mut State, held: &Held, id: WalletId) -> Vec<Out> {
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = held;
    seen(Wallets::update(state, Msg::Press(Press::Receive(id)), &cx)).outs
}

/// Invariant: A wallet's card shows its first receive address, the one BIP84 publishes for its account key, and its press opens that address's code.
/// Regression: The card showed no receive address, so money could only be received by exploring the wallet's keys (main 1c11e9963).
/// Owner: app
#[test]
fn the_card_shows_the_first_receive_address_and_opens_its_code() {
    let (held, mut state, id) = bip84_held();
    let (addresses, _) = said(&state, &held);
    let [(address, Some(press))] = addresses.as_slice() else {
        panic!("one address with a press: {}", addresses.len());
    };
    assert_eq!(address, FIRST);
    assert!(*press == Press::Receive(id));
    assert!(matches!(
        pressed(&mut state, &held, id).as_slice(),
        [Out::Code(CodeOf::Address, a)] if a.as_str() == FIRST
    ));
}

/// Invariant: While a key of the wallet waits for its backup the card shows Back up before you receive and no receive address, and a press for its code is refused; once the backup is done the address shows.
/// Regression: Money received to a key whose only copy is in this session, which a lock loses (F31).
/// Owner: app
#[test]
fn no_receive_address_while_a_key_waits_for_its_backup() {
    let (mut held, state, id) = savings_held_with_key_waiting();
    let (addresses, lines) = said(&state, &held);
    assert!(addresses.is_empty());
    let back_up = faraday_strings::EN.glance_back_up_before;
    assert!(lines.iter().any(|l| l == back_up));
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = &held;
    assert!(matches!(
        Wallets::refuses(&state, &Msg::Press(Press::Receive(id)), &cx.view),
        Some(Refusal::BackUpFirst)
    ));
    held.waiting.clear();
    let (addresses, lines) = said(&state, &held);
    assert_eq!(addresses.len(), 1);
    assert!(!lines.iter().any(|l| l == back_up));
}

/// The savings wallet with its loaded key waiting for its backup.
fn savings_held_with_key_waiting() -> (Held, State, WalletId) {
    let (mut held, state, id) = savings_held();
    held.waiting = vec![session::WaitingItem::Held(KeyId::minted(1))];
    (held, state, id)
}
