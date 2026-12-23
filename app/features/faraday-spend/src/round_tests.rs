//! A MuSig2 spend's rounds (WALLETS §4.2, F220): Round 1 lists each participant with whether its
//! nonce is in and offers this device's share; the cosigners' nonces come in as copies; a nonce of
//! this device's made before a lock says the round starts again; and the count and Sign follow what
//! a partial signature proves.

use faraday_app_test::TestView;
use faraday_kernel::shared::AnyChange;
use faraday_kernel::shared::session::Change;
use faraday_kernel::{FlowMsg, StepFlow, route};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_present::{FlowPress, ShowFlow};
use faraday_psbt::MusigSession;
use faraday_strings::EN;
use faraday_testkit::{TestWallet, musig_pass, musig_unsigned, test_seeds};

use crate::review_tests::drawn_lines;
use crate::sign_tests::{offered_flow, tap_continue};
use crate::{Own, Press, Spend, State, Step};

fn musig_wallet() -> TestWallet {
    TestWallet {
        id: "musig",
        name: "MuSig2",
        descriptor: faraday_testkit::musig_policy()
            .expect("the MuSig2 policy")
            .to_descriptor()
            .to_string(),
        cosigner: None,
        fee: 0,
    }
}

/// A seeded session holding test seed 1 with the MuSig2 wallet loaded, the spend `bytes` opened
/// and taken by its drawn Continues to `step`.
fn at(bytes: Vec<u8>, step: Step) -> (TestView, State) {
    let tv = TestView::demo()
        .with_seeded()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(musig_wallet());
    let mut flow = offered_flow(&tv, bytes);
    for _ in 0..8 {
        if flow.inner().at() == step {
            return (tv, flow);
        }
        // Past Sign, which presses its own act, Collect is opened as its drawn step is.
        if flow.inner().at() == Step::Sign && step == Step::Collect {
            let _ = route::<Spend>(&mut flow, FlowMsg::Open(Step::Collect), &tv.ctx());
            continue;
        }
        tap_continue(&mut flow, &tv);
    }
    panic!("Continue never reached {step:?}");
}

/// The round's rows, a participant each: its fingerprint, whether it is this device, its tag.
fn nonce_rows(flow: &State, tv: &TestView) -> Vec<(String, bool, String)> {
    tv.showing(|view, show| {
        let mut out = Vec::new();
        for block in ShowFlow::card(flow.inner(), view, show).0 {
            if let Block::Rows(rows) = block {
                for r in rows {
                    out.push((
                        r.headline.as_str().to_string(),
                        r.supporting.as_str() == EN.step_this_device,
                        r.trailing
                            .as_ref()
                            .map_or(String::new(), |t| t.0.as_str().to_string()),
                    ));
                }
            }
        }
        out
    })
}

/// The labels of the card's buttons that take a press.
fn buttons(flow: &State, tv: &TestView) -> Vec<(String, FlowPress<Step, Press>)> {
    tv.showing(|view, show| {
        let mut out = Vec::new();
        for block in ShowFlow::card(flow.inner(), view, show).0 {
            if let Block::Buttons(list) = block {
                for b in list {
                    if let Offered::Yes(p) = b.offered {
                        out.push((b.label.as_str().to_string(), p));
                    }
                }
            }
        }
        out
    })
}

/// A press on the drawn button labelled `label`, through the flow's root: the signings it asked
/// of the session.
fn press(flow: &mut State, tv: &TestView, label: &str) -> usize {
    let Some((_, FlowPress::Own(p))) = buttons(flow, tv).into_iter().find(|(l, _)| l == label)
    else {
        panic!("no button {label} is drawn: {:?}", labels(flow, tv));
    };
    let fx = faraday_app_test::seen(route::<Spend>(flow, FlowMsg::Own(Own::Press(p)), &tv.ctx()));
    fx.changes
        .into_iter()
        .map(|c| faraday_app_test::changed(c).0)
        .filter(|c| matches!(c, AnyChange::Session(Change::Sign(_))))
        .count()
}

fn labels(flow: &State, tv: &TestView) -> Vec<String> {
    buttons(flow, tv).into_iter().map(|(l, _)| l).collect()
}

fn fp(n: usize) -> String {
    faraday_testkit::fingerprint(n).expect("a fingerprint")
}

/// Invariant: Round 1 of a MuSig2 spend is titled so and lists the wallet's three participants, this device's marked, none with a nonce in; it offers Go first, whose press asks the session to sign (a pass that shares this device's nonce), and Scan a copy for the others'.
/// Regression: The Nonces step drew only "Not reached yet", so a MuSig2 wallet's spend could never share a nonce and no round 2 could follow.
/// Owner: app
#[test]
fn round_one_lists_the_participants_and_shares_this_devices_nonce() {
    let (tv, mut flow) = at(musig_unsigned().expect("a MuSig2 spend"), Step::Nonces);
    let title = tv.showing(|_, show| ShowFlow::title(flow.inner(), Step::Nonces, show));
    assert!(matches!(title, faraday_kernel::Line::Fixed(t) if t == EN.app_round_nonces));
    let rows = nonce_rows(&flow, &tv);
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert!(
        rows.iter().all(|(_, _, tag)| tag == EN.step_waiting),
        "{rows:?}"
    );
    let mine: Vec<&String> = rows.iter().filter(|r| r.1).map(|r| &r.0).collect();
    assert_eq!(mine.len(), 1);
    assert!(
        mine[0].replace(' ', "").eq_ignore_ascii_case(&fp(0)),
        "{mine:?}"
    );
    assert!(
        buttons(&flow, &tv)
            .iter()
            .any(|(l, _)| l == EN.step_scan_a_copy)
    );
    assert_eq!(press(&mut flow, &tv, EN.step_go_first_share), 1);
}

/// Invariant: A cosigner's copy carrying its nonce, read by the camera on Round 1, marks that participant's nonce in, and the share press then reads "Share this device's nonce".
/// Regression: Round 1 had no way in for the cosigners' nonces, so the device could never reach round 2 with every nonce in.
/// Owner: app
#[test]
fn a_cosigners_nonce_comes_in_by_its_copy() {
    let unsigned = musig_unsigned().expect("a MuSig2 spend");
    let mut theirs = None;
    let shared = musig_pass(1, &unsigned, &mut theirs, [1; 32]).expect("seed 2 shares");
    let (tv, mut flow) = at(unsigned, Step::Nonces);
    let _ = press(&mut flow, &tv, EN.step_scan_a_copy);
    let _ = route::<Spend>(
        &mut flow,
        FlowMsg::Own(Own::Scanned(Bytes::new(shared))),
        &tv.ctx(),
    );
    let rows = nonce_rows(&flow, &tv);
    let row = |n: usize| {
        rows.iter()
            .find(|r| r.0.replace(' ', "").eq_ignore_ascii_case(&fp(n)))
            .map(|r| r.2.clone())
    };
    assert_eq!(row(1).as_deref(), Some(EN.step_nonce_here), "{rows:?}");
    assert_eq!(row(2).as_deref(), Some(EN.step_waiting), "{rows:?}");
    assert!(
        buttons(&flow, &tv)
            .iter()
            .any(|(l, _)| l == EN.step_share_nonce),
        "{:?}",
        labels(&flow, &tv)
    );
}

/// Invariant: A spend whose file carries this device's nonce from a session that ended (a lock between the rounds) holds no round, marks that nonce made before a lock, says the round starts again, and offers to share a new nonce, whose press asks the session to sign.
/// Regression: After a lock between the rounds the device showed its old nonce as in, and round 2 could never sign with a secret nonce the lock had wiped.
/// Owner: app
#[test]
fn a_nonce_made_before_a_lock_starts_the_round_again() {
    let unsigned = musig_unsigned().expect("a MuSig2 spend");
    // This device's own pass in a session since locked: the round it kept is gone with it.
    let mut earlier = None;
    let shared = musig_pass(0, &unsigned, &mut earlier, [7; 32]).expect("seed 1 shares");
    drop(earlier);
    let (tv, mut flow) = at(shared, Step::Nonces);
    assert!(!flow.inner().open().expect("opened").round_held());
    let rows = nonce_rows(&flow, &tv);
    let mine = rows.iter().find(|r| r.1).expect("this device's row");
    assert_eq!(mine.2, EN.step_nonce_stale);
    let lines = drawn_lines(flow.inner(), &tv);
    assert!(
        lines
            .iter()
            .any(|(k, t)| *k == "caution" && t == EN.step_nonce_round_again),
        "{lines:?}"
    );
    assert_eq!(press(&mut flow, &tv, EN.step_share_new_nonce), 1);
}

/// Every participant's nonce shared, each device keeping its round: the file and the rounds. The
/// last pass (seed 3) finds every other nonce in and signs last, so its partial is in the file too.
fn all_nonces() -> (Vec<u8>, [Option<MusigSession>; 3]) {
    let mut rounds = [None, None, None];
    let mut bytes = musig_unsigned().expect("a MuSig2 spend");
    for (n, round) in rounds.iter_mut().enumerate() {
        bytes = musig_pass(n, &bytes, round, [n as u8 + 1; 32]).expect("a nonce is shared");
    }
    (bytes, rounds)
}

/// Invariant: A partial signature that verifies and that this session did not write (this device's own from a session since locked, and a cosigner's) reads "In file, unconfirmed" on Collect, is not counted, and gets no Sign: Round 2 says this device's key is in the file, unconfirmed, and offers no press.
/// Regression: A verifying partial in the file was read as the participant having signed, so the count rose on a signature the online side could have built from public nonces, or Sign was offered and discarded the cosigners' partials; and Round 2 said no key of the session signs when this device's own earlier partial was in the file.
/// Owner: app
#[test]
fn a_partial_this_session_did_not_write_is_in_the_file_unconfirmed() {
    let (mut bytes, mut rounds) = all_nonces();
    // This device's own partial, from a session since locked; seed 3's is in from its last pass.
    bytes = musig_pass(0, &bytes, &mut rounds[0], [0; 32]).expect("a partial is written");
    let (tv, flow) = at(bytes.clone(), Step::Sign);
    assert!(
        !buttons(&flow, &tv)
            .iter()
            .any(|(_, p)| matches!(p, FlowPress::Own(Press::SignHere))),
        "no Sign"
    );
    let lines = drawn_lines(flow.inner(), &tv);
    assert!(
        lines.contains(&("plain", EN.step_in_file_unconfirmed.to_string())),
        "Round 2 reads in the file, unconfirmed: {lines:?}"
    );
    let (tv, flow) = at(bytes.clone(), Step::Signers);
    let mine = nonce_rows(&flow, &tv)
        .into_iter()
        .find(|r| r.0.replace(' ', "").eq_ignore_ascii_case(&fp(0)))
        .map(|r| r.2);
    assert_eq!(
        mine.as_deref(),
        Some(EN.step_in_file_unconfirmed),
        "Signers reads this device's key in the file, unconfirmed"
    );
    let (tv, flow) = at(bytes, Step::Collect);
    let lines = drawn_lines(flow.inner(), &tv);
    for n in [0, 2] {
        assert!(
            lines.iter().any(|(k, t)| *k == "row"
                && t.replace(' ', "")
                    .to_lowercase()
                    .starts_with(&fp(n).to_lowercase())
                && t.ends_with(EN.step_in_file_unconfirmed)),
            "seed {} reads in the file, unconfirmed: {lines:?}",
            n + 1
        );
    }
    let count = Text::fill(EN.spend_panel_count, &["0", "3"]);
    assert!(
        lines
            .iter()
            .any(|(k, t)| *k == "fact" && t.ends_with(count.as_str())),
        "nothing counted: {lines:?}"
    );
}

/// Invariant: A partial signature of this device's key that does not verify reads "Does not verify" on Collect, and Round 2 offers Sign for that key.
/// Regression: A partial that fails to verify was left standing, its key never offered Sign again, so the round could not finish.
/// Owner: app
#[test]
fn a_partial_that_does_not_verify_is_offered_sign_again() {
    let (mut bytes, mut rounds) = all_nonces();
    bytes = musig_pass(0, &bytes, &mut rounds[0], [0; 32]).expect("a partial is written");
    // The file's partial of this device's key is changed by one bit: it no longer verifies.
    let mut psbt =
        faraday_psbt::Psbt::parse_bytes(faraday_app_test::test_compute(), &bytes).expect("a PSBT");
    let input = &mut psbt.inner_mut().inputs[0];
    for (k, v) in input.unknown.iter_mut() {
        if k.type_value == faraday_psbt::musig::IN_PARTIAL_SIG {
            v[31] ^= 1;
        }
    }
    let bytes = psbt.to_bytes();
    let (tv, flow) = at(bytes.clone(), Step::Collect);
    let lines = drawn_lines(flow.inner(), &tv);
    assert!(
        lines.iter().any(|(k, t)| *k == "row"
            && t.replace(' ', "")
                .to_lowercase()
                .starts_with(&fp(0).to_lowercase())
            && t.ends_with(EN.step_does_not_verify)),
        "{lines:?}"
    );
    let (tv, flow) = at(bytes, Step::Sign);
    assert!(
        buttons(&flow, &tv).iter().any(|(l, p)| {
            matches!(p, FlowPress::Own(Press::SignHere))
                && l.replace(' ', "")
                    .to_lowercase()
                    .contains(&fp(0).to_lowercase())
        }),
        "{:?}",
        labels(&flow, &tv)
    );
}

/// Invariant: A spend that opens a MuSig2 round says its Nonces and Sign steps lead to a press that draws the system's randomness, and no earlier step does.
/// Regression: The small panel's menu offered no Add randomness before a round's secret nonces were drawn.
/// Owner: app
#[test]
fn a_rounds_nonce_and_sign_steps_draw_at_their_press() {
    let unsigned = musig_unsigned().expect("a MuSig2 spend");
    for (step, draws) in [
        (Step::Transaction, false),
        (Step::Nonces, true),
        (Step::Sign, true),
    ] {
        let (_, flow) = at(unsigned.clone(), step);
        assert_eq!(flow.inner().draws_at_press(), draws, "{:?}", step.index());
    }
}

/// Invariant: A MuSig2 spend gets its aggregate signature, and is finished, only once every participant's partial signature is in: with one missing no input is signed, and with all of them it is.
/// Regression: The aggregate is made from the partials that are there, so the input reads as signed by a signature no node accepts; or it is never made, and a spend everyone signed never finishes.
/// Owner: app
#[test]
fn a_musig2_spend_is_finished_only_with_every_partial_in() {
    // Seed 3's partial is in from its last pass.
    let (bytes, mut rounds) = all_nonces();
    let two = musig_pass(0, &bytes, &mut rounds[0], [0; 32]).expect("seed 1 signs");
    let three = musig_pass(1, &two, &mut rounds[1], [0; 32]).expect("seed 2 signs");
    // The last signer wrote the aggregate too: left out, as by one that writes its partial alone.
    let three = crate::review_tests::tweaked(&three, |p| p.inputs[0].tap_key_sig = None);
    for (bytes, all) in [(two, false), (three, true)] {
        let (_, flow) = at(bytes, Step::Transaction);
        let spend = &flow.inner().open().expect("opened").work.spend;
        assert_eq!(spend.psbt.inner().inputs[0].tap_key_sig.is_some(), all);
        assert_eq!(spend.finished.is_some(), all);
    }
}
