//! An entry's one-time code on its page: what is shown and when, the badges, and that no code or
//! QR of a secret outlives its page.

use faraday_app_test::{TestView, counted, forget_counts, seen, test_compute};
use faraday_crypto::work::Work;
use faraday_kernel::reveal::Answer;
use faraday_kernel::{AtLock, Ctx, FactsChanged, Feature, Notice};
use faraday_keys::job::StretchJob;
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_organisms::content::Block;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::msg::Secret;
use crate::tests::{Shelf, file};
use crate::{Msg, Out, Press, State, VaultContents};

/// The RFC 6238 SHA-1 secret ("12345678901234567890"), Base32.
const SHA1: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

/// A vault holding a code entry, an HOTP entry and a Steam entry, each by place.
struct Rig {
    view: TestView,
    id: VaultId,
    code: usize,
    hotp: usize,
    steam: usize,
}

fn rig() -> Rig {
    let mut store = OpenVaults::default();
    let stretched = StretchJob::open(file().clone(), SecretText::of("abc")).run(test_compute());
    let Ok((id, _)) = store.adopt(stretched) else {
        panic!("the vault file opens")
    };
    let mut put = |title: &str, totp: String| {
        store
            .insert(
                id,
                Record::new(kind::ENTRY)
                    .with(field::TITLE, title.as_bytes())
                    .with(field::TOTP, totp.as_bytes()),
            )
            .unwrap_or(usize::MAX)
    };
    let code = put("Code", SHA1.to_owned());
    let hotp = put("Hotp", format!("otpauth://hotp/A?secret={SHA1}&counter=1"));
    let steam = put(
        "Steam",
        format!("otpauth://totp/A?secret={SHA1}&encoder=steam"),
    );
    Rig {
        view: TestView::device()
            .with_selftest_passed()
            .with_vaults(Box::new(Shelf(store, Some(id)))),
        id,
        code,
        hotp,
        steam,
    }
}

/// The view's context with the clock checked and reading `at` (Unix seconds), or not checked.
fn cx_at(r: &Rig, at: Option<u64>) -> Ctx<'_> {
    let mut cx = r.view.ctx();
    if let Some(t) = at {
        cx.view.clock.set = true;
        cx.view.clock.unix_secs = 1_790_000_000;
        cx.view.clock.offset_secs = i64::try_from(t).unwrap_or(0) - 1_790_000_000;
    } else {
        cx.view.clock.set = false;
    }
    cx
}

fn press(r: &Rig, state: &mut State, p: Press, at: Option<u64>) -> Vec<Out> {
    let cx = cx_at(r, at);
    seen(VaultContents::update(state, Msg::Press(p), &cx)).outs
}

fn tick(r: &Rig, state: &mut State, at: Option<u64>) {
    let cx = cx_at(r, at);
    let _ = seen(VaultContents::notice(
        state,
        &Notice::Facts(FactsChanged::Time),
        &cx,
    ));
}

/// The page of entry `i`, the clock at `at`.
fn on_page(r: &Rig, i: usize, at: Option<u64>) -> State {
    let mut state = State::new();
    let cx = cx_at(r, at);
    let _ = seen(VaultContents::update(
        &mut state,
        Msg::Open(r.id, Text::of("a.kdbx")),
        &cx,
    ));
    let _ = press(r, &mut state, Press::Kind(2), at);
    let _ = press(r, &mut state, Press::Item(i), at);
    state
}

/// The code drawn on the page, as a secret fact, spaces taken out.
fn code_drawn(r: &Rig, state: &State) -> Option<String> {
    r.view.showing(|view, show| {
        let model = <VaultContents as faraday_present::Present>::present(state, view, show);
        model.0.0.iter().find_map(|b| match b {
            Block::Fact { label, value, .. }
                if value.is_secret() && label.as_str() == show.strings().vault_code =>
            {
                Some(value.as_str().replace(' ', ""))
            }
            _ => None,
        })
    })
}

/// Whether the page offers `press`.
fn offers(r: &Rig, state: &State, press: &Press) -> bool {
    let h = crate::tests::seen_as(&r.view, state);
    h.contains(&(press.clone(), false))
}

/// Whether the page says the code has `left` seconds.
fn says_left(r: &Rig, state: &State, left: u32) -> bool {
    r.view.showing(|view, show| {
        let model = <VaultContents as faraday_present::Present>::present(state, view, show);
        model.0.0.iter().any(|b| {
            matches!(b, Block::Heading(t) if t.as_str().split(' ').any(|w| w == left.to_string()))
        })
    })
}

fn totp_work() -> usize {
    counted().iter().filter(|w| **w == Work::TotpCode).count()
}

/// Presses the eye of `which` and answers its gate as the device check does.
fn eye(r: &Rig, state: &mut State, which: Secret, at: Option<u64>) -> Vec<Out> {
    let cx = cx_at(r, at);
    let mut outs = Vec::new();
    for out in press(r, state, Press::Eye(which), at) {
        if let Out::Reveal(gate) = out {
            outs.extend(
                seen(VaultContents::update(
                    state,
                    Msg::Answered(Answer::cleared(gate)),
                    &cx,
                ))
                .outs,
            );
        }
    }
    outs
}

/// Invariant: an entry's page shows the RFC 6238 code of its secret at the checked clock, made once for each period (one HMAC counted), and with no checked clock it works out none and leads to Set the time.
/// Regression: codes were once worked out at a fixed time with no clock and shown as if right, and drawing worked a code out each frame.
/// Owner: app
#[test]
fn an_entry_shows_its_code_once_for_each_period_and_none_without_a_checked_clock() {
    let r = rig();
    forget_counts();
    let state = on_page(&r, r.code, Some(59));
    assert_eq!(code_drawn(&r, &state).as_deref(), Some("287082"));
    assert_eq!(totp_work(), 1);
    // The clock's second moves on inside the period: the same code, the seconds left follow it,
    // no more work.
    let mut state = on_page(&r, r.code, Some(31));
    assert!(says_left(&r, &state, 29));
    tick(&r, &mut state, Some(32));
    assert!(says_left(&r, &state, 28));
    assert_eq!(code_drawn(&r, &state).as_deref(), Some("287082"));
    assert_eq!(totp_work(), 2);
    // The period turned: the code of RFC 4226's table for SHA-1 at 1111111109.
    tick(&r, &mut state, Some(1_111_111_109));
    assert_eq!(code_drawn(&r, &state).as_deref(), Some("081804"));
    assert_eq!(totp_work(), 3);
    // No checked clock: no code is worked out; the row leads to Set the time.
    forget_counts();
    let state = on_page(&r, r.code, None);
    assert_eq!(code_drawn(&r, &state), None);
    assert_eq!(totp_work(), 0);
    assert!(offers(&r, &state, &Press::SetTime));
}

/// Invariant: an HOTP entry and an unreadable secret (a Steam URI) show no code on their page, whatever the clock says, and offer no Show as QR.
/// Regression: a Steam URI was read as an ordinary secret and showed a code Steam refuses.
/// Owner: app
#[test]
fn hotp_and_unreadable_entries_never_show_a_code() {
    let r = rig();
    forget_counts();
    let qr = Press::Eye(Secret::TotpQr);
    for i in [r.hotp, r.steam] {
        let state = on_page(&r, i, Some(59));
        assert_eq!(code_drawn(&r, &state), None);
        assert!(!offers(&r, &state, &qr));
    }
    assert_eq!(totp_work(), 0);
    assert!(offers(&r, &on_page(&r, r.code, Some(59)), &qr));
}

/// Invariant: a held code is gone when the page is hidden (and stays off at the clock's second until a press), when the item is left, when the page is left, when something is put over the item and at a lock.
/// Regression: a code of a TOTP secret stayed in the page's state after its page was left or the device locked.
/// Owner: app
#[test]
fn a_held_code_is_wiped_when_hidden_left_or_locked() {
    let r = rig();
    let at = Some(59);
    let mut state = on_page(&r, r.code, at);
    assert!(state.holds_a_secret());
    // The idle warning: it goes; the clock's second does not bring the code back; a press does.
    let cx = cx_at(&r, at);
    let _ = seen(VaultContents::notice(&mut state, &Notice::Hide, &cx));
    assert!(!state.holds_a_secret() && !state.holds().typed);
    tick(&r, &mut state, at);
    assert!(!state.holds_a_secret());
    let _ = press(&r, &mut state, Press::Search, at);
    assert_eq!(code_drawn(&r, &state).as_deref(), Some("287082"));
    // Something put over the item.
    state.set_aside(true);
    let cx = cx_at(&r, at);
    let _ = seen(VaultContents::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Time),
        &cx,
    ));
    assert!(!state.holds_a_secret());
    state.set_aside(false);
    // Back to the list and the page left.
    let _ = press(&r, &mut state, Press::Item(r.code), at);
    assert!(state.holds_a_secret());
    let _ = press(&r, &mut state, Press::ItemBack, at);
    assert!(!state.holds_a_secret());
    let _ = press(&r, &mut state, Press::Item(r.code), at);
    let _ = press(&r, &mut state, Press::Back, at);
    assert!(!state.holds_a_secret());
    // A lock.
    let mut state = on_page(&r, r.code, at);
    assert!(state.holds_a_secret());
    state.at_lock();
    assert!(!state.holds_a_secret() && !state.holds().typed);
}

/// Invariant: Show as QR waits for the device check like an eye, then hands the entry's TOTP secret up to the code sheet (titled with the entry, never drawn in the page) for a secret that reads as TOTP only, and the page keeps no copy of it.
/// Regression: The secret's QR code was drawn in the page itself, without the sheet's Secret mark, or came up without the device check or for an HOTP entry that has no secret to show.
/// Owner: app
#[test]
fn show_as_qr_waits_for_the_device_check_and_hands_the_secret_to_the_code_sheet() {
    let r = rig();
    let at = Some(59);
    let mut state = on_page(&r, r.code, at);
    let outs = press(&r, &mut state, Press::Eye(Secret::TotpQr), at);
    assert!(matches!(outs.as_slice(), [Out::Reveal(_)]));
    let outs = eye(&r, &mut state, Secret::TotpQr, at);
    let [Out::Code(title, text)] = outs.as_slice() else {
        panic!("the cleared press hands one secret up: {}", outs.len())
    };
    assert!(title.as_str().contains("Code"));
    assert_eq!(text.as_str(), SHA1);
    assert!(!state.secrets.any());
    // An HOTP entry: pressed anyway, nothing is made.
    let mut state = on_page(&r, r.hotp, at);
    assert!(eye(&r, &mut state, Secret::TotpQr, at).is_empty());
}
