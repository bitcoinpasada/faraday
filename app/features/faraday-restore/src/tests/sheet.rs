//! The wallet confirmation sheet over Keys (F254, F286): what the hold sends, what stands still
//! under it, and what takes it down.

use faraday_app_test::{TestView, changed, seen};
use faraday_kernel::shared::{AnyChange, Changed, Done as Reply};
use faraday_kernel::{Feature, FileId, FlowMsg, KeyId, Notice, WalletId, route, session};
use faraday_organisms::content::Block;
use faraday_strings::{EN, fill};

use super::stands::held_back;
use super::{DESCRIPTION, noted, press, say, scanned, started};
use crate::{Out, Own, Restore, State};

/// `text` read, its three slots passed as Not here and Make the wallet answered with the sheet.
fn asked(tv: &TestView, text: &str) -> State {
    let mut flow = started(tv);
    let _ = scanned(&mut flow, tv, text);
    for _ in 0..3 {
        let _ = press(&mut flow, tv, "Not here", 0);
    }
    held_back(&mut flow, tv);
    flow
}

/// The descriptor checksum row of the sheet the template draws; none where no sheet is drawn.
fn checksum_row(flow: &State, tv: &TestView) -> Option<String> {
    tv.showing(|view, show| {
        let model = faraday_present::fill(flow, view, show);
        model
            .asking_sheet()?
            .sheet
            .body
            .0
            .iter()
            .find_map(|b| match b {
                Block::Fact { label, value, .. } if label.as_str() == EN.mscheck_checksum => {
                    Some(value.as_str().to_owned())
                }
                _ => None,
            })
    })
}

/// Invariant: The hold sends the session the wallet the sheet listed; its answer notes how many keys nothing vouches for and hands on the keys ticked, a key unticked again not among them.
/// Regression: The ticks went with the sheet, so a key the person compared read "Not checked" for the rest of the session.
/// Owner: app
#[test]
fn the_hold_hands_on_the_keys_ticked() {
    let tv = TestView::device();
    let mut flow = asked(&tv, DESCRIPTION);
    for n in [0, 2, 0] {
        let _ = say(&mut flow, &tv, Own::Tick(n));
    }
    let mut held = say(&mut flow, &tv, Own::Confirm);
    let (change, reply) = changed(held.changes.remove(0));
    let AnyChange::Session(session::Change::ConfirmWallet(sent)) = change else {
        panic!("the hold confirms the wallet");
    };
    let id = WalletId::minted(0);
    let (msg, _) = reply(Reply::Session(session::Done::ConfirmWallet(Ok(id))));
    let told = seen(route::<Restore>(&mut flow, msg, &tv.ctx()));
    assert_eq!(
        noted(&tv, &told),
        [fill(EN.keycheck_added_many, &[EN.wallet_default_name, "2"])],
        "a wallet with no name is told under the default one"
    );
    let [
        Out::Ticked {
            wallet,
            from,
            ticks,
        },
    ] = told.outs.as_slice()
    else {
        panic!("the ticks go on");
    };
    assert!(*wallet == id && **from == sent.0.policy);
    assert_eq!(ticks, &[false, false, true]);
}

/// Invariant: While the sheet stands no press under it is taken and Continue adds nothing; it goes, the wallet not added, with its Cancel, with Back, which stays on Keys, with the page left, with a key come into the session or gone from it, and with a file that begins Restore again.
/// Regression: The hold added a wallet other than the one the slots showed, or the sheet still read "Yours" for a key no longer loaded.
/// Owner: app
#[test]
fn the_sheet_is_modal_and_goes_with_any_change_under_it() {
    let tv = TestView::device();
    let up = |flow: &State| checksum_row(flow, &tv).is_some();
    let mut flow = asked(&tv, DESCRIPTION);
    for under in [Own::NotHere, Own::Reopen(0), Own::CustomPath] {
        assert_eq!(say(&mut flow, &tv, under).refused.len(), 1);
    }
    let onward = seen(route::<Restore>(&mut flow, FlowMsg::Forward, &tv.ctx()));
    assert!(onward.changes.is_empty(), "Continue adds nothing");
    assert!(up(&flow), "and the sheet stands");
    let came = Changed::Session(session::Changed::KeyCame(KeyId::minted(1)));
    let gone = Changed::Session(session::Changed::KeyGone(KeyId::minted(1)));
    for notice in [Notice::Left, Notice::Shared(&came), Notice::Shared(&gone)] {
        let mut flow = asked(&tv, DESCRIPTION);
        assert!(up(&flow));
        let _ = <Restore as Feature>::notice(&mut flow, &notice, &tv.ctx());
        assert!(!up(&flow));
    }
    for way in [
        FlowMsg::Own(Own::Decline),
        FlowMsg::Back,
        FlowMsg::Own(Own::SeedFile(FileId::minted(100))),
        FlowMsg::Own(Own::Sheets(vec![FileId::minted(100)])),
    ] {
        let mut flow = asked(&tv, DESCRIPTION);
        let stays = matches!(way, FlowMsg::Back);
        let fx = seen(route::<Restore>(&mut flow, way, &tv.ctx()));
        assert!(!up(&flow));
        assert!(
            !fx.changes.into_iter().any(|c| matches!(
                changed(c).0,
                AnyChange::Session(session::Change::ConfirmWallet(_))
            )),
            "the wallet is not added"
        );
        if stays {
            assert_eq!(super::StepFlow::at(flow.inner()), crate::Step::Seeds);
        }
    }
}

/// Invariant: The sheet's checksum row shows the checksum the description gave, as given, with "holds"; for a description given without one, the wallet's own as worked out here.
/// Regression: A checksum Faraday worked out read as one the setup had given.
/// Owner: app
#[test]
fn the_checksum_a_description_gave_is_shown_as_given() {
    let tv = TestView::device();
    let policy =
        faraday_intake::wallet::read_wallet(tv.ctx().compute, DESCRIPTION).expect("a wallet");
    let sum = policy.checksum().to_string();
    let given = policy.to_descriptor_checksummed();
    assert_eq!(
        checksum_row(&asked(&tv, &given), &tv),
        Some(fill(EN.mscheck_checksum_holds, &[&sum]))
    );
    assert_eq!(
        checksum_row(&asked(&tv, DESCRIPTION), &tv),
        Some(fill(EN.mscheck_checksum_worked_out, &[&sum]))
    );
}

/// Invariant: The checksum a description gave is still shown as given after the move to the description's network that restarted Restore.
/// Regression: The move carried Faraday's own text of the wallet alone, so the sheet said none was given.
/// Owner: app
#[test]
fn the_checksum_given_is_kept_across_a_move() {
    let tv = TestView::device();
    let mut carried = faraday_kernel::Carried::empty();
    carried.put(
        crate::follow::WALLET,
        &crate::follow::Kept {
            descriptor: faraday_text::Text::of(DESCRIPTION),
            name: None,
            given: Some(faraday_text::Text::of("63t45cpe")),
        },
    );
    let (mut flow, _) = <Restore as Feature>::start(&mut carried, &tv.ctx());
    let no = faraday_present::vault_first::VaultPress::No;
    let _ = say(&mut flow, &tv, Own::Vault(no));
    for _ in 0..3 {
        let _ = press(&mut flow, &tv, "Not here", 0);
    }
    held_back(&mut flow, &tv);
    assert_eq!(
        checksum_row(&flow, &tv),
        Some(fill(EN.mscheck_checksum_holds, &["63t45cpe"]))
    );
}
