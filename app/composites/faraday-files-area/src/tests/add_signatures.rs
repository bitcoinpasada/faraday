//! Add to signatures: another signer's copy of the spend open on Spend's page, in the Inbox.

use faraday_app_test::TestView;
use faraday_kernel::session::{FileKind, Found, SpendOpen};
use faraday_text::Text;

use super::{Giving, start};
use crate::offers::button;
use crate::update::offered_in;
use crate::{Msg, Offer};

/// Invariant: A PSBT of the open spend's transaction leads its menu and its row with Add to signatures and offers no Sign, whoever is left to sign it; the file that spend came from, a PSBT of another transaction, and every file once the spend is gone keep their own offers.
/// Regression: Files offered to open another signer's copy as a spend of its own, or only to check it, so its signature could not be added from there.
/// Owner: app
#[test]
fn a_copy_of_the_open_spend_offers_its_signatures() {
    let view = TestView::device()
        .with_inbox_file("pay.psbt", FileKind::Psbt)
        .with_inbox_file("signed.psbt", FileKind::Psbt)
        .with_inbox_file("other.psbt", FileKind::Psbt);
    let mut state = start(&view);
    let ids: Vec<_> = super::inbox(&view);
    let [own, copy, other] = ids[..] else {
        panic!("three files");
    };
    let giving = Giving {
        inner: view.ctx().view.session,
        found: Found {
            to_sign: ids.clone(),
            psbts: vec![(own, [1; 32]), (copy, [1; 32]), (other, [2; 32])],
            ..Found::default()
        },
    };
    let mut cx = view.ctx();
    cx.view.session = &giving;
    let first = |state: &crate::State, id| {
        let menu = offered_in(&state.menus, &cx.view, id);
        let file = giving.inner.inbox().iter().find(|f| f.id == id);
        let row = button(&cx.view, file.expect("held"), state.menus.spend.as_ref());
        assert_eq!(
            row,
            menu.first().copied(),
            "the row's button leads the menu"
        );
        assert_eq!(
            menu.contains(&Offer::Sign(id)),
            !menu.contains(&Offer::AddSignatures(id))
        );
        row
    };
    assert_eq!(first(&state, copy), Some(Offer::Sign(copy)));
    let tell = |state: &mut crate::State, open| {
        let _ = super::send(state, &view, Msg::Spending(open));
    };
    tell(
        &mut state,
        Some(SpendOpen {
            wallet: None,
            source: Text::of("pay.psbt"),
            txid: [1; 32],
            begun: false,
            finished: false,
        }),
    );
    assert_eq!(first(&state, copy), Some(Offer::AddSignatures(copy)));
    assert_eq!(first(&state, own), Some(Offer::Sign(own)));
    assert_eq!(first(&state, other), Some(Offer::Sign(other)));
    tell(&mut state, None);
    assert_eq!(first(&state, copy), Some(Offer::Sign(copy)));
}
