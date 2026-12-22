//! Check an address's rules: what is searched, what is refused, what a file is read as, how the
//! look further goes on and what a late answer, a lock and a leave leave behind.

use faraday_app_test::{TestView, answer, changed, seen, test_compute, work};
use faraday_bip::keys::Network;
use faraday_kernel::session::{self, FileKind, MessageAt};
use faraday_kernel::shared::{AnyChange, Changed, Done};
use faraday_kernel::{
    AtLock, Carried, Ending, Feature, FileId, FlowMsg, Job, Notice, StepFlow, route,
};
use faraday_organisms::content::Block;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_present::{FlowPress, ShowFlow};
use faraday_testkit::{TestWallet, kits};
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_text_field::Msg as FieldMsg;

use crate::accounts::same_account;
use crate::{
    Check, CheckMsg as Msg, CheckOwn, CheckPress as Press, CheckState as State, CheckStep,
    FILE_MAX, LOOK, Outcome, Secret, Source, Unread, Way, Why,
};

const WORDS: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

fn spending() -> TestWallet {
    kits().into_iter().find(|k| k.id == "spending").unwrap()
}

/// A testnet device holding the Spending wallet, a single native SegWit key.
fn view() -> TestView {
    TestView::device_on(Network::Testnet)
        .with_selftest_passed()
        .with_loaded_wallet(spending())
}

fn address(view: &TestView, change: bool, index: u32) -> String {
    let wallets = view.ctx().view.session.wallets();
    wallets[0]
        .policy
        .address_at(test_compute(), Network::Testnet, change, index)
        .unwrap()
        .to_string()
}

/// A new Check an address, on its Address card.
fn new(view: &TestView) -> State {
    <Check as Feature>::start(&mut Carried::empty(), &view.ctx()).0
}

fn pasted(
    state: &mut State,
    view: &TestView,
    text: &str,
) -> faraday_app_test::Seen<Msg, crate::Out> {
    deliver(
        state,
        view,
        FlowMsg::Own(CheckOwn::Pasted(SecretText::of(text))),
    )
}

fn press(state: &mut State, view: &TestView, p: Press) -> faraday_app_test::Seen<Msg, crate::Out> {
    deliver(state, view, FlowMsg::Own(CheckOwn::Press(p)))
}

fn run(job: Job<Msg>) -> Msg {
    work(job).1
}

fn deliver(state: &mut State, view: &TestView, m: Msg) -> faraday_app_test::Seen<Msg, crate::Out> {
    seen(route::<Check>(state, m, &view.ctx()))
}

/// Invariant: An address of a loaded wallet's first hundred receive or change addresses is found, naming the wallet, the chain and the index; the next one is a miss that offers the longer looks.
/// Regression: The first search stopped short of the wallet's change chain or of the last of its first hundred indices.
/// Owner: app
/// Slow (over 0.1 s): each check derives the first addresses of the wallet.
#[test]
fn a_wallets_first_hundred_addresses_are_found() {
    let view = view();
    let mut state = new(&view);
    for (change, index) in [(true, 5), (false, 100)] {
        let _ = pasted(&mut state, &view, &address(&view, change, index));
        let found = state.inner().look().and_then(|l| l.found());
        assert!(
            found.is_some_and(|f| !f.account && f.change == change && f.index == index),
            "{change} {index}"
        );
    }
    let _ = pasted(&mut state, &view, &address(&view, false, 101));
    let look = state.inner().look().unwrap();
    assert!(look.found().is_none());
    assert_eq!(
        look.offered().map(|(_, d)| d).collect::<Vec<_>>(),
        [1_000, 10_000]
    );
}

/// Invariant: Stop keeps the indices already looked at, and a chunk answered after a Stop or for an earlier look moves nothing and asks for nothing.
/// Regression: A chunk that came back after Stop moved the new look on from its own place.
/// Owner: app
/// Slow (over 0.1 s): the first check derives the wallet's first addresses.
#[test]
fn a_late_chunk_is_dropped_and_stop_keeps_what_was_looked() {
    let view = view();
    let mut state = new(&view);
    let _ = pasted(&mut state, &view, &address(&view, false, 5_000));
    let mut fx = press(&mut state, &view, Press::LookTo(1));
    let first = run(fx.jobs.pop().unwrap());
    fx = deliver(&mut state, &view, first);
    let second = run(fx.jobs.pop().unwrap());
    let stopped = press(&mut state, &view, Press::Stop);
    assert_eq!(stopped.stops, [LOOK]);
    assert_eq!(state.inner().look().unwrap().looked(), 164);
    let again = press(&mut state, &view, Press::LookTo(1));
    assert_eq!(again.jobs.len(), 1);
    let late = deliver(&mut state, &view, second);
    assert!(late.jobs.is_empty());
    assert_eq!(state.inner().look().unwrap().progress(), Some((164, 1_000)));
}

/// Invariant: Loading or dropping a wallet ends a look begun in the others, and its answer after that is dropped.
/// Regression: A look went on in a list of wallets that was no longer the one it began in, so a wallet loaded in a removed one's place was searched only from where the look had got to (main 093de8e21).
/// Owner: app
/// Slow (over 0.1 s): the first check derives the wallet's first addresses.
#[test]
fn a_wallet_change_ends_the_look() {
    let view = view();
    let mut state = new(&view);
    let _ = pasted(&mut state, &view, &address(&view, false, 5_000));
    let mut fx = press(&mut state, &view, Press::LookTo(1));
    let job = fx.jobs.pop().unwrap();
    let none = TestView::device_on(Network::Testnet).with_selftest_passed();
    let gone = faraday_kernel::WalletId::minted(0);
    let said = seen(<Check as Feature>::notice(
        &mut state,
        &Notice::Shared(&Changed::Session(session::Changed::WalletGone(gone))),
        &none.ctx(),
    ));
    assert_eq!(said.stops, [LOOK]);
    let late = deliver(&mut state, &none, run(job));
    assert!(late.jobs.is_empty());
    assert!(drawn(&none, &state).1.is_none());
}

/// Invariant: Leaving the page stops a look under way where it is, for the address checked and for a row of a file's list: the text and the answer so far stay, the look is offered again and its late chunk is dropped.
/// Regression: The person came back to a Result card with no answer on it, or to a row that said it was looking when nothing was.
/// Owner: app
/// Slow (over 0.1 s): an address and a file's list are each checked, then looked further for.
#[test]
fn leaving_stops_the_look_where_it_is() {
    let (view, file, _) = with_files(view());
    let far = address(&view, false, 5_000);
    let listed = format!("{far}\n{}\n", address(&view, true, 1));
    for in_a_file in [false, true] {
        let mut state = new(&view);
        if in_a_file {
            taking(&mut state, &view, file, listed.clone().into_bytes());
            let _ = press(&mut state, &view, Press::Row(0));
        } else {
            let _ = pasted(&mut state, &view, &far);
        }
        let mut fx = press(&mut state, &view, Press::LookTo(1));
        let chunk = run(fx.jobs.pop().unwrap());
        let mut fx = deliver(&mut state, &view, chunk);
        let left = seen(<Check as Feature>::notice(
            &mut state,
            &Notice::Left,
            &view.ctx(),
        ));
        assert_eq!(left.stops, [LOOK]);
        let late = run(fx.jobs.pop().unwrap());
        assert!(deliver(&mut state, &view, late).jobs.is_empty());
        let (presses, card) = drawn(&view, &state);
        assert_eq!(card.map(|(found, _)| found), Some(false), "{in_a_file}");
        assert!(presses.contains(&Press::LookTo(1)) && !presses.contains(&Press::Stop));
        assert!(in_a_file || !state.inner().field().is_empty());
    }
}

/// Invariant: With no key and no wallet loaded no address is searched for, one typed or several of a file: the page says to load one, and no answer opens.
/// Regression: An address checked with no wallet loaded read as "Not found".
/// Owner: app
/// Slow (over 0.1 s): each check derives the first addresses of what is loaded.
#[test]
fn nothing_is_searched_without_a_key_or_a_wallet() {
    let holding = view();
    let (one, two) = (address(&holding, false, 0), address(&holding, false, 1));
    let (bare, file, _) = with_files(TestView::device_on(Network::Testnet).with_selftest_passed());
    let unsearched = |state: &State| {
        let check = state.inner();
        check.load_first() && !check.has_result() && check.step() == CheckStep::Address
    };
    let mut state = new(&bare);
    let _ = pasted(&mut state, &bare, &one);
    assert!(unsearched(&state));
    let mut state = new(&bare);
    taking(
        &mut state,
        &bare,
        file,
        format!("{one}\n{two}\n").into_bytes(),
    );
    assert!(unsearched(&state));
}

/// Invariant: Text that holds a secret, pasted or read from a file, is refused naming it, and the field is emptied so nothing of it or of the address before it stays.
/// Regression: A pasted seed's words stayed in the field, or a file of words was read for addresses.
/// Owner: app
/// Slow (over 0.1 s): each check derives the first addresses of what is loaded.
#[test]
fn a_secret_is_refused_and_the_field_emptied() {
    let (view, file, _) = with_files(view());
    for from_a_file in [false, true] {
        let mut state = new(&view);
        let _ = pasted(&mut state, &view, "not an address");
        assert!(state.holds().typed);
        if from_a_file {
            let words = format!("{ABANDON_FIRST}\n{WORDS}\n");
            taking(&mut state, &view, file, words.into_bytes());
        } else {
            let _ = pasted(&mut state, &view, WORDS);
        }
        assert_eq!(state.inner().refusal(), Some(Why::Secret(Secret::Words)));
        assert!(state.inner().field().is_empty() && !state.inner().has_result());
        assert!(!state.holds().typed);
    }
}

/// Invariant: After a lock the typed text is gone and nothing of it is held.
/// Regression: A lock left an address, or a secret mistyped into the field, in the state.
/// Owner: app
/// Slow (over 0.1 s): the wallet the view holds is loaded, and the text read for every kind of secret.
#[test]
fn a_lock_wipes_the_typed_text() {
    let view = view();
    let mut state = new(&view);
    let _ = pasted(&mut state, &view, "not an address");
    assert!(state.holds().typed);
    state.at_lock();
    assert!(state.inner().field().is_empty() && !state.holds().any());
}

/// Invariant: Once a character of a checked address is typed or erased its answer is gone, and Continue checks the text as it now stands.
/// Regression: An edited address kept the answer of the one before it, so another address read as the wallet's own.
/// Owner: app
/// Slow (over 0.1 s): each check derives the first addresses of what is loaded.
#[test]
fn an_edited_address_loses_its_answer() {
    let view = view();
    let mut state = new(&view);
    let _ = pasted(&mut state, &view, &address(&view, false, 2));
    let _ = deliver(&mut state, &view, FlowMsg::Back);
    let _ = deliver(&mut state, &view, key(Key::Backspace));
    assert!(!state.inner().has_result());
    let _ = deliver(&mut state, &view, FlowMsg::Forward);
    assert!(!state.inner().has_result());
    assert_eq!(
        state.inner().refusal(),
        Some(Why::Unread(Unread::ChecksumFails))
    );
}

/// A key typed into the field.
fn key(k: Key) -> Msg {
    FlowMsg::Own(CheckOwn::Field(FieldMsg::Key(k)))
}

fn with_files(view: TestView) -> (TestView, FileId, FileId) {
    let view = view
        .with_inbox_file("a.txt", FileKind::Text)
        .with_inbox_file("b.txt", FileKind::Text)
        .with_inbox_file("w.txt", FileKind::Wallet);
    let ids: Vec<FileId> = view
        .ctx()
        .view
        .session
        .inbox()
        .iter()
        .map(|f| f.id)
        .collect();
    (view, ids[0], ids[2])
}

/// Presses a file and answers the one change it makes with `bytes`.
fn taking(state: &mut State, view: &TestView, id: FileId, bytes: Vec<u8>) {
    let mut fx = press(state, view, Press::File(id));
    let (_, reply) = changed(fx.changes.pop().unwrap());
    let (m, _) = reply(Done::Session(session::Done::TakeFile(Ok(Bytes::new(
        bytes,
    )))));
    let _ = deliver(state, view, m);
}

/// Invariant: A file is read as main read it: empty, over 64 KiB or not UTF-8 is not text, a wallet is refused, one address is checked as typed and several are listed.
/// Regression: A file over the size limit, or a file of bytes, was read for addresses.
/// Owner: app
/// Slow (over 0.1 s): an address and a file's list are each checked.
#[test]
fn a_file_is_read_for_its_addresses() {
    let (view, a, w) = with_files(view());
    let one = address(&view, false, 1);
    let two = address(&view, true, 2);
    let mut state = new(&view);
    for bytes in [
        vec![],
        vec![b' '; 3],
        vec![0xff, 0xfe, b'a'],
        vec![b'a'; FILE_MAX + 1],
    ] {
        taking(&mut state, &view, a, bytes);
        assert_eq!(state.inner().refusal(), Some(Why::NotText));
    }
    taking(&mut state, &view, a, b"nothing here".to_vec());
    assert_eq!(state.inner().refusal(), Some(Why::NoneInFile));
    let _ = press(&mut state, &view, Press::File(w));
    assert_eq!(state.inner().refusal(), Some(Why::Descriptor));
    taking(&mut state, &view, a, one.clone().into_bytes());
    assert!(
        state
            .inner()
            .look()
            .and_then(|l| l.found())
            .is_some_and(|f| f.index == 1)
    );
    taking(&mut state, &view, a, format!("{one}\n{two}\n").into_bytes());
    let list = state.inner().list().unwrap();
    assert_eq!(list.rows.len(), 2);
    assert!(state.inner().look().is_none() && state.inner().field().is_empty());
    assert!(list.rows.iter().all(|r| matches!(
        &r.outcome,
        Outcome::Checked(l) if l.found().is_some()
    )));
}

/// Invariant: Each address of a file's list is drawn whole, on a page too narrow to hold it on one line: every character of it is on the page, in order.
/// Regression: Each address in a file's list was cut short (main 2798ed131).
/// Owner: app
/// Slow (over 0.1 s): the list is checked against the wallet's first addresses.
#[test]
fn each_address_of_a_files_list_is_drawn_whole() {
    let (view, a, _) = with_files(view());
    let one = address(&view, false, 1);
    let two = address(&view, true, 2);
    let mut state = new(&view);
    taking(&mut state, &view, a, format!("{one}\n{two}\n").into_bytes());
    assert_eq!(state.inner().list().map(|l| l.rows.len()), Some(2));
    let drawn = view.showing(|v, s| {
        let model = <Check as faraday_present::Present>::present(&state, v, s);
        faraday_app_test::texts_of((260, 4000), |ui| {
            <Check as faraday_present::Page>::draw(&model, ui)
        })
    });
    let page: String = drawn.concat().replace(' ', "");
    assert!(page.contains(&one), "{drawn:?}");
    assert!(page.contains(&two), "{drawn:?}");
}

/// Invariant: With a key loaded and no wallet, an address of the key's standard account (BIP-84 account 0, the published first receive address of the abandon-about words) is found and named as the key's account, not as a wallet.
/// Regression: A loaded key with no wallet was told to load a wallet, or its standard accounts were not searched.
/// Owner: app
/// Slow (over 0.1 s): each check derives the first addresses of what is loaded.
#[test]
fn a_loaded_keys_standard_account_is_found() {
    let view = abandon();
    let mut state = new(&view);
    let _ = pasted(&mut state, &view, ABANDON_FIRST);
    let found = state.inner().look().and_then(|l| l.found());
    assert!(found.is_some_and(|f| f.account && !f.change && f.index == 0));
}

/// What the flow draws for `state`: each of its own controls' press, in the order drawn, and what
/// the Result card's answer says.
fn drawn(view: &TestView, state: &State) -> (Vec<Press>, Option<(bool, String)>) {
    view.showing(|v, s| {
        let model = <Check as faraday_present::Present>::present(state, v, s);
        let presses = faraday_app_test::hits_of((480, 4000), |ui| {
            <Check as faraday_present::Page>::draw(&model, ui)
        })
        .into_iter()
        .filter_map(|h| match h.press {
            FlowPress::Own(p) => Some(p),
            _ => None,
        })
        .collect();
        let card = ShowFlow::card(state.inner(), v, s)
            .0
            .iter()
            .find_map(|b| match b {
                Block::Good(c) => Some((true, c.text.as_str().to_owned())),
                Block::Caution(c) => Some((false, c.text.as_str().to_owned())),
                _ => None,
            });
        (presses, card)
    })
}

/// Invariant: A missed address draws the longer looks and no Stop; the look pressed draws Stop in their place, goes on a chunk at a time through both chains, and ends on the find, which draws neither.
/// Regression: The chunks skipped the change chain or went on past the find, or a look under way offered the looks again instead of Stop.
/// Owner: app
/// Slow (over 0.1 s): the first check and the look derive the wallet's addresses past the first hundred.
#[test]
fn a_look_further_goes_on_to_its_find() {
    let view = view();
    let mut state = new(&view);
    let _ = pasted(&mut state, &view, &address(&view, true, 170));
    let (presses, card) = drawn(&view, &state);
    assert!(card.is_some_and(|(found, _)| !found));
    assert!(presses.contains(&Press::LookTo(1)) && presses.contains(&Press::LookTo(2)));
    assert!(!presses.contains(&Press::Stop));
    let mut fx = press(&mut state, &view, Press::LookTo(1));
    let (presses, _) = drawn(&view, &state);
    assert!(presses.contains(&Press::Stop) && !presses.contains(&Press::LookTo(1)));
    let mut chunks = 0;
    while let Some(job) = fx.jobs.pop() {
        chunks += 1;
        let m = run(job);
        fx = deliver(&mut state, &view, m);
    }
    assert_eq!(chunks, 2, "the find is in the second chunk of 64");
    let found = state.inner().look().and_then(|l| l.found());
    assert!(found.is_some_and(|f| f.change && f.index == 170));
    let (presses, card) = drawn(&view, &state);
    assert!(card.is_some_and(|(found, _)| found));
    let looks = |p: &Press| matches!(p, Press::LookTo(_) | Press::Stop);
    assert!(!presses.iter().any(looks));
}

fn row_look(state: &State, i: usize) -> &crate::look::Look {
    match &state.inner().list().unwrap().rows[i].outcome {
        Outcome::Checked(look) => look,
        Outcome::Unread(_) => panic!("row {i} is not a check"),
    }
}

/// Invariant: A row's look is its own: Back pauses it, a chunk asked for by one row never moves another row, and a row reopened looks further from where it stopped.
/// Regression: A chunk of row B's look, answered after Back and with row A open, moved A on to B's place and could say Found for B's address.
/// Owner: app
/// Slow (over 0.1 s): the list is checked, then two of its rows are looked further for.
#[test]
fn a_rows_look_is_its_own_after_back() {
    let (view, a, _) = with_files(view());
    let first = address(&view, false, 5_000);
    let second = address(&view, true, 6_000);
    let mut state = new(&view);
    taking(
        &mut state,
        &view,
        a,
        format!("{first}\n{second}\n").into_bytes(),
    );
    let _ = press(&mut state, &view, Press::Row(0));
    let mut fx = press(&mut state, &view, Press::LookTo(1));
    let _ = run(fx.jobs.pop().unwrap());
    let back = press(&mut state, &view, Press::List);
    assert_eq!(back.stops, [LOOK]);
    assert!(!row_look(&state, 0).running());
    let _ = press(&mut state, &view, Press::Row(1));
    let mut fx = press(&mut state, &view, Press::LookTo(1));
    let late = run(fx.jobs.pop().unwrap());
    let _ = press(&mut state, &view, Press::List);
    let _ = press(&mut state, &view, Press::Row(0));
    let before = row_look(&state, 0).looked();
    let after = deliver(&mut state, &view, late);
    assert!(after.jobs.is_empty());
    assert!(row_look(&state, 0).found().is_none());
    assert_eq!(row_look(&state, 0).looked(), before);
    assert_eq!(row_look(&state, 0).progress(), None);
    assert_eq!(press(&mut state, &view, Press::LookTo(1)).jobs.len(), 1);
}

fn refused() -> Done {
    Done::Session(session::Done::AddWallet(Err(
        faraday_kernel::session::AddRefusal::Refused(faraday_keys::Refusal::Words(Text::of("x"))),
    )))
}

const ABANDON_FIRST: &str = "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu";

const ABANDON: faraday_testkit::TestSeed = faraday_testkit::TestSeed {
    name: "abandon",
    words: WORDS,
};

fn abandon() -> TestView {
    TestView::device_on(Network::Mainnet)
        .with_selftest_passed()
        .with_key(ABANDON)
}

/// Invariant: The answer to a Make is worded only in the check that asked it: a new check (a paste, a scan, Another) between the ask and a refusing answer drops the answer, and a Make pressed again or Back clears the earlier refusal, so a made wallet is never drawn under "Not made yet".
/// Regression: A late refusal of the first find's Make was worded under the next check's field, a refusal stayed on the page after a later Make succeeded, or it stood under the address on the card before.
/// Owner: app
/// Slow (over 0.1 s): a miss derives the first addresses of the key's four accounts.
#[test]
fn a_makes_answer_is_worded_in_its_own_check_and_a_new_make_clears_the_refusal() {
    let view = abandon();
    let mut state = new(&view);
    let _ = pasted(&mut state, &view, ABANDON_FIRST);
    let mut fx = press(&mut state, &view, Press::Way(Way::Make));
    let (_, reply) = changed(fx.changes.pop().unwrap());
    // Another address is checked before the answer comes.
    let _ = pasted(&mut state, &view, "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa");
    let (late, _) = reply(refused());
    let _ = deliver(&mut state, &view, late);
    assert_eq!(state.inner().refusal(), None);
    // A refusal goes with a Make pressed again, and is never said under the address's field.
    let _ = pasted(&mut state, &view, ABANDON_FIRST);
    for on in [
        FlowMsg::Own(CheckOwn::Press(Press::Way(Way::Make))),
        FlowMsg::Back,
    ] {
        let mut fx = press(&mut state, &view, Press::Way(Way::Make));
        let (_, reply) = changed(fx.changes.pop().unwrap());
        let (msg, _) = reply(refused());
        let _ = deliver(&mut state, &view, msg);
        assert!(refusal_said(&view, &state));
        let _ = deliver(&mut state, &view, on);
        assert!(!refusal_said(&view, &state));
    }
}

/// Whether the card says why something was refused, under its field or its answer.
fn refusal_said(view: &TestView, state: &State) -> bool {
    view.showing(|v, s| {
        let card = ShowFlow::card(state.inner(), v, s);
        card.0.iter().any(|b| match b {
            Block::Refused(_) => true,
            Block::AddressField(f) => f.error.is_some(),
            _ => false,
        })
    })
}

/// Invariant: Make from a find is refused, as Explore's is, when the key of the account is no longer loaded: nothing is sent to the session and the page says to load a key.
/// Regression: Make added a "made here" wallet of a key that had left the session, with no check of the key or its first address.
/// Owner: app
/// Slow (over 0.1 s): each check derives the first addresses of what is loaded.
#[test]
fn a_make_of_a_key_that_left_is_refused_before_the_session() {
    let with_key = abandon();
    let mut state = new(&with_key);
    let _ = pasted(&mut state, &with_key, ABANDON_FIRST);
    let without = TestView::device_on(Network::Mainnet)
        .with_selftest_passed()
        .with_key(faraday_testkit::test_seeds()[0]);
    let fx = press(&mut state, &without, Press::Way(Way::Make));
    assert!(fx.changes.is_empty());
    assert!(matches!(
        state.inner().make_why(),
        Some(crate::explore::state::MakeWhy::NotLoaded)
    ));
}

/// Invariant: A find of a file's list, opened from its row, offers no way over (Open the wallet, Make a wallet, Sign a message), and a press of one does nothing.
/// Regression: A row's find offered Make and Sign, which `main` offered only on a check of one address.
/// Owner: app
/// Slow (over 0.1 s): the list is checked against every account of the key.
#[test]
fn a_file_rows_find_offers_no_way_over() {
    let (view, a, _) = with_files(abandon());
    let mut state = new(&view);
    let list = format!("{ABANDON_FIRST}\n1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa\n");
    taking(&mut state, &view, a, list.into_bytes());
    let _ = press(&mut state, &view, Press::Row(0));
    assert!(row_look(&state, 0).found().is_some());
    let (presses, _) = drawn(&view, &state);
    assert!(!presses.iter().any(|p| matches!(p, Press::Way(_))));
    for way in [Way::Open, Way::Make, Way::Sign] {
        let none = press(&mut state, &view, Press::Way(way));
        assert!(none.outs.is_empty() && none.changes.is_empty());
    }
}

/// Invariant: A find in a loaded wallet opens that wallet and offers no Make; a find in a key's account no wallet is made from makes one of that very account; once that wallet is loaded the find opens it.
/// Regression: A find offered no way over, Make sent another account than the one found, or Make was still offered after the wallet was made.
/// Owner: app
/// Slow (over 0.1 s): each check derives the first addresses of what is loaded.
#[test]
fn a_find_opens_its_wallet_or_makes_one_of_its_account() {
    let ways = |view: &TestView, state: &State| -> Vec<Press> {
        let (presses, _) = drawn(view, state);
        let over = |p: &Press| matches!(p, Press::Way(Way::Open | Way::Make));
        presses.into_iter().filter(over).collect()
    };
    let key = TestView::device_on(Network::Testnet)
        .with_selftest_passed()
        .with_key(faraday_testkit::test_seeds()[0]);
    // The Spending wallet is the key's BIP-84 account.
    let made = TestView::device_on(Network::Testnet)
        .with_selftest_passed()
        .with_key(faraday_testkit::test_seeds()[0])
        .with_loaded_wallet(spending());
    let id = made.ctx().view.session.wallets()[0].id;
    let mut state = new(&key);
    let _ = pasted(&mut state, &key, &address(&made, false, 3));
    assert_eq!(ways(&key, &state).len(), 1);
    let mut fx = press(&mut state, &key, Press::Way(Way::Make));
    let (change, _) = changed(fx.changes.pop().unwrap());
    let wallet = &made.ctx().view.session.wallets()[0].policy;
    assert!(matches!(
        &change,
        AnyChange::Session(session::Change::AddWallet(add))
            if add.source == session::WalletSource::Made && same_account(&add.policy, wallet)
    ));
    // The wallet made is loaded: the same find, and a check begun with it, open it.
    let mut again = new(&made);
    let _ = pasted(&mut again, &made, &address(&made, false, 3));
    for mut state in [state, again] {
        assert!(ways(&made, &state) == [Press::Way(Way::Open)]);
        let none = press(&mut state, &made, Press::Way(Way::Make));
        assert!(none.changes.is_empty() && none.outs.is_empty());
        let fx = press(&mut state, &made, Press::Way(Way::Open));
        assert!(matches!(fx.outs.as_slice(), [crate::Out::OpenWallet(w)] if *w == id));
    }
    // A wallet of several keys is no key's account, and opens as the others do.
    let several = TestView::device_on(Network::Testnet)
        .with_selftest_passed()
        .with_loaded_wallet(kits().into_iter().find(|k| k.id == "savings").unwrap());
    let mut state = new(&several);
    let _ = pasted(&mut state, &several, &address(&several, true, 1));
    assert!(ways(&several, &state) == [Press::Way(Way::Open)]);
}

/// Invariant: Your choices names where the checked text came from (typed, scanned, a file by its name); Back from the Result keeps the text and Continue opens the same answer without checking again; Done on the Result ends the flow.
/// Regression: Back from the Result emptied the field and lost the answer, or a file's or a scan's address was named as typed.
/// Owner: app
/// Slow (over 0.1 s): each check derives the first addresses of what is loaded.
#[test]
fn the_result_names_its_source_and_back_keeps_the_text() {
    let (view, file, _) = with_files(view());
    let a = address(&view, false, 3);
    let source = |state: &State| StepFlow::answer(state.inner(), CheckStep::Address);
    let mut state = new(&view);
    let _ = pasted(&mut state, &view, &a);
    assert!(source(&state) == Some(Source::Typed));
    let _ = deliver(&mut state, &view, FlowMsg::Back);
    assert!(state.inner().step() == CheckStep::Address);
    assert_eq!(state.inner().field().secret().as_str(), a);
    faraday_app_test::forget_counts();
    let _ = deliver(&mut state, &view, FlowMsg::Forward);
    assert_eq!(faraday_app_test::counted(), [], "nothing is checked again");
    assert!(state.inner().step() == CheckStep::Result);
    let done = deliver(&mut state, &view, FlowMsg::Forward);
    assert!(matches!(
        done.outs.as_slice(),
        [crate::Out::Leave(Ending::Finished)]
    ));
    let scanned = FlowMsg::Own(CheckOwn::Scanned(SecretText::of(&a)));
    let _ = deliver(&mut state, &view, scanned);
    assert!(source(&state) == Some(Source::Scanned));
    taking(&mut state, &view, file, a.into_bytes());
    assert!(source(&state) == Some(Source::File(Text::of("a.txt"))));
}

/// Invariant: On the Result card no key changes the text checked or its answer; Escape there goes back from a row's answer to the file's list, and otherwise leaves the flow, as Escape on the Address card does.
/// Regression: Keys sent to Check an address while its Result was on show typed into the hidden field and dropped the answer under the card.
/// Owner: app
/// Slow (over 0.1 s): an address and a file's list are each checked.
#[test]
fn keys_on_the_result_change_nothing_and_escape_goes_back_or_leaves() {
    let (view, file, _) = with_files(view());
    let a = address(&view, false, 3);
    let mut state = new(&view);
    let _ = pasted(&mut state, &view, &a);
    let _ = deliver(&mut state, &view, key(Key::Char('x')));
    let _ = deliver(&mut state, &view, key(Key::Backspace));
    assert_eq!(state.inner().field().secret().as_str(), a);
    assert!(state.inner().has_result());
    let left = deliver(&mut state, &view, key(Key::Escape));
    assert!(matches!(
        left.outs.as_slice(),
        [crate::Out::Leave(Ending::Left)]
    ));
    assert!(state.inner().field().is_empty() && !state.inner().has_result());

    taking(
        &mut state,
        &view,
        file,
        format!("{a}\n{}\n", address(&view, true, 6)).into_bytes(),
    );
    let _ = press(&mut state, &view, Press::Row(0));
    let back = deliver(&mut state, &view, key(Key::Escape));
    assert!(back.outs.is_empty());
    assert!(state.inner().list().is_some_and(|l| l.shown.is_none()));
    assert!(state.inner().step() == CheckStep::Result);
}

/// Invariant: A find of a loaded key's address signs a message with that very address: a wallet's receive address by the wallet at its index, its change address and an address of a key's account at the key's full path.
/// Regression: Check an address had no way to Sign a message, or signed at another path or index than the one the address was found at.
/// Owner: app
/// Slow (over 0.1 s): each check derives the wallet's and the key's first addresses.
#[test]
fn a_find_signs_at_the_place_it_was_found() {
    let sign = |view: &TestView, address: &str| {
        let mut state = new(view);
        let _ = pasted(&mut state, view, address);
        assert!(drawn(view, &state).0.contains(&Press::Way(Way::Sign)));
        let mut fx = press(&mut state, view, Press::Way(Way::Sign));
        match fx.outs.pop() {
            Some(crate::Out::SignMessage(at)) => at,
            _ => panic!("Sign asks to sign"),
        }
    };
    let key_at = |at: MessageAt| match at {
        MessageAt::Key { path, address, .. } => (path.to_string(), address.as_str().to_owned()),
        MessageAt::Wallet { .. } => panic!("signed at the key's path"),
    };
    let account = key_at(sign(&abandon(), ABANDON_FIRST));
    assert_eq!(
        account,
        ("84'/0'/0'/0/0".to_owned(), ABANDON_FIRST.to_owned())
    );

    let held = view().with_key(faraday_testkit::test_seeds()[0]);
    let id = held.ctx().view.session.wallets()[0].id;
    let receive = sign(&held, &address(&held, false, 4));
    assert!(matches!(receive, MessageAt::Wallet { wallet, index: 4 } if wallet == id));
    let change = address(&held, true, 5);
    assert_eq!(
        key_at(sign(&held, &change)),
        ("84'/1'/0'/1/5".to_owned(), change)
    );
}

/// Invariant: A find offers no Sign where nothing here can sign for the address alone: a wallet whose key is not loaded, a key held for its backup, a wallet of several keys; a press of it sends nothing.
/// Regression: Sign was offered for an address no loaded key can sign, for a key whose backup is not done, or for a multisig address, which signs no message.
/// Owner: app
/// Slow (over 0.1 s): each check derives the wallet's and the key's first addresses.
#[test]
fn a_find_no_loaded_key_signs_for_offers_no_sign() {
    let savings = kits().into_iter().find(|k| k.id == "savings").unwrap();
    let several = TestView::device_on(Network::Testnet)
        .with_selftest_passed()
        .with_loaded_wallet(savings)
        .with_key(faraday_testkit::test_seeds()[0]);
    let watched = view();
    let of_several = address(&several, false, 3);
    let of_watched = address(&watched, true, 3);
    for (view, address) in [
        (watched, of_watched),
        (abandon().with_held_key(), ABANDON_FIRST.to_owned()),
        (several, of_several),
    ] {
        let mut state = new(&view);
        let _ = pasted(&mut state, &view, &address);
        assert!(state.inner().look().is_some_and(|l| l.found().is_some()));
        assert!(!drawn(&view, &state).0.contains(&Press::Way(Way::Sign)));
        let none = press(&mut state, &view, Press::Way(Way::Sign));
        assert!(none.outs.is_empty() && none.changes.is_empty());
    }
}

/// Invariant: An address of another network in a file's list is refused on its row, which opens no answer, while the others are checked.
/// Regression: An address of another network read as not found, or its row opened an empty answer.
/// Owner: app
/// Slow (over 0.1 s): each check derives the first addresses of what is loaded.
#[test]
fn a_lists_address_of_another_network_opens_no_answer() {
    let (view, file, _) = with_files(view());
    let ours = address(&view, false, 1);
    let mut state = new(&view);
    taking(
        &mut state,
        &view,
        file,
        format!("{ABANDON_FIRST}\n{ours}\n").into_bytes(),
    );
    let rows = &state.inner().list().unwrap().rows;
    assert!(matches!(
        rows[0].outcome,
        Outcome::Unread(Unread::WrongNetwork {
            of: Network::Mainnet,
            here: Network::Testnet
        })
    ));
    assert!(row_look(&state, 1).found().is_some());
    let opens = |p: &Press| matches!(p, Press::Row(_));
    let drawn: Vec<Press> = drawn(&view, &state).0.into_iter().filter(opens).collect();
    assert!(drawn == [Press::Row(1)]);
    let _ = press(&mut state, &view, Press::Row(0));
    assert!(state.inner().list().is_some_and(|l| l.shown.is_none()));
}

/// The characters typed into the field, then Enter.
fn typed_and_entered(state: &mut State, view: &TestView, text: &str) {
    let keys = text.chars().map(Key::Char).chain([Key::Enter]);
    for k in keys {
        let _ = deliver(state, view, key(k));
    }
}

/// Invariant: Of the clipboard and a held file only the one asked for last is read, and neither once the person typed and checked an address; a press on the field takes nothing back.
/// Regression: The clipboard's or a file's late answer took the place of the address checked since, so the answer on show was of another address than the one typed.
/// Owner: app
/// Slow (over 0.1 s): four addresses are checked.
#[test]
fn a_late_paste_or_file_never_replaces_a_newer_check() {
    let (view, file, _) = with_files(
        TestView::demo()
            .with_selftest_passed()
            .with_loaded_wallet(spending()),
    );
    let [typed, clip, held] = [1, 2, 3].map(|i| address(&view, false, i));
    let paste = |state: &mut State| {
        let ask = press(state, &view, Press::Paste).asks.pop().unwrap();
        let clip = SecretText::of(&clip);
        answer(ask, faraday_port::ask::Answer::Clipboard(Ok(clip)))
    };
    let read = |state: &mut State| {
        let mut fx = press(state, &view, Press::File(file));
        let (_, reply) = changed(fx.changes.pop().unwrap());
        let bytes = Bytes::new(held.clone().into_bytes());
        reply(Done::Session(session::Done::TakeFile(Ok(bytes)))).0
    };
    let checked = |state: &State| state.inner().look().map(|l| l.address.as_str().to_owned());
    for ask in [&paste as &dyn Fn(&mut State) -> Msg, &read] {
        let mut state = new(&view);
        let late = ask(&mut state);
        typed_and_entered(&mut state, &view, &typed);
        let _ = deliver(&mut state, &view, late);
        assert_eq!(checked(&state), Some(typed.clone()));
    }
    for (first, last, wanted) in [
        (
            &paste as &dyn Fn(&mut State) -> Msg,
            &read as &dyn Fn(&mut State) -> Msg,
            &held,
        ),
        (&read, &paste, &clip),
    ] {
        let mut state = new(&view);
        let _ = deliver(
            &mut state,
            &view,
            FlowMsg::Own(CheckOwn::Field(FieldMsg::Key(Key::Char('b')))),
        );
        let (late, live) = (first(&mut state), last(&mut state));
        let _ = press(
            &mut state,
            &view,
            Press::Field(faraday_text_field::Press::Field),
        );
        let _ = deliver(&mut state, &view, late);
        let _ = deliver(&mut state, &view, live);
        assert_eq!(checked(&state).as_ref(), Some(wanted));
    }
}

/// The session says `change` of what it holds, and holds what `view` does.
fn told(
    state: &mut State,
    view: &TestView,
    change: session::Changed,
) -> faraday_app_test::Seen<Msg, crate::Out> {
    let notice = Changed::Session(change);
    seen(<Check as Feature>::notice(
        state,
        &Notice::Shared(&notice),
        &view.ctx(),
    ))
}

/// The answer the page says, and whether it is a find.
fn says(view: &TestView, state: &State) -> Option<(bool, String)> {
    drawn(view, state).1
}

/// What the rows of a file's list say, by their order; none with no list on the page.
fn list_says(view: &TestView, state: &State) -> Vec<String> {
    if state.inner().step() != CheckStep::Result {
        return Vec::new();
    }
    view.showing(|v, s| {
        let card = ShowFlow::card(state.inner(), v, s);
        let rows = card.0.iter().filter_map(|b| match b {
            Block::Rows(rows) => Some(rows),
            _ => None,
        });
        rows.flatten()
            .map(|r| r.supporting.as_str().to_owned())
            .collect()
    })
}

/// A device with a key that is not the Spending wallet's own, whose account would hold the
/// wallet's addresses.
fn other_key(network: Network) -> TestView {
    TestView::device_on(network)
        .with_selftest_passed()
        .with_key(faraday_testkit::test_seeds()[1])
}

/// Goes on with a look to its end.
fn looked_to_the_end(
    state: &mut State,
    view: &TestView,
    mut fx: faraday_app_test::Seen<Msg, crate::Out>,
) {
    while let Some(job) = fx.jobs.pop() {
        let m = run(job);
        fx = deliver(state, view, m);
    }
}

/// Invariant: An address not found is said so only beside the keys and wallets it was looked for in: once another comes, with the answer on the page and a look under way or from the card before it, no way back shows the old answer, and Continue checks the address again, its source still named as it was.
/// Regression: The page still said "Not found" of an address of the wallet or the key just loaded, and Look further went on through the old keys alone; the bar's forward arrow, a row of Your choices or Continue brought the old answer back.
/// Owner: app
/// Slow (over 0.1 s): each address is checked with and without its wallet or key.
#[test]
fn a_miss_is_checked_again_once_a_key_or_a_wallet_came() {
    let wallet = other_key(Network::Testnet).with_loaded_wallet(spending());
    let key = other_key(Network::Mainnet).with_key(ABANDON);
    let came_wallet = wallet.ctx().view.session.wallets()[0].id;
    let came_key = key.ctx().view.session.key_ids()[1];
    let came = [
        (
            other_key(Network::Testnet),
            &wallet,
            (|id: &(faraday_kernel::WalletId, faraday_kernel::KeyId)| {
                session::Changed::WalletCame(id.0)
            }) as fn(&_) -> _,
            address(&wallet, false, 0),
        ),
        (
            other_key(Network::Mainnet),
            &key,
            |id| session::Changed::KeyCame(id.1),
            ABANDON_FIRST.to_owned(),
        ),
    ];
    for (before, after, change, text) in came {
        for on_the_result in [true, false] {
            let mut state = new(&before);
            let scanned = FlowMsg::Own(CheckOwn::Scanned(SecretText::of(&text)));
            let _ = deliver(&mut state, &before, scanned);
            assert!(says(&before, &state).is_some_and(|(found, _)| !found));
            let mut look = None;
            if on_the_result {
                look = press(&mut state, &before, Press::LookTo(1)).jobs.pop();
            } else {
                let _ = deliver(&mut state, &before, FlowMsg::Back);
            }
            let fx = told(&mut state, after, change(&(came_wallet, came_key)));
            if let Some(chunk) = look {
                assert_eq!(fx.stops, [LOOK]);
                let late = deliver(&mut state, after, run(chunk));
                assert!(late.jobs.is_empty());
            }
            assert_eq!(says(after, &state), None);
            for way in [FlowMsg::ForwardAgain, FlowMsg::Open(CheckStep::Result)] {
                let _ = deliver(&mut state, after, way);
                assert_eq!(says(after, &state), None);
            }
            let _ = deliver(&mut state, after, FlowMsg::Forward);
            assert!(says(after, &state).is_some_and(|(found, _)| found));
            assert!(state.inner().source() == Some(&Source::Scanned));
        }
    }
}

/// Invariant: A find stays the page's answer, by Back and Continue too, when a wallet is made of it or an unrelated key comes; it goes with the wallet or the key it was found in, and Continue then checks the address again.
/// Regression: An address found by Look further past the first hundred was called "Not found" once its own wallet was made, or stood as a find in a key no longer loaded.
/// Owner: app
/// Slow (over 0.1 s): the address is looked for past the first hundred of the key's four accounts.
#[test]
fn a_find_stands_until_the_wallet_or_the_key_it_was_found_in_leaves() {
    let own = || {
        TestView::device_on(Network::Testnet)
            .with_selftest_passed()
            .with_key(faraday_testkit::test_seeds()[0])
    };
    let made = own().with_loaded_wallet(spending());
    let more = own()
        .with_key(faraday_testkit::test_seeds()[1])
        .with_loaded_wallet(spending());
    let wallet = |v: &TestView| v.ctx().view.session.wallets()[0].id;
    let keys = |v: &TestView| v.ctx().view.session.key_ids();
    let found = |view: &TestView, state: &State| says(view, state).is_some_and(|(f, _)| f);
    let start = own();
    let mut state = new(&start);
    let _ = pasted(&mut state, &start, &address(&made, false, 130));
    let fx = press(&mut state, &start, Press::LookTo(1));
    looked_to_the_end(&mut state, &start, fx);
    assert!(found(&start, &state));
    for (view, change) in [
        (&made, session::Changed::WalletCame(wallet(&made))),
        (&more, session::Changed::KeyCame(keys(&more)[1])),
    ] {
        let _ = told(&mut state, view, change);
        assert!(found(view, &state));
        let _ = deliver(&mut state, view, FlowMsg::Back);
        let _ = deliver(&mut state, view, FlowMsg::Forward);
        assert!(found(view, &state));
    }
    // The key it was found in leaves: the wallet made of it is looked in again.
    let left = other_key(Network::Testnet).with_loaded_wallet(spending());
    let _ = told(&mut state, &left, session::Changed::KeyGone(keys(&more)[0]));
    assert_eq!(says(&left, &state), None);
    let _ = pasted(&mut state, &left, &address(&made, false, 3));
    assert!(found(&left, &state));
    // And the wallet it was found in.
    let none = other_key(Network::Testnet);
    let gone = session::Changed::WalletGone(wallet(&left));
    let _ = told(&mut state, &none, gone);
    assert_eq!(says(&none, &state), None);
    let _ = deliver(&mut state, &none, FlowMsg::Forward);
    assert!(says(&none, &state).is_some_and(|(f, _)| !f));
}

/// Invariant: A file's list says "Not found" only beside the keys and wallets its addresses were looked for in: once a key comes no way back shows the old list, Continue looks for the misses again and keeps each find, one made by Look further too; with nothing loaded it says to load a key or a wallet, until one comes.
/// Regression: The list still said "Not found" of the addresses of a key loaded since, or a find past the first hundred read as not found when the rest was checked again.
/// Owner: app
/// Slow (over 0.1 s): a list is checked, one address looked further for, and the misses checked again.
#[test]
fn a_files_misses_are_checked_again_and_its_finds_kept() {
    let (view, file, _) = with_files(view());
    let both = other_key(Network::Testnet).with_loaded_wallet(spending());
    let other = other_key(Network::Testnet);
    let theirs = crate::accounts::unmade(test_compute(), other.ctx().view.session.keys(), &[])[0]
        .policy
        .address_at(test_compute(), Network::Testnet, false, 2)
        .unwrap();
    let mut state = new(&view);
    let text = format!("{}\n{theirs}\n", address(&view, false, 130));
    taking(&mut state, &view, file, text.into_bytes());
    let _ = press(&mut state, &view, Press::Row(0));
    let fx = press(&mut state, &view, Press::LookTo(1));
    looked_to_the_end(&mut state, &view, fx);
    let _ = press(&mut state, &view, Press::List);
    let before = list_says(&view, &state);
    assert!(before.len() == 2 && before[0] != before[1]);
    let _ = press(&mut state, &view, Press::Row(1));
    let mut fx = press(&mut state, &view, Press::LookTo(1));
    let chunk = fx.jobs.pop().unwrap();
    let came = both.ctx().view.session.key_ids()[0];
    let fx = told(&mut state, &both, session::Changed::KeyCame(came));
    assert_eq!(fx.stops, [LOOK]);
    assert!(deliver(&mut state, &both, run(chunk)).jobs.is_empty());
    for way in [FlowMsg::ForwardAgain, FlowMsg::Open(CheckStep::Result)] {
        let _ = deliver(&mut state, &both, way);
        assert!(says(&both, &state).is_none() && list_says(&both, &state).is_empty());
    }
    let _ = deliver(&mut state, &both, FlowMsg::Forward);
    let after = list_says(&both, &state);
    assert_eq!(after[0], before[0]);
    assert!(after.len() == 2 && after[1] != before[1]);
    let _ = press(&mut state, &both, Press::Row(1));
    assert!(says(&both, &state).is_some_and(|(found, _)| found));
    // Nothing is loaded any more: nothing is said to be found or not.
    let bare = TestView::device_on(Network::Testnet).with_selftest_passed();
    let _ = told(&mut state, &bare, session::Changed::KeyGone(came));
    let _ = deliver(&mut state, &bare, FlowMsg::Forward);
    assert!(list_says(&bare, &state).is_empty() && load_first(&bare, &state));
    let _ = told(&mut state, &both, session::Changed::KeyCame(came));
    assert!(!load_first(&both, &state));
    let _ = deliver(&mut state, &both, FlowMsg::Forward);
    assert_eq!(list_says(&both, &state).len(), 2);
}

/// Whether the page says to load a key or a wallet first.
fn load_first(view: &TestView, state: &State) -> bool {
    view.showing(|v, s| {
        let card = ShowFlow::card(state.inner(), v, s);
        card.0.iter().any(|b| match b {
            Block::Para(p) => p
                .runs
                .iter()
                .any(|(t, _)| t.as_str() == faraday_strings::EN.address_check_load_first),
            _ => false,
        })
    })
}
