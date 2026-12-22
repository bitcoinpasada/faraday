//! Sign a transaction's review beside another transaction of Files spending the same inputs
//! (`docs/COMPARE.md` §4), run whole by drawn presses: the fee bump result on the Transaction
//! step, its lines, and its Compare, which opens Check a signer on the pair.

use std::path::Path;

use faraday_fixture_adapters::Fixtures;
use faraday_present::FlowPress as F;
use faraday_strings::EN;

use super::{Run, SEED_WORDS, key_typed_on, spend_press};
use crate::{AppPress, Press};

/// A fee bump's original as Bitcoin Core made it, the same signed and finished, and Core's
/// replacement of it (`tools/vectors/psbt/`): the change's key is BIP-39's "abandon … about".
const ORIGINAL: &str = include_str!("../../../../../tools/vectors/psbt/bump-core-original.psbt");
const ORIGINAL_TX: &str = include_str!("../../../../../tools/vectors/psbt/bump-core-original.tx");
const REPLACEMENT: &str =
    include_str!("../../../../../tools/vectors/psbt/bump-core-replacement.psbt");

/// A fixture's PSBT as its bytes, as a wallet writes a PSBT file.
fn raw(psbt: &str) -> Vec<u8> {
    faraday_bip::base64::decode(psbt.trim())
        .expect("the fixture is base64")
        .to_vec()
}

/// The small panel.
const SMALL: (u16, u16, u16) = (480, 640, 286);

fn files(list: &[(&str, &[u8])]) -> Vec<(faraday_text::Text, faraday_port::bytes::Bytes)> {
    list.iter()
        .map(|(name, body)| {
            (
                faraday_text::Text::of(name),
                faraday_port::bytes::Bytes::new(body.to_vec()),
            )
        })
        .collect()
}

fn started(kit: &Path, carry: faraday_port::storage::Carry) -> Run {
    let mut fixtures = Fixtures::device(kit);
    fixtures.display_of(SMALL.0, SMALL.1, SMALL.2);
    fixtures.carrying(carry);
    let mut run = Run::start_with(fixtures, SMALL.0, SMALL.1);
    // A kit's stick waits outside.
    if !kit.as_os_str().is_empty() {
        stick(&mut run, false);
    }
    // The stick's list opens Files at the start: Home, where the person begins.
    to_home(&mut run);
    run
}

/// Home, where the page is not it already.
fn to_home(run: &mut Run) {
    let home = Press::App(AppPress::Open(crate::Page::Device(
        faraday_device::Page::Home,
    )));
    if super::has(run, &home) {
        run.touch(&home);
    }
}

/// The product in Testnet (Core's fixtures are regtest's, which Mainnet's session does not
/// take with these keys) with `inbox` From the stick and `outbox` For the stick, and the key of
/// `words` added.
fn on_testnet(words: &str, inbox: &[(&str, &[u8])], outbox: &[(&str, &[u8])], kit: &Path) -> Run {
    key_typed_on(testnet(inbox, outbox, kit), words)
}

/// [`on_testnet`] with no key: Settings' Testnet asks the Lock sheet, its Lock keeps the carry
/// and the mode, and the next process starts from them.
fn testnet(inbox: &[(&str, &[u8])], outbox: &[(&str, &[u8])], kit: &Path) -> Run {
    use faraday_port::storage::Carry;
    let mut run = started(
        kit,
        Carry {
            inbox: files(inbox),
            outbox: files(outbox),
            kept: Vec::new(),
        },
    );
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Settings),
    ))));
    run.touch(&Press::Settings(faraday_settings::Press::ModeAsk(
        faraday_settings::ModeAsked::Testnet,
    )));
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Lock,
    ))));
    let kept = run.fixtures.kept().expect("the lock kept the carry");
    let again = |list: &faraday_port::storage::Files| -> faraday_port::storage::Files {
        list.iter()
            .map(|(name, bytes)| {
                (
                    name.clone(),
                    faraday_port::bytes::Bytes::new(bytes.expose().clone()),
                )
            })
            .collect()
    };
    let carry = Carry {
        inbox: again(&kept.inbox),
        outbox: again(&kept.outbox),
        kept: again(&kept.kept),
    };
    started(kit, carry)
}

/// Home's Sign on the PSBT of the Inbox: Spend opens on it.
fn open_spend(run: &mut Run) {
    to_home(run);
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Home(
                faraday_home::Press::Sign(_)
            )))
        )
    });
    run.rest();
    run.watch_text();
    assert!(on_spend(run), "Sign opened Spend");
}

fn on_spend(run: &Run) -> bool {
    let a = faraday_device::anchor(faraday_device::Page::Signing(
        faraday_signing_area::Page::Spend,
    ));
    run.page() == (a.scope, a.n)
}

/// Every line the page draws as the wheel takes it from its top to its foot and back.
fn scrolled_through(run: &mut Run) -> Vec<String> {
    let mut shown = Vec::new();
    for dy in [40, -40] {
        for _ in 0..30 {
            shown.extend(run.texts());
            run.input(faraday_port::event::Input::Wheel {
                at: faraday_port::values::Point { x: 240, y: 300 },
                dx: 0,
                dy,
            });
            for _ in 0..4 {
                run.fixtures.advance(100);
                run.settle();
            }
        }
    }
    shown.extend(run.texts());
    shown
}

/// Continue pressed until the review's Transaction step, which states whether the transaction
/// can be replaced: every line it draws.
fn transaction_step(run: &mut Run) -> Vec<String> {
    let forward = spend_press(|s| matches!(s, F::Forward(_)));
    for _ in 0..8 {
        let shown = scrolled_through(run);
        if shown.iter().any(|t| t == EN.step_replacement) {
            return shown;
        }
        run.bring_where(&forward);
        run.rest();
    }
    panic!(
        "the review never reached its Transaction step: {:?}",
        run.texts()
    );
}

/// Whether the lines drawn say `phrase`, a line wrapped over several read as one.
fn says(shown: &[String], phrase: &str) -> bool {
    shown.join(" ").contains(phrase)
}

fn filled(template: &str, values: &[&str]) -> String {
    faraday_text::Text::fill(template, values)
        .as_str()
        .to_owned()
}

/// Core's replacement with its payment's script another address's: "No longer pays" and "which
/// the original does not".
fn paying_another() -> Vec<u8> {
    let mut psbt = faraday_testkit::read_psbt(&raw(REPLACEMENT)).expect("the replacement reads");
    let mut script = vec![0x00, 0x14];
    script.extend([0x11; 20]);
    // The payment is the larger output; the other is the change.
    let payment = (0..psbt.unsigned_tx.output.len())
        .max_by_key(|i| psbt.unsigned_tx.output[*i].value)
        .expect("an output");
    psbt.unsigned_tx.output[payment].script_pubkey =
        faraday_psbt::bitcoin::ScriptBuf::from_bytes(script);
    psbt.serialize()
}

/// Invariant: Core's replacement opened on Sign a transaction with Core's original in Files, the key of both loaded, shows on its Transaction step "Fee bump" and "Only the fee is raised from" the original's name, with both fees; Compare under it opens Check a signer, which says the same of the pair.
/// Regression: Sign a transaction's review showed nothing of another transaction spending the same inputs, so a person re-signing a replacement could not see that only the fee changed.
/// Owner: app
#[test]
fn the_replacement_reads_as_only_the_fee_raised_and_compare_opens_check_a_signer() {
    let mut run = on_testnet(
        SEED_WORDS,
        &[("r.psbt", &raw(REPLACEMENT)[..])],
        &[("o.psbt", &raw(ORIGINAL)[..])],
        Path::new(""),
    );
    open_spend(&mut run);
    let shown = transaction_step(&mut run);
    assert!(
        shown.iter().any(|t| t == EN.compare_fee_bump_label),
        "{shown:?}"
    );
    assert!(
        says(&shown, &filled(EN.bump_only_fee_from, &["o.psbt"])),
        "{shown:?}"
    );
    assert!(
        shown.iter().any(|t| t.starts_with(EN.bump_fact_original)),
        "the fees are stated: {shown:?}"
    );
    let compare = spend_press(|s| matches!(s, F::Own(faraday_spend::Press::Compare(_))));
    run.bring_where(&compare);
    run.rest();
    let signer = faraday_device::anchor(faraday_device::Page::Signing(
        faraday_signing_area::Page::SignerCheck,
    ));
    assert_eq!(
        run.page(),
        (signer.scope, signer.n),
        "Compare opened Check a signer"
    );
    let shown = scrolled_through(&mut run);
    assert!(
        shown.iter().any(|t| t == EN.bump_only_fee),
        "Check a signer judged the pair: {shown:?}"
    );
}

/// The files For the stick beside the replacement, and the result line the review shows, if any.
type Case<'a> = (Vec<(&'a str, &'a [u8])>, Option<String>);

/// Invariant: With no other transaction in Files the review's Transaction step has no "Fee bump"; a copy of the PSBT under review under another name is the same transaction and does not count; and the finished original, For the stick, counts as the PSBT does.
/// Regression: The review compared a copy of the same transaction as if it were another, or ignored a finished transaction that the replacement replaces.
/// Owner: app
#[test]
fn only_another_transaction_counts_and_a_finished_original_does() {
    let replacement = raw(REPLACEMENT);
    let cases: [Case<'_>; 3] = [
        (Vec::new(), None),
        (vec![("c.psbt", &replacement[..])], None),
        (
            vec![("o.txn", ORIGINAL_TX.as_bytes())],
            Some(filled(EN.bump_only_fee_from, &["o.txn"])),
        ),
    ];
    for (outbox, result) in cases {
        let mut run = on_testnet(
            SEED_WORDS,
            &[("r.psbt", &replacement[..])],
            &outbox,
            Path::new(""),
        );
        open_spend(&mut run);
        let shown = transaction_step(&mut run);
        match result {
            None => assert!(
                !shown.iter().any(|t| t == EN.compare_fee_bump_label),
                "{outbox:?}: {shown:?}",
                outbox = outbox.iter().map(|f| f.0).collect::<Vec<_>>()
            ),
            Some(line) => assert!(says(&shown, &line), "{shown:?}"),
        }
    }
}

/// Invariant: A replacement paying another script than the original's payment reads "More than the fee changed from" the original, with "No longer pays" and "which the original does not" under it, and the review still goes on to Sign.
/// Regression: A replacement that changed a payment was not told from a fee bump, or its result stopped the signing (the result is a statement, not a gate).
/// Owner: app
#[test]
fn a_payment_changed_is_more_than_the_fee_and_signing_goes_on() {
    let other = paying_another();
    let mut run = on_testnet(
        SEED_WORDS,
        &[("r.psbt", &other[..])],
        &[("o.psbt", &raw(ORIGINAL)[..])],
        Path::new(""),
    );
    open_spend(&mut run);
    let shown = transaction_step(&mut run);
    assert!(
        says(&shown, &filled(EN.bump_more_changed_from, &["o.psbt"])),
        "{shown:?}"
    );
    let no_longer = EN
        .bump_no_longer_pays
        .split("{}")
        .next()
        .unwrap_or_default();
    let pays_new = EN.bump_pays_new.split("{}").last().unwrap_or_default();
    assert!(says(&shown, no_longer.trim()), "{shown:?}");
    assert!(says(&shown, pays_new.trim()), "{shown:?}");
    let sign = spend_press(|s| matches!(s, F::Own(faraday_spend::Press::SignHere)));
    let forward = spend_press(|s| matches!(s, F::Forward(_)));
    for _ in 0..8 {
        if run.draws_where(&sign) {
            break;
        }
        run.bring_where(&forward);
        run.rest();
    }
    assert!(
        run.draws_where(&sign),
        "the review went on to Sign: {:?}",
        run.texts()
    );
}

/// Invariant: Without the key of the original's change loaded the result reads "Cannot tell whether only the fee is raised from" the original, naming the key not loaded.
/// Regression: Without the key, Core's change was taken as the person's and the pair called a fee bump.
/// Owner: app
#[test]
fn without_the_changes_key_it_cannot_tell() {
    let mut run = on_testnet(
        super::ORDINARY,
        &[("r.psbt", &raw(REPLACEMENT)[..])],
        &[("o.psbt", &raw(ORIGINAL)[..])],
        Path::new(""),
    );
    open_spend(&mut run);
    let shown = transaction_step(&mut run);
    assert!(
        says(&shown, &filled(EN.bump_cannot_tell_from, &["o.psbt"])),
        "{shown:?}"
    );
    assert!(
        says(&shown, "73c5da0a"),
        "the key not loaded is named: {shown:?}"
    );
}

/// The stick of `kit` put in, or taken out.
fn stick(run: &mut Run, in_: bool) {
    let stick = faraday_port::storage::StickId(faraday_text::Text::of("stick"));
    run.fixtures
        .input(&[faraday_fixture_adapters::Scripted::Stick(stick, in_)]);
    run.settle();
    run.rest();
}

/// Invariant: The original copied into Files from a stick while the review of its replacement is open adds the fee bump result to that review: the person comes back to the same step, and it judges the pair, which with no key loaded it cannot tell. A stick's files come in only while no key is loaded.
/// Regression: The review read the other transactions of Files once, as the spend opened, so an original brought in after that was never compared.
/// Owner: app
#[test]
fn an_original_brought_in_while_the_review_is_open_adds_the_result() {
    #[expect(
        clippy::disallowed_methods,
        reason = "the fixture stick is a folder the test makes and takes away"
    )]
    fn put(kit: &super::Kit) {
        std::fs::write(kit.0.join("stick").join("o.psbt"), raw(ORIGINAL)).expect("the file");
    }
    let kit = super::Kit::with_an_empty_stick();
    put(&kit);
    let mut run = testnet(&[("r.psbt", &raw(REPLACEMENT)[..])], &[], &kit.0);
    open_spend(&mut run);
    let shown = transaction_step(&mut run);
    assert!(
        !shown.iter().any(|t| t == EN.compare_fee_bump_label),
        "nothing to compare yet: {shown:?}"
    );
    stick(&mut run, true);
    super::go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    run.bring_where(super::files_press_visit(|p| {
        matches!(p, faraday_stick_visit::Press::Copy(_))
    }));
    run.rest();
    stick(&mut run, false);
    run.input(faraday_port::event::Input::Key(
        faraday_port::event::Key::Escape,
    ));
    run.rest();
    assert!(on_spend(&run), "back to the review: {:?}", run.texts());
    let shown = scrolled_through(&mut run);
    assert!(
        says(&shown, &filled(EN.bump_cannot_tell_from, &["o.psbt"])),
        "{shown:?}"
    );
}
