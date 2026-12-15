//! The quick paper backup's end card (`docs/BACKUP-FLOW.md` §19.2): the wallet's first receive
//! address, its code, Show wallet QR and Open the wallet.

use faraday_app_test::{TestView, test_compute};
use faraday_kernel::CodeOf;
use faraday_present::ShowFlow;
use faraday_strings::EN;
use faraday_text::Text;

use super::quick_support::{begun_quick, quick, typed_back, written};
use super::{Pressing, drawn, held, on, press_drawn};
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
    assert!(texts.iter().any(|t| *t == address), "{texts:?}");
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
