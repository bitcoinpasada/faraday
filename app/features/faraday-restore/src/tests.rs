//! Restore's rules: what a config and its derivations may say, how shares merge, what each step
//! takes, which seeds the slots take, and what a lock leaves.

use faraday_app_test::{Seen, TestView, seen};
use faraday_bip::keys::Fingerprint;
use faraday_kernel::shared::Changed;
use faraday_kernel::{AtLock, Carried, Feature, FlowMsg, KeyId, Notice, StepFlow, route, session};
use faraday_organisms::Offered;
use faraday_organisms::content::{Block, Organism};
use faraday_present::{FlowPress, ShowFlow};
use faraday_testkit::test_seeds;
use faraday_text::Text;
use faraday_ways_in::{Opening, SlotRefusal, Wants};

use crate::Kind;
use crate::config::{Refusal, merge, readable};
use crate::{Count, Msg, Out, Own, Press, Restore, State, Step};

mod copy_in;
mod pick;
mod stands;
mod vault_first;

const KEY: &str = "xpub6EeqK2JLwngrHJEQ4X4iqrySZV9qU3TgwMgf6NStLZa37AfNiHTtTE9ji1F9YQDLArJMLy8sw3Q2samVj5VQQjaaUHr5z2Hz57NWHJCfh31";
const KEY_B: &str = "xpub6EFjRTDekDh2sARTm1vbBFeVFb8srMNspMpgypVTSRnzabCbm5ch3oqiw5K9ah7mo9gLub8yU6ciBnrbFwtrXRJY93CThvb9oqVCK47dBEx";
const KEY_C: &str = "xpub6EvbTisSw8RtWaatFV6xEgY1v1TymXwGfu4kn8PfYcdbPthFWK8McYnVQwxF5EfQQeu6bYpgQ9vG3wgSREeeQSkUzvcidGMjujQroTd1VrT";
const PATH: &str = "m/48'/0'/0'/2'";

/// The three keys of a 2 of 3 as a share of the keys at `which`.
pub(crate) fn share(which: &[usize]) -> String {
    let keys = [("9a6a2580", KEY), ("5d388376", KEY_B), ("cf2e083d", KEY_C)];
    let mut s = "# Partial\nName: T\nPolicy: 2 of 3\nFormat: P2WSH\n".to_owned();
    for &i in which {
        s.push_str(&format!(
            "\nDerivation: {PATH}\n{}: {}\n",
            keys[i].0, keys[i].1
        ));
    }
    s
}

/// Invariant: Restore's pieces put together on the one model: shares of one wallet merge once every key is in hand, and not before, the rebuilt config reads as the wallet, and a whole description joins them through the reader of whole descriptions, kept as it arrived; shares of two wallets, a fingerprint named twice, a text that is no piece and no text are refused.
/// Regression: Sheets of two wallets are combined into one, a share that names one fingerprint twice is taken for the wallet's, or a description read whole by Restore is not one of the pieces.
/// Owner: app
#[test]
fn shares_merge_into_the_wallet_they_are_of() {
    let tv = TestView::device();
    let c = tv.ctx().compute;
    let one = merge(c, &[share(&[0, 1])]).unwrap();
    assert!(one.whole().is_none(), "two of three keys do not rebuild");
    assert_eq!(one.keys().len(), 2);
    let two = merge(c, &[share(&[0, 1]), share(&[1, 2])]).unwrap();
    let rebuilt = two.whole().expect("every key is in hand");
    assert!(readable(c, &rebuilt));
    // The wallet's descriptor, read whole, with a share of it: the descriptor as it arrived.
    let descriptor = format!(
        "wsh(sortedmulti(2,[9a6a2580/48h/0h/0h/2h]{KEY}/<0;1>/*,[5d388376/48h/0h/0h/2h]{KEY_B}/<0;1>/*,[cf2e083d/48h/0h/0h/2h]{KEY_C}/<0;1>/*))"
    );
    let with = merge(c, &[share(&[0]), descriptor.clone()]).unwrap();
    assert_eq!(with.whole().as_deref(), Some(descriptor.as_str()));
    // Another quorum, another name, another size: not of one wallet.
    let other = share(&[2]).replace("2 of 3", "3 of 3");
    assert_eq!(
        merge(c, &[share(&[0, 1]), other]).err(),
        Some(Refusal::OtherWallet)
    );
    let named = share(&[2]).replace("Name: T", "Name: U");
    assert_eq!(
        merge(c, &[share(&[0, 1]), named]).err(),
        Some(Refusal::OtherWallet)
    );
    let twice = format!("{}\n9a6a2580: {KEY}\n", share(&[0]));
    assert_eq!(
        merge(c, &[twice]).err(),
        Some(Refusal::KeyTwice(Text::of("9a6a2580")))
    );
    assert_eq!(merge(c, &["not a config"]).err(), Some(Refusal::NotAPiece));
    assert_eq!(merge::<&str>(c, &[]).err(), Some(Refusal::NoPieces));
}

/// Invariant: A rebuilt config whose key carries a SLIP-132 version of another script than the file's (a single-key zpub or a nested Ypub in a P2WSH wallet) does not read as a wallet; one of the file's own script does.
/// Regression: A key of the wrong script is rebuilt into a wallet whose addresses are not the backup's.
/// Owner: app
#[test]
fn a_config_with_a_slip132_key_of_another_script_is_not_readable() {
    use faraday_bip::slip132::{Script, encode};
    let tv = TestView::device();
    let c = tv.ctx().compute;
    let config = |second: &str| {
        format!(
            "Policy: 2 of 2\nFormat: P2WSH\nDerivation: {PATH}\n9a6a2580: {KEY}\n5d388376: {second}\n"
        )
    };
    assert!(readable(c, &config(KEY_B)));
    let multi = encode(KEY_B, Script::NativeMultisig).unwrap();
    assert!(readable(c, &config(&multi)));
    for script in [Script::NativeSegwit, Script::NestedMultisig] {
        let other = encode(KEY_B, script).unwrap();
        assert!(!readable(c, &config(&other)), "{}", other.as_str());
    }
}

// ---- the flow ----

/// Restore as it opens: on the Vault question.
pub(crate) fn opened(tv: &TestView) -> State {
    <Restore as Feature>::start(&mut Carried::empty(), &tv.ctx()).0
}

/// Restore past the Vault question, answered No: on Kind, where a test begins when the vault is
/// not what it is about.
pub(crate) fn started(tv: &TestView) -> State {
    let mut flow = opened(tv);
    let _ = say(
        &mut flow,
        tv,
        Own::Vault(faraday_present::vault_first::VaultPress::No),
    );
    assert_eq!(flow.inner().at, Step::Kind);
    flow
}

/// Every control the card offers, by its label: the press it sends.
pub(crate) fn drawn(flow: &State, tv: &TestView) -> Vec<(String, FlowPress<Step, Press>)> {
    tv.showing(|view, show| {
        let mut out = Vec::new();
        for block in ShowFlow::card(flow.inner(), view, show).0 {
            match block {
                Block::Buttons(buttons) => {
                    for b in buttons {
                        if let Offered::Yes(p) = b.offered {
                            out.push((b.label.as_str().to_owned(), p));
                        }
                    }
                }
                Block::Rows(rows) => {
                    for r in rows {
                        if let Offered::Yes(p) = r.offered {
                            out.push((r.headline.as_str().to_owned(), p));
                        }
                    }
                }
                // The ways in over the open slot, the ways-in component's buttons.
                Block::Part(Organism::WaysIn(ways)) => {
                    let label = ways.other_label.as_str().to_owned();
                    for w in ways.first.into_iter().chain(ways.others) {
                        out.push((w.label.as_str().to_owned(), w.press));
                    }
                    out.push((label, ways.open_others));
                }
                _ => {}
            }
        }
        out
    })
}

/// The refusal line the step shows at its foot (`ShowFlow::failure`, which the template stands
/// there), as a list of none or one.
pub(crate) fn refusals(flow: &State, tv: &TestView) -> Vec<String> {
    tv.showing(|view, show| {
        ShowFlow::failure(flow.inner(), view, show)
            .into_iter()
            .map(|l| match l {
                faraday_kernel::Line::Fixed(t) => t.to_owned(),
                faraday_kernel::Line::Filled(t) => t.as_str().to_owned(),
            })
            .collect()
    })
}

/// Presses the `nth` control the card draws under `label`: nothing the card does not offer.
pub(crate) fn press(flow: &mut State, tv: &TestView, label: &str, nth: usize) -> Seen<Msg, Out> {
    let found = drawn(flow, tv)
        .into_iter()
        .filter(|(l, _)| l == label)
        .nth(nth)
        .unwrap_or_else(|| panic!("the card draws no {label} to press"));
    seen(route::<Restore>(flow, found.1.into(), &tv.ctx()))
}

pub(crate) fn say(flow: &mut State, tv: &TestView, own: Own) -> Seen<Msg, Out> {
    seen(route::<Restore>(flow, FlowMsg::Own(own), &tv.ctx()))
}

pub(crate) const SINGLE: &str = "Single key";
pub(crate) const MULTI: &str = "Multisig";

/// Invariant: A Kind row moves the flow on, to Quorum for a multisig, which starts at two of three, and to Description for a single key; More steps the keys and the majority follows them, and a count at its least offers no Fewer.
/// Regression: A multisig starts at one key, so its quorum is 1 of 1, or a count changed leaves the quorum at a number the keys no longer allow.
/// Owner: app
#[test]
fn a_kind_moves_on_and_a_multisig_starts_at_two_of_three() {
    let tv = TestView::device();
    let mut single = started(&tv);
    let _ = press(&mut single, &tv, SINGLE, 0);
    assert_eq!(single.inner().at, Step::Description);
    let mut flow = started(&tv);
    let _ = press(&mut flow, &tv, MULTI, 0);
    assert_eq!(flow.inner().at, Step::Quorum);
    assert_eq!((flow.inner().m, flow.inner().n), (2, 3));
    // The keys' More steps to four, and the majority with it.
    let _ = press(&mut flow, &tv, "More", 1);
    assert_eq!((flow.inner().m, flow.inner().n), (3, 4));
    let _ = press(&mut flow, &tv, "Fewer", 1);
    let _ = press(&mut flow, &tv, "Fewer", 1);
    assert_eq!((flow.inner().m, flow.inner().n), (2, 2));
    let fewer = drawn(&flow, &tv)
        .iter()
        .filter(|(l, _)| l == "Fewer")
        .count();
    assert_eq!(
        fewer, 1,
        "only the signatures' Fewer: two keys is the least"
    );
}

/// A single key's flow at its Seeds step: its one slot open.
pub(crate) fn at_seeds(tv: &TestView) -> State {
    let mut flow = started(tv);
    let _ = press(&mut flow, tv, SINGLE, 0);
    let _ = press(&mut flow, tv, "I have the seed", 0);
    assert_eq!(flow.inner().at, Step::Seeds);
    flow
}

fn two_keys() -> (TestView, Fingerprint, Fingerprint) {
    let [a, b, _] = test_seeds();
    let tv = TestView::device().with_key(a).with_key(b);
    let fps: Vec<Fingerprint> = tv
        .ctx()
        .view
        .session
        .keys()
        .all()
        .map(|k| k.fingerprint)
        .collect();
    (tv, fps[0], fps[1])
}

/// Invariant: The open slot asks Add a key for its key with what the slots take, and the key Add a key answers with fills the slot; once every slot is filled the next seed is refused with the slots' words and no way to add one is drawn.
/// Regression: Restore takes a second seed for a wallet of one key, or draws the ways in over a slot that cannot take a key.
/// Owner: app
#[test]
fn a_slot_takes_a_seed_and_a_filled_wallet_takes_no_more() {
    let (tv, first, second) = two_keys();
    let mut flow = at_seeds(&tv);
    let asked = press(&mut flow, &tv, "Type the words", 0);
    let [Out::Slot(slot)] = asked.outs.as_slice() else {
        panic!("one ask of Add a key, got {}", asked.outs.len());
    };
    assert_eq!(slot.opening, Opening::RestoreSlot);
    assert_eq!(
        slot.wants,
        Wants::Seeds {
            taken: vec![],
            room: true
        }
    );
    let _ = say(&mut flow, &tv, Own::Took(first));
    assert_eq!(flow.inner().taken, vec![first]);
    assert!(
        !drawn(&flow, &tv).iter().any(|(l, _)| l == "Type the words"),
        "no way in over a wallet whose slots are filled"
    );
    let _ = say(&mut flow, &tv, Own::Took(second));
    assert_eq!(
        flow.inner().taken,
        vec![first],
        "the second seed is refused"
    );
    assert_eq!(flow.inner().problem, Some(SlotRefusal::EverySlot));
    assert!(refusals(&flow, &tv).contains(&"Every slot is filled".to_owned()));
    // The same seed again is taken as it is.
    let _ = say(&mut flow, &tv, Own::Took(first));
    assert_eq!(flow.inner().taken, vec![first]);
    assert_eq!(flow.inner().problem, None);
}

/// Invariant: A key removed from the session opens its slot again, and a key that is still loaded keeps its slot.
/// Regression: A removed seed still counts as one of Restore's, so the wallet is made from a key that is no longer there (main 083d29bc5).
/// Owner: app
#[test]
fn a_key_removed_from_the_session_opens_its_slot() {
    let (tv, first, _) = two_keys();
    let mut flow = at_seeds(&tv);
    let _ = say(&mut flow, &tv, Own::Took(first));
    let gone = Changed::Session(session::Changed::KeyGone(KeyId::minted(0)));
    let _ = <Restore as Feature>::notice(&mut flow, &Notice::Shared(&gone), &tv.ctx());
    assert_eq!(flow.inner().taken, vec![first], "the key is still loaded");
    let empty = TestView::device();
    let _ = <Restore as Feature>::notice(&mut flow, &Notice::Shared(&gone), &empty.ctx());
    assert!(flow.inner().taken.is_empty());
}

/// Invariant: Back from Description returns to Kind with the kind kept, Back from Kind returns to the Vault question and Back from it leaves, and a lock leaves nothing of what was in hand: the kind, the quorum, the seeds taken and the step, which is the Vault question again.
/// Regression: A lock leaves the kind, the quorum, the seeds taken or the step on the screen for the next person, or Back drops the kind chosen.
/// Owner: app
#[test]
fn back_keeps_the_kind_and_a_lock_leaves_nothing() {
    let (tv, first, _) = two_keys();
    let mut flow = started(&tv);
    let _ = say(&mut flow, &tv, Own::Kind(1));
    assert_eq!(flow.inner().kind, Kind::Taproot);
    let _ = press(&mut flow, &tv, "I have the seed", 0);
    let _ = say(&mut flow, &tv, Own::Took(first));
    let _ = seen(route::<Restore>(&mut flow, FlowMsg::Back, &tv.ctx()));
    let _ = seen(route::<Restore>(&mut flow, FlowMsg::Back, &tv.ctx()));
    assert_eq!(flow.inner().at, Step::Kind);
    assert_eq!(flow.inner().kind, Kind::Taproot, "Back keeps the kind");
    let _ = seen(route::<Restore>(&mut flow, FlowMsg::Back, &tv.ctx()));
    assert_eq!(
        flow.inner().at,
        Step::Vault,
        "Back from Kind asks the vault"
    );
    let left = seen(route::<Restore>(&mut flow, FlowMsg::Back, &tv.ctx()));
    assert!(matches!(left.outs.as_slice(), [Out::Leave(_)]));
    let mut flow = started(&tv);
    let _ = say(&mut flow, &tv, Own::Kind(4));
    assert_eq!(flow.inner().kind, Kind::Multi);
    assert_eq!((flow.inner().m, flow.inner().n), (2, 3));
    let _ = say(&mut flow, &tv, Own::Took(first));
    flow.at_lock();
    let held = flow.inner();
    assert_eq!(held.at, Step::Vault);
    assert!(held.vault.answer().is_none(), "the vault is asked again");
    assert_eq!(held.kind, Kind::NativeSegwit);
    assert_eq!((held.m, held.n), (1, 1));
    assert!(held.taken.is_empty() && !StepFlow::begun(held));
}

/// Invariant: Each way in over the open slot asks Add a key for the slot: Type the words on the words, codex32 on its own form, with what the slots take; Other forms opens its rows, Krux code among them, and asks nothing.
/// Regression: A way in over the slot is drawn and reaches nothing, or opens Add a key on another form than the one pressed, so the seed typed is not the slot's.
/// Owner: app
#[test]
fn the_open_slots_ways_in_ask_add_a_key_on_their_form() {
    let tv = TestView::device();
    let mut flow = at_seeds(&tv);
    let words = press(&mut flow, &tv, "Type the words", 0);
    let [Out::Slot(slot)] = words.outs.as_slice() else {
        panic!("Type the words asks Add a key once");
    };
    assert_eq!(slot.form, None, "the words are Add a key's own form");
    let codex = press(&mut flow, &tv, "codex32", 0);
    let [Out::Slot(slot)] = codex.outs.as_slice() else {
        panic!("codex32 asks Add a key once");
    };
    assert_eq!(slot.form, Some(faraday_forms::Form::Codex32.code()));
    assert_eq!(
        slot.wants,
        Wants::Seeds {
            taken: vec![],
            room: true
        }
    );
    let other = press(&mut flow, &tv, "Other forms", 0);
    assert!(other.outs.is_empty(), "Other forms opens its rows in place");
    assert!(flow.inner().slot_forms);
    let krux = press(&mut flow, &tv, faraday_forms::Form::Krux.name(), 0);
    let [Out::Slot(slot)] = krux.outs.as_slice() else {
        panic!("Krux code asks Add a key once");
    };
    assert_eq!(slot.form, Some(faraday_forms::Form::Krux.code()));
}

/// Invariant: The keys never fall below the seeds taken, and a single key is refused while more than one seed is held: a multisig of three keys with three seeds taken steps no lower than three and does not become a single key.
/// Regression: Fewer or a switch to a single key drops the count under the seeds in hand, so the wallet is made from fewer keys than the person loaded.
/// Owner: app
#[test]
fn the_keys_never_fall_below_the_seeds_taken() {
    let [a, b, c] = test_seeds();
    let tv = TestView::device().with_key(a).with_key(b).with_key(c);
    let fps: Vec<Fingerprint> = tv
        .ctx()
        .view
        .session
        .keys()
        .all()
        .map(|k| k.fingerprint)
        .collect();
    let mut flow = started(&tv);
    let _ = press(&mut flow, &tv, MULTI, 0);
    let _ = seen(route::<Restore>(&mut flow, FlowMsg::Forward, &tv.ctx()));
    let _ = press(&mut flow, &tv, "I do not have it", 0);
    assert_eq!(flow.inner().at, Step::Seeds);
    for fp in &fps {
        let _ = say(&mut flow, &tv, Own::Took(*fp));
    }
    assert_eq!(flow.inner().taken.len(), 3);
    for _ in 0..2 {
        let _ = seen(route::<Restore>(&mut flow, FlowMsg::Back, &tv.ctx()));
    }
    assert_eq!(flow.inner().at, Step::Quorum);
    let _ = say(&mut flow, &tv, Own::Keys(Count::Fewer));
    assert_eq!(flow.inner().n, 3, "three seeds are held");
    let _ = say(&mut flow, &tv, Own::Keys(Count::More));
    assert_eq!(flow.inner().n, 4);
    let _ = say(&mut flow, &tv, Own::Keys(Count::Fewer));
    let _ = say(&mut flow, &tv, Own::Keys(Count::Fewer));
    assert_eq!(flow.inner().n, 3);
    let _ = seen(route::<Restore>(&mut flow, FlowMsg::Back, &tv.ctx()));
    assert!(
        !drawn(&flow, &tv).iter().any(|(l, _)| l == SINGLE),
        "no single key is offered"
    );
    let _ = say(&mut flow, &tv, Own::Kind(0));
    assert!(
        flow.inner().kind.multi(),
        "a single key is refused for three seeds"
    );
    assert_eq!(flow.inner().at, Step::Kind);
}

/// The BIP-39 test mnemonic every BIP-44, 49, 84 and 86 vector is worked from.
pub(crate) const ABANDON: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// Invariant: Make the wallet asks the session for the wallet the kind's standard path gives at account 0: from the BIP-39 test mnemonic, the first receive address of each single-key kind is the one its BIP publishes (BIP-84, BIP-86, BIP-49, BIP-44).
/// Regression: Restore writes the descriptor at another path or script than the kind's, so the wallet made from the seeds is not the one the person had and its addresses do not match.
/// Owner: app
#[test]
fn make_the_wallet_gives_each_kinds_published_first_address() {
    let cases = [
        (0, "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu"),
        (
            1,
            "bc1p5cyxnuxmeuwuvkwfem96lqzszd02n6xdcjrs20cac6yqjjwudpxqkedrcr",
        ),
        (2, "37VucYSaXLCAsxYyAPfbSi9eh4iEcbShgf"),
        (3, "1LqBGSKuX5yYUonjxT5qGfpUsXKYYWeabA"),
    ];
    let tv = TestView::device().with_key(faraday_testkit::TestSeed {
        name: "abandon",
        words: ABANDON,
    });
    let fp = tv
        .ctx()
        .view
        .session
        .keys()
        .all()
        .map(|k| k.fingerprint)
        .next();
    let fp = fp.expect("the key is loaded");
    for (kind, address) in cases {
        let mut flow = started(&tv);
        let _ = say(&mut flow, &tv, Own::Kind(kind));
        let _ = press(&mut flow, &tv, "I have the seed", 0);
        let _ = say(&mut flow, &tv, Own::Took(fp));
        let mut asked = seen(route::<Restore>(&mut flow, FlowMsg::Forward, &tv.ctx()));
        let change = asked
            .changes
            .pop()
            .expect("Make the wallet asks the session");
        let faraday_kernel::shared::AnyChange::Session(session::Change::AddWallet(add)) =
            faraday_app_test::changed(change).0
        else {
            panic!("the ask is a wallet added");
        };
        let first = add
            .policy
            .address_at(
                tv.ctx().compute,
                faraday_bip::keys::Network::Mainnet,
                false,
                0,
            )
            .expect("an address");
        assert_eq!(format!("{first}"), address, "kind {kind}");
    }
}

/// Invariant: Check shows no address of the wallet made while one of its keys, made here, waits for its backup, and says to back up first; once the backup is written the addresses stand.
/// Regression: Restore's Check showed a receive address of a wallet holding a key made here before its backup was done (main f50c4cf01).
/// Owner: app
#[test]
fn check_shows_no_address_while_a_key_made_here_waits_for_its_backup() {
    for held in [false, true] {
        let kit = faraday_testkit::kits()
            .into_iter()
            .find(|k| k.name == "Spending")
            .expect("the single-key kit");
        let [a, _, _] = test_seeds();
        let mut tv = TestView::device().with_key(a);
        if held {
            tv = tv.with_held_key();
        }
        let tv = tv.with_loaded_wallet(kit);
        let (fp, id) = (
            tv.ctx()
                .view
                .session
                .keys()
                .all()
                .next()
                .map(|k| k.fingerprint),
            tv.ctx().view.session.wallets()[0].id,
        );
        let mut flow = at_seeds(&tv);
        let _ = say(&mut flow, &tv, Own::Took(fp.expect("the key is loaded")));
        let mut asked = seen(route::<Restore>(&mut flow, FlowMsg::Forward, &tv.ctx()));
        let (_, reply) = faraday_app_test::changed(asked.changes.remove(0));
        let (msg, _) = reply(faraday_kernel::shared::Done::Session(
            session::Done::AddWallet(Ok(id)),
        ));
        let _ = seen(route::<Restore>(&mut flow, msg, &tv.ctx()));
        assert_eq!(flow.inner().at, Step::Check);
        let (addresses, cautioned) = tv.showing(|view, show| {
            let (mut addresses, mut cautioned) = (0, false);
            for block in ShowFlow::card(flow.inner(), view, show).0 {
                match block {
                    Block::Address(..) => addresses += 1,
                    Block::Caution(m) => {
                        cautioned |= m.text.as_str() == faraday_strings::EN.glance_back_up_before;
                    }
                    _ => {}
                }
            }
            (addresses, cautioned)
        });
        assert_eq!((addresses > 0, cautioned), (!held, held), "held: {held}");
    }
}

/// Invariant: A Taproot multisig rebuilt from two of its share sheets, which carry its name, is made under that name.
/// Regression: A Taproot multisig rebuilt from share sheets came back as "Restored wallet" (main 690835427).
/// Owner: app
#[test]
fn a_taproot_wallet_rebuilt_from_share_sheets_keeps_its_name() {
    let tv = TestView::device();
    let mut flow = started(&tv);
    let sheet = |which: &[usize]| {
        share(which)
            .replace("P2WSH", "P2TR")
            .replace("Name: T", "Name: Family trust")
    };
    let _ = scanned(&mut flow, &tv, &sheet(&[0, 1]));
    assert_eq!(flow.inner().at, Step::Description, "two of three keys wait");
    let _ = scanned(&mut flow, &tv, &sheet(&[1, 2]));
    assert_eq!(flow.inner().at, Step::Seeds, "the keys are all in hand");
    for _ in 0..3 {
        let _ = press(&mut flow, &tv, "Not here", 0);
    }
    let mut asked = seen(route::<Restore>(&mut flow, FlowMsg::Forward, &tv.ctx()));
    let faraday_kernel::shared::AnyChange::Session(session::Change::AddWallet(add)) =
        faraday_app_test::changed(
            asked
                .changes
                .pop()
                .expect("Make the wallet asks the session"),
        )
        .0
    else {
        panic!("the ask is a wallet added");
    };
    assert_eq!(add.name.as_ref().map(|n| n.as_str()), Some("Family trust"));
}

/// Invariant: A seed taken for a described wallet reads as the key of every slot whose whole key it gives (the same seed at two accounts), Not here or empty; a slot that names its fingerprint over another key stays as it was.
/// Regression: A seed loaded in Restore cleared Not here only on the first slot of its fingerprint (main 9288d196a), or stands as the key of a slot whose key only claims its fingerprint, so the wallet reads as one this seed signs for.
/// Owner: app
#[test]
fn a_seed_fills_every_slot_whose_key_it_gives() {
    let tv = TestView::device().with_key(faraday_testkit::TestSeed {
        name: "ordinary",
        words: ORDINARY,
    });
    let cx = tv.ctx();
    let keys = cx.view.session.keys();
    let fp = keys.all().next().expect("the key is loaded").fingerprint;
    let at_0: faraday_bip::bitcoin::bip32::DerivationPath =
        "m/48'/0'/0'/2'".parse().expect("a path");
    let own = keys.xpub_at(cx.compute, 0, &at_0).expect("its key");
    // Key 2 is a stranger's under this seed's fingerprint; Key 3 is the seed's at account 0.
    let third = DESCRIPTION
        .split([',', ')'])
        .find(|p| p.starts_with("[3596be95"))
        .expect("the third key");
    let text = DESCRIPTION
        .replace(third, &format!("[bf459b98/48h/0h/0h/2h]{own}/<0;1>/*"))
        .replace("c0344c97", "bf459b98");
    let mut flow = started(&tv);
    let _ = scanned(&mut flow, &tv, &text);
    assert_eq!(described_slots(&flow), Some(3));
    for _ in 0..3 {
        let _ = press(&mut flow, &tv, "Not here", 0);
    }
    let away = |flow: &State| -> Vec<bool> {
        let rows = row_heads(flow, &tv);
        rows.iter().map(|r| r.ends_with("Not here")).collect()
    };
    assert_eq!(away(&flow), [true; 3]);
    let _ = say(&mut flow, &tv, Own::Took(fp));
    assert_eq!(away(&flow), [false, true, false]);
}

/// Invariant: Back from the slots of a description keeps it: the way forward opens Seeds again on the slots as they were filled.
/// Regression: Back once from Seeds leaves no way to it but reading the description again or giving it up.
/// Owner: app
#[test]
fn the_way_forward_after_back_opens_the_descriptions_slots_again() {
    let tv = TestView::device();
    let mut flow = started(&tv);
    let _ = scanned(&mut flow, &tv, DESCRIPTION);
    let _ = press(&mut flow, &tv, "Not here", 0);
    let _ = seen(route::<Restore>(&mut flow, FlowMsg::Back, &tv.ctx()));
    assert_eq!(flow.inner().at, Step::Description);
    let _ = seen(route::<Restore>(&mut flow, FlowMsg::ForwardAgain, &tv.ctx()));
    assert_eq!(flow.inner().at, Step::Seeds);
    assert_eq!(row_heads(&flow, &tv).len(), 1);
}

/// Invariant: A wallet made from typed seeds takes no seed after it: a key that comes in once the wallet is made is none of its seeds, and its keys stay as they were.
/// Regression: A loose key could still be added to a finished wallet of Restore (main 0e1315252).
/// Owner: app
#[test]
fn a_key_that_comes_in_after_the_wallet_is_made_is_none_of_its_seeds() {
    let kit = faraday_testkit::kits()
        .into_iter()
        .find(|k| k.name == "Spending")
        .expect("the single-key kit");
    let [a, b, _] = test_seeds();
    let tv = TestView::device()
        .with_key(a)
        .with_key(b)
        .with_loaded_wallet(kit);
    let fps: Vec<Fingerprint> = tv
        .ctx()
        .view
        .session
        .keys()
        .all()
        .map(|k| k.fingerprint)
        .collect();
    let id = tv.ctx().view.session.wallets()[0].id;
    let mut flow = at_seeds(&tv);
    let _ = say(&mut flow, &tv, Own::Took(fps[0]));
    let mut asked = seen(route::<Restore>(&mut flow, FlowMsg::Forward, &tv.ctx()));
    let (_, reply) = faraday_app_test::changed(asked.changes.remove(0));
    let (msg, _) = reply(faraday_kernel::shared::Done::Session(
        session::Done::AddWallet(Ok(id)),
    ));
    let _ = seen(route::<Restore>(&mut flow, msg, &tv.ctx()));
    assert_eq!(flow.inner().at, Step::Check);
    let before = flow.inner().filled();
    let _ = say(&mut flow, &tv, Own::Took(fps[1]));
    assert_eq!(
        flow.inner().filled(),
        before,
        "no loose key joins the wallet"
    );
}

/// Invariant: A wallet from typed seeds that waits for the person's confirmation shows no reason of an earlier refusal beside it, and the confirmation's answer finishes it as Make's own does, on Check.
/// Regression: Create showed a reason beside the confirmation sheet while its wallet waited for the hold; a Restore from typed seeds was not finished as Make would be (main e4347e8d4).
/// Owner: app
#[test]
fn a_wallet_waiting_for_its_confirmation_shows_no_old_reason_and_ends_on_check() {
    let [a, _, _] = test_seeds();
    let tv = TestView::device().with_key(a);
    let fp = tv
        .ctx()
        .view
        .session
        .keys()
        .all()
        .map(|k| k.fingerprint)
        .next()
        .expect("the key is loaded");
    let mut flow = at_seeds(&tv);
    let _ = say(&mut flow, &tv, Own::Took(fp));
    let answer = |flow: &mut State, given: session::Done| {
        let mut asked = seen(route::<Restore>(flow, FlowMsg::Forward, &tv.ctx()));
        let (change, reply) = faraday_app_test::changed(asked.changes.remove(0));
        let (msg, _) = reply(faraday_kernel::shared::Done::Session(given));
        let _ = seen(route::<Restore>(flow, msg, &tv.ctx()));
        change
    };
    let _ = answer(
        &mut flow,
        session::Done::AddWallet(Err(session::AddRefusal::Refused(
            faraday_keys::Refusal::Words(faraday_text::Text::of("x")),
        ))),
    );
    assert_eq!(refusals(&flow, &tv).len(), 1, "the refusal is shown");
    // The same wallet again, held back for its sheet: the old reason goes.
    let mut asked = seen(route::<Restore>(&mut flow, FlowMsg::Forward, &tv.ctx()));
    let (change, reply) = faraday_app_test::changed(asked.changes.remove(0));
    let faraday_kernel::shared::AnyChange::Session(session::Change::AddWallet(add)) = change else {
        panic!("the ask is a wallet added");
    };
    let held = session::Confirm {
        policy: add.policy,
        name: None,
        source: session::WalletSource::TypedSeeds,
    };
    let (msg, _) = reply(faraday_kernel::shared::Done::Session(
        session::Done::AddWallet(Err(session::AddRefusal::Unconfirmed(held))),
    ));
    let _ = seen(route::<Restore>(&mut flow, msg, &tv.ctx()));
    assert!(
        refusals(&flow, &tv).is_empty(),
        "no reason beside the sheet"
    );
    assert_eq!(flow.inner().at, Step::Seeds, "it waits for the hold");
}

/// Invariant: A refusal of Make the wallet is about the wallet as it stood: going back a step, or opening another from Your choices, takes it away, and the Seeds step drawn again shows no refusal for a wallet that was not made.
/// Regression: A key refusal stayed on screen after the slot count changed or another step opened (main fcfa15964).
/// Owner: app
#[test]
fn a_refusal_of_make_goes_when_another_step_opens() {
    let [a, _, _] = test_seeds();
    let tv = TestView::device().with_key(a);
    let fp = tv
        .ctx()
        .view
        .session
        .keys()
        .all()
        .map(|k| k.fingerprint)
        .next()
        .expect("the key is loaded");
    let mut flow = at_seeds(&tv);
    let _ = say(&mut flow, &tv, Own::Took(fp));
    let mut asked = seen(route::<Restore>(&mut flow, FlowMsg::Forward, &tv.ctx()));
    let (_, reply) = faraday_app_test::changed(asked.changes.remove(0));
    let (msg, _) = reply(faraday_kernel::shared::Done::Session(
        session::Done::AddWallet(Err(session::AddRefusal::Refused(
            faraday_keys::Refusal::Words(faraday_text::Text::of("x")),
        ))),
    ));
    let _ = seen(route::<Restore>(&mut flow, msg, &tv.ctx()));
    assert_eq!(refusals(&flow, &tv).len(), 1, "the session's refusal shows");
    let _ = seen(route::<Restore>(&mut flow, FlowMsg::Back, &tv.ctx()));
    let _ = press(&mut flow, &tv, "I have the seed", 0);
    assert_eq!(flow.inner().at, Step::Seeds);
    assert!(refusals(&flow, &tv).is_empty());
}

// ---- a description ----

/// Three seeds and the 2-of-3 `wsh(sortedmulti)` wallet of their keys at m/48'/0'/1'/2': the
/// seeds' BIP-39 words (embit 0.8's, as the device product's restore tests take them), and the
/// keys from the BIP-39 and BIP-32 of Python's standard library, held by Bitcoin Core 31.1:
/// `deriveaddresses` of this descriptor over [0,2] gives `DESCRIBED_FIRST`.
pub(crate) const ORDINARY: &str =
    "leader kingdom glass bitter cart office mammal goose muscle enlist again crucial";
pub(crate) const DESCRIPTION: &str = "wsh(sortedmulti(2,[bf459b98/48h/0h/1h/2h]xpub6FQezqvpgNUXX9wRvk37K6g5dwYsmZPxFg5uYGtpz35WdL86WkZCjnm8kmZLAe1vLBPdKMFChtToM8dMJyN6wMJHCBYHbwTnTuL547nv6Me/<0;1>/*,[c0344c97/48h/0h/1h/2h]xpub6E9RC8Vah1XEE7R9rLQMDaVpa2sLeSTKHbbyo1W9Tgy6GMKCJhkkDDX5VQ6ZUyidihv6Ky63PCXxpYbnMidLxfnyCLaFKunMXZrD3hz9Vbu/<0;1>/*,[3596be95/48h/0h/1h/2h]xpub6DoQGQA3oRyQNKXDFQ8PEKta8oQaAb2sx9Pt7m5nQHt5ceT1eFJbX9fRwcgLZqWCih4Yu81pgRnFvc8vmhhZgGZWmt86qGFKQTjYYqk7zUw/<0;1>/*))";
pub(crate) const DESCRIBED_FIRST: [&str; 3] = [
    "bc1qrlgcpdvvkk0x9arrm7vf2tf807wmpvxtvmg56cse8ddxc54qvzgq5kt84t",
    "bc1qwv6twgm2s6djp7t7v0xt8a989dkatr8wfesu7lgl97q2m2u3s5qss7jftg",
    "bc1q0p8ycvj93asx3we9a57zlprkeqjjm8fujd8uvh5kak4jy6lfmjjszfeyeg",
];

pub(crate) fn scanned(flow: &mut State, tv: &TestView, text: &str) -> Seen<Msg, Out> {
    say(
        flow,
        tv,
        Own::Scanned(faraday_text::secret::SecretText::of(text)),
    )
}

/// The frame's notes, as the person reads them.
pub(crate) fn noted(tv: &TestView, seen: &Seen<Msg, Out>) -> Vec<String> {
    tv.showing(|_, show| {
        seen.notes
            .iter()
            .map(|n| match n.words(show) {
                faraday_kernel::Line::Fixed(s) => s.to_owned(),
                faraday_kernel::Line::Filled(t) => t.as_str().to_owned(),
            })
            .collect()
    })
}

/// The rows under Keys in Your choices, one for each slot filled, in order: "Key k | its
/// fingerprint | what fills it".
pub(crate) fn row_heads(flow: &State, tv: &TestView) -> Vec<String> {
    under(flow, tv).into_iter().map(|(row, _)| row).collect()
}

/// [`row_heads`] with the press each row sends, where it sends its own.
pub(crate) fn under(flow: &State, tv: &TestView) -> Vec<(String, Option<Press>)> {
    let text = |l: faraday_kernel::Line| match l {
        faraday_kernel::Line::Fixed(t) => t.to_owned(),
        faraday_kernel::Line::Filled(t) => t.as_str().to_owned(),
    };
    tv.showing(|view, show| {
        ShowFlow::rows_under(flow.inner(), Step::Seeds, view, show)
            .into_iter()
            .map(|k| {
                let mark = k.mark.map(text).unwrap_or_default();
                let row = format!("{mark} | {} | {}", text(k.fingerprint), text(k.name));
                (row, k.press)
            })
            .collect()
    })
}

/// The key of the description the card asks for, "Key k of the wallet" with its fingerprint.
pub(crate) fn slot_asked(flow: &State, tv: &TestView) -> Option<String> {
    tv.showing(|view, show| {
        ShowFlow::card(flow.inner(), view, show)
            .0
            .into_iter()
            .find_map(|b| match b {
                Block::Fact { label, value, .. } if label.as_str().ends_with("of the wallet") => {
                    Some(format!("{} {}", label.as_str(), value.as_str()))
                }
                _ => None,
            })
    })
}

/// How many slots the description read has.
pub(crate) fn described_slots(flow: &State) -> Option<usize> {
    flow.inner().described.as_ref().map(|d| d.slots.len())
}

/// Invariant: Scan it on Kind asks the scanner for a wallet; the description it reads fills the kind, the quorum and a slot for each of its keys ("Key k of the wallet") and opens Seeds; pieces that do not yet say the whole wallet wait on Description, which counts the keys in hand, until the last one arrives; a text that is no description, a key with no origin, one key used twice (BIP-388's keys are distinct) and a wallet of another network are refused with their words, and leave the flow where it was.
/// Regression: A scanned description is dropped or read as the seeds' kind at its own quorum, a piece is taken for the whole wallet, a bare xpub fills a slot with a guessed origin, or a description using one key twice loads.
/// Owner: app
#[test]
fn a_scanned_description_fills_the_kind_quorum_and_its_slots() {
    let tv = TestView::device();
    let mut flow = started(&tv);
    let asked = press(&mut flow, &tv, "Scan it", 0);
    assert!(matches!(
        asked.outs.as_slice(),
        [Out::Scan(faraday_kernel::ScanFor::Wallet)]
    ));
    let read = scanned(&mut flow, &tv, DESCRIPTION);
    assert!(read.notes.is_empty(), "{:?}", noted(&tv, &read));
    assert_eq!(flow.inner().at, Step::Seeds);
    assert_eq!(flow.inner().kind, Kind::Multi);
    assert_eq!((flow.inner().m, flow.inner().n), (2, 3));
    assert_eq!(described_slots(&flow), Some(3));
    assert!(row_heads(&flow, &tv).is_empty(), "no slot is filled yet");
    assert_eq!(
        slot_asked(&flow, &tv).as_deref(),
        Some("Key 1 of the wallet bf459b98")
    );
    // Pieces: two keys of three wait on Description, the third completes the wallet.
    let mut flow = started(&tv);
    let _ = scanned(&mut flow, &tv, &share(&[0, 1]));
    assert_eq!(flow.inner().at, Step::Description);
    let shown = tv.showing(|view, show| {
        ShowFlow::card(flow.inner(), view, show)
            .0
            .into_iter()
            .filter_map(|b| match b {
                Block::Heading(h) => Some(h.as_str().to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>()
    });
    assert!(
        shown.iter().any(|h| h.starts_with("2 of 3 keys in hand")),
        "{shown:?}"
    );
    let _ = scanned(&mut flow, &tv, &share(&[2]));
    assert_eq!(flow.inner().at, Step::Seeds);
    assert_eq!(described_slots(&flow), Some(3));
    // Refused, with words, and nothing in hand changes.
    let bare = format!("wpkh({KEY}/<0;1>/*)");
    let en = &faraday_strings::EN;
    let no_origin = Text::fill(en.wallet_not_a_wallet, &[en.wallet_key_no_origin]);
    for (text, words) in [
        // `read_wallet`'s own sentence: what the text is not.
        ("not a wallet", "Not a wallet: "),
        (bare.as_str(), no_origin.as_str()),
    ] {
        let mut flow = started(&tv);
        let seen = scanned(&mut flow, &tv, text);
        let said = noted(&tv, &seen);
        assert_eq!(said.len(), 1, "{text}");
        assert!(
            said[0].starts_with(words) && !said[0].contains("Refusal"),
            "{said:?}"
        );
        assert_eq!(flow.inner().at, Step::Kind, "{text}");
        assert!(flow.inner().described.is_none());
    }
    // One key twice, under another origin: BIP-388's keys are distinct, so the policy refuses it.
    let first = DESCRIPTION
        .split([',', ')'])
        .find(|p| p.starts_with('['))
        .expect("a key");
    let again = first.replacen("[bf459b98/48h/0h/1h/2h]", "[00000001/48h/0h/7h/2h]", 1);
    let twice = DESCRIPTION.replacen("(2,", &format!("(2,{again},"), 1);
    let mut flow = started(&tv);
    let seen = scanned(&mut flow, &tv, &twice);
    let said = noted(&tv, &seen);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains(en.bip_policy_repeated_key), "{said:?}");
    assert_eq!(flow.inner().at, Step::Kind);
    assert!(flow.inner().described.is_none());
}

/// Invariant: A described wallet's slots take only the description's keys: a seed of the description fills its slot, another seed is refused with the slots' words, Not here fills the next empty slot so Make the wallet stands, a slot Not here pressed is empty again, and Make the wallet asks the session for the description's own wallet: with one seed typed and two Not here, its first receive addresses are the ones Bitcoin Core gives for the description.
/// Regression: Make the wallet rebuilds the wallet from the seeds in hand, so a description with keys whose seeds are elsewhere makes another wallet (or none), or a seed of no slot is taken.
/// Owner: app
#[test]
fn a_described_wallet_is_its_descriptions_own_and_not_here_fills_a_slot() {
    let [other, ..] = test_seeds();
    let tv = TestView::device()
        .with_key(faraday_testkit::TestSeed {
            name: "ordinary",
            words: ORDINARY,
        })
        .with_key(other);
    let fps: Vec<Fingerprint> = tv
        .ctx()
        .view
        .session
        .keys()
        .all()
        .map(|k| k.fingerprint)
        .collect();
    let mut flow = started(&tv);
    let _ = scanned(&mut flow, &tv, DESCRIPTION);
    let asked = press(&mut flow, &tv, "Type the words", 0);
    let [Out::Slot(slot)] = asked.outs.as_slice() else {
        panic!("one ask of Add a key");
    };
    let Wants::Described(keys) = &slot.wants else {
        panic!("a described slot wants the description's keys");
    };
    assert_eq!(keys.len(), 3);
    // A seed of no slot is refused; the description's first seed fills Key 1.
    let _ = say(&mut flow, &tv, Own::Took(fps[1]));
    assert_eq!(refusals(&flow, &tv).len(), 1);
    let _ = say(&mut flow, &tv, Own::Took(fps[0]));
    assert!(refusals(&flow, &tv).is_empty());
    let first = faraday_organisms::fp_text(fps[0].0);
    assert!(
        row_heads(&flow, &tv)[0].starts_with(&format!("Key 1 | {} | ", first.as_str())),
        "{:?}",
        row_heads(&flow, &tv)
    );
    // Make is refused with two slots empty; Not here fills them one by one.
    assert!(matches!(
        StepFlow::onward(flow.inner(), &tv.ctx().view),
        faraday_kernel::Onward::Refused(crate::Refusal::SlotsOpen(2))
    ));
    let _ = press(&mut flow, &tv, "Not here", 0);
    assert_eq!(row_heads(&flow, &tv)[1], "Key 2 | c0344c97 | Not here");
    // The row of a slot Not here, under Keys, empties it again.
    let (_, reopen) = under(&flow, &tv).remove(1);
    let reopen = reopen.expect("a slot Not here opens again");
    let _ = say(&mut flow, &tv, Own::from(reopen));
    assert_eq!(row_heads(&flow, &tv).len(), 1, "Key 2 is empty again");
    assert_eq!(
        slot_asked(&flow, &tv).as_deref(),
        Some("Key 2 of the wallet c0344c97")
    );
    let _ = press(&mut flow, &tv, "Not here", 0);
    let _ = press(&mut flow, &tv, "Not here", 0);
    assert_eq!(
        row_heads(&flow, &tv)[1..],
        ["Key 2 | c0344c97 | Not here", "Key 3 | 3596be95 | Not here"]
    );
    let mut asked = seen(route::<Restore>(&mut flow, FlowMsg::Forward, &tv.ctx()));
    let change = asked
        .changes
        .pop()
        .expect("Make the wallet asks the session");
    let faraday_kernel::shared::AnyChange::Session(session::Change::AddWallet(add)) =
        faraday_app_test::changed(change).0
    else {
        panic!("the ask is a wallet added");
    };
    for (i, want) in DESCRIBED_FIRST.iter().enumerate() {
        let got = add
            .policy
            .address_at(
                tv.ctx().compute,
                faraday_bip::keys::Network::Mainnet,
                false,
                u32::try_from(i).unwrap(),
            )
            .expect("an address");
        assert_eq!(format!("{got}"), *want, "address {i}");
    }
}

/// Invariant: A multisig's open slot with no description takes a cosigner's key by Its xpub: the scan is asked for that slot's key, a key with its origin at the kind's path and account fills the slot, a bare xpub, a key at another account and a key already in hand are refused with their words; with one seed and two cosigners' keys, Make the wallet gives the first receive addresses Bitcoin Core gives for that 2-of-3.
/// Regression: Its xpub takes a bare key with a guessed origin, or a key at another path, so the wallet made is not the cosigners', or the cosigners' keys are left out of the descriptor.
/// Owner: app
#[test]
fn a_multisig_slot_takes_its_xpub_with_its_origin() {
    let tv = TestView::device().with_key(faraday_testkit::TestSeed {
        name: "ordinary",
        words: ORDINARY,
    });
    let fp = tv
        .ctx()
        .view
        .session
        .keys()
        .all()
        .map(|k| k.fingerprint)
        .next()
        .expect("the key is loaded");
    let mut flow = started(&tv);
    let _ = press(&mut flow, &tv, MULTI, 0);
    let _ = say(&mut flow, &tv, Own::Account(None));
    let _ = say(&mut flow, &tv, Own::Account(Some(Count::More)));
    let _ = seen(route::<Restore>(&mut flow, FlowMsg::Forward, &tv.ctx()));
    let _ = press(&mut flow, &tv, "I do not have it", 0);
    assert_eq!(flow.inner().at, Step::Seeds);
    let _ = say(&mut flow, &tv, Own::Took(fp));
    let asked = press(&mut flow, &tv, "Its xpub", 0);
    assert!(matches!(
        asked.outs.as_slice(),
        [Out::Scan(faraday_kernel::ScanFor::Xpub(2))]
    ));
    // The keys of DESCRIPTION, at m/48'/0'/1'/2'.
    let key = |i: usize| {
        DESCRIPTION
            .split([',', ')'])
            .filter(|p| p.starts_with('['))
            .nth(i)
            .expect("a key")
            .to_owned()
    };
    let en = &faraday_strings::EN;
    let bare = key(1).split(']').nth(1).expect("its xpub").to_owned();
    let other_account = key(1).replace("/1h/2h]", "/0h/2h]");
    for (text, said) in [
        (bare.as_str(), en.restore_scan_no_origin.to_owned()),
        (
            other_account.as_str(),
            Text::fill(
                en.restore_xpub_other_path,
                &["m/48'/0'/0'/2'", "m/48'/0'/1'/2'"],
            )
            .as_str()
            .to_owned(),
        ),
    ] {
        let refused = scanned(&mut flow, &tv, text);
        assert_eq!(noted(&tv, &refused), [said], "{text}");
        assert_eq!(flow.inner().filled().0, 1, "{text}");
    }
    let _ = scanned(&mut flow, &tv, &key(1));
    let twice = scanned(&mut flow, &tv, &key(1));
    assert_eq!(twice.notes.len(), 1, "a key in hand is not taken again");
    let _ = scanned(&mut flow, &tv, &key(2));
    assert_eq!(flow.inner().filled(), (3, 3));
    let mut asked = seen(route::<Restore>(&mut flow, FlowMsg::Forward, &tv.ctx()));
    let change = asked
        .changes
        .pop()
        .expect("Make the wallet asks the session");
    let faraday_kernel::shared::AnyChange::Session(session::Change::AddWallet(add)) =
        faraday_app_test::changed(change).0
    else {
        panic!("the ask is a wallet added");
    };
    for (i, want) in DESCRIBED_FIRST.iter().enumerate() {
        let got = add
            .policy
            .address_at(
                tv.ctx().compute,
                faraday_bip::keys::Network::Mainnet,
                false,
                u32::try_from(i).unwrap(),
            )
            .expect("an address");
        assert_eq!(format!("{got}"), *want, "address {i}");
    }
}

/// A multisig of `kind` with no description at its Seeds step, every slot open, at account 0.
fn without_description(tv: &TestView, kind: Kind) -> State {
    let mut flow = started(tv);
    let i = Kind::ALL
        .iter()
        .position(|k| *k == kind)
        .and_then(|i| u8::try_from(i).ok())
        .expect("a kind Restore offers");
    let _ = say(&mut flow, tv, Own::Kind(i));
    let _ = seen(route::<Restore>(&mut flow, FlowMsg::Forward, &tv.ctx()));
    let _ = press(&mut flow, tv, "I do not have it", 0);
    assert_eq!(flow.inner().at, Step::Seeds);
    flow
}

/// `key` as a Testnet key: the same key and chain code, `tpub`.
fn on_testnet(key: &str) -> String {
    let mut x: faraday_bip::bitcoin::bip32::Xpub = key.parse().expect("an xpub");
    x.network = faraday_bip::bitcoin::NetworkKind::Test;
    x.to_string()
}

/// Invariant: Its xpub takes a cosigner's key only in a SLIP-132 spelling of the kind's script and on the session's network: a `Ypub` (nested multisig) at a P2WSH multisig's path and a `zpub` (single-key SegWit) at a Taproot multisig's are refused with the key named, the same keys as `Zpub` or `xpub` fill the slot, and a `tpub` on a Bitcoin session is refused as a key of another network.
/// Regression: Its xpub drops the version a SLIP-132 key names, so a key written for another script than the wallet's fills a slot (Make a new wallet refuses it), or a key of another network is worded as a wallet of another network.
/// Owner: app
#[test]
fn its_xpub_takes_only_the_kinds_script_and_network() {
    use faraday_bip::slip132::{Script, encode};
    let tv = TestView::device();
    let en = &faraday_strings::EN;
    let wrong = Text::fill(en.restore_scan_wrong_script, &["9a6a2580"]);
    let wsh = "[9a6a2580/48h/0h/0h/2h]";
    let mut flow = without_description(&tv, Kind::Multi);
    let ypub = format!(
        "{wsh}{}",
        encode(KEY, Script::NestedMultisig)
            .expect("a Ypub")
            .as_str()
    );
    let refused = scanned(&mut flow, &tv, &ypub);
    assert_eq!(noted(&tv, &refused), [wrong.as_str()]);
    assert_eq!(flow.inner().filled().0, 0);
    let tpub = format!("{wsh}{}", on_testnet(KEY));
    let refused = scanned(&mut flow, &tv, &tpub);
    assert_eq!(noted(&tv, &refused), [en.restore_xpub_network]);
    assert_eq!(flow.inner().filled().0, 0);
    let zpub = format!(
        "{wsh}{}",
        encode(KEY, Script::NativeMultisig)
            .expect("a Zpub")
            .as_str()
    );
    let taken = scanned(&mut flow, &tv, &zpub);
    assert!(taken.notes.is_empty(), "{:?}", noted(&tv, &taken));
    assert_eq!(flow.inner().filled().0, 1);
    // A Taproot multisig: `zpub` names single-key SegWit; the plain `xpub` names nothing.
    let tr = "[9a6a2580/48h/0h/0h/3h]";
    let mut flow = without_description(&tv, Kind::TapMulti);
    let zpub = format!(
        "{tr}{}",
        encode(KEY, Script::NativeSegwit).expect("a zpub").as_str()
    );
    let refused = scanned(&mut flow, &tv, &zpub);
    assert_eq!(noted(&tv, &refused), [wrong.as_str()]);
    assert_eq!(flow.inner().filled().0, 0);
    let taken = scanned(&mut flow, &tv, &format!("{tr}{KEY}"));
    assert!(taken.notes.is_empty(), "{:?}", noted(&tv, &taken));
    assert_eq!(flow.inner().filled().0, 1);
}

/// Invariant: One key never fills two of a wallet's slots, whatever its origin says: a cosigner's key that is a seed's own account key under another fingerprint is refused, and a seed from Add a key whose key a cosigner's key already holds (by its fingerprint, or by its key under another fingerprint) is refused; each refusal names the slot that holds the key, and the slots stay as they were.
/// Regression: The slots compare a cosigner's fingerprint alone, and with the seeds' only, so one seed fills two slots and Make the wallet fails with no key named.
/// Owner: app
#[test]
fn a_key_already_in_hand_is_refused_whatever_its_origin() {
    let tv = TestView::device().with_key(faraday_testkit::TestSeed {
        name: "ordinary",
        words: ORDINARY,
    });
    let fp = tv
        .ctx()
        .view
        .session
        .keys()
        .all()
        .map(|k| k.fingerprint)
        .next()
        .expect("the key is loaded");
    let en = &faraday_strings::EN;
    let key_1 = Text::fill(en.restore_key_in_hand, &["1"]);
    // ORDINARY's own account key at m/48'/0'/1'/2', as DESCRIPTION's first key.
    let own = DESCRIPTION
        .split([',', ')'])
        .find(|p| p.starts_with("[bf459b98"))
        .expect("ORDINARY's key")
        .to_owned();
    let elsewhere = own.replace("[bf459b98/", "[0badf00d/");
    let at_account_1 = |tv: &TestView| {
        let mut flow = started(tv);
        let _ = press(&mut flow, tv, MULTI, 0);
        let _ = say(&mut flow, tv, Own::Account(None));
        let _ = say(&mut flow, tv, Own::Account(Some(Count::More)));
        let _ = seen(route::<Restore>(&mut flow, FlowMsg::Forward, &tv.ctx()));
        let _ = press(&mut flow, tv, "I do not have it", 0);
        flow
    };
    // The seed first, then its own key under another fingerprint.
    let mut flow = at_account_1(&tv);
    let _ = say(&mut flow, &tv, Own::Took(fp));
    let refused = scanned(&mut flow, &tv, &elsewhere);
    assert_eq!(noted(&tv, &refused), [key_1.as_str()]);
    assert_eq!(flow.inner().filled().0, 1);
    // The cosigner's key first, under its own fingerprint or another; then the seed.
    for cosigner in [&own, &elsewhere] {
        let mut flow = at_account_1(&tv);
        let taken = scanned(&mut flow, &tv, cosigner);
        assert!(taken.notes.is_empty(), "{:?}", noted(&tv, &taken));
        let refused = say(&mut flow, &tv, Own::Took(fp));
        assert_eq!(noted(&tv, &refused), [key_1.as_str()], "{cosigner}");
        assert_eq!(flow.inner().filled().0, 1, "{cosigner}");
        assert!(flow.inner().taken.is_empty(), "{cosigner}");
    }
}

/// Invariant: A description is dropped by what says it is not the wallet's: a kind chosen on Kind, or "I do not have it" on Description, leaves no description and its slots are the kind's again; a description of a kind Restore does not make (a miniscript wallet) is refused with its words and nothing in hand changes.
/// Regression: A description read stays after the person chose the seeds alone or another kind, so Make the wallet adds the old description's wallet, or a wallet of another kind is read as the nearest kind Restore makes.
/// Owner: app
#[test]
fn a_description_is_dropped_by_a_kind_or_i_do_not_have_it() {
    let tv = TestView::device();
    let back_to = |flow: &mut State, step: Step| {
        for _ in 0..5 {
            if flow.inner().at == step {
                return;
            }
            let _ = seen(route::<Restore>(flow, FlowMsg::Back, &tv.ctx()));
        }
        assert_eq!(flow.inner().at, step, "Back reaches it");
    };
    let mut flow = started(&tv);
    let _ = scanned(&mut flow, &tv, DESCRIPTION);
    assert!(flow.inner().described.is_some());
    back_to(&mut flow, Step::Kind);
    let _ = press(&mut flow, &tv, MULTI, 0);
    assert!(flow.inner().described.is_none());
    let mut flow = started(&tv);
    let _ = scanned(&mut flow, &tv, DESCRIPTION);
    back_to(&mut flow, Step::Description);
    let _ = press(&mut flow, &tv, "I do not have it", 0);
    assert!(flow.inner().described.is_none());
    assert_eq!(flow.inner().at, Step::Seeds);
    assert_eq!(
        slot_asked(&flow, &tv),
        None,
        "no key of the description is asked for"
    );
    // A miniscript wallet: a description, of no kind Restore makes.
    let keys: Vec<&str> = DESCRIPTION
        .split([',', ')'])
        .filter(|p| p.starts_with('['))
        .collect();
    let miniscript = format!("wsh(and_v(v:pk({}),pk({})))", keys[0], keys[1]);
    let mut flow = started(&tv);
    let refused = scanned(&mut flow, &tv, &miniscript);
    assert_eq!(
        noted(&tv, &refused),
        [faraday_strings::EN.restore_scan_kind]
    );
    assert_eq!(flow.inner().at, Step::Kind);
    assert!(flow.inner().described.is_none());
}

/// Invariant: A piece of a description of another network than the session's is refused as it arrives with its words, and is not kept: the flow stays where it was, and the session's own pieces that follow are counted alone.
/// Regression: A piece of another network is kept and counted until the whole wallet is read, so Description says keys are in hand that no wallet of the session can use.
/// Owner: app
#[test]
fn a_piece_of_another_network_is_refused_as_it_arrives() {
    let tv = TestView::device();
    let tpub = format!(
        "# Partial\nName: T\nPolicy: 2 of 3\nFormat: P2WSH\n\nDerivation: m/48'/1'/0'/2'\n9a6a2580: {}\n",
        on_testnet(KEY)
    );
    let mut flow = started(&tv);
    let refused = scanned(&mut flow, &tv, &tpub);
    assert_eq!(
        noted(&tv, &refused),
        [faraday_strings::EN.restore_scan_network]
    );
    assert_eq!(flow.inner().at, Step::Kind);
    assert!(flow.inner().pieces.keys().is_empty());
    let _ = scanned(&mut flow, &tv, &share(&[1]));
    assert_eq!(flow.inner().pieces.keys().len(), 1);
}
