//! One-time codes through the vault composite: the codes screen reads the open vaults, a row
//! opens its entry, Add an entry is the contents page's form, and a lock leaves no code.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_crypto::Zeroizing;
use faraday_kernel::{AtLock, Ctx, Feature, FileId};
use faraday_keys::job::StretchJob;
use faraday_keys::vault::SEAL_RANDOM_LEN;
use faraday_keys::vault::VaultId;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::records::{field, kind};
use faraday_vault::{Cost, Record};

use crate::{Msg, State, Vaults};

/// The RFC 6238 SHA-1 secret, Base32.
const SHA1: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

fn drive(state: &mut State, msg: Msg, cx: &Ctx<'_>) {
    let mut queue = std::collections::VecDeque::from([msg]);
    while let Some(m) = queue.pop_front() {
        let fx = seen(Vaults::update(state, m, cx));
        queue.extend(fx.thens);
    }
}

fn totp(p: faraday_totp::Press) -> Msg {
    Msg::Totp(faraday_totp::Msg::Press(p))
}

fn contents(p: faraday_vault_contents::Press) -> Msg {
    Msg::Contents(faraday_vault_contents::Msg::Press(p))
}

/// The context with the clock checked and reading 59 s.
fn cx_at(view: &TestView) -> Ctx<'_> {
    let mut cx = view.ctx();
    cx.view.clock.set = true;
    cx.view.clock.unix_secs = 1_790_000_000;
    cx.view.clock.offset_secs = 59 - 1_790_000_000;
    cx
}

fn made_file() -> Vec<u8> {
    StretchJob::make(
        [7; 16],
        Text::of("t"),
        Cost {
            memory_kib: 64 * 1024,
            passes: 3,
            lanes: faraday_vault::file::LANES,
        },
        SecretText::of("abc"),
        Zeroizing::new([9; SEAL_RANDOM_LEN]),
        None,
    )
    .run(test_compute())
    .into_made()
    .unwrap_or_default()
}

/// A composite with one vault open holding the entry "Mail" with a TOTP secret, and its place.
fn opened(cx: &Ctx<'_>) -> (State, VaultId, usize) {
    let mut carried = faraday_kernel::Carried::empty();
    let mut state = Vaults::start(&mut carried, cx).0;
    let opened = faraday_vault_unlock::Opened {
        stretched: StretchJob::open(made_file(), SecretText::of("abc")).run(test_compute()),
        file: FileId::minted(1),
        name: Text::of("a.kdbx"),
        key_file: None,
    };
    drive(&mut state, Msg::Opened(Box::new(opened)), cx);
    let id = state.open.each()[0].id;
    let at = state.open.store.insert(
        id,
        Record::new(kind::ENTRY)
            .with(field::TITLE, b"Mail")
            .with(field::TOTP, SHA1.as_bytes()),
    );
    drive(
        &mut state,
        Msg::Contents(faraday_vault_contents::Msg::Refresh),
        cx,
    );
    (state, id, at.unwrap_or(usize::MAX))
}

/// Opens the codes screen and answers its gate as the device check does when nothing is held.
fn codes(state: &mut State, cx: &Ctx<'_>) {
    drive(state, Msg::Codes, cx);
    if let Some(gate) = state.totp.asked() {
        drive(state, Msg::Totp(faraday_totp::Msg::Cleared(gate)), cx);
    }
}

/// Invariant: the codes screen, which the runtime updates over the composite's own state, shows the code of each open vault's entry only once the device check cleared it, a row opens its entry on its own page, and Opening Codes leaves the contents page so that nothing is held under it.
/// Regression: the composite dropped the codes screen's messages and gave it the runtime's empty reader, so it showed no vault open and no code, and a row opened nothing.
/// Owner: app
#[test]
fn the_codes_screen_reads_the_open_vaults_and_opens_its_rows() {
    let view = TestView::device().with_selftest_passed();
    let cx = cx_at(&view);
    let (mut state, _, _) = opened(&cx);
    // Asked, not cleared: no code yet.
    drive(&mut state, Msg::Codes, &cx);
    assert!(state.totp.is_up() && !state.totp.holds_a_code());
    let Some(gate) = state.totp.asked() else {
        panic!("the show asked the device check")
    };
    drive(&mut state, Msg::Totp(faraday_totp::Msg::Cleared(gate)), &cx);
    assert!(state.totp.holds_a_code());
    assert!(view.showing(|v, s| matches!(
        <Vaults as faraday_present::Present>::present(&state, v, s),
        crate::Model::Codes(_)
    )));
    // Its row opens the entry in its vault, on its own page, and the codes screen is left.
    drive(&mut state, totp(faraday_totp::Press::Row(0)), &cx);
    assert!(!state.totp.is_up() && !state.totp.holds_a_code());
    assert!(state.contents.holds_a_secret());
    // Opening Codes again leaves the entry's page: nothing is held under it, and back from Codes
    // there is no page with a code row missing.
    codes(&mut state, &cx);
    assert!(!state.contents.holds_a_secret() && !state.contents.is_up());
    drive(&mut state, totp(faraday_totp::Press::Back), &cx);
    assert!(!state.totp.is_up() && !state.contents.is_up());
}

/// Invariant: Add an entry on the codes screen opens the contents page's entry form, saves through it as part 3's edit (one change counted), and shows the codes screen again after a Save or a Cancel.
/// Regression: Add an entry left the person on the entries list instead of the codes screen they came from.
/// Owner: app
#[test]
fn add_an_entry_from_the_codes_screen_returns_to_it_after_save_or_cancel() {
    let view = TestView::device().with_selftest_passed();
    let cx = cx_at(&view);
    let (mut state, id, _) = opened(&cx);
    codes(&mut state, &cx);
    drive(&mut state, totp(faraday_totp::Press::Add), &cx);
    assert!(!state.totp.is_up() && state.contents.form_is_up());
    let key = faraday_vault_contents::Msg::Key(faraday_port::event::Key::Char('N'));
    drive(&mut state, Msg::Contents(key), &cx);
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::FormSave),
        &cx,
    );
    assert!(!state.contents.form_is_up() && state.totp.is_up());
    assert_eq!(state.open.each()[0].changes, 1);
    assert_eq!(state.open.store.records(id).of(kind::ENTRY).count(), 2);
    // Cancel returns too.
    drive(&mut state, totp(faraday_totp::Press::Add), &cx);
    assert!(state.contents.form_is_up() && !state.totp.is_up());
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::FormCancel),
        &cx,
    );
    assert!(!state.contents.form_is_up() && state.totp.is_up());
    // An ordinary Add on the contents page is not the codes screen's.
    drive(&mut state, totp(faraday_totp::Press::Back), &cx);
    assert!(!state.open.from_codes);
}

/// Invariant: a lock leaves no code, neither on the codes screen nor on an entry's page, each tested while it holds one.
/// Regression: a code shown on either page survived the composite's lock because a child's state was left out of it.
/// Owner: app
#[test]
fn a_lock_leaves_no_code_on_the_codes_screen_or_the_entrys_page() {
    let view = TestView::device().with_selftest_passed();
    let cx = cx_at(&view);
    let (mut state, _, _) = opened(&cx);
    codes(&mut state, &cx);
    assert!(state.totp.holds_a_code());
    state.at_lock();
    assert!(!state.totp.holds_a_code());
    let (mut state, _, _) = opened(&cx);
    codes(&mut state, &cx);
    drive(&mut state, totp(faraday_totp::Press::Row(0)), &cx);
    assert!(state.contents.holds_a_secret());
    state.at_lock();
    assert!(!state.contents.holds_a_secret());
}
