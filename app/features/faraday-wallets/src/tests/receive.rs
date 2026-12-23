//! The card's First receive address: what it shows, what its press sends, and what is held back
//! while a key waits for its backup.

use faraday_app_test::TestView;
use faraday_kernel::{CodeOf, Ctx};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;

use super::{came, id, on_the_card, press, savings_with, wallet_of};
use crate::{Out, Press, State};

/// BIP84's published test vector: the account key of its words, and its first receive address.
const BIP84: &str = "wpkh([73c5da0a/84h/0h/0h]xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/<0;1>/*)";
const FIRST: &str = "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu";

/// Each address the wallet's page shows, with the press it takes, and how many cautions.
fn addresses(state: &State, cx: &Ctx<'_>) -> (Vec<(String, Option<Press>)>, usize) {
    on_the_card(state, cx, |_, _, blocks| {
        let (mut addresses, mut cautions) = (Vec::new(), 0);
        for block in blocks {
            match block {
                Block::Address(m, offered) => {
                    let press = match offered {
                        Offered::Yes(p) => Some(p.clone()),
                        _ => None,
                    };
                    addresses.push((m.address.as_str().to_owned(), press));
                }
                Block::Caution(_) => cautions += 1,
                _ => {}
            }
        }
        (addresses, cautions)
    })
}

/// Invariant: A wallet's card shows its first receive address, the one BIP84 publishes for its account key, and its press opens that address's code.
/// Regression: The card showed no receive address, so money could only be received by exploring the wallet's keys (main 1c11e9963).
/// Owner: app
#[test]
fn the_card_shows_the_first_receive_address_and_opens_its_code() {
    let view = TestView::device().with_loaded_wallet(wallet_of(BIP84));
    let cx = view.ctx();
    let mut state = came(&cx);
    let (shown, _) = addresses(&state, &cx);
    assert!(shown == [(FIRST.to_owned(), Some(Press::Receive(id())))]);
    assert!(matches!(
        press(&mut state, &cx, Press::Receive(id())).outs.as_slice(),
        [Out::Code(CodeOf::Address, a)] if a.as_str() == FIRST
    ));
}

/// Invariant: While a key of the wallet waits for its backup the card shows a caution in its first receive address's place, and a press for its code is refused; once the backup is done the address shows.
/// Regression: Money received to a key whose only copy is in this session, which a lock loses (F31).
/// Owner: app
#[test]
fn no_receive_address_while_a_key_waits_for_its_backup() {
    let mut cautions = Vec::new();
    for (view, waits) in [
        (savings_with(&[0]).with_held_key(), true),
        (savings_with(&[0]), false),
    ] {
        let cx = view.ctx();
        let mut state = came(&cx);
        let (shown, caution) = addresses(&state, &cx);
        assert_eq!(shown.is_empty(), waits);
        cautions.push(caution);
        let fx = press(&mut state, &cx, Press::Receive(id()));
        assert_eq!(fx.outs.is_empty(), waits);
        assert_eq!(!fx.refused.is_empty(), waits);
    }
    assert!(cautions[0] > cautions[1], "it says why");
}
