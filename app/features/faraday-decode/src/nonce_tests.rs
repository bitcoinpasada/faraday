//! The Nonce check page (`docs/FLOWS.md`, Nonce check and Nonce history; F227): a file of Files
//! checked against the open vaults' history, a key found to have used a nonce before kept until
//! the page leaves the file, the entries noted once, a raw transaction read with the outputs a
//! PSBT of the same transaction states, and all of it dropped at a lock.

use faraday_app_test::TestView;
use faraday_bip::bitcoin::Witness;
use faraday_bip::bitcoin::consensus::encode::serialize_hex;
use faraday_kernel::session::FileKind;
use faraday_kernel::shared::{AnyChange, Changed};
use faraday_kernel::vaults::{self, NonceEntry, Nonces};
use faraday_kernel::{AtLock, Back, FileId, FlowFx, Notice, StepFlow};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_port::bytes::Bytes;
use faraday_present::{FlowPress, ShowFlow};
use faraday_strings::EN;
use faraday_testkit::{kits, read_psbt, spend};

use crate::{NonceFlow, NonceOwn, NoncePress, NonceStep};

/// What the page's card says and what it offers to press.
struct Card {
    texts: Vec<String>,
    presses: Vec<NoncePress>,
}

impl Card {
    fn says(&self, words: &str) -> bool {
        self.texts.iter().any(|t| t.contains(words))
    }
}

/// The page's card as `tv` draws it.
fn card(flow: &NonceFlow, tv: &TestView) -> Card {
    tv.showing(|view, show| {
        let mut out = Card {
            texts: Vec::new(),
            presses: Vec::new(),
        };
        let mut press = |o: &Offered<FlowPress<NonceStep, NoncePress>>| {
            if let Offered::Yes(FlowPress::Own(p)) = o {
                out.presses.push(p.clone());
            }
        };
        let mut texts = Vec::new();
        for block in ShowFlow::card(flow, view, show).0 {
            match block {
                Block::Lost(m) | Block::Caution(m) | Block::Good(m) => {
                    texts.push(m.text.as_str().to_string());
                }
                Block::Heading(h) => texts.push(h.as_str().to_string()),
                Block::Para(p) => texts.extend(p.runs.iter().map(|(t, _)| t.as_str().to_string())),
                Block::Rows(rows) => {
                    for r in &rows {
                        texts.push(r.headline.as_str().to_string());
                        press(&r.offered);
                    }
                }
                Block::List { rows, empty } if rows.is_empty() => {
                    texts.push(empty.line.as_str().to_string());
                    empty.ways.iter().for_each(|b| press(&b.offered));
                }
                Block::List { rows, .. } => {
                    for r in &rows {
                        texts.push(r.headline.as_str().to_string());
                        press(&r.offered);
                    }
                }
                Block::Buttons(list) => list.iter().for_each(|b| press(&b.offered)),
                _ => {}
            }
        }
        out.texts = texts;
        out
    })
}

/// The words between a line's two blanks.
fn between(line: &'static str) -> &'static str {
    line.split("{}").nth(1).expect("a line with a blank")
}

/// What the history says of a key found to have used a nonce before.
fn used_before() -> &'static str {
    between(EN.nonce_history_used)
}

/// What the page says of inputs whose outputs are not here.
fn outputs_not_here() -> &'static str {
    between(EN.nonce_unread_head)
}

/// The file the card offers to check, pressed; the effects of the press.
fn pick(flow: &mut NonceFlow, tv: &TestView) -> (FileId, FlowFx<NonceFlow>) {
    let id = card(flow, tv)
        .presses
        .into_iter()
        .find_map(|p| match p {
            NoncePress::Pick(id) => Some(id),
            _ => None,
        })
        .expect("the card offers a file to check");
    (
        id,
        flow.own(NonceOwn::from(NoncePress::Pick(id)), &tv.ctx()),
    )
}

/// `bytes` picked from the card and read: the effects of the read.
fn checked(flow: &mut NonceFlow, tv: &TestView, bytes: &[u8]) -> FlowFx<NonceFlow> {
    let (id, _) = pick(flow, tv);
    flow.own(
        NonceOwn::Read(id, Ok(Bytes::new(bytes.to_vec()))),
        &tv.ctx(),
    )
}

/// The history moved: the page hears of it with `tv`'s view.
fn history_moved(flow: &mut NonceFlow, tv: &TestView) -> FlowFx<NonceFlow> {
    let moved = Changed::Vaults(vaults::Changed::Nonces);
    StepFlow::notice(flow, &Notice::Shared(&moved), &tv.ctx())
}

/// The notes of the history a step asked for.
fn noted(fx: FlowFx<NonceFlow>) -> Vec<vaults::NoteNonces> {
    faraday_app_test::seen(fx)
        .changes
        .into_iter()
        .filter_map(|c| match faraday_app_test::changed(c).0 {
            AnyChange::Vaults(vaults::Change::NoteNonces(n)) => Some(n),
            _ => None,
        })
        .collect()
}

/// A device with the Savings wallet loaded, its cosigned spend waiting in the Inbox.
fn device() -> TestView {
    TestView::device()
        .with_loaded_wallet(kits()[0].clone())
        .with_inbox_file("pay.psbt", FileKind::Psbt)
}

/// The cosigned Savings spend's bytes.
fn cosigned() -> Vec<u8> {
    spend().expect("the savings spend").1
}

/// The check's entries, each over another message: what a vault holds when the same keys used
/// the same nonces on another transaction.
fn reused(flow: &NonceFlow) -> Vec<NonceEntry> {
    let entries = flow.check().expect("checked").entries();
    assert!(
        !entries.is_empty(),
        "the Savings wallet proves its cosigner's keys"
    );
    entries
        .iter()
        .map(|e| NonceEntry { msg: [7; 32], ..*e })
        .collect()
}

/// Invariant: A file whose key used its nonce before over another message, in an open vault's history, reads "nonce used before" and "Not finished: a nonce was used before" and offers no Decode it; the key stays found when the vault closes or the history is turned off and when the session's keys change, and goes only when Back leaves the file.
/// Regression: A file held for nonce reuse was released by closing the vault, turning history off or opening another vault (main 432aaae12).
/// Owner: app
/// Slow (over 0.1 s): making the signed spend derives its keys.
#[test]
fn a_nonce_used_before_stays_found_until_the_page_leaves_the_file() {
    let clean = device().with_nonces(Nonces::of_entries(&[]));
    let mut flow = NonceFlow::new();
    let _ = checked(&mut flow, &clean, &cosigned());
    let shown = card(&flow, &clean);
    assert!(shown.says(EN.nonce_history_clean), "{:?}", shown.texts);
    assert!(shown.presses.contains(&NoncePress::Decode));

    let used = device().with_nonces(Nonces::of_entries(&reused(&flow)));
    let _ = history_moved(&mut flow, &used);
    let shown = card(&flow, &used);
    assert!(shown.says(used_before()), "{:?}", shown.texts);
    assert!(
        shown.says(EN.nonce_screen_refused_used),
        "{:?}",
        shown.texts
    );
    assert!(!shown.presses.contains(&NoncePress::Decode));

    // The vault closed, or the setting turned off: the history is off, the key stays found.
    let off = device();
    let _ = history_moved(&mut flow, &off);
    let shown = card(&flow, &off);
    assert!(
        shown.says(EN.nonce_screen_refused_used),
        "{:?}",
        shown.texts
    );
    assert!(!shown.presses.contains(&NoncePress::Decode));

    // Another vault, clean, and a key came: the check is made again, the key stays found.
    let mut other = device().with_nonces(Nonces::of_entries(&[]));
    other.edit_session();
    let _ = history_moved(&mut flow, &other);
    let shown = card(&flow, &other);
    assert!(
        shown.says(EN.nonce_screen_refused_used),
        "{:?}",
        shown.texts
    );
    assert!(!shown.presses.contains(&NoncePress::Decode));

    // Back leaves the file: checked again, against a clean history, nothing was used before.
    assert!(matches!(flow.back(), Back::Stepped));
    assert!(flow.at() == NonceStep::Choose);
    let _ = checked(&mut flow, &other, &cosigned());
    let shown = card(&flow, &other);
    assert!(!shown.says(used_before()), "{:?}", shown.texts);
    assert!(shown.presses.contains(&NoncePress::Decode));
}

/// Invariant: The entries the page's check found valid are noted in the history once, with a vault open and the history on; with the history off nothing is noted, and the history moving again notes nothing new.
/// Regression: The Nonce check page never noted what it checked, so a later spend reusing the nonce passed; or noted it at every refresh.
/// Owner: app
/// Slow (over 0.1 s): making the signed spend derives its keys.
#[test]
fn a_files_entries_are_noted_once_with_a_vault_open() {
    let mut flow = NonceFlow::new();
    let fx = checked(&mut flow, &device(), &cosigned());
    assert!(noted(fx).is_empty(), "nothing is noted with no vault open");

    let on = device().with_nonces(Nonces::of_entries(&[]));
    let notes = noted(history_moved(&mut flow, &on));
    assert_eq!(notes.len(), 1, "the entries are noted when a vault opens");
    assert!(notes[0].entries == flow.check().expect("checked").entries());
    assert!(
        noted(history_moved(&mut flow, &on)).is_empty(),
        "and not again"
    );
}

/// Invariant: A PSBT whose inputs are all final, one of them with a previous transaction of another txid, is not a finished transaction: the page says "Not finished: an input's output cannot be read" and offers no Decode it.
/// Regression: Every input being final made the page take a PSBT for a finished transaction, so a final input whose output does not read passed with Decode it offered (main 0bf2afb5b).
/// Owner: app
/// Slow (over 0.1 s): making the signed spend derives its keys.
#[test]
fn a_final_psbt_whose_output_does_not_read_is_not_finished() {
    let mut psbt = read_psbt(&cosigned()).expect("the savings spend");
    let other = psbt.unsigned_tx.clone();
    for input in &mut psbt.inputs {
        input.final_script_witness = Some(Witness::from_slice(&[vec![1u8; 72], vec![2u8; 33]]));
        input.non_witness_utxo = Some(other.clone());
    }
    let tv = device();
    let mut flow = NonceFlow::new();
    let _ = checked(&mut flow, &tv, &psbt.serialize());
    let check = flow.check().expect("checked");
    assert!(
        check.unread > 0,
        "the false previous transaction reads as unread"
    );
    let shown = card(&flow, &tv);
    assert!(
        shown.says(EN.nonce_screen_refused_unread),
        "{:?}",
        shown.texts
    );
    assert!(!shown.presses.contains(&NoncePress::Decode));
}

/// Invariant: A raw transaction whose final inputs state no output they spend is read with the outputs a PSBT in Files of the same transaction states; with no such PSBT the page says how many were not checked, the outputs they spend not being here.
/// Regression: A raw transaction was checked with no outputs at all, so every final input read as unread although Files held its PSBT (FLOWS, Nonce check).
/// Owner: app
/// Slow (over 0.1 s): making the signed spend derives its keys.
#[test]
fn a_raw_transaction_takes_its_outputs_from_the_psbt_of_the_same_transaction() {
    let psbt = read_psbt(&cosigned()).expect("the savings spend");
    let mut tx = psbt.unsigned_tx.clone();
    for input in &mut tx.input {
        input.witness = Witness::from_slice(&[vec![1u8; 72], vec![2u8; 33]]);
    }
    let raw = serialize_hex(&tx).into_bytes();

    let alone = TestView::device()
        .with_loaded_wallet(kits()[0].clone())
        .with_inbox_file("pay.txn", FileKind::Transaction);
    let mut flow = NonceFlow::new();
    let _ = checked(&mut flow, &alone, &raw);
    let shown = card(&flow, &alone);
    assert!(shown.says(outputs_not_here()), "{:?}", shown.texts);

    // The spend's PSBT waits in Files too: it is read, and the outputs come from it.
    let with = alone.with_inbox_file("pay.psbt", FileKind::Psbt);
    let mut flow = NonceFlow::new();
    let fx = flow.own(
        NonceOwn::from(NoncePress::Pick(FileId::minted(100))),
        &with.ctx(),
    );
    assert_eq!(
        faraday_app_test::seen(fx).changes.len(),
        1,
        "the file is read"
    );
    let fx = flow.own(
        NonceOwn::Read(FileId::minted(100), Ok(Bytes::new(raw))),
        &with.ctx(),
    );
    assert_eq!(
        faraday_app_test::seen(fx).changes.len(),
        1,
        "the PSBT is read"
    );
    assert!(flow.check().is_none(), "the check waits for the PSBT");
    let _ = flow.own(
        NonceOwn::Prevouts(FileId::minted(101), Ok(Bytes::new(cosigned()))),
        &with.ctx(),
    );
    let shown = card(&flow, &with);
    assert!(flow.check().is_some());
    assert!(!shown.says(outputs_not_here()), "{:?}", shown.texts);
}

/// Invariant: Opened from Tools or Check with a file of Files to check, the page checks the first one; with none it lists none and offers Open Files; a lock drops the file and its check.
/// Regression: The Nonce check opened on an empty list with a signed file waiting, or kept a checked file past a lock.
/// Owner: app
/// Slow (over 0.1 s): making the signed spend derives its keys.
#[test]
fn the_page_opens_on_the_first_file_and_a_lock_drops_it() {
    let empty = TestView::device();
    let mut flow = NonceFlow::new();
    let fx = flow.own(NonceOwn::Open, &empty.ctx());
    assert!(faraday_app_test::seen(fx).changes.is_empty());
    let shown = card(&flow, &empty);
    assert!(shown.presses == vec![NoncePress::Files]);

    let tv = device();
    let fx = flow.own(NonceOwn::Open, &tv.ctx());
    assert_eq!(
        faraday_app_test::seen(fx).changes.len(),
        1,
        "the first file is read"
    );
    let _ = flow.own(
        NonceOwn::Read(FileId::minted(100), Ok(Bytes::new(cosigned()))),
        &tv.ctx(),
    );
    assert!(flow.at() == NonceStep::Check && flow.check().is_some());

    flow.at_lock();
    assert!(flow.check().is_none() && flow.at() == NonceStep::Choose);
}
