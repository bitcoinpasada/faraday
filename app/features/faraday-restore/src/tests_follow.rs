//! Restore's description from Files, and a whole description of another network followed and
//! carried over a move (03 §7.4, A36).

use faraday_app_test::{Seen, TestView, changed, seen};
use faraday_bip::keys::Network;
use faraday_kernel::session::{Done, Follow, Followed};
use faraday_kernel::shared::{AnyChange, Done as Reply};
use faraday_kernel::{Carried, CarryValue, Feature, FileId, FlowMsg, StepFlow, route, session};
use faraday_port::bytes::Bytes;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::follow::{Kept, WALLET};
use crate::tests::{
    DESCRIPTION, described_slots, noted, row_heads, say, scanned, slot_asked, started,
};
use crate::{Msg, Out, Own, State, Step};

/// ORDINARY's Testnet account key at m/84'/1'/0', as Python's reference reads it: a whole
/// description of a single key on Testnet.
pub(crate) const TESTNET: &str = "wpkh([bf459b98/84h/1h/0h]tpubDDXYaqVmTf6pEsoqkMQyjfRnSYBmzVygJYH8afkmtFV8kvDJmbWoxL48csRzrgJQv9swyex22HBiDLiREA3xkFGLwx6C2pzQScTQRQn9Tmp/<0;1>/*)";

/// The session's answer to the first change `fx` asks, given to the flow: what was asked, and
/// what the flow did with the answer.
fn answer(
    flow: &mut State,
    tv: &TestView,
    fx: &mut Seen<Msg, Out>,
    given: Done,
) -> (AnyChange, Seen<Msg, Out>) {
    let (change, reply) = changed(fx.changes.remove(0));
    let (msg, _) = reply(Reply::Session(given));
    (change, seen(route::<crate::Restore>(flow, msg, &tv.ctx())))
}

fn carried_now(flow: &mut State) -> Option<Kept> {
    let mut into = Carried::empty();
    <crate::Restore as Feature>::carry(flow, &mut into);
    into.take::<Kept>(WALLET)
}

fn network_said() -> Vec<String> {
    vec![faraday_strings::EN.restore_scan_network.to_owned()]
}

/// Invariant: A whole description of another network than the session's is not refused at once: the session is asked to follow its network, with nothing the move would lose; on `Moves` no slot opens here and the next lock carries the description's public descriptor and name once, and a lock with no `Moves` carries nothing; a session that refuses the move, or answers `Same` and still differs, has the description refused as another network's, asked once.
/// Regression: Restore refused every wallet of another network, so a testnet description could never move an empty session to Testnet (rule A36); or the move dropped the wallet the person scanned, or a plain lock carried it.
/// Owner: app
#[test]
fn a_whole_description_of_another_network_asks_to_follow_and_a_move_carries_it() {
    let tv = TestView::device();
    let mut flow = started(&tv);
    let mut asked = scanned(&mut flow, &tv, TESTNET);
    assert!(asked.notes.is_empty(), "{:?}", noted(&tv, &asked));
    assert!(carried_now(&mut flow).is_none(), "nothing before Moves");
    let (change, moved) = answer(
        &mut flow,
        &tv,
        &mut asked,
        Done::Follow(Ok(Followed::Moves(Network::Testnet))),
    );
    assert!(matches!(
        change,
        AnyChange::Session(session::Change::Follow(Follow(Network::Testnet, losses)))
            if losses.iter().next().is_none()
    ));
    assert!(moved.notes.is_empty() && moved.changes.is_empty());
    assert_eq!(flow.inner().at, Step::Kind);
    assert!(flow.inner().described.is_none());
    let kept = carried_now(&mut flow).expect("the move carries the description");
    let back = Kept::decode(kept.encode().expose()).expect("the entry reads back");
    assert!(back == kept);
    let policy = faraday_intake::wallet::read_wallet(tv.ctx().compute, &kept.descriptor)
        .expect("the carried descriptor is the wallet");
    let same = faraday_intake::wallet::read_wallet(tv.ctx().compute, TESTNET).expect("a wallet");
    assert_eq!(policy.same_text(), same.same_text());
    assert!(carried_now(&mut flow).is_none(), "carried once");
    // Refused by the session, or `Same` on a session still of another network: refused, once.
    for given in [
        Done::Follow(Err(faraday_keys::Refusal::Moving)),
        Done::Follow(Ok(Followed::Same)),
    ] {
        let mut flow = started(&tv);
        let mut asked = scanned(&mut flow, &tv, TESTNET);
        let (_, after) = answer(&mut flow, &tv, &mut asked, given);
        assert_eq!(noted(&tv, &after), network_said());
        assert!(after.changes.is_empty(), "asked once");
        assert!(flow.inner().described.is_none());
        assert!(carried_now(&mut flow).is_none());
    }
}

/// Invariant: A whole description the session follows at once (`Same`) is read there, its slots open under the name it carried and no custom path in force.
/// Regression: The network changes and the description that changed it is gone, or the wallet comes back unnamed, or a path typed before it still holds Make the wallet back.
/// Owner: app
#[test]
fn a_description_followed_at_once_is_read_under_its_name() {
    let tv = TestView::device();
    let mut flow = crate::tests::at_seeds(&tv);
    let _ = say(&mut flow, &tv, Own::CustomPath);
    let _ = say(
        &mut flow,
        &tv,
        Own::Field(faraday_text_field::Msg::Fill(
            faraday_text::secret::SecretText::of("m/x"),
        )),
    );
    let _ = say(&mut flow, &tv, Own::UseTyped);
    assert_eq!(crate::tests::refusals(&flow, &tv).len(), 1);
    let _ = seen(route::<crate::Restore>(
        &mut flow,
        faraday_kernel::FlowMsg::Back,
        &tv.ctx(),
    ));
    let named = crate::tests::share(&[0, 1, 2])
        .replace("m/48'/0'", "m/48'/1'")
        .split(' ')
        .map(|w| {
            w.split_once('\n')
                .filter(|(k, _)| k.starts_with("xpub"))
                .map_or_else(
                    || w.to_owned(),
                    |(k, rest)| format!("{}\n{rest}", crate::tests::on_testnet(k)),
                )
        })
        .collect::<Vec<_>>()
        .join(" ");
    let mut asked = scanned(&mut flow, &tv, &named);
    let now = TestView::device_on(Network::Testnet);
    let _ = answer(
        &mut flow,
        &now,
        &mut asked,
        Done::Follow(Ok(Followed::Same)),
    );
    assert_eq!(flow.inner().at, Step::Seeds);
    let d = flow.inner().described.as_ref().expect("the description");
    assert_eq!(d.name.as_ref().map(Text::as_str), Some("T"));
    assert!(crate::tests::refusals(&flow, &now).is_empty());
}

/// Invariant: The build after a move shows Restore's page with the carried description read on the session's network: the Vault question asked first, then its slots open on Seeds under the name it carried; an entry that does not read whole starts a new flow and shows nothing.
/// Regression: The carried description was taken in but the page never shown, so the person ended on Home in the new mode with their wallet gone; or a torn entry brought back half a wallet.
/// Owner: app
#[test]
fn a_carried_description_reopens_restore_on_its_slots() {
    let tv = TestView::device_on(Network::Testnet);
    let descriptor = faraday_intake::wallet::read_wallet(tv.ctx().compute, TESTNET)
        .expect("a wallet")
        .to_descriptor_checksummed();
    let mut carried = Carried::empty();
    carried.put(
        WALLET,
        &Kept {
            descriptor,
            name: Some(Text::of("Spending")),
            given: None,
        },
    );
    let (flow, fx) = <crate::Restore as Feature>::start(&mut carried, &tv.ctx());
    let fx = seen(fx);
    assert!(matches!(fx.outs.as_slice(), [Out::Open]));
    assert!(fx.notes.is_empty());
    // The Vault question comes first, the description kept; its answer opens the slots.
    assert_eq!(flow.inner().at, Step::Vault);
    let mut flow = flow;
    let _ = say(
        &mut flow,
        &tv,
        Own::Vault(faraday_present::vault_first::VaultPress::No),
    );
    assert_eq!(flow.inner().at, Step::Seeds);
    let d = flow.inner().described.as_ref().expect("the description");
    assert_eq!(d.name.as_ref().map(Text::as_str), Some("Spending"));
    assert_eq!(described_slots(&flow), Some(1));
    assert!(row_heads(&flow, &tv).is_empty(), "its one slot is empty");
    assert!(
        slot_asked(&flow, &tv).is_some_and(|k| k.starts_with("Key 1 of the wallet ")),
        "{:?}",
        slot_asked(&flow, &tv)
    );
    // A torn entry: the descriptor could not be written, so nothing comes back.
    let mut torn = Carried::empty();
    torn.put(
        WALLET,
        &Kept {
            descriptor: Text::of("wpkh(\tx)"),
            name: None,
            given: None,
        },
    );
    let (flow, fx) = <crate::Restore as Feature>::start(&mut torn, &tv.ctx());
    assert!(seen(fx).outs.is_empty());
    assert_eq!(
        flow.inner().at,
        Step::Vault,
        "a new flow asks the vault first"
    );
    assert!(flow.inner().described.is_none());
}

/// Invariant: Files' Load the wallet begins Restore again wherever it stood and reads the file's own bytes as a scanned description: its slots open on Seeds; an answer to an earlier ask is dropped, and a file gone is no description and leaves the flow on Kind.
/// Regression: Load the wallet kept the seeds and the kind of the flow it interrupted, read the wrong file's late answer, or did nothing for a file that went.
/// Owner: app
#[test]
fn load_the_wallet_reads_the_files_description() {
    let tv = TestView::device();
    let mut flow = started(&tv);
    let _ = say(&mut flow, &tv, Own::Kind(0));
    let id = FileId::minted(100);
    let mut first = say(&mut flow, &tv, Own::File(id));
    assert_eq!(flow.inner().at, Step::Kind, "the flow begins again");
    assert!(
        !flow.inner().done[Step::Kind.index()..].iter().any(|d| *d),
        "nothing past the Vault question stands"
    );
    let mut second = say(&mut flow, &tv, Own::File(id));
    let bytes = || Bytes::new(DESCRIPTION.as_bytes().to_vec());
    let (_, late) = answer(&mut flow, &tv, &mut first, Done::ReadFile(Ok(bytes())));
    assert!(late.notes.is_empty());
    assert_eq!(
        flow.inner().at,
        Step::Kind,
        "the earlier ask's answer is dropped"
    );
    let (change, read) = answer(&mut flow, &tv, &mut second, Done::ReadFile(Ok(bytes())));
    assert!(matches!(
        change,
        AnyChange::Session(session::Change::ReadFile(session::ReadFile(f))) if f == id
    ));
    assert!(read.notes.is_empty(), "{:?}", noted(&tv, &read));
    assert_eq!(flow.inner().at, Step::Seeds);
    assert_eq!(described_slots(&flow), Some(3));
    // The file went before its bytes came.
    let mut asked = say(&mut flow, &tv, Own::File(id));
    let (_, gone) = answer(
        &mut flow,
        &tv,
        &mut asked,
        Done::ReadFile(Err(faraday_keys::Refusal::NoSuchFile)),
    );
    assert_eq!(
        noted(&tv, &gone),
        [faraday_strings::EN.restore_scan_not_description]
    );
    assert_eq!(flow.inner().at, Step::Kind);
    assert!(flow.inner().described.is_none());
}

/// Invariant: Files' Restore from share files reads each in turn: the sheets of one wallet are put together and open its slots, a sheet of another wallet between them passed over; where they do not open them, Restore says once why a file gave nothing (gone, no text, another wallet's), also beside the pieces in hand, and a sheet in hand read again is no such file.
/// Regression: One file that does not fit ends the reading, so the sheets after it are never read, or a file gone leaves Description, with or without pieces, with no word of why nothing came.
/// Owner: app
#[test]
fn share_files_are_read_in_turn_and_a_file_gone_is_said() {
    use crate::tests::share;
    let tv = TestView::device();
    let read = |files: Vec<Result<String, faraday_keys::Refusal>>| {
        let mut flow = started(&tv);
        let ids = (0..files.len()).map(|i| FileId::minted(100 + i as u32));
        let mut fx = say(&mut flow, &tv, Own::Sheets(ids.collect()));
        let mut said = Vec::new();
        for file in files {
            let given = file.map(|t| Bytes::new(t.into_bytes()));
            fx = answer(&mut flow, &tv, &mut fx, Done::ReadFile(given)).1;
            said.extend(noted(&tv, &fx));
        }
        assert!(fx.changes.is_empty(), "nothing more is asked");
        (flow, said)
    };
    let other = share(&[2]).replace("Name: T", "Name: U");
    let (flow, said) = read(vec![Ok(share(&[0, 1])), Ok(other), Ok(share(&[1, 2]))]);
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(StepFlow::at(flow.inner()), Step::Seeds);
    assert_eq!(described_slots(&flow), Some(3));
    // Another wallet's sheets over the description read: Restore begins again on them.
    let mut flow = flow;
    let again = say(&mut flow, &tv, Own::Sheets(vec![FileId::minted(100)]));
    assert_eq!(again.changes.len(), 1);
    assert_eq!(described_slots(&flow), None);
    let (flow, said) = read(vec![Err(faraday_keys::Refusal::NoSuchFile)]);
    assert_eq!(said, [faraday_strings::EN.restore_scan_not_description]);
    assert_eq!(StepFlow::at(flow.inner()), Step::Description);
    // Beside a piece in hand: the first file that gave nothing is said, once.
    let none = || Err(faraday_keys::Refusal::NoSuchFile);
    let other = share(&[2]).replace("Name: T", "Name: U");
    let (_, said) = read(vec![Ok(share(&[0])), Ok(other), none()]);
    assert_eq!(said, [faraday_strings::EN.restore_scan_other_wallet]);
    let (_, said) = read(vec![none(), Ok(share(&[0]))]);
    assert_eq!(said, [faraday_strings::EN.restore_scan_not_description]);
    let (_, said) = read(vec![Ok(share(&[0])), Ok(share(&[0]))]);
    assert!(said.is_empty(), "{said:?}");
}

/// Invariant: A file read asked before Restore was cancelled, or before it began again on a description scanned, does nothing when its answer comes: nothing is read and nothing is said.
/// Regression: The answer is taken for the restore on the screen, which then stands on a wallet the person had left, or says the file it never asked for is no description.
/// Owner: app
#[test]
fn a_file_asked_before_cancel_or_a_new_description_answers_nothing() {
    let tv = TestView::device();
    for again in [false, true] {
        for given in [
            Ok(Bytes::new(crate::tests::share(&[0, 1]).into_bytes())),
            Err(faraday_keys::Refusal::NoSuchFile),
        ] {
            let mut flow = started(&tv);
            let mut asked = say(&mut flow, &tv, Own::File(FileId::minted(100)));
            let (_, reply) = changed(asked.changes.remove(0));
            if again {
                let _ = say(&mut flow, &tv, Own::Described(SecretText::of(DESCRIPTION)));
            } else {
                let _ = seen(route::<crate::Restore>(
                    &mut flow,
                    FlowMsg::Cancel,
                    &tv.ctx(),
                ));
            }
            let stood = (StepFlow::at(flow.inner()), described_slots(&flow));
            let (msg, _) = reply(Reply::Session(Done::ReadFile(given)));
            let fx = seen(route::<crate::Restore>(&mut flow, msg, &tv.ctx()));
            assert!(noted(&tv, &fx).is_empty(), "again: {again}");
            assert!((StepFlow::at(flow.inner()), described_slots(&flow)) == stood);
            assert_eq!(StepFlow::begun(flow.inner()), again);
        }
    }
}
