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

/// The contents page's kind of entries.
const ENTRIES: usize = 2;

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
        sha: None,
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
    for gate in drive_asks(state, Msg::Codes, cx) {
        drive(state, Msg::Cleared(gate), cx);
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
    let asks = drive_asks(&mut state, Msg::Codes, &cx);
    assert!(state.totp.is_up() && !state.totp.holds_a_code());
    let [gate] = asks.as_slice() else {
        panic!("the show asked the device check")
    };
    // The composite routes the device check's answer to the screen's reveal part.
    drive(&mut state, Msg::Cleared(*gate), &cx);
    assert!(state.totp.holds_a_code());
    assert!(view.showing(|v, s| matches!(
        <Vaults as faraday_present::Present>::present(&state, v, s),
        crate::Model::Codes(_)
    )));
    // Its row opens the entry in its vault, on its own page, and the codes screen is left.
    drive(&mut state, totp(faraday_totp::Press::Row(0)), &cx);
    assert!(!state.totp.is_up() && !state.totp.holds_a_code());
    assert!(state.contents.holds_a_secret());
    // Opening Codes again covers the entry's page: nothing is held under it.
    codes(&mut state, &cx);
    assert!(!state.contents.holds_a_secret() && state.contents.is_up());
}

/// Invariant: Back from the codes screen shows the page seen before as it was seen: an entry's page with its code, with no press needed, and an entry form half typed.
/// Regression: opening Codes left the contents page, so Back landed on the vault list and the typed form was gone.
/// Owner: app
#[test]
fn back_from_the_codes_screen_returns_to_the_page_seen_before() {
    let view = TestView::device().with_selftest_passed();
    let cx = cx_at(&view);
    let (mut state, _, at) = opened(&cx);
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::Kind(ENTRIES)),
        &cx,
    );
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::Item(at)),
        &cx,
    );
    assert!(state.contents.holds_a_secret());
    codes(&mut state, &cx);
    assert!(!state.contents.holds_a_secret());
    // A second passes under the codes screen: the covered page makes no code.
    let notice = faraday_kernel::Notice::Facts(faraday_kernel::FactsChanged::Time);
    let _ = seen(Vaults::notice(&mut state, &notice, &cx));
    assert!(!state.contents.holds_a_secret());
    drive(&mut state, totp(faraday_totp::Press::Back), &cx);
    assert!(!state.totp.is_up() && state.contents.is_up());
    assert!(state.contents.holds_a_secret());
    // The same with an entry form half typed on the entries list.
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::ItemBack),
        &cx,
    );
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::Add),
        &cx,
    );
    assert!(state.contents.form_is_up());
    let key = faraday_vault_contents::Msg::Key(faraday_port::event::Key::Char('N'));
    drive(&mut state, Msg::Contents(key), &cx);
    codes(&mut state, &cx);
    assert!(state.contents.form_is_up() && !state.open.from_codes);
    drive(&mut state, totp(faraday_totp::Press::Back), &cx);
    assert!(state.contents.is_up() && state.contents.form_is_up());
}

/// Invariant: the entries list's and an entry's TOTP codes buttons open the codes screen through the same device check as the frame's way in, and Back returns to the page they were pressed on.
/// Regression: the vault pages had no way to the codes screen.
/// Owner: app
#[test]
fn the_codes_buttons_of_the_vault_pages_open_the_gated_codes_screen() {
    let view = TestView::device().with_selftest_passed();
    let cx = cx_at(&view);
    let (mut state, _, at) = opened(&cx);
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::Kind(ENTRIES)),
        &cx,
    );
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::OpenCodes),
        &cx,
    );
    assert!(state.totp.is_up() && !state.totp.holds_a_code() && state.totp.asked());
    drive(&mut state, totp(faraday_totp::Press::Back), &cx);
    assert!(!state.totp.is_up() && state.contents.is_up());
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::Item(at)),
        &cx,
    );
    let asks = drive_asks(
        &mut state,
        contents(faraday_vault_contents::Press::OpenCodes),
        &cx,
    );
    let [gate] = asks.as_slice() else {
        panic!("the button's Show asked the device check")
    };
    assert!(!state.totp.holds_a_code());
    drive(&mut state, Msg::Cleared(*gate), &cx);
    assert!(state.totp.holds_a_code());
    drive(&mut state, totp(faraday_totp::Press::Back), &cx);
    assert!(state.contents.holds_a_secret());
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
    // Escape from the form an Add an entry opened returns to the codes screen as well.
    drive(&mut state, totp(faraday_totp::Press::Add), &cx);
    assert!(state.open.from_codes);
    drive(
        &mut state,
        Msg::Contents(faraday_vault_contents::Msg::Key(
            faraday_port::event::Key::Escape,
        )),
        &cx,
    );
    assert!(!state.contents.form_is_up() && state.totp.is_up() && !state.open.from_codes);
}

/// Invariant: the codes screen's Add flag lives only as long as its form, so an edit after the form was given up some other way stays on the contents page.
/// Regression: the flag outlived a form ended by another entry picked, and a later save threw the person onto the codes screen.
/// Owner: app
#[test]
fn the_codes_screens_add_does_not_outlive_its_form() {
    let view = TestView::device().with_selftest_passed();
    let cx = cx_at(&view);
    let (mut state, _, at) = opened(&cx);
    codes(&mut state, &cx);
    drive(&mut state, totp(faraday_totp::Press::Add), &cx);
    assert!(state.open.from_codes);
    // Another entry picked beside the form ends it.
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::Item(at)),
        &cx,
    );
    assert!(!state.contents.form_is_up() && !state.open.from_codes);
    // An ordinary Add, saved, stays on the contents page.
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::ItemBack),
        &cx,
    );
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::Add),
        &cx,
    );
    let key = faraday_vault_contents::Msg::Key(faraday_port::event::Key::Char('N'));
    drive(&mut state, Msg::Contents(key), &cx);
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::FormSave),
        &cx,
    );
    assert!(!state.contents.form_is_up() && !state.totp.is_up() && state.contents.is_up());
    assert_eq!(state.open.each()[0].changes, 1);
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

/// Invariant: an Add an entry the contents page refuses (a stick in the way) leaves the person on the codes screen, with the page under it as it was.
/// Regression: Add an entry took the codes screen down and reset the page before the refusal, leaving the person on the Entries list.
/// Owner: app
#[test]
fn a_refused_add_an_entry_leaves_the_codes_screen_up() {
    let view = TestView::device().with_selftest_passed().with_sticks(vec![
        faraday_port::storage::StickInfo {
            id: faraday_port::storage::StickId(Text::of("s")),
            label: Text::of("s"),
            boot: false,
            serial: None,
            files: Vec::new(),
            vaults: Vec::new(),
            make: Default::default(),
        },
    ]);
    let cx = cx_at(&view);
    let (mut state, _, at) = opened(&cx);
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::Kind(ENTRIES)),
        &cx,
    );
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::Item(at)),
        &cx,
    );
    codes(&mut state, &cx);
    drive(&mut state, totp(faraday_totp::Press::Add), &cx);
    assert!(state.totp.is_up() && state.totp.holds_a_code());
    assert!(!state.contents.form_is_up() && !state.open.from_codes);
    drive(&mut state, totp(faraday_totp::Press::Back), &cx);
    assert!(state.contents.holds_a_secret());
}

/// Drives `msg` as `drive` does and returns the device check's asks that went up.
fn drive_asks(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Vec<faraday_kernel::Gate> {
    let mut asks = Vec::new();
    let mut queue = std::collections::VecDeque::from([msg]);
    while let Some(m) = queue.pop_front() {
        let fx = seen(Vaults::update(state, m, cx));
        for out in fx.outs {
            if let faraday_kernel::Top::Reveal(g) = out {
                asks.push(g);
            }
        }
        queue.extend(fx.thens);
    }
    asks
}

/// Whether answering this gate hands a secret up to the code sheet (`Top::SecretCode`).
fn cleared_sends_a_code(state: &mut State, gate: faraday_kernel::Gate, cx: &Ctx<'_>) -> bool {
    let mut sent = false;
    let mut queue = std::collections::VecDeque::from([Msg::Cleared(gate)]);
    while let Some(m) = queue.pop_front() {
        let fx = seen(Vaults::update(state, m, cx));
        sent |= fx
            .outs
            .iter()
            .any(|o| matches!(o, faraday_kernel::Top::SecretCode(..)));
        queue.extend(fx.thens);
    }
    sent
}

/// Invariant: the contents page's eye and the codes screen's Show each ask the device check with a gate of the composite's own, though both count their own from 1, and an answer reaches only the child that asked, once; a gate nobody asked shows nothing.
/// Regression: the composite dropped both asks, so no eye, QR or code showed; passing a child's gate straight up would let totp's answer show the contents page's secret.
/// Owner: app
#[test]
fn the_device_check_answers_the_child_that_asked_and_no_other() {
    let view = TestView::device().with_selftest_passed();
    let cx = cx_at(&view);
    let (mut state, _, at) = opened(&cx);
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::Kind(ENTRIES)),
        &cx,
    );
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::Item(at)),
        &cx,
    );
    let eye = || {
        contents(faraday_vault_contents::Press::Eye(
            faraday_vault_contents::Secret::TotpQr,
        ))
    };
    let asked = drive_asks(&mut state, eye(), &cx);
    assert_eq!(asked.len(), 1);
    // A gate nobody asked shows nothing; the answer hands the secret to the code sheet, once.
    assert!(!cleared_sends_a_code(
        &mut state,
        faraday_kernel::Gate::app(99),
        &cx
    ));
    assert!(cleared_sends_a_code(&mut state, asked[0], &cx));
    assert!(!cleared_sends_a_code(&mut state, asked[0], &cx));
    // Both children now count a gate 1 and 2 of their own: the codes screen's answer is its own.
    let again = drive_asks(&mut state, eye(), &cx);
    let other = drive_asks(&mut state, Msg::Codes, &cx);
    assert_eq!((again.len(), other.len()), (1, 1));
    assert_ne!(again[0], other[0]);
    drive(&mut state, Msg::Cleared(other[0]), &cx);
    assert!(state.totp.holds_a_code());
    drive(&mut state, totp(faraday_totp::Press::Back), &cx);
}

/// Invariant: the codes screen answered by the device check with no checked clock asks for Set the time, which goes up out of the vault area.
/// Regression: Set the time from the codes screen was dropped, so a person with no checked clock saw no code and had no way to set it.
/// Owner: app
#[test]
fn the_codes_screen_without_a_checked_clock_asks_for_set_the_time() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let (mut state, _, _) = opened(&cx);
    let asked = drive_asks(&mut state, Msg::Codes, &cx);
    assert_eq!(asked.len(), 1);
    let fx = seen(Vaults::update(&mut state, Msg::Cleared(asked[0]), &cx));
    assert!(
        fx.outs
            .iter()
            .any(|o| matches!(o, faraday_kernel::Top::SetTime))
    );
}

/// Invariant: both children waiting on the same inner gate number, an answer to the codes screen's gate never shows the entry page's QR, and the entry page's own answer does.
/// Regression: a child's gate passed straight up, or an answer given to both children, let a stale codes answer show the entry's QR.
/// Owner: app
#[test]
fn a_stale_answer_to_the_codes_screen_shows_nothing_on_the_entry_page() {
    let view = TestView::device().with_selftest_passed();
    let cx = cx_at(&view);
    let (mut state, _, at) = opened(&cx);
    // The codes screen asks (its gate 1) and is left with the ask unanswered.
    let codes_ask = drive_asks(&mut state, Msg::Codes, &cx);
    assert_eq!(codes_ask.len(), 1);
    drive(&mut state, totp(faraday_totp::Press::Back), &cx);
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::Kind(ENTRIES)),
        &cx,
    );
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::Item(at)),
        &cx,
    );
    let eye = contents(faraday_vault_contents::Press::Eye(
        faraday_vault_contents::Secret::TotpQr,
    ));
    let entry_ask = drive_asks(&mut state, eye, &cx);
    assert_eq!(entry_ask.len(), 1);
    assert_ne!(codes_ask[0], entry_ask[0]);
    assert!(!cleared_sends_a_code(&mut state, codes_ask[0], &cx));
    assert!(cleared_sends_a_code(&mut state, entry_ask[0], &cx));
}

/// An entry's page with the eye of its TOTP secret pressed: the gate asked, and the state.
fn eye_pressed(cx: &Ctx<'_>) -> (State, faraday_kernel::Gate) {
    let (mut state, _, at) = opened(cx);
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::Kind(ENTRIES)),
        cx,
    );
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::Item(at)),
        cx,
    );
    let eye = contents(faraday_vault_contents::Press::Eye(
        faraday_vault_contents::Secret::Totp,
    ));
    let asked = drive_asks(&mut state, eye, cx);
    assert_eq!(asked.len(), 1);
    (state, asked[0])
}

/// Invariant: A notice that the vault pages were left takes a shown secret out of the vault owner's state, with no press on the page.
/// Regression: Leaving the vault pages for Home kept the words of an eye in the owner's state while Home was up.
/// Owner: app
#[test]
fn leaving_the_vault_pages_takes_the_shown_secret_out_of_the_state() {
    let view = TestView::device().with_selftest_passed();
    let cx = cx_at(&view);
    let (mut state, gate) = eye_pressed(&cx);
    drive(&mut state, Msg::Cleared(gate), &cx);
    assert!(state.contents.holds_a_secret());
    let _ = seen(Vaults::notice(
        &mut state,
        &faraday_kernel::Notice::Left,
        &cx,
    ));
    assert!(!state.contents.holds_a_secret());
}

/// Invariant: An answer of the device check that comes after the vault pages were left shows nothing.
/// Regression: The vault owner kept the gate of an ask across leaving, so a late answer showed a secret on a page the person had left.
/// Owner: app
#[test]
fn an_answer_after_leaving_the_vault_pages_shows_nothing() {
    let view = TestView::device().with_selftest_passed();
    let cx = cx_at(&view);
    let (mut state, gate) = eye_pressed(&cx);
    let _ = seen(Vaults::notice(
        &mut state,
        &faraday_kernel::Notice::Left,
        &cx,
    ));
    drive(&mut state, Msg::Cleared(gate), &cx);
    assert!(!state.contents.holds_a_secret());
}

/// The camera asks the vault owner made while `msg` and what it queued ran: each ticket and what
/// it asked for.
fn camera_asks(
    state: &mut State,
    msg: Msg,
    cx: &Ctx<'_>,
) -> Vec<(faraday_kernel::Ticket, faraday_kernel::ScanFor)> {
    let mut asks = Vec::new();
    let mut queue = std::collections::VecDeque::from([msg]);
    while let Some(m) = queue.pop_front() {
        let fx = seen(Vaults::update(state, m, cx));
        for out in fx.outs {
            if let faraday_kernel::Top::ScanAsked(t, scan) = out {
                asks.push((t, scan));
            }
        }
        queue.extend(fx.thens);
    }
    asks
}

/// A TOTP setup code as a service's QR holds it.
const SETUP: &str =
    "otpauth://totp/Example:ann%40example.com?secret=JBSWY3DPEHPK3PXP&issuer=Example";

/// Invariant: Scan a setup code on the codes screen asks the camera for a setup code, and the one code it reads opens the new entry's form filled (the title and username its label names, the code in the TOTP field), which shows the codes screen again with the new row once it is saved; the answer is taken once, and a code that is no setup code opens nothing.
/// Regression: The codes screen had no Scan a setup code (the vault owner asked the camera for no setup code), or the code read went to the GPG page that asks for a paperkey.
/// Owner: app
#[test]
fn a_setup_code_scanned_from_the_codes_screen_fills_the_new_entrys_form() {
    let view = TestView::device().with_selftest_passed();
    let cx = cx_at(&view);
    let (mut state, id, _) = opened(&cx);
    codes(&mut state, &cx);
    let asks = camera_asks(&mut state, totp(faraday_totp::Press::Scan), &cx);
    let [(ticket, faraday_kernel::ScanFor::Entries)] = asks.as_slice() else {
        panic!("one camera ask for a setup code: {}", asks.len())
    };
    let ticket = *ticket;
    // Words are no setup code: nothing opens, and the ask is spent.
    drive(
        &mut state,
        Msg::Scanned(ticket, SecretText::of("seven words")),
        &cx,
    );
    assert!(state.totp.is_up() && !state.contents.form_is_up());
    // A second ask, answered with a setup code.
    let asks = camera_asks(&mut state, totp(faraday_totp::Press::Scan), &cx);
    let ticket = asks[0].0;
    drive(&mut state, Msg::Scanned(ticket, SecretText::of(SETUP)), &cx);
    assert!(!state.totp.is_up() && state.contents.form_is_up() && state.open.from_codes);
    // The answer is taken once.
    drive(&mut state, Msg::Scanned(ticket, SecretText::of(SETUP)), &cx);
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::FormSave),
        &cx,
    );
    assert!(state.totp.is_up() && !state.contents.form_is_up());
    let records = state.open.store.records(id);
    assert_eq!(records.of(kind::ENTRY).count(), 2);
    let Some((at, made)) = records
        .of(kind::ENTRY)
        .find(|(_, r)| r.public_text(field::TITLE) == Some("Example"))
    else {
        panic!("the scanned entry is saved")
    };
    assert_eq!(made.public_text(field::USERNAME), Some("ann@example.com"));
    // The secret in it reads as a TOTP secret of the label's account.
    let why = faraday_keys::session::Reveal::VaultEntry(faraday_keys::session::Part::Totp);
    let read = state.open.store.totp(id, at, Some(59), why);
    assert_eq!(
        read.and_then(|t| t.account).as_deref(),
        Some("ann@example.com")
    );
}

/// Invariant: Several entries in one code read at the codes screen's Scan a setup code are all added to the vault last shown, and the codes screen stays.
/// Regression: The scan took the code as one it was asked for, added nothing and said nothing (main's `vault_scanned_entry`).
/// Owner: app
#[test]
fn entries_read_at_the_codes_screen_are_added() {
    let view = TestView::device().with_selftest_passed();
    let cx = cx_at(&view);
    let (mut state, id, _) = opened(&cx);
    codes(&mut state, &cx);
    let asks = camera_asks(&mut state, totp(faraday_totp::Press::Scan), &cx);
    let two = "Title: Bank\nUsername: ann\n\nTitle: Shop\nUsername: ben\n";
    drive(
        &mut state,
        Msg::Scanned(asks[0].0, SecretText::of(two)),
        &cx,
    );
    let records = state.open.store.records(id);
    let titles: Vec<_> = records
        .of(kind::ENTRY)
        .filter_map(|(_, r)| r.public_text(field::TITLE))
        .collect();
    assert_eq!(titles, ["Mail", "Bank", "Shop"]);
    assert!(state.totp.is_up() && !state.contents.form_is_up());
}

/// Invariant: A setup code that answers an ask another Scan a setup code has since replaced opens nothing: the codes screen stays as it was and no form opens.
/// Regression: A replaced ask's ticket still answered later, opening a filled form over a page that no longer waited for it.
/// Owner: app
#[test]
fn a_setup_code_that_arrives_after_the_ask_was_dropped_opens_nothing() {
    let view = TestView::device().with_selftest_passed();
    let cx = cx_at(&view);
    let (mut state, _, _) = opened(&cx);
    codes(&mut state, &cx);
    let asks = camera_asks(&mut state, totp(faraday_totp::Press::Scan), &cx);
    let ticket = asks[0].0;
    // Another ask replaces the first: the first's answer is stale.
    let _ = camera_asks(&mut state, totp(faraday_totp::Press::Scan), &cx);
    drive(&mut state, Msg::Scanned(ticket, SecretText::of(SETUP)), &cx);
    assert!(state.totp.is_up() && !state.contents.form_is_up());
}

/// Invariant: A setup code read while a stick is attached opens no form and adds no entry: the codes screen stays up, as Add an entry does with a stick in the way.
/// Regression: A setup code scanned with a stick attached was added to a vault form, where a key's secret is typed only with every stick out (main 31147119b).
/// Owner: app
#[test]
fn a_setup_code_read_with_a_stick_attached_opens_no_form() {
    let view = TestView::device().with_selftest_passed();
    let cx = cx_at(&view);
    let (mut state, id, _) = opened(&cx);
    codes(&mut state, &cx);
    let entries = state.open.store.records(id).of(kind::ENTRY).count();
    let asks = camera_asks(&mut state, totp(faraday_totp::Press::Scan), &cx);
    let ticket = asks[0].0;
    // A stick comes while the camera reads.
    let stick = TestView::device().with_selftest_passed().with_sticks(vec![
        faraday_port::storage::StickInfo {
            id: faraday_port::storage::StickId(Text::of("s")),
            label: Text::of("s"),
            boot: false,
            serial: None,
            files: Vec::new(),
            vaults: Vec::new(),
            make: Default::default(),
        },
    ]);
    let cx = cx_at(&stick);
    drive(&mut state, Msg::Scanned(ticket, SecretText::of(SETUP)), &cx);
    assert!(state.totp.is_up() && !state.contents.form_is_up());
    drive(
        &mut state,
        contents(faraday_vault_contents::Press::FormSave),
        &cx,
    );
    assert_eq!(
        state.open.store.records(id).of(kind::ENTRY).count(),
        entries
    );
}

/// Invariant: A Tools tile of the vault pages pressed with a vault open shows the codes screen or the vault's contents at once, and pressed with none open waits and shows it once a vault is unlocked.
/// Regression: The Tools tiles for TOTP codes, GPG keys and the KeePass export were not routed, so none opened, and `main`'s tile that leads into unlocking a vault and comes back had no counterpart.
/// Owner: app
#[test]
fn a_tools_tile_of_the_vault_pages_opens_now_or_once_a_vault_is_open() {
    let view = TestView::device().with_selftest_passed();
    let cx = cx_at(&view);
    let (mut state, _, _) = opened(&cx);
    drive(&mut state, Msg::Tool(faraday_kernel::Tool::Codes), &cx);
    assert!(
        state.totp.is_up(),
        "the codes screen opens with a vault open"
    );
    drive(
        &mut state,
        Msg::Tool(faraday_kernel::Tool::KeepassExport),
        &cx,
    );
    assert!(state.contents.is_up(), "the contents open on the entries");

    let mut state = Vaults::start(&mut faraday_kernel::Carried::empty(), &cx).0;
    drive(&mut state, Msg::Tool(faraday_kernel::Tool::Codes), &cx);
    assert!(!state.totp.is_up(), "no vault open: the list stays");
    let opened = faraday_vault_unlock::Opened {
        stretched: StretchJob::open(made_file(), SecretText::of("abc")).run(test_compute()),
        file: FileId::minted(1),
        name: Text::of("a.kdbx"),
        key_file: None,
        sha: None,
    };
    drive(&mut state, Msg::Opened(Box::new(opened)), &cx);
    assert!(state.totp.is_up(), "the unlock ends on the codes screen");
}
