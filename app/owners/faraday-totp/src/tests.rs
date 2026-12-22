//! One-time codes: what is worked out and when, the badges, and what the screen holds.

use std::sync::OnceLock;

use faraday_app_test::{TestView, seen, test_compute};
use faraday_crypto::Zeroizing;
use faraday_kernel::reveal::Answer;
use faraday_kernel::{AtLock, Ctx, Edits, Feature, Notice, route, vaults};
use faraday_keys::job::StretchJob;
use faraday_keys::vault::{OpenVaults, SEAL_RANDOM_LEN, VaultId};
use faraday_organisms::content::Block;
use faraday_present::Present;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::records::{field, kind};
use faraday_vault::{Cost, Record};

use crate::state::Code;
use crate::{Msg, Out, Press, State, Totp};

/// The RFC 6238 secrets, Base32 without padding: 20, 32 and 64 bytes of "1234567890".
const SHA1: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";
const SHA256: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZA";
const SHA512: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNA";

fn file() -> &'static Vec<u8> {
    static FILE: OnceLock<Vec<u8>> = OnceLock::new();
    FILE.get_or_init(|| {
        StretchJob::make(
            [7; 16],
            Text::of("t"),
            // The least a vault may cost: these tests are of the codes, not of the stretch.
            Cost {
                memory_kib: *faraday_vault::kdbx::MEMORY_KIB.start(),
                passes: 1,
                lanes: 1,
            },
            SecretText::of("abc"),
            Zeroizing::new([9; SEAL_RANDOM_LEN]),
            None,
        )
        .run(test_compute())
        .into_made()
        .unwrap_or_default()
    })
}

struct Shelf(OpenVaults);

impl vaults::Read for Shelf {
    fn open(&self) -> &OpenVaults {
        &self.0
    }
    fn current(&self) -> Option<VaultId> {
        None
    }
    fn edits(&self) -> Edits {
        Edits::NONE
    }
}

struct Held {
    view: TestView,
    /// The first vault.
    id: VaultId,
    /// Every vault, in the order they opened.
    ids: Vec<VaultId>,
}

fn uri(kind: &str, secret: &str, rest: &str) -> String {
    format!("otpauth://{kind}/Acct?secret={secret}{rest}")
}

/// A vault holding these entries (title, TOTP field), and a note and a plain entry beside them.
fn open_vault(store: &mut OpenVaults, entries: &[(&str, String)]) -> VaultId {
    let stretched = StretchJob::open(file().clone(), SecretText::of("abc")).run(test_compute());
    let Ok((id, _)) = store.adopt(stretched) else {
        panic!("the vault file opens")
    };
    store.insert(
        id,
        Record::new(kind::ENTRY)
            .with(field::TITLE, b"Plain")
            .with(field::PASSWORD, b"hunter2"),
    );
    store.insert(id, Record::new(kind::NOTE).with(field::NOTE, b"a note"));
    for (title, totp) in entries {
        store.insert(
            id,
            Record::new(kind::ENTRY)
                .with(field::TITLE, title.as_bytes())
                .with(field::USERNAME, b"ann")
                .with(field::TOTP, totp.as_bytes()),
        );
    }
    id
}

/// These vaults open, one for each list of entries.
fn held_each(vaults: &[&[(&str, String)]]) -> Held {
    let mut store = OpenVaults::default();
    let ids: Vec<VaultId> = vaults
        .iter()
        .map(|entries| open_vault(&mut store, entries))
        .collect();
    Held {
        view: TestView::device().with_vaults(Box::new(Shelf(store))),
        id: ids[0],
        ids,
    }
}

fn held(entries: &[(&str, String)]) -> Held {
    held_each(&[entries])
}

/// The view's context with the clock checked and reading `at` (Unix seconds), or not checked.
fn cx_at(h: &Held, at: Option<u64>) -> Ctx<'_> {
    let mut cx = h.view.ctx();
    if let Some(t) = at {
        cx.view.clock.set = true;
        cx.view.clock.unix_secs = 1_790_000_000;
        cx.view.clock.offset_secs = i64::try_from(t).unwrap_or(0) - 1_790_000_000;
    } else {
        cx.view.clock.set = false;
    }
    cx
}

/// Shows the screen and answers its gate as the device check does when nothing is held.
fn show(h: &Held, state: &mut State, at: Option<u64>) -> Vec<Out> {
    let cx = cx_at(h, at);
    let mut outs = seen(Totp::update(
        state,
        Msg::Show(h.ids.iter().map(|id| (*id, Text::of("a.kdbx"))).collect()),
        &cx,
    ))
    .outs;
    let gates: Vec<_> = outs
        .iter()
        .filter_map(|o| match o {
            Out::Reveal(g) => Some(*g),
            _ => None,
        })
        .collect();
    outs.retain(|o| !matches!(o, Out::Reveal(_)));
    for g in gates {
        outs.extend(seen(Totp::update(state, Msg::Revealed(Answer::cleared(g)), &cx)).outs);
    }
    outs
}

fn tick(h: &Held, state: &mut State, at: Option<u64>) {
    let cx = cx_at(h, at);
    let _ = seen(Totp::notice(
        state,
        &Notice::Facts(faraday_kernel::FactsChanged::Time),
        &cx,
    ));
}

/// The codes held by title, spaces taken out; `None` for a row with no code.
fn codes(state: &State) -> Vec<(String, Option<String>)> {
    state
        .held
        .rows
        .iter()
        .map(|r| {
            let code = match &r.code {
                Code::Code { grouped, .. } => Some(grouped.as_str().replace(' ', "")),
                _ => None,
            };
            (r.title.as_str().to_owned(), code)
        })
        .collect()
}

fn code_of(state: &State, title: &str) -> Option<String> {
    codes(state)
        .into_iter()
        .find(|(t, _)| t == title)
        .and_then(|c| c.1)
}

fn left_of(state: &State, title: &str) -> Option<u32> {
    state.held.rows.iter().find_map(|r| match &r.code {
        Code::Code { left, .. } if r.title.as_str() == title => Some(*left),
        _ => None,
    })
}

/// The headline of each row drawn, and whether it is drawn as a secret.
fn drawn(h: &Held, state: &State) -> Vec<(String, bool)> {
    h.view.showing(|view, show| {
        let model = <Totp as Present>::present(state, view, show);
        model
            .0
            .0
            .iter()
            .filter_map(|b| match b {
                Block::Counted(rows) => Some(
                    rows.iter()
                        .map(|(r, _)| (r.headline.as_str().to_owned(), r.headline.is_secret()))
                        .collect::<Vec<_>>(),
                ),
                _ => None,
            })
            .flatten()
            .collect()
    })
}

fn three() -> Held {
    held(&[
        ("One", uri("totp", SHA1, "&digits=8&algorithm=SHA1")),
        ("Two", uri("totp", SHA256, "&digits=8&algorithm=SHA256")),
        ("Three", uri("totp", SHA512, "&digits=8&algorithm=SHA512")),
    ])
}

/// Invariant: a code on the screen is the RFC 6238 code of the entry's secret at the clock's time, for each of its three algorithms.
/// Regression: a code worked out with the wrong counter or algorithm would show a code the service refuses.
/// Owner: app
#[test]
fn the_codes_are_the_rfc_6238_vectors() {
    let h = three();
    let mut state = State::new();
    let _ = show(&h, &mut state, Some(59));
    assert_eq!(code_of(&state, "One").as_deref(), Some("94287082"));
    assert_eq!(code_of(&state, "Two").as_deref(), Some("46119246"));
    assert_eq!(code_of(&state, "Three").as_deref(), Some("90693936"));
    // Only entries with a TOTP secret have a row.
    assert_eq!(state.held.rows.len(), 3);
    let mut later = State::new();
    let _ = show(&h, &mut later, Some(1_111_111_109));
    assert_eq!(code_of(&later, "One").as_deref(), Some("07081804"));
    assert_eq!(code_of(&later, "Two").as_deref(), Some("68084774"));
    assert_eq!(code_of(&later, "Three").as_deref(), Some("25091201"));
}

/// Invariant: with the clock not known or not checked this power-on no code is worked out or drawn, the row says to set the time, and showing the screen asks for Set the time.
/// Regression: codes were once worked out at a fixed time and shown as if right (the clock-unknown fix) (main 74995c2e2).
/// Owner: app
#[test]
fn no_code_is_worked_out_without_a_checked_clock() {
    let h = three();
    let mut state = State::new();
    let outs = show(&h, &mut state, None);
    assert!(matches!(outs.as_slice(), [Out::SetTime]));
    assert!(codes(&state).iter().all(|c| c.1.is_none()));
    assert!(!state.holds_a_code());
    assert!(drawn(&h, &state).iter().all(|(_, secret)| !secret));
    // A clock that reads before the floor, with no offset set, is not known either.
    let mut cx = h.view.ctx();
    cx.view.clock.set = true;
    cx.view.clock.unix_secs = 1_000;
    cx.view.clock.offset_secs = 0;
    let outs = seen(Totp::update(
        &mut state,
        Msg::Show(vec![(h.id, Text::of("a"))]),
        &cx,
    ))
    .outs;
    for out in outs {
        if let Out::Reveal(gate) = out {
            let _ = seen(Totp::update(
                &mut state,
                Msg::Revealed(Answer::cleared(gate)),
                &cx,
            ));
        }
    }
    assert!(!state.holds_a_code());
    // Once the clock is checked, the next second brings the codes.
    tick(&h, &mut state, Some(59));
    assert_eq!(code_of(&state, "One").as_deref(), Some("94287082"));
}

/// Invariant: a counter-based entry and an entry whose secret is not read show a badge and never a code, with the clock right.
/// Regression: a Steam URI was read with its encoder ignored and showed a 6-digit code Steam refuses.
/// Owner: app
#[test]
fn hotp_and_unreadable_entries_show_a_badge_never_a_code() {
    let h = held(&[
        ("Counter", uri("hotp", SHA1, "&counter=1")),
        ("Steam", uri("totp", SHA1, "&encoder=steam")),
        ("Fine", uri("totp", SHA1, "")),
    ]);
    let mut state = State::new();
    let _ = show(&h, &mut state, Some(1_790_000_000));
    let by = codes(&state);
    assert_eq!(by.len(), 3);
    assert!(by[..2].iter().all(|c| c.1.is_none()));
    assert!(by[2].1.is_some());
    assert!(matches!(state.held.rows[0].code, Code::Hotp));
    assert!(matches!(state.held.rows[1].code, Code::Unreadable));
    let secrets = drawn(&h, &state).iter().filter(|d| d.1).count();
    assert_eq!(secrets, 1);
}

/// Invariant: a code is worked out once for its period and kept, one HMAC counted as costly work each time; the seconds left follow the clock, and the code changes when the period turns, at the boundary reading the full period.
/// Regression: codes were worked out at every frame, or kept past their period.
/// Owner: app
#[test]
fn a_code_is_made_once_for_its_period_and_the_time_left_follows_the_clock() {
    let h = held(&[("One", uri("totp", SHA1, "&digits=8"))]);
    let mut state = State::new();
    faraday_app_test::forget_counts();
    let _ = show(&h, &mut state, Some(31));
    let first = code_of(&state, "One");
    assert_eq!(left_of(&state, "One"), Some(29));
    tick(&h, &mut state, Some(32));
    assert_eq!(counted_codes(), 1);
    assert_eq!(code_of(&state, "One"), first);
    assert_eq!(left_of(&state, "One"), Some(28));
    tick(&h, &mut state, Some(59));
    assert_eq!(left_of(&state, "One"), Some(1));
    tick(&h, &mut state, Some(60));
    assert_eq!(left_of(&state, "One"), Some(30));
    assert_eq!(code_of(&state, "One").as_deref(), Some("37359152"));
    assert_ne!(code_of(&state, "One"), first);
    assert_eq!(counted_codes(), 2);
}

fn counted_codes() -> usize {
    let work = faraday_app_test::counted();
    work.iter()
        .filter(|w| **w == faraday_crypto::work::Work::TotpCode)
        .count()
}

/// Invariant: no code is held once the screen is left, hidden, or locked, and a press after a hide does what it was for and brings no code back.
/// Regression: a held code stayed in the app's state after Back, the idle warning or a lock, or a press after a hide showed the codes without the device check.
/// Owner: app
#[test]
fn held_codes_are_gone_after_leaving_hiding_and_a_lock() {
    let h = three();
    let up = |state: &mut State| {
        *state = State::new();
        let _ = show(&h, state, Some(59));
        assert!(state.holds_a_code());
    };
    let mut state = State::new();
    up(&mut state);
    let cx = cx_at(&h, Some(59));
    let _ = seen(Totp::update(&mut state, Msg::Press(Press::Back), &cx));
    assert!(!state.holds_a_code() && !state.is_up() && state.held.rows.is_empty());
    up(&mut state);
    let _ = seen(Totp::notice(&mut state, &Notice::Left, &cx));
    assert!(!state.holds_a_code() && state.held.rows.is_empty());
    up(&mut state);
    state.hide();
    assert!(!state.holds_a_code());
    assert!(drawn(&h, &state).iter().all(|(_, secret)| !secret));
    // A second passes while hidden: nothing comes back by itself.
    tick(&h, &mut state, Some(60));
    assert!(!state.holds_a_code());
    // A press does what it was for (Search takes the typing) and brings no code back.
    let _ = seen(Totp::update(&mut state, Msg::Press(Press::Search), &cx));
    assert!(!state.holds_a_code() && state.place.typing);
    up(&mut state);
    assert!(state.holds().typed);
    state.at_lock();
    assert!(!state.holds_a_code() && state.held.rows.is_empty());
    assert!(!state.holds().typed);
    // The notice that hides secrets does the same.
    up(&mut state);
    let _ = seen(Totp::notice(&mut state, &Notice::Hide, &cx));
    assert!(!state.holds_a_code());
}

/// Invariant: while the search takes the typing or holds words its way out is SearchAway, which Back presses on a compact window: it empties the search and typing leaves it, and then the page has no view for Back to close.
/// Regression: Back on a compact window over a search left the codes page with the search still open, or the search view stayed recorded after it was put away, so Back never left the page.
/// Owner: app
#[test]
fn back_over_the_search_puts_it_away_before_the_page() {
    let h = three();
    let mut state = State::new();
    let _ = show(&h, &mut state, Some(59));
    let cx = cx_at(&h, Some(59));
    let close = |state: &State| {
        h.view
            .showing(|view, show| <Totp as Present>::present(state, view, show).1)
    };
    assert!(close(&state).is_none(), "no search is open");
    let _ = seen(Totp::update(&mut state, Msg::Press(Press::Search), &cx));
    let _ = seen(Totp::update(
        &mut state,
        Msg::Key(faraday_port::event::Key::Char('t')),
        &cx,
    ));
    assert!(close(&state) == Some(Press::SearchAway));
    let _ = seen(Totp::update(&mut state, Msg::Press(Press::SearchAway), &cx));
    assert!(!state.place.typing && state.place.query_text().is_empty());
    assert_eq!(drawn(&h, &state).len(), 3);
    assert!(close(&state).is_none(), "Back is the page's again");
}

/// Invariant: the search keeps the rows whose title holds the query, a press on a row opens that entry in its vault whatever the search, and an edit of the vault makes the rows again.
/// Regression: a row's press opened the entry at its place before the search.
/// Owner: app
#[test]
fn a_row_opens_its_own_entry_under_a_search_and_an_edit_makes_the_rows_again() {
    let h = three();
    let mut state = State::new();
    let _ = show(&h, &mut state, Some(59));
    let cx = cx_at(&h, Some(59));
    let _ = seen(Totp::update(&mut state, Msg::Press(Press::Search), &cx));
    for c in "thr".chars() {
        let _ = seen(Totp::update(
            &mut state,
            Msg::Key(faraday_port::event::Key::Char(c)),
            &cx,
        ));
    }
    assert_eq!(drawn(&h, &state).len(), 1);
    let want = state.held.rows[2].record;
    let fx = seen(Totp::update(&mut state, Msg::Press(Press::Row(0)), &cx));
    assert!(matches!(fx.outs.as_slice(), [Out::OpenEntry(v, r)] if *v == h.id && *r == want));
    let _ = seen(Totp::update(
        &mut state,
        Msg::Press(Press::SearchClear),
        &cx,
    ));
    assert_eq!(drawn(&h, &state).len(), 3);
    // An edit the store sees: One's secret changed and an entry added. A code kept from before
    // would still be the old one.
    let before = code_of(&state, "One");
    let edited = held(&[
        ("One", uri("totp", SHA256, "&digits=8&algorithm=SHA256")),
        ("Two", uri("totp", SHA256, "&digits=8&algorithm=SHA256")),
        ("Three", uri("totp", SHA512, "&digits=8&algorithm=SHA512")),
        ("Four", uri("totp", SHA1, "&digits=8")),
    ]);
    assert_eq!(edited.id, h.id);
    let cx2 = cx_at(&edited, Some(59));
    let _ = seen(Totp::notice(
        &mut state,
        &Notice::Shared(&faraday_kernel::shared::Changed::Vaults(
            vaults::Changed::Edited(h.id),
        )),
        &cx2,
    ));
    assert_eq!(state.held.rows.len(), 4);
    assert_eq!(code_of(&state, "One").as_deref(), Some("46119246"));
    assert_ne!(code_of(&state, "One"), before);
    // A vault that closes takes its rows.
    let _ = seen(Totp::update(&mut state, Msg::Closed(h.id), &cx));
    assert!(!state.is_up() && state.held.rows.is_empty());
}

/// Invariant: showing the codes asks the device check first and no code is made, kept or drawn before it answers.
/// Regression: the codes screen worked out and drew every code with a capture or remote device held under the Devices sheet.
/// Owner: app
#[test]
fn no_code_is_made_before_the_device_check_clears_the_show() {
    let h = three();
    let mut state = State::new();
    let cx = cx_at(&h, Some(59));
    let outs = seen(Totp::update(
        &mut state,
        Msg::Show(vec![(h.id, Text::of("a.kdbx"))]),
        &cx,
    ))
    .outs;
    let [Out::Reveal(gate)] = outs.as_slice() else {
        panic!("one gate asked")
    };
    assert!(!state.holds_a_code() && state.held.rows.is_empty());
    tick(&h, &mut state, Some(59));
    assert!(state.held.rows.is_empty());
    let _ = seen(Totp::update(
        &mut state,
        Msg::Revealed(Answer::cleared(*gate)),
        &cx,
    ));
    assert!(state.holds_a_code());
}

/// The press the page draws to show the codes, if it draws one.
fn show_press(h: &Held, state: &State) -> Option<Press> {
    h.view.showing(|view, show| {
        let model = <Totp as Present>::present(state, view, show);
        model.0.0.iter().find_map(|b| match b {
            Block::Buttons(bs) => bs.iter().find_map(|b| match &b.offered {
                faraday_organisms::Offered::Yes(p) if *p == Press::Show => Some(p.clone()),
                _ => None,
            }),
            _ => None,
        })
    })
}

/// Invariant: after a Hide and a second the page draws a Show the codes press that asks the device check, and only its answer brings the codes back.
/// Regression: a Hide and a second left a screen with nothing to press that asked the device check, and a Search press the page did not draw was what the test pressed.
/// Owner: app
#[test]
fn the_drawn_show_the_codes_press_asks_after_a_hide_and_its_answer_brings_the_codes_back() {
    let h = three();
    let mut state = State::new();
    let _ = show(&h, &mut state, Some(59));
    assert!(state.holds_a_code() && show_press(&h, &state).is_none());
    let cx = cx_at(&h, Some(59));
    let _ = seen(Totp::notice(&mut state, &Notice::Hide, &cx));
    tick(&h, &mut state, Some(60));
    let cx = cx_at(&h, Some(60));
    assert!(!state.holds_a_code());
    let Some(press) = show_press(&h, &state) else {
        panic!("the page draws a press that shows the codes")
    };
    let outs = seen(Totp::update(&mut state, Msg::Press(press), &cx)).outs;
    let [Out::Reveal(gate)] = outs.as_slice() else {
        panic!("the press asked the device check")
    };
    tick(&h, &mut state, Some(61));
    assert!(!state.holds_a_code());
    let cx = cx_at(&h, Some(61));
    let _ = seen(Totp::update(
        &mut state,
        Msg::Revealed(Answer::cleared(*gate)),
        &cx,
    ));
    assert!(state.holds_a_code() && show_press(&h, &state).is_none());
}

/// Invariant: a Show the codes press asks the device check again each time, the new gate replacing a gate nobody answers, and only the latest answer shows the codes.
/// Regression: after a Cancel at the Devices sheet the screen kept a gate that would never be answered and no press asked again.
/// Owner: app
#[test]
fn a_show_the_codes_press_asks_again_after_an_unanswered_gate() {
    let h = three();
    let mut state = State::new();
    let cx = cx_at(&h, Some(59));
    let outs = seen(Totp::update(
        &mut state,
        Msg::Show(vec![(h.id, Text::of("a.kdbx"))]),
        &cx,
    ))
    .outs;
    let [Out::Reveal(first)] = outs.as_slice() else {
        panic!("one gate asked")
    };
    // The Devices sheet was cancelled: the gate is never answered, and the page draws the press.
    let Some(press) = show_press(&h, &state) else {
        panic!("the page draws a press that shows the codes")
    };
    let outs = seen(Totp::update(&mut state, Msg::Press(press), &cx)).outs;
    let [Out::Reveal(second)] = outs.as_slice() else {
        panic!("a new ask")
    };
    assert_ne!(first, second);
    let _ = seen(Totp::update(
        &mut state,
        Msg::Revealed(Answer::cleared(*first)),
        &cx,
    ));
    assert!(!state.holds_a_code());
    let _ = seen(Totp::update(
        &mut state,
        Msg::Revealed(Answer::cleared(*second)),
        &cx,
    ));
    assert!(state.holds_a_code());
}

/// Invariant: an answer to a Show asked before a lock or before the screen was left shows no code once the screen is shown again, and only the new ask's answer does.
/// Regression: the screen's count of asks started again at a lock, so the new Show asked under the gate the earlier one had and the late answer to the earlier ask showed the codes.
/// Owner: app
#[test]
fn an_answer_to_an_ask_from_before_a_lock_or_a_leave_shows_no_code() {
    let h = three();
    let cx = cx_at(&h, Some(59));
    let ask = |state: &mut State| -> faraday_kernel::Gate {
        let outs = seen(Totp::update(
            state,
            Msg::Show(vec![(h.id, Text::of("a.kdbx"))]),
            &cx,
        ))
        .outs;
        let [Out::Reveal(gate)] = outs.as_slice() else {
            panic!("one gate asked")
        };
        *gate
    };
    let mut state = State::new();
    let before_lock = ask(&mut state);
    AtLock::at_lock(&mut state);
    let after_lock = ask(&mut state);
    let _ = seen(Totp::update(
        &mut state,
        Msg::Revealed(Answer::cleared(before_lock)),
        &cx,
    ));
    assert!(!state.holds_a_code() && state.asked());
    let _ = seen(Totp::update(&mut state, Msg::Press(Press::Back), &cx));
    let after_leave = ask(&mut state);
    let _ = seen(Totp::update(
        &mut state,
        Msg::Revealed(Answer::cleared(after_lock)),
        &cx,
    ));
    assert!(!state.holds_a_code());
    let _ = seen(Totp::update(
        &mut state,
        Msg::Revealed(Answer::cleared(after_leave)),
        &cx,
    ));
    assert!(state.holds_a_code());
}

/// Invariant: With two vaults open each row keeps its own entry's code from one second to the next, and a vault that closes takes only its own rows.
/// Regression: A code kept from the last second is matched to a row by the entry's place alone, so an account of one vault shows the other's code.
/// Owner: app
#[test]
fn two_vaults_rows_keep_their_own_codes() {
    let a = [
        ("One", uri("totp", SHA1, "&digits=8")),
        ("Two", uri("totp", SHA256, "&digits=8&algorithm=SHA256")),
    ];
    let b = [
        ("Three", uri("totp", SHA512, "&digits=8&algorithm=SHA512")),
        ("Four", uri("totp", SHA1, "&digits=6")),
    ];
    let h = held_each(&[&a, &b]);
    let codes_drawn = |state: &State| -> Vec<String> {
        drawn(&h, state)
            .iter()
            .map(|(code, _)| code.replace(' ', ""))
            .collect()
    };
    // RFC 4226's and RFC 6238's codes of the first counter, in the order the rows stand.
    let each = ["94287082", "46119246", "90693936", "287082"];
    let mut state = State::new();
    let show = Msg::Show(h.ids.iter().map(|id| (*id, Text::of("a.kdbx"))).collect());
    let cx = cx_at(&h, Some(31));
    for out in seen(route::<Totp>(&mut state, show, &cx)).outs {
        if let Out::Reveal(gate) = out {
            let _ = route::<Totp>(&mut state, Msg::Revealed(Answer::cleared(gate)), &cx);
        }
    }
    assert_eq!(codes_drawn(&state), each);
    tick(&h, &mut state, Some(32));
    assert_eq!(codes_drawn(&state), each);
    let cx = cx_at(&h, Some(32));
    let _ = route::<Totp>(&mut state, Msg::Closed(h.id), &cx);
    assert_eq!(codes_drawn(&state), each[2..]);
}
