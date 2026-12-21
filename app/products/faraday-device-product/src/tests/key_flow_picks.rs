//! The key flows ask which key (or wallet, or file) with the pick: Child keys, Convert, Vanity,
//! Silent payments, Krux codes, Sign a message, Make a new wallet and Decode. The rows stand in
//! the session pane where the flow's pair stands and in the step's card, before its blocks, on a
//! window with no pane; a press on a row moves the flow on and Back comes back to the pick.
//! Driven by drawn presses alone.

use faraday_bip85::Press as B85;
use faraday_convert::Press as Conv;
use faraday_decode::DecodePress;
use faraday_krux::{Press as KruxP, Source};
use faraday_messages::SignPress as S;
use faraday_present::FlowPress as F;
use faraday_present::Pressed as _;
use faraday_silent::Press as Sil;
use faraday_vanity::Press as Van;

use super::decode_ways::{FINISHED, with_inbox};
use faraday_port::event::{Input, Key};

use super::{
    KeysPress, ORDINARY, ORDINARY_TOO, Run, go_to, key_typed_on, keys_press, open_keys_page,
    sign_press, vanity_press, vanity_searched_on, with_typed_at,
};
use crate::{AppPress, Press};

const WIDE: (u16, u16, u16) = (1600, 1100, 160);
/// The wide window the session pane tests of Sign use.
const WIDE_SIGN: (u16, u16, u16) = (1366, 768, 96);
const NARROW: (u16, u16, u16) = (480, 640, 286);

/// Two ordinary keys loaded, on a window of `size`.
fn with_two_keys(size: (u16, u16, u16)) -> Run {
    key_typed_on(with_typed_at(size, ORDINARY), ORDINARY_TOO)
}

/// Where each control whose press `is` stands: its corner.
fn spots(run: &Run, is: impl Fn(&Press) -> bool) -> Vec<(i32, i32)> {
    run.runtime
        .hits()
        .iter()
        .filter(|h| is(&h.press))
        .map(|h| (h.rect.x, h.rect.y))
        .collect()
}

/// What is drawn that takes a press, for a failure to say.
fn drawn(run: &Run) -> Vec<&'static str> {
    run.runtime.hits().iter().map(|h| h.press.kind()).collect()
}

/// The bar's Back, the flow's own or the app's.
fn back(run: &mut Run) {
    run.touch_where(|p| p.kind() == "faraday-present.Back" || *p == Press::App(AppPress::Back));
    run.rest();
}

/// What one flow's pick is: its rows, a control that stands in the card beside them where it
/// has one, and the press that moves it on.
struct Pick {
    row: fn(&Press) -> bool,
    beside: Option<fn(&Press) -> bool>,
}

/// The pick drawn on `run`: `rows` rows, in the pane at the card's left on a wide window and
/// before the card's own control on a narrow one; pressing the first moves the flow on (no row
/// is left), and Back brings the rows back.
fn stands_and_moves_on(
    mut run: Run,
    (w, h, _): (u16, u16, u16),
    pick: &Pick,
    rows: usize,
    name: &str,
) {
    let at = spots(&run, pick.row);
    assert_eq!(at.len(), rows, "{name} {w}x{h}: the pick's rows");
    if let Some(beside) = pick.beside {
        let card = spots(&run, beside);
        let card = card
            .first()
            .unwrap_or_else(|| panic!("{name} {w}x{h}: the card's control"));
        if w > 1000 {
            assert!(
                at[0].0 < card.0,
                "{name}: the pick stands in the pane at the card's left"
            );
        } else {
            assert!(
                at[0].1 < card.1,
                "{name}: the pick stands before the card's own control"
            );
        }
    } else if w > 1000 {
        assert!(
            at[0].0 < i32::from(w) / 3,
            "{name}: the pick stands in the pane at the left"
        );
    }
    run.touch_where(pick.row);
    run.rest();
    assert!(
        spots(&run, pick.row).is_empty(),
        "{name} {w}x{h}: the step moved on"
    );
    back(&mut run);
    assert_eq!(
        spots(&run, pick.row).len(),
        rows,
        "{name} {w}x{h}: Back lands on the pick"
    );
}

fn bip85_row(p: &Press) -> bool {
    keys_press(|k| matches!(k, KeysPress::Bip85(F::Own(B85::Pick(_)))))(p)
}

fn bip85_beside(p: &Press) -> bool {
    keys_press(|k| matches!(k, KeysPress::Bip85(F::Own(B85::AddKey))))(p)
}

/// Invariant: Child keys' Key step draws each loaded key as a pick row, in the session pane at the card's left on a wide window and before the card's Add a key on the small panel; pressing a key goes on to Application and Back comes back to the keys.
/// Regression: The Key step lists the keys in its own card on every window, so the pane's pick and the card's differ, or Back from Application does not land on the keys.
/// Owner: app
#[test]
fn child_keys_picks_its_key_in_the_pane_or_the_card() {
    for size in [WIDE, NARROW] {
        let mut run = with_two_keys(size);
        open_keys_page(&mut run, faraday_kernel::Tool::Bip85);
        let pick = Pick {
            row: bip85_row,
            beside: Some(bip85_beside),
        };
        stands_and_moves_on(run, size, &pick, 2, "Child keys");
    }
}

fn convert_row(p: &Press) -> bool {
    keys_press(|k| matches!(k, KeysPress::Convert(F::Own(Conv::Key(_)))))(p)
}

fn convert_beside(p: &Press) -> bool {
    keys_press(|k| {
        matches!(
            k,
            KeysPress::Convert(F::Own(Conv::Ways(faraday_ways_in::Press::AddAKey)))
        )
    })(p)
}

/// Invariant: Convert's From step draws each loaded key as a pick row, in the session pane at the card's left on a wide window and before the card's ways in on the small panel; pressing a key goes on to To and Back comes back to the keys.
/// Regression: From lists the keys in its own card on every window, or a press on a key leaves From where it was.
/// Owner: app
#[test]
fn convert_picks_its_key_in_the_pane_or_the_card() {
    for size in [WIDE, NARROW] {
        let mut run = with_two_keys(size);
        open_keys_page(&mut run, faraday_kernel::Tool::Convert);
        let pick = Pick {
            row: convert_row,
            beside: Some(convert_beside),
        };
        stands_and_moves_on(run, size, &pick, 2, "Convert");
    }
}

fn vanity_row(p: &Press) -> bool {
    keys_press(|k| matches!(k, KeysPress::Vanity(F::Own(Van::Key(_)))))(p)
}

fn vanity_beside(p: &Press) -> bool {
    keys_press(|k| matches!(k, KeysPress::Vanity(F::Own(Van::AddKey))))(p)
}

/// Invariant: Vanity's Key step draws each loaded key as a pick row, in the session pane at the card's left on a wide window and before the card's Add a key on the small panel; pressing a key goes on and Back comes back to the keys.
/// Regression: The Key step lists the keys in its own card on every window, or a press on a key does not choose it.
/// Owner: app
#[test]
fn vanity_picks_its_key_in_the_pane_or_the_card() {
    for size in [WIDE, NARROW] {
        let mut run = with_two_keys(size);
        open_keys_page(&mut run, faraday_kernel::Tool::Vanity);
        let pick = Pick {
            row: vanity_row,
            beside: Some(vanity_beside),
        };
        stands_and_moves_on(run, size, &pick, 2, "Vanity");
    }
}

fn silent_row(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::Silent(F::Own(Sil::Key(_)))
        )))
    )
}

/// Invariant: Silent payments' Key step draws each loaded key as a pick row, in the session pane on a wide window and in the step's card on the small panel; pressing a key goes on and Back comes back to the keys.
/// Regression: The Key step lists the keys in its own card on every window, or Back from the address does not land on the keys.
/// Owner: app
#[test]
fn silent_payments_picks_its_key_in_the_pane_or_the_card() {
    for size in [WIDE, NARROW] {
        let mut run = with_two_keys(size);
        open_keys_page(&mut run, faraday_kernel::Tool::Silent);
        let pick = Pick {
            row: silent_row,
            beside: None,
        };
        stands_and_moves_on(run, size, &pick, 2, "Silent payments");
    }
}

fn krux_key_row(p: &Press) -> bool {
    keys_press(|k| matches!(k, KeysPress::Krux(F::Own(KruxP::Source(Source::Key(..))))))(p)
}

fn krux_type_it(p: &Press) -> bool {
    keys_press(|k| matches!(k, KeysPress::Krux(F::Own(KruxP::Source(Source::Typed)))))(p)
}

fn krux_file_row(p: &Press) -> bool {
    keys_press(|k| matches!(k, KeysPress::Krux(F::Own(KruxP::File(_)))))(p)
}

/// Krux codes on its Contents step.
fn krux_contents(run: &mut Run) {
    open_keys_page(run, faraday_kernel::Tool::KruxCode);
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
}

/// Invariant: Krux codes' Contents step draws each loaded key as a pick row, in the session pane at the card's left on a wide window and before the card's Type it on the small panel; pressing a key chooses it and Back from the next step comes back to the keys.
/// Regression: Contents lists the keys as buttons in its own card on every window, so the pane's pick and the card's differ.
/// Owner: app
#[test]
fn krux_picks_the_key_of_a_code_in_the_pane_or_the_card() {
    for size in [WIDE, NARROW] {
        let mut run = with_two_keys(size);
        krux_contents(&mut run);
        let at = spots(&run, krux_key_row);
        // The small panel may hold the second row below its edge.
        let rows = at.len();
        assert!(
            rows == 2 || (size.0 < 1000 && rows == 1),
            "{size:?}: the keys' rows"
        );
        let card = spots(&run, krux_type_it);
        assert_eq!(card.len(), 1, "{size:?}: Type it stands in the card");
        if size.0 > 1000 {
            assert!(
                at[0].0 < card[0].0,
                "the pick stands in the pane at the card's left"
            );
        } else {
            assert!(
                at[0].1 < card[0].1,
                "the pick stands before the card's Type it"
            );
        }
        // A key's words go on to the next step; Back lands on the pick again.
        run.touch_where(krux_key_row);
        run.rest();
        run.touch_where(|p| p.kind() == "faraday-present.Forward");
        run.rest();
        assert!(
            spots(&run, krux_key_row).is_empty(),
            "{size:?}: the step moved on from {:?}",
            drawn(&run)
        );
        back(&mut run);
        // The step starts at its top again: the small panel holds as many of the keys as it did
        // when the step was first opened, or more.
        assert!(
            spots(&run, krux_key_row).len() >= rows,
            "{size:?}: Back lands on the keys"
        );
    }
}

/// Invariant: Krux codes' Contents step draws a key with no 12 or 24 English words as a row that takes no press and says why, beside the words key's row that does.
/// Regression: The key with no words is a button whose press fails after it, or is left out with no word of why.
/// Owner: app
#[test]
fn krux_says_why_a_key_with_no_words_is_not_picked() {
    let mut run = with_typed_at(WIDE, ORDINARY);
    super::vaults_marks::xprv_typed_on(&mut run);
    krux_contents(&mut run);
    assert_eq!(
        spots(&run, krux_key_row).len(),
        1,
        "only the words key takes a press"
    );
    run.watch_text();
    let why = faraday_strings::EN.kef_tool_not_this_key;
    assert!(run.texts().iter().any(|t| t == why), "{:?}", run.texts());
}

/// Invariant: Krux codes' Read step draws a held file that may be a code as a pick row, in the session pane on a wide window and in the card on the small panel, and a press on it reads it.
/// Regression: Read lists Files' codes in its own card on every window.
/// Owner: app
#[test]
fn krux_picks_the_file_of_a_code_in_the_pane_or_the_card() {
    for size in [WIDE, NARROW] {
        let code = faraday_testkit::krux_code(b"a note", "krux test", b"id").expect("a code");
        let (mut run, _kit) = super::krux_reads::at_krux_on("picks", &[("code.kef", code)], size);
        assert_eq!(
            spots(&run, krux_file_row).len(),
            1,
            "{size:?}: the file's row among {:?}",
            drawn(&run)
        );
        if size.0 > 1000 {
            let at = spots(&run, krux_file_row);
            assert!(
                at[0].0 < i32::from(size.0) / 3,
                "the file stands in the pane at the left"
            );
        }
        run.touch_where(krux_file_row);
        run.rest();
        assert!(
            spots(&run, krux_file_row).is_empty(),
            "{size:?}: the file was read"
        );
    }
}

fn sign_row(p: &Press) -> bool {
    sign_press(|s| matches!(s, F::Own(S::Wallet(_))))(p)
}

/// Invariant: Sign a message's Address step draws each wallet it can list as a pick row, in the session pane on a wide window and in the card on the small panel; pressing the wallet goes on to Message with the wallet's address in the summary, and Back comes back to the wallets.
/// Regression: The Address card lists the wallets as its own rows on every window.
/// Owner: app
#[test]
fn sign_a_message_picks_its_wallet_in_the_pane_or_the_card() {
    for size in [WIDE_SIGN, NARROW] {
        let mut run = vanity_searched_on(with_typed_at(size, ORDINARY), 'q');
        // The page's text is read after its last frame: the ink is kept from here on.
        run.watch_text();
        run.touch(&vanity_press(Van::Use));
        run.rest();
        go_to(
            &mut run,
            faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
            faraday_home::Place::Tools,
        );
        let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
            faraday_tools_area::Press::Catalog(faraday_kernel::Tool::SignMessage),
        )));
        run.touch(&tile);
        run.rest();
        let at = spots(&run, sign_row);
        assert_eq!(at.len(), 1, "{size:?}: the wallet's row");
        if size.0 > 1000 {
            assert!(
                at[0].0 < i32::from(size.0) / 3,
                "the pick stands in the pane at the left"
            );
        }
        run.touch_where(sign_row);
        run.rest();
        assert!(
            spots(&run, sign_row).is_empty(),
            "{size:?}: the step moved on"
        );
        if size.0 > 1000 {
            run.watch_text();
            assert!(
                run.texts().iter().any(|t| t.contains("bc1q")),
                "{size:?}: the summary names the wallet's address"
            );
        }
        back(&mut run);
        assert_eq!(
            spots(&run, sign_row).len(),
            1,
            "{size:?}: Back lands on the wallets"
        );
    }
}

/// A tool opened through Tools' search, which both windows draw.
fn open_by_search(run: &mut Run, words: &str, tool: faraday_kernel::Tool) {
    go_to(
        run,
        faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
        faraday_home::Place::Tools,
    );
    for c in words.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Session(faraday_present::SessionPress::Search(
            faraday_present::SearchPress::Tool(tool),
        )),
    )));
    run.scroll_to(&tile);
    run.touch(&tile);
    run.rest();
}

fn decode_row(p: &Press) -> bool {
    super::decode_ways::is_file(p)
}

fn decode_beside(p: &Press) -> bool {
    *p == super::decode_ways::decode(DecodePress::Scan)
}

/// Invariant: Decode's Transaction step draws each held transaction as a pick row, in the session pane at the card's left on a wide window and before the card's Scan on the small panel; pressing one decodes it and Back comes back to the files.
/// Regression: The Transaction card lists the held files as its own rows on every window.
/// Owner: app
#[test]
fn decode_picks_its_transaction_in_the_pane_or_the_card() {
    for size in [WIDE, NARROW] {
        let mut run = with_inbox(size, &[("pay.tx", FINISHED)]);
        open_by_search(&mut run, "decode", faraday_kernel::Tool::Decode);
        let pick = Pick {
            row: decode_row,
            beside: Some(decode_beside),
        };
        stands_and_moves_on(run, size, &pick, 1, "Decode");
    }
}

fn create_row(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::Create(F::Own(faraday_create::Press::SlotHere(..)))
        )))
    )
}

fn create_beside(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::Create(F::Own(faraday_create::Press::KeyOnCard(_)))
        )))
    )
}

/// Make a new wallet on its Keys step, a single key's slot, with two keys loaded.
fn create_keys(size: (u16, u16, u16)) -> Run {
    use faraday_create::{NewKind, Press as C};
    let mut run = with_two_keys(size);
    run.touch(&Press::App(AppPress::Open(crate::Page::Device(
        faraday_device::Page::Home,
    ))));
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    for press in [
        C::Vault(faraday_present::vault_first::VaultPress::No),
        C::Kind(NewKind::NativeSegwit.index()),
        C::Backup(faraday_forms::Form::Words.code()),
    ] {
        run.rest();
        let press = super::create_press(press);
        run.scroll_to(&press);
        run.touch(&press);
    }
    run.rest();
    run
}

/// Invariant: Make a new wallet's Keys step draws each held key as a pick row for the slot, in the session pane at the card's left on a wide window and before the card's New key on the small panel; pressing a key fills the slot.
/// Regression: The Keys card lists the held keys as its own rows on every window.
/// Owner: app
#[test]
fn make_a_new_wallet_picks_its_keys_in_the_pane_or_the_card() {
    for size in [WIDE, NARROW] {
        let mut run = create_keys(size);
        let at = spots(&run, create_row);
        assert_eq!(at.len(), 2, "{size:?}: the held keys' rows");
        let card = spots(&run, create_beside);
        if let Some(card) = card.first() {
            if size.0 > 1000 {
                assert!(
                    at[0].0 < card.0,
                    "the pick stands in the pane at the card's left"
                );
            } else {
                assert!(
                    at[0].1 < card.1,
                    "the pick stands before the card's own control"
                );
            }
        }
        // Continue is refused until the slot holds a key, and goes on once it does.
        let forward = |p: &Press| p.kind() == "faraday-present.Forward";
        run.touch_where(forward);
        run.rest();
        assert_eq!(
            spots(&run, create_row).len(),
            2,
            "{size:?}: Continue with no key chosen stays"
        );
        run.touch_where(create_row);
        run.rest();
        run.touch_where(forward);
        run.rest();
        assert!(
            spots(&run, create_row).is_empty(),
            "{size:?}: with the key chosen Continue goes on"
        );
    }
}
