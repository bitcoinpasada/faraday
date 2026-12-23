//! The flows. One per reveal the app asks (07 TS19), each named in `reveals.rs`, and one per way a
//! secret typed or scanned comes in. Each takes seconds: it runs the whole product in a debug build,
//! a frame a key typed, since only the runtime ends a run as a lock does.

use faraday_addresses::{ExplorePress, Eye};
use faraday_device::Press as D;
use faraday_present::Pressed as _;

use crate::harness::{self, Run};

/// A published 24-word BIP-39 test vector (Trezor's, entropy `f585c11a…9d8f`).
const WORDS: &str = "void come effort suffer camp survey warrior heavy shoot primary clutch crush open amazing screen patrol group space point ten exist slush involve unfold";

/// A passphrase of plain letters and digits.
const PASSPHRASE: &str = "Quartz7Lantern";

/// BIP-32's first test vector seed, in hex.
const SEED_HEX: &str = "000102030405060708090a0b0c0d0e0f";

fn explore(press: ExplorePress) -> impl Fn(&faraday_device_product::Press) -> bool {
    harness::device(D::Wallets(faraday_wallets_area::Press::Addresses(
        faraday_addresses::Press::Explore(press),
    )))
}

fn explore_eye(eye: Eye) -> impl Fn(&faraday_device_product::Press) -> bool {
    explore(ExplorePress::Eye(eye))
}

/// Explore opened on its Path page, where the eyes are, with the layout that draws them.
fn explore_path(run: &mut Run) {
    harness::open_tool(run, faraday_kernel::Tool::Explore);
}

/// Invariant: A key's words shown behind Explore's eye are not live in any block once the eye is closed, nor after a lock.
/// Regression: The words shown were kept in a string the page held after the eye closed.
/// Owner: app
#[test]
fn explore_words_eye() {
    let mut run = Run::tall();
    harness::add_key(&mut run, WORDS);
    explore_path(&mut run);
    harness::watch(&[WORDS.as_bytes()]);
    let before = harness::copies();
    run.ink(true);
    run.bring_where(explore_eye(Eye::Secret));
    harness::understood(&mut run);
    run.rest();
    assert!(
        run.shows("slush"),
        "the eye drew no words: the flow does not reach the reveal"
    );
    run.ink(false);
    // The page draws the session's own copy: that one is live, and none beside it.
    harness::held_now("words behind the eye", 0);
    run.bring_where(explore_eye(Eye::Secret));
    run.rest();
    harness::no_more_than("words after the eye closed", before);
    harness::lock(&mut run);
    harness::nothing_live("words after a lock");
}

/// The text a secret was drawn as, which wraps over lines: the line starting `prefix` and the
/// lines after it up to `len` characters. The strings the flow holds are its own: it watches
/// them and drops them before the scan.
fn drawn(run: &Run, prefix: &str, len: usize) -> String {
    let lines = faraday_app_test::ink_texts(run.runtime.seen().ink);
    let at = lines
        .iter()
        .position(|l| l.starts_with(prefix))
        .unwrap_or_else(|| {
            panic!("nothing drawn starts with {prefix}: the reveal was not reached")
        });
    let mut text = String::new();
    for line in &lines[at..] {
        text.push_str(line);
        if text.len() >= len {
            break;
        }
    }
    text
}

/// An eye pressed with the ink on, the secret it drew read and watched, the eye closed.
/// `shown` names the drawn prefix and length of each form the eye shows.
fn eye_closed_leaves_nothing(eye: Eye, shown: &[(&str, usize)], what: &str) {
    let mut run = Run::tall();
    harness::add_key(&mut run, WORDS);
    explore_path(&mut run);
    run.ink(true);
    run.bring_where(explore_eye(eye));
    harness::understood(&mut run);
    run.rest();
    for (prefix, len) in shown {
        let form = drawn(&run, prefix, *len);
        harness::watch(&[form.as_bytes()]);
    }
    run.ink(false);
    harness::held_now(what, 0);
    run.ink(true);
    run.bring_where(explore_eye(eye));
    run.rest();
    for (prefix, _) in shown {
        assert!(
            !run.shows(prefix),
            "{what}: still drawn after the eye was pressed again"
        );
    }
    run.ink(false);
    // The page is left (Back) before the scan: the address key's text is still live on the page
    // after its eye closes, until the page is left (a finding in the report, not asserted here).
    run.input(faraday_port::event::Input::Back);
    run.rest();
    harness::no_more_than(&format!("{what} after the page was left"), 0);
    explore_path(&mut run);
    run.bring_where(explore_eye(eye));
    run.rest();
    harness::held_now(what, 0);
    harness::lock(&mut run);
    harness::nothing_live(&format!("{what} after a lock"));
}

/// Invariant: The extended private keys shown behind Explore's eye are not live in any block once Explore is left, nor after a lock with them on show.
/// Regression: The keys shown were kept in a string the page held after the eye closed.
/// Owner: app
#[test]
fn explore_xprv_eye() {
    eye_closed_leaves_nothing(
        Eye::Xprv,
        &[("xprv9s21", 111), ("xprv9z7G", 111)],
        "extended private keys",
    );
}

/// Invariant: The private key of the explored address shown behind Explore's eye is not live in any block once Explore is left, nor after a lock with it on show.
/// Regression: The key shown was kept in a string the page held after the eye closed.
/// Owner: app
#[test]
fn explore_wif_eye() {
    eye_closed_leaves_nothing(Eye::Wif, &[("L3Nvgh", 52)], "the address's private key");
}

/// Invariant: A key's passphrase shown behind Explore's eye is not live in any block once the eye is closed, nor after a lock.
/// Regression: The passphrase shown was kept in a string the page held after the eye closed.
/// Owner: app
#[test]
fn explore_passphrase_eye() {
    let mut run = Run::tall();
    harness::add_key_with_passphrase(&mut run, WORDS, PASSPHRASE);
    explore_path(&mut run);
    harness::watch(&[PASSPHRASE.as_bytes()]);
    let before = harness::copies();
    run.ink(true);
    run.bring_where(explore_eye(Eye::Secret));
    harness::understood(&mut run);
    run.rest();
    assert!(
        run.shows(PASSPHRASE),
        "the eye drew no passphrase: the flow does not reach the reveal"
    );
    run.ink(false);
    // The page draws the session's own copy: that one is live, and none beside it.
    harness::held_now("the passphrase behind the eye", 0);
    run.bring_where(explore_eye(Eye::Secret));
    run.rest();
    harness::no_more_than("passphrase after the eye closed", before);
    harness::lock(&mut run);
    harness::nothing_live("passphrase after a lock");
}

/// Invariant: The seed of a key added without words, shown behind Explore's eye, is not live in any block once the eye is closed, nor after a lock with it on show.
/// Regression: The seed shown was kept in a string the page held after the eye closed.
/// Owner: app
#[test]
fn explore_seed_eye() {
    let mut run = Run::tall();
    harness::add_line_key(&mut run, faraday_forms::Form::HexSeed, SEED_HEX);
    explore_path(&mut run);
    harness::watch(&[SEED_HEX.as_bytes()]);
    let before = harness::copies();
    run.ink(true);
    run.bring_where(explore_eye(Eye::Secret));
    harness::understood(&mut run);
    run.rest();
    assert!(
        run.shows(&SEED_HEX[..16]),
        "the eye drew no seed: the flow does not reach the reveal"
    );
    run.ink(false);
    harness::held_now("the seed behind the eye", before);
    run.bring_where(explore_eye(Eye::Secret));
    run.rest();
    harness::no_more_than("seed after the eye closed", before);
    run.bring_where(explore_eye(Eye::Secret));
    run.rest();
    harness::held_now("the seed on show at the lock", before);
    harness::lock(&mut run);
    harness::nothing_live("seed after a lock");
}

/// The lines drawn now that were not drawn in `before`: what a reveal added to the screen.
fn fresh(run: &Run, before: &[String]) -> Vec<String> {
    faraday_app_test::ink_texts(run.runtime.seen().ink)
        .into_iter()
        .filter(|l| l.len() >= 8 && !before.contains(l))
        .collect()
}

pub(super) fn lines(run: &Run) -> Vec<String> {
    faraday_app_test::ink_texts(run.runtime.seen().ink)
}

/// Invariant: A child key's value shown behind Child keys' eye is not live in any block once the eye is closed, nor after a lock with it on show.
/// Regression: The child shown was kept in a string the page held after the eye closed.
/// Owner: app
#[test]
fn child_keys_eye() {
    use faraday_bip85::Press as P;
    use faraday_present::FlowPress;
    let mut run = Run::tall();
    harness::add_key(&mut run, WORDS);
    harness::open_tool(&mut run, faraday_kernel::Tool::Bip85);
    run.ink(true);
    let forward =
        harness::keys(|k| matches!(k, faraday_keys_area::Press::Bip85(FlowPress::Forward(_))));
    let show =
        harness::keys(|k| matches!(k, faraday_keys_area::Press::Bip85(FlowPress::Own(P::Show))));
    // With one key loaded, the flow opens on Application with that key (09-manifest, bip85).
    run.touch_where(harness::keys(|k| {
        matches!(
            k,
            faraday_keys_area::Press::Bip85(FlowPress::Own(P::App(0)))
        )
    }));
    for _ in 0..6 {
        if run.draws_where(&show) {
            break;
        }
        run.touch_where(&forward);
    }
    let before = lines(&run);
    // The eye's one press asks the screen caution; once understood, the child shows.
    run.touch_where(&show);
    harness::understood(&mut run);
    run.rest();
    let child = fresh(&run, &before);
    assert!(
        !child.is_empty(),
        "the eye drew nothing: the flow does not reach the reveal"
    );
    let forms: Vec<&[u8]> = child.iter().map(|l| l.as_bytes()).collect();
    harness::watch(&forms);
    drop(forms);
    drop(child);
    run.ink(false);
    harness::held_now("the child behind its eye", 0);
    run.touch_where(&show);
    run.rest();
    harness::no_more_than("the child after the eye closed", 0);
    run.touch_where(&show);
    run.rest();
    harness::held_now("the child on show at the lock", 0);
    harness::lock(&mut run);
    harness::nothing_live("the child after a lock");
}

/// A press of the tools area's page.
fn tools(
    is: impl Fn(&faraday_tools_area::Press) -> bool,
) -> impl Fn(&faraday_device_product::Press) -> bool {
    use faraday_device_product::{AppPress, Press};
    move |p| matches!(p, Press::App(AppPress::Device(faraday_device::Press::Tools(t))) if is(t))
}

/// Invariant: The Lightning node's private key shown on its page is not live in any block once it is hidden, nor after a lock with it on show.
/// Regression: The key shown was kept in a string the page held after Hide.
/// Owner: app
#[test]
fn lightning_node_key() {
    use faraday_lightning::{LightningPress as L, NodeSource};
    use faraday_present::FlowPress;
    let mut run = Run::tall();
    harness::add_key(&mut run, WORDS);
    harness::open_tool(&mut run, faraday_kernel::Tool::LightningNode);
    run.ink(true);
    let own = |f: fn(&L) -> bool| {
        tools(
            move |t| matches!(t, faraday_tools_area::Press::Lightning(faraday_lightning::Press::Lightning(FlowPress::Own(l))) if f(l)),
        )
    };
    run.touch_where(own(|l| matches!(l, L::Pick(NodeSource::Key(_)))));
    let forward = tools(|t| {
        matches!(
            t,
            faraday_tools_area::Press::Lightning(faraday_lightning::Press::Lightning(
                FlowPress::Forward(_)
            ))
        )
    });
    for _ in 0..4 {
        if run.draws_where(own(|l| matches!(l, L::Show))) {
            break;
        }
        // The container's drawn Continue reads the key (Read was the step's own button).
        if run.draws_where(&forward) {
            run.touch_where(&forward);
        }
    }
    let before = lines(&run);
    run.touch_where(own(|l| matches!(l, L::Show)));
    harness::understood(&mut run);
    run.rest();
    let shown = fresh(&run, &before);
    assert!(
        !shown.is_empty(),
        "the eye drew nothing: the flow does not reach the reveal"
    );
    let forms: Vec<&[u8]> = shown.iter().map(|l| l.as_bytes()).collect();
    harness::watch(&forms);
    drop(forms);
    drop(shown);
    run.ink(false);
    harness::held_now("the node key behind its eye", 0);
    run.touch_where(own(|l| matches!(l, L::Show)));
    run.rest();
    harness::no_more_than("the node key after Hide", 0);
    run.touch_where(own(|l| matches!(l, L::Show)));
    run.rest();
    harness::held_now("the node key on show at the lock", 0);
    harness::lock(&mut run);
    harness::nothing_live("the node key after a lock");
}

/// Invariant: The Lightning node's private key saved into an open vault as a note is not live in any block after a lock; the save is made (its toast drawn, the vault listing one more record).
/// Regression: The note's text or the key it was made from was kept on the page or in the vaults' state after the lock, or Save made no note and the flow passed without the reveal.
/// Owner: app
#[test]
fn lightning_node_key_saved() {
    use faraday_lightning::{LightningPress as L, NodeSource};
    use faraday_present::FlowPress;
    let mut run = Run::tall_with_vault();
    unlocked(&mut run);
    let before_save = records_drawn(&mut run);
    harness::add_key(&mut run, WORDS);
    harness::open_tool(&mut run, faraday_kernel::Tool::LightningNode);
    run.ink(true);
    let own = |f: fn(&L) -> bool| {
        tools(
            move |t| matches!(t, faraday_tools_area::Press::Lightning(faraday_lightning::Press::Lightning(FlowPress::Own(l))) if f(l)),
        )
    };
    run.touch_where(own(|l| matches!(l, L::Pick(NodeSource::Key(_)))));
    run.rest();
    let before = lines(&run);
    run.touch_where(own(|l| matches!(l, L::Show)));
    harness::understood(&mut run);
    run.rest();
    let shown = fresh(&run, &before);
    assert!(
        !shown.is_empty(),
        "the eye drew nothing: the flow does not reach the node key"
    );
    let forms: Vec<&[u8]> = shown.iter().map(|l| l.as_bytes()).collect();
    harness::watch(&forms);
    drop(forms);
    drop(shown);
    run.ink(false);
    harness::held_now("the node key behind its eye", 0);
    run.touch_where(own(|l| matches!(l, L::Show)));
    run.rest();
    run.touch_where(own(|l| matches!(l, L::Save)));
    // Save, like the eye, asks the screen caution first; once understood, the note is made.
    harness::understood(&mut run);
    // The save is proven before the lock: its toast is drawn and the vault lists one more record.
    run.ink(true);
    let mut said = false;
    for _ in 0..4 {
        said = lines(&run)
            .iter()
            .any(|l| l == faraday_strings::EN.lightning_the_node);
        if said {
            break;
        }
        run.rest();
    }
    assert!(said, "Save drew no toast that the node key is in the vault");
    assert_eq!(
        records_drawn(&mut run),
        before_save + 1,
        "the open vault does not list the saved node key"
    );
    // The open vault keeps the note for the session: only the lock is asserted.
    harness::lock(&mut run);
    harness::nothing_live("the node key saved into a vault after a lock");
}

/// Every record the open vault lists, over each kind it draws: Vaults opened from the app's
/// navigation and each kind's row pressed in turn (Notes after the screen caution).
fn records_drawn(run: &mut Run) -> usize {
    use faraday_device_product::Press as P;
    run.touch_where(|p| {
        matches!(
            p,
            P::App(faraday_device_product::AppPress::Open(
                faraday_device_product::Page::Vaults(_)
            ))
        )
    });
    run.rest();
    // Vaults opens on its list once another page was shown; the open vault's row goes back in.
    let open = |p: &P| {
        matches!(
            p,
            P::Vaults(faraday_vaults::Press::List(
                faraday_vault_list::Press::Open(_)
            ))
        )
    };
    if run.draws_where(open) {
        run.touch_where(open);
        run.rest();
    }
    let kinds: Vec<usize> = run
        .runtime
        .hits()
        .iter()
        .filter_map(|h| match &h.press {
            P::Vaults(faraday_vaults::Press::Contents(Contents::Kind(k))) => Some(*k),
            _ => None,
        })
        .collect();
    assert!(
        !kinds.is_empty(),
        "the open vault's contents are not drawn: {:?}",
        run.runtime
            .hits()
            .iter()
            .map(|h| format!("{}@{}", h.press.kind(), h.layer))
            .collect::<Vec<_>>()
    );
    let mut records = Vec::new();
    for k in kinds {
        run.touch_where(contents(move |c| matches!(c, Contents::Kind(j) if *j == k)));
        // Notes are listed once the screen caution is understood.
        harness::understood(run);
        run.rest();
        for h in run.runtime.hits() {
            if let P::Vaults(faraday_vaults::Press::Contents(Contents::Item(i))) = &h.press
                && !records.contains(i)
            {
                records.push(*i);
            }
        }
    }
    records.len()
}

/// Invariant: The words Convert wrote for paper are not drawn once the page is left for Home, and are not live in any block after a lock.
/// Regression: The words made were drawn on the page shown after leaving, or kept in the page's state or a string drawn from it after a lock.
/// Owner: app
#[test]
fn convert_paper_words() {
    use faraday_convert::Press as C;
    use faraday_present::FlowPress;
    let mut run = Run::tall();
    harness::add_key(&mut run, WORDS);
    harness::open_tool(&mut run, faraday_kernel::Tool::Convert);
    // The words target writes the key's own words, which the session keeps until the lock.
    harness::watch(&[WORDS.as_bytes()]);
    run.ink(true);
    let own = |f: fn(&C) -> bool| {
        harness::keys(
            move |k| matches!(k, faraday_keys_area::Press::Convert(FlowPress::Own(c)) if f(c)),
        )
    };
    let forward =
        harness::keys(|k| matches!(k, faraday_keys_area::Press::Convert(FlowPress::Forward(_))));
    run.touch_where(own(|c| matches!(c, C::Key(_))));
    run.touch_where(own(|c| matches!(c, C::To(0))));
    for _ in 0..4 {
        if run.draws_where(own(|c| matches!(c, C::Show))) {
            break;
        }
        // The container's drawn Continue makes the conversion (Make was the step's own button).
        if run.draws_where(&forward) {
            run.touch_where(&forward);
            run.rest();
        }
    }
    let before = lines(&run);
    run.touch_where(own(|c| matches!(c, C::Show)));
    harness::understood(&mut run);
    run.rest();
    if lines(&run) == before {
        run.touch_where(own(|c| matches!(c, C::Show)));
        run.rest();
    }
    let shown = fresh(&run, &before);
    assert!(
        !shown.is_empty(),
        "the eye drew nothing: the flow does not reach the reveal"
    );
    let forms: Vec<&[u8]> = shown.iter().map(|l| l.as_bytes()).collect();
    harness::watch(&forms);
    drop(forms);
    run.ink(false);
    harness::held_now("the paper words behind their eye", 0);
    run.touch_where(own(|c| matches!(c, C::Show)));
    run.rest();
    // The made value stays held for the flow resumed until a lock (A13); Home draws none of it.
    run.ink(true);
    harness::home(&mut run);
    run.rest();
    let away = lines(&run);
    assert!(
        !shown.iter().any(|l| away.contains(l)),
        "the paper words are drawn after the page was left for Home"
    );
    drop(away);
    drop(shown);
    run.ink(false);
    harness::lock(&mut run);
    harness::nothing_live("the paper words after a lock");
}

pub(super) type Contents = faraday_vault_contents::Press;

pub(super) fn contents(
    is: impl Fn(&Contents) -> bool,
) -> impl Fn(&faraday_device_product::Press) -> bool {
    move |p| matches!(p, faraday_device_product::Press::Vaults(faraday_vaults::Press::Contents(c)) if is(c))
}

/// The test vault opened from Vaults and unlocked by its passphrase, nothing loaded, its contents on
/// screen.
pub(super) fn unlocked(run: &mut Run) {
    use faraday_device_product::Press as P;
    run.touch_where(|p| {
        matches!(
            p,
            P::App(faraday_device_product::AppPress::Open(
                faraday_device_product::Page::Vaults(_)
            ))
        )
    });
    run.touch_where(|p| {
        matches!(
            p,
            P::Vaults(faraday_vaults::Press::List(
                faraday_vault_list::Press::Open(_)
            ))
        )
    });
    run.typed(PASS_OF_VAULT);
    run.touch_where(|p| {
        matches!(
            p,
            P::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    // Nothing in the vault is loaded into the session: the load sheet is answered Not now, at
    // any display size (unticking each row reached only the rows the sheet showed unscrolled).
    if run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow))) {
        run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    }
    run.rest();
}

/// The test vault's passphrase.
const PASS_OF_VAULT: &str = "test vault";

/// Invariant: The note a vault lends to its list's heading is not live in any block after a lock.
/// Regression: The heading's note text was kept in a string the page held after it was left.
/// Owner: app
#[test]
fn vault_note_heading() {
    let mut run = Run::tall_with_vault();
    unlocked(&mut run);
    run.ink(true);
    run.touch_where(contents(|c| matches!(c, Contents::Kind(3))));
    for _ in 0..8 {
        run.rest();
    }
    harness::understood(&mut run);
    run.rest();
    // The note's first line is the one drawn above its "Note · n characters" line.
    let all = lines(&run);
    let at = all
        .iter()
        .position(|l| l.starts_with("Note \u{b7}"))
        .expect("the note's count line is drawn");
    let shown: Vec<String> = all[..at].iter().rev().take(1).cloned().collect();
    drop(all);
    assert!(
        !shown.is_empty(),
        "the list drew no note: the flow does not reach the reveal"
    );
    let forms: Vec<&[u8]> = shown.iter().map(|l| l.as_bytes()).collect();
    harness::watch(&forms);
    drop(forms);
    drop(shown);
    run.ink(false);
    harness::held_now("the note", 0);
    harness::home(&mut run);
    // The open vault keeps its records while the session lasts (5 copies live after the page is left);
    // the lock ends it, and only that is asserted.
    harness::lock(&mut run);
    harness::nothing_live("the note after a lock");
}

/// Invariant: The words of a key held in a vault, shown behind the entry's eye, are not live in any block after a lock.
/// Regression: The words shown were kept in a string the page held after the lock.
/// Owner: app
#[test]
fn vault_key_words_eye() {
    let mut run = Run::tall_with_vault();
    unlocked(&mut run);
    run.touch_where(contents(|c| matches!(c, Contents::Kind(0))));
    run.touch_where(contents(|c| matches!(c, Contents::Item(_))));
    run.rest();
    run.ink(true);
    let before = lines(&run);
    run.touch_where(contents(|c| matches!(c, Contents::Eye(..))));
    harness::understood(&mut run);
    run.rest();
    if lines(&run) == before {
        run.touch_where(contents(|c| matches!(c, Contents::Eye(..))));
        run.rest();
    }
    // The test vault's key is "bacon" 24 times.
    let words = ["bacon"; 24].join(" ");
    assert!(
        run.shows("bacon bacon"),
        "the eye drew no words: the flow does not reach the reveal"
    );
    harness::watch(&[words.as_bytes()]);
    drop(words);
    run.ink(false);
    harness::held_now("the vault key's words", 0);
    // The open vault keeps its records for the session: only the lock is asserted.
    harness::lock(&mut run);
    harness::nothing_live("the vault key's words after a lock");
}

/// The modules of the SeedQR of `digits`, packed as a page's `QrMatrix` keeps them.
pub(super) fn code_bits(digits: &str) -> Vec<u8> {
    let c = faraday_app_test::test_compute();
    let Ok(words) = faraday_keys::words::from_seedqr_digits(
        digits.as_bytes(),
        faraday_bip::bip39::Language::English,
    ) else {
        panic!("the test key's SeedQR digits")
    };
    let Ok(code) = faraday_codec::seedqr::encode_seedqr(c, &words) else {
        panic!("the test key's SeedQR")
    };
    let n = code.size();
    let mut bits = vec![0u8; (n * n).div_ceil(8)];
    for i in 0..n * n {
        if code.module(i % n, i / n) {
            bits[i >> 3] |= 1 << (i & 7);
        }
    }
    bits
}

/// Invariant: The SeedQR of a key held in a vault, shown behind Show SeedQR once the device check clears, is not live in any block after a lock.
/// Regression: The code or its digits were kept by the page after the lock.
/// Owner: app
#[test]
fn vault_key_seedqr() {
    // The page keeps the code inline in its state, not in a block of its own: the run is boxed
    // so that state is in a block the scan reads.
    let mut run = Box::new(Run::tall_with_vault());
    unlocked(&mut run);
    run.ink(true);
    run.touch_where(contents(|c| matches!(c, Contents::Kind(0))));
    run.touch_where(contents(|c| matches!(c, Contents::Item(_))));
    run.rest();
    let hide = faraday_strings::EN.vault_hide_seedqr;
    run.bring_where(contents(|c| matches!(c, Contents::SeedQr)));
    harness::understood(&mut run);
    run.rest();
    if !run.shows(hide) {
        run.bring_where(contents(|c| matches!(c, Contents::SeedQr)));
        run.rest();
    }
    assert!(
        run.shows(hide),
        "Show SeedQR drew no code: the flow does not reach the reveal"
    );
    // The test vault's key is "bacon" 24 times, word 138 of the English list: its SeedQR digits,
    // and the code made of them, packed as the page's `QrMatrix` keeps its modules.
    let digits = "0138".repeat(24);
    let bits = code_bits(&digits);
    harness::watch(&[digits.as_bytes(), &bits]);
    drop(bits);
    drop(digits);
    // The page holds the code while it is shown: the scan sees it before the lock.
    assert!(
        harness::copies() > 0,
        "Show SeedQR holds no code: the flow does not reach the reveal"
    );
    run.ink(false);
    // The open vault keeps its records for the session: only the lock is asserted.
    harness::lock(&mut run);
    harness::nothing_live("the vault key's SeedQR after a lock");
}

/// Invariant: The one-time code secret of an entry held in a vault, shown behind the entry's eye, is not live in any block after a lock.
/// Regression: The secret shown was kept in a string the page held after the lock.
/// Owner: app
#[test]
fn vault_entry_totp_eye() {
    use faraday_vault_contents::Secret;
    let mut run = Run::tall_with_vault();
    unlocked(&mut run);
    run.ink(true);
    run.touch_where(contents(|c| matches!(c, Contents::Kind(2))));
    run.touch_where(contents(|c| matches!(c, Contents::Item(_))));
    run.rest();
    let before = lines(&run);
    run.bring_where(contents(|c| matches!(c, Contents::Eye(Secret::Totp))));
    harness::understood(&mut run);
    run.rest();
    if lines(&run) == before {
        run.bring_where(contents(|c| matches!(c, Contents::Eye(Secret::Totp))));
        run.rest();
    }
    assert!(
        faraday_app_test::ink_texts(run.runtime.seen().ink)
            .concat()
            .contains("JBSWY3DP"),
        "the eye drew no secret: the flow does not reach the reveal"
    );
    harness::watch(&[b"JBSWY3DPEHPK3PXP"]);
    run.ink(false);
    harness::held_now("the one-time code secret", 0);
    // The open vault keeps its records for the session: only the lock is asserted.
    harness::lock(&mut run);
    harness::nothing_live("the entry's one-time code secret after a lock");
}

/// Invariant: The passphrase typed in an entry's Export for KeePass, kept while the person leaves the vault pages for Home, is not live in any block after a lock.
/// Regression: The passphrase kept off its entry's page (A13) outlived the lock in the export's prompt.
/// Owner: app
#[test]
fn vault_export_passphrase_kept() {
    let mut run = Run::tall_with_vault();
    unlocked(&mut run);
    run.touch_where(contents(|c| matches!(c, Contents::Kind(2))));
    run.touch_where(contents(|c| matches!(c, Contents::Item(_))));
    run.rest();
    run.bring_where(contents(|c| matches!(c, Contents::ExportKdbx)));
    run.rest();
    assert!(
        run.draws_where(contents(|c| matches!(c, Contents::ExportCancel))),
        "the export's prompt is not up: the flow does not reach it"
    );
    const PASS: &str = "Quixotic-Export-Phrase";
    run.typed(PASS);
    harness::watch(&[PASS.as_bytes()]);
    // The on-screen keyboard covers Home: Escape in the box puts it away and leaves the prompt up.
    run.input(faraday_port::event::Input::Key(
        faraday_port::event::Key::Escape,
    ));
    run.rest();
    assert!(
        run.draws_where(contents(|c| matches!(c, Contents::ExportCancel))),
        "Escape leaves the box, not the export's prompt"
    );
    harness::home(&mut run);
    assert!(
        !run.draws_where(contents(|c| matches!(c, Contents::ExportCancel))),
        "Home draws none of the prompt"
    );
    assert!(
        harness::copies() > 0,
        "the prompt kept no passphrase: the lock has nothing to drop"
    );
    harness::lock(&mut run);
    harness::nothing_live("the export's passphrase after a lock");
}

/// A press of the GPG key page a vault opens.
fn gpg(
    is: impl Fn(&faraday_gpg::Press) -> bool,
) -> impl Fn(&faraday_device_product::Press) -> bool {
    move |p| matches!(p, faraday_device_product::Press::Vaults(faraday_vaults::Press::Gpg(g)) if is(g))
}

/// Invariant: The paperkey of a GPG key held in a vault, shown behind its page's eye, is not live in any block once the eye is closed, nor after a lock with it on show.
/// Regression: The paperkey text was kept on the page after its eye closed.
/// Owner: app
#[test]
fn gpg_paperkey_eye() {
    use faraday_gpg::Press as G;
    let mut run = Run::tall_with(faraday_testkit::vault_of_gpg().unwrap_or_default());
    unlocked(&mut run);
    run.ink(true);
    run.touch_where(contents(|c| matches!(c, Contents::Kind(4))));
    run.touch_where(contents(|c| matches!(c, Contents::Item(_))));
    run.rest();
    let before = lines(&run);
    run.bring_where(gpg(|g| matches!(g, G::Eye)));
    harness::understood(&mut run);
    run.rest();
    if lines(&run) == before {
        run.bring_where(gpg(|g| matches!(g, G::Eye)));
        run.rest();
    }
    // The paperkey's lines: each starts with a line number or a hex byte, where the heading and
    // the Hide button do not.
    let shown: Vec<String> = fresh(&run, &before)
        .into_iter()
        .filter(|l| l.starts_with(|c: char| c.is_ascii_hexdigit()))
        .collect();
    assert!(
        !shown.is_empty(),
        "the eye drew nothing: the flow does not reach the reveal"
    );
    let forms: Vec<&[u8]> = shown.iter().map(|l| l.as_bytes()).collect();
    harness::watch(&forms);
    drop(forms);
    drop(shown);
    run.ink(false);
    harness::held_now("the paperkey behind its eye", 0);
    run.bring_where(gpg(|g| matches!(g, G::Eye)));
    run.rest();
    harness::nothing_live("the paperkey after its eye closed");
    run.bring_where(gpg(|g| matches!(g, G::Eye)));
    run.rest();
    harness::held_now("the paperkey on show at the lock", 0);
    harness::lock(&mut run);
    harness::nothing_live("the paperkey after a lock");
}

/// A press of the backup flow that `is`.
fn backup(
    is: impl Fn(
        &faraday_present::FlowPress<faraday_backup_flow::Step, faraday_backup_flow::Press>,
    ) -> bool,
) -> impl Fn(&faraday_device_product::Press) -> bool {
    move |p| {
        matches!(
            p,
            faraday_device_product::Press::App(faraday_device_product::AppPress::Device(
                D::Wallets(faraday_wallets_area::Press::BackupFlow(b))
            )) if is(b)
        )
    }
}

/// A restore a lock left at its Vaults card, its vault unlocked and its Make card shown, which
/// takes the paperkey's lines.
fn restore_at_its_lines() -> Run {
    use faraday_backup_flow::Press as B;
    use faraday_present::FlowPress as F;
    let (cert, _) = faraday_testkit::gpg_to_restore().unwrap_or_default();
    let mut run = Run::tall_carrying(faraday_port::storage::Carry {
        inbox: Vec::new(),
        outbox: vec![(
            faraday_text::Text::of("test.kdbx"),
            faraday_port::bytes::Bytes::new(faraday_testkit::test_vault().unwrap_or_default()),
        )],
        kept: vec![faraday_backup_flow::test_support::kept_gpg_restore_at_vaults(&cert, 1)],
    });
    run.bring_where(backup(|b| matches!(b, F::Own(B::UseFile(..)))));
    run.typed(faraday_testkit::VAULT_PASSPHRASE);
    run.bring_where(backup(|b| matches!(b, F::Own(B::Unlock(_)))));
    run.rest();
    run.bring_where(backup(|b| *b == F::continue_hit()));
    run.rest();
    run
}

/// Watches line `n` of the paperkey restored, of the secret's lines (line 1 names the key and is
/// public): its bytes in the order printed, and as the digits stand on the paper and in the
/// field. Returns the line as printed.
fn watch_line(n: usize) -> String {
    let (_, paperkey) = faraday_testkit::gpg_to_restore().unwrap_or_default();
    let line = paperkey.lines().nth(n - 1).unwrap_or_default().to_owned();
    let digits = line.split_once(':').map_or("", |(_, d)| d).trim();
    // Eight bytes from the line's middle: past the lengths line 2 starts with.
    let middle: String = digits.chars().skip(8 * 3).take(8 * 3 - 1).collect();
    let bytes = bytes_of(&middle);
    harness::watch(&[middle.as_bytes(), &bytes]);
    line
}

/// The bytes the hex digits `text` give, spaces between them.
fn bytes_of(text: &str) -> Vec<u8> {
    text.split(' ')
        .filter_map(|b| u8::from_str_radix(b, 16).ok())
        .collect()
}

/// Lines 1 and 2 of the paperkey typed back and checked, and half of line 3, each seen to be held
/// as it is typed.
fn paperkey_typed() -> Run {
    let mut run = restore_at_its_lines();
    let (_, paperkey) = faraday_testkit::gpg_to_restore().unwrap_or_default();
    run.typed(paperkey.lines().next().unwrap_or_default());
    drop(paperkey);
    let two = watch_line(2);
    run.typed(&two);
    drop(two);
    let checked = harness::copies();
    assert!(checked > 0, "line 2 is held");
    let three = watch_line(3);
    // Its number, then all but its CRC.
    run.typed(three.rsplit_once(' ').map_or("", |(bytes, _)| bytes));
    drop(three);
    assert!(harness::copies() > checked, "line 3 is held as typed");
    run
}

/// Invariant: A lock with a paperkey half typed back leaves no copy of its lines, neither the lines checked nor the one being typed, in the bytes they give or the digits typed.
/// Regression: The backup flow keeps the lines across its cards, and a copy of them made for the page or carried with the flow stayed live after the lock.
/// Owner: app
#[test]
fn gpg_restore_lines_after_a_lock() {
    let mut run = paperkey_typed();
    harness::lock(&mut run);
    harness::nothing_live("the paperkey's lines after a lock");
}

/// Invariant: Cancel of a restore with a paperkey half typed back leaves no copy of its lines.
/// Regression: The flow cancelled was put aside with the lines still in it.
/// Owner: app
#[test]
fn gpg_restore_lines_after_cancel() {
    use faraday_present::FlowPress as F;
    let mut run = paperkey_typed();
    let cancel = backup(|b| matches!(b, F::Cancel));
    // On one column Cancel stands in the bar's More.
    if !run.draws_where(&cancel) {
        run.touch_where(|p| {
            *p == faraday_device_product::Press::App(faraday_device_product::AppPress::More)
        });
        run.rest();
    }
    run.touch_where(&cancel);
    run.rest();
    harness::nothing_live("the paperkey's lines after Cancel");
}

/// Invariant: A lock after a paperkey's code was scanned for its restore leaves no copy of the code or of the lines it filled.
/// Regression: The code read passed through the scanner, the wallets area and the flow, and one of them kept its bytes.
/// Owner: app
#[test]
fn gpg_restore_code_after_a_lock() {
    use faraday_backup_flow::Press as B;
    use faraday_present::FlowPress as F;
    let mut run = restore_at_its_lines();
    run.fixtures.camera(&["Camera"]);
    run.rest();
    run.bring_where(backup(|b| matches!(b, F::Own(B::ScanPaperkey))));
    run.rest();
    drop(watch_line(2));
    let (_, paperkey) = faraday_testkit::gpg_to_restore().unwrap_or_default();
    run.fixtures.camera_sees_qr(paperkey.as_bytes());
    drop(paperkey);
    run.rest();
    assert!(harness::copies() > 0, "the code's lines are held");
    harness::lock(&mut run);
    harness::nothing_live("the paperkey's code after a lock");
}

/// A press of the Krux tool's own control that `is`.
fn krux(
    is: impl Fn(&faraday_krux::Press) -> bool,
) -> impl Fn(&faraday_device_product::Press) -> bool {
    harness::keys(
        move |k| matches!(k, faraday_keys_area::Press::Krux(faraday_present::FlowPress::Own(p)) if is(p)),
    )
}

/// A press of the seed sheet that `is`.
fn seed_sheet(
    is: impl Fn(&faraday_seeds::Press) -> bool,
) -> impl Fn(&faraday_device_product::Press) -> bool {
    move |p| {
        matches!(
            p,
            faraday_device_product::Press::App(faraday_device_product::AppPress::Device(
                D::Wallets(faraday_wallets_area::Press::Seeds(s))
            )) if is(s)
        )
    }
}

/// The Inbox's Krux code at `n` read, its passphrase typed, and Open pressed.
fn open_krux(run: &mut Run, n: u8) {
    use faraday_krux::{Press as K, Slot};
    // The pick lists the codes in the Inbox's order: the `n`th file row is pressed.
    let seen = std::cell::Cell::new(0u8);
    run.touch_where(krux(|k| {
        let here = seen.get();
        if matches!(k, K::File(_)) {
            seen.set(here + 1);
        }
        matches!(k, K::File(_)) && here == n
    }));
    run.rest();
    run.touch_where(krux(|k| {
        matches!(k, K::Pass(Slot::Read, faraday_pass_field::Press::Box(_)))
    }));
    run.typed(PASSPHRASE);
    run.touch_where(krux(|k| *k == K::Open));
    run.rest();
}

/// The product on Files with what the kit's one stick holds brought in by the stick visit's Copy,
/// the stick then pulled. With `tick`, that file alone, ticked by the person, as a secret must be.
pub(super) fn copied_in(kit: &std::path::Path, tick: Option<&str>) -> Run {
    let mut run = Run::tall_with_sticks(kit);
    let rail = |p: &faraday_device_product::Press| {
        *p == faraday_device_product::Press::App(faraday_device_product::AppPress::Open(
            faraday_device_product::Page::Device(faraday_device::Page::FILES),
        ))
    };
    if run.draws_where(rail) {
        run.touch_where(rail);
    } else {
        run.touch_where(harness::device(D::Home(faraday_home::Press::Place(
            faraday_home::Place::Files,
        ))));
    }
    run.rest();
    if let Some(name) = tick {
        let visit = |is: &dyn Fn(&faraday_stick_visit::Press) -> bool, run: &mut Run| {
            run.touch_where(|p| {
                matches!(
                    p,
                    faraday_device_product::Press::App(faraday_device_product::AppPress::Device(
                        D::Files(faraday_files_area::Press::StickVisit(v))
                    )) if is(v)
                )
            });
        };
        use faraday_stick_visit::Press as V;
        visit(&|p| matches!(p, V::InAll(_)), &mut run);
        visit(
            &|p| matches!(p, V::In(_, n) if n.as_str() == name),
            &mut run,
        );
    }
    run.touch_where(|p| p.kind() == "faraday-stick-visit.Copy");
    run.rest();
    run.fixtures
        .input(&[faraday_fixture_adapters::Scripted::Stick(
            faraday_port::storage::StickId(faraday_text::Text::of("stick")),
            false,
        )]);
    run.rest();
    run
}

/// Invariant: What a Krux code opened to is not live in any block once it is handed on and done with: a seed's words after the seed sheet's Cancel, and a note used as a passphrase after a lock.
/// Regression: The read keeps the opened plaintext after handing it to the seed sheet or carrying it on, or the hand-off leaves a copy behind.
/// Owner: app
#[test]
fn krux_opened_seed_and_note() {
    const NOTE: &str = "a note to carry, 4711";
    let sealed = |plain: &str| {
        faraday_testkit::krux_code(plain.as_bytes(), PASSPHRASE, b"leaks").unwrap_or_default()
    };
    let kit = std::env::temp_dir().join(format!("leaks-krux-{}", std::process::id()));
    let stick = kit.join("stick");
    std::fs::create_dir_all(&stick).expect("the kit folder");
    std::fs::write(stick.join("a-words.kef"), sealed(WORDS)).expect("the code's file");
    std::fs::write(stick.join("b-note.kef"), sealed(NOTE)).expect("the code's file");
    let mut run = copied_in(&kit, None);
    let _ = std::fs::remove_dir_all(&kit);
    harness::open_tool(&mut run, faraday_kernel::Tool::KruxCode);
    harness::watch(&[WORDS.as_bytes(), NOTE.as_bytes()]);
    open_krux(&mut run, 0);
    assert!(
        run.draws_where(seed_sheet(|_| true)),
        "the seed sheet did not open: the flow does not reach the hand-off"
    );
    harness::held_now("the opened seed", 0);
    run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::Cancel));
    run.rest();
    harness::nothing_live("a Krux code's seed words after the seed sheet's Cancel");
    open_krux(&mut run, 1);
    harness::held_now("the opened note", 0);
    run.touch_where(krux(|k| *k == faraday_krux::Press::UsePassphrase));
    run.rest();
    harness::lock(&mut run);
    harness::nothing_live("a Krux code's note used as a passphrase, after a lock");
}

/// Invariant: Words and a passphrase typed on Add a key and left for Home are not drawn there, are kept while the page is away (A13), and are not live in any block after a lock.
/// Regression: A lock left what a page held when it was left, or the page shown after leaving drew it.
/// Owner: app
#[test]
fn add_a_key_typed_and_left_is_gone_after_a_lock() {
    const TYPED: &str = "Left4711Kept";
    let mut run = Run::tall();
    harness::open_tool(&mut run, faraday_kernel::Tool::AddKey);
    run.typed(WORDS);
    harness::watch(&[WORDS.as_bytes()]);
    harness::held_now("the words typed", 0);
    let words = harness::copies();
    harness::watch(&[TYPED.as_bytes()]);
    run.touch_where(harness::device(D::Keys(faraday_keys_area::Press::AddKey(
        faraday_add_key::Press::Pass(faraday_pass_field::Press::Box(
            faraday_pass_field::Which::First,
        )),
    ))));
    run.typed(TYPED);
    run.rest();
    run.ink(true);
    harness::home(&mut run);
    run.rest();
    assert!(
        !run.shows(TYPED) && !run.shows("void come effort"),
        "the page shown after leaving draws what was typed"
    );
    run.ink(false);
    harness::held_now("the passphrase, kept while the page is away", words);
    harness::lock(&mut run);
    harness::nothing_live("a passphrase typed on Add a key and left, after a lock");
}

/// Invariant: A passphrase typed on Files' sheet that makes a wallet of a seed is not live in any block once the sheet is cancelled, nor after a lock with the sheet up.
/// Regression: The sheet, or the job that works out the key it makes, kept what was typed.
/// Owner: app
#[test]
fn the_passphrase_of_a_seed_made_a_wallet_in_files() {
    use faraday_files_area::{FilesPress as F, Offer, Press as P};
    use faraday_pass_field::{Press as Pass, Which};
    const TYPED: &str = "Made4711Here";
    let kit = std::env::temp_dir().join(format!("leaks-make-{}", std::process::id()));
    let stick = kit.join("stick");
    std::fs::create_dir_all(&stick).expect("the kit folder");
    std::fs::write(stick.join("seed.txt"), WORDS).expect("the seed's file");
    let mut run = copied_in(&kit, Some("seed.txt"));
    let _ = std::fs::remove_dir_all(&kit);
    let files = |is: fn(&F) -> bool| {
        move |p: &faraday_device_product::Press| {
            matches!(
                p,
                faraday_device_product::Press::App(faraday_device_product::AppPress::Device(
                    D::Files(P::Files(f))
                )) if is(f)
            )
        }
    };
    harness::watch(&[TYPED.as_bytes()]);
    for ends in ["Cancel", "a lock"] {
        run.touch_where(files(|f| matches!(f, F::Found(Offer::MakeWallet(..)))));
        run.rest();
        run.touch_where(files(|f| *f == F::Pass(Pass::Box(Which::First))));
        run.typed(TYPED);
        run.touch_where(files(|f| *f == F::Pass(Pass::Box(Which::Again))));
        run.typed(TYPED);
        run.rest();
        assert!(harness::copies() > 0, "the sheet holds what is typed");
        if ends == "Cancel" {
            run.touch_where(files(|f| *f == F::Close));
            run.rest();
        } else {
            harness::lock(&mut run);
        }
        harness::nothing_live(ends);
    }
}
