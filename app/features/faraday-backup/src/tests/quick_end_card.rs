//! The quick paper backup's end card (`docs/BACKUP-FLOW.md` §19.2): the wallet's first receive
//! address, its code, Show wallet QR and Open the wallet.

use faraday_app_test::{TestView, test_compute};
use faraday_kernel::session::WaitingItem;
use faraday_kernel::{CodeOf, KeyId};
use faraday_present::ShowFlow;
use faraday_strings::EN;
use faraday_text::Text;

use super::quick_support::{begun_quick, quick, typed_back, written};
use super::{Pressing, drawn, held, on, press_bar, press_drawn};
use crate::{From, Out, QuickPress};

/// Invariant: Done after the match opens the end card titled Backup done with the wallet's name, whose First receive address row shows the wallet's address 0/0 and opens its code, whose Show wallet QR opens the wallet's code, and whose Open the wallet ends the backup as Finished from Make a new wallet.
/// Regression: The quick paper backup ended on the checklist's Done with nothing to receive at, so the person left with no address and no way to the wallet's code.
/// Owner: app
#[test]
fn the_end_card_gives_the_first_address_and_the_wallets_code() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let (mut state, _) = begun_quick(&cx, From::Create);
    written(&mut state, &cx);
    let _ = typed_back(&mut state, &cx);
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    let named = faraday_app_test::with_show(|show| {
        let flow = state.inner();
        match ShowFlow::title(flow, crate::Step::Checklist, show) {
            faraday_kernel::Line::Filled(t) => Some(t),
            faraday_kernel::Line::Fixed(_) => None,
        }
    });
    assert_eq!(
        named,
        Some(Text::fill(EN.wallet_done_backup, &["Spending"]))
    );
    let wallet = cx.view.session.wallet(faraday_kernel::WalletId::minted(0));
    let address = wallet
        .and_then(|w| {
            w.policy
                .address_at(test_compute(), w.network, false, 0)
                .ok()
        })
        .map(|a| a.to_string())
        .expect("the wallet's first address");
    let (texts, _) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.compact_first_receive));
    assert!(texts.contains(&address), "{texts:?}");
    let fx = press_drawn(&mut state, &cx, false, quick(QuickPress::Receive));
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Code(CodeOf::Address, a)] if a.as_str() == address
    ));
    let fx = press_drawn(&mut state, &cx, false, quick(QuickPress::WalletQr));
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Code(CodeOf::Descriptor(_), _)]
    ));
    let fx = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    assert!(matches!(fx.outs.as_slice(), [Out::Finished(From::Create)]));
}

/// Invariant: The end card of a key that still waits for its backup shows no First receive address row and its press opens no code; once the key is released the row shows.
/// Regression: A key kept back after its words were copied (a passphrase with no copy, another backup not written) had its first receive address shown, so money could be received to a key a lock loses (F31).
/// Owner: app
#[test]
fn the_end_card_shows_no_address_while_the_key_waits() {
    let view = TestView::device();
    let mut held = held("Spending", true, 0).with_first_key();
    held.waiting = vec![WaitingItem::Held(KeyId::minted(0))];
    let cx = on(&view, &held);
    let (mut state, _) = begun_quick(&cx, From::Create);
    written(&mut state, &cx);
    let _ = typed_back(&mut state, &cx);
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    let (texts, hits) = drawn(&state, &cx, false);
    assert!(!texts.iter().any(|t| t == EN.compact_first_receive));
    assert!(!hits.contains(&quick(QuickPress::Receive)));
    let fx = press_bar(&mut state, &cx, quick(QuickPress::Receive));
    assert!(!fx.outs.iter().any(|o| matches!(o, Out::Code(..))));
    held.waiting.clear();
    let cx = on(&view, &held);
    let (texts, hits) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.compact_first_receive));
    assert!(hits.contains(&quick(QuickPress::Receive)));
}

/// Invariant: The end card shows the plan's three checks, the one place read as No: a single place, and its Lock and Power off ask for the lock and the Power sheet; the online app's reads Quit.
/// Regression: The backup ended with no word on what one lost or found place means, and no way to lock or power off from its last screen.
/// Owner: app
#[test]
fn the_end_card_says_the_plans_checks_and_ends_the_visit() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let mut cx = on(&view, &held);
    let (mut state, _) = begun_quick(&cx, From::Create);
    written(&mut state, &cx);
    let _ = typed_back(&mut state, &cx);
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    let (texts, _) = drawn(&state, &cx, false);
    for line in faraday_plan::CHECK_LINES {
        assert!(texts.iter().any(|t| t == line), "{line}: {texts:?}");
    }
    assert!(texts.iter().any(|t| t == EN.plan_no_single_place));
    assert!(texts.iter().any(|t| t == EN.nav_power_off));
    let fx = press_drawn(&mut state, &cx, false, quick(QuickPress::Lock));
    assert!(matches!(fx.outs.as_slice(), [Out::LockAsk]));
    let fx = press_drawn(&mut state, &cx, false, quick(QuickPress::PowerOff));
    assert!(matches!(fx.outs.as_slice(), [Out::PowerOff]));
    cx.view.mode.online = true;
    let (texts, _) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.settings_quit), "{texts:?}");
    assert!(!texts.iter().any(|t| t == EN.nav_power_off));
}

/// Invariant: The end card draws the wallet's chart at both sizes: the wallet with its key, held here, and Place 1, where the seed is kept.
/// Regression: The backup ended with no picture of where the seed is kept, which `main`'s end card draws.
/// Owner: app
#[test]
fn the_end_card_draws_where_the_seed_is_kept() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let (mut state, _) = begun_quick(&cx, From::Create);
    written(&mut state, &cx);
    let _ = typed_back(&mut state, &cx);
    let _ = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    for compact in [false, true] {
        // A line of the chart may wrap.
        let texts = drawn(&state, &cx, compact).0.join(" ");
        for want in [
            Text::fill(EN.glance_place, &["1"]).as_str(),
            EN.mscheck_yours_single,
        ] {
            assert!(texts.contains(want), "{want}: {texts}");
        }
    }
}
