//! Check an address's rules: what is searched, what is refused, what a file is read as, how the
//! look further goes on and what a late answer, a lock and a leave leave behind.

use faraday_app_test::{TestView, answer, changed, seen, test_compute, work};
use faraday_bip::keys::Network;
use faraday_kernel::session::{self, FileKind};
use faraday_kernel::shared::{AnyChange, Changed, Done};
use faraday_kernel::{AtLock, Carried, Feature, FileId, FlowMsg, Job, Notice};
use faraday_organisms::content::Block;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_present::{FlowPress, ShowFlow};
use faraday_testkit::{TestWallet, kits};
use faraday_text::secret::SecretText;
use faraday_text_field::Msg as FieldMsg;

use crate::accounts::same_account;
use crate::{
    Check, CheckMsg as Msg, CheckOwn, CheckPress as Press, CheckState as State, FILE_MAX, LOOK,
    Outcome, Secret, Why,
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
    seen(<Check as Feature>::update(state, m, &view.ctx()))
}

/// Invariant: An address of a loaded wallet's first hundred receive or change addresses is found, naming the wallet, the chain and the index; one beyond them is a miss that offers the longer looks.
/// Regression: The first search stopped short of the wallet's change chain or its first hundred indices.
/// Owner: app
#[test]
fn a_wallets_first_hundred_addresses_are_found() {
    let view = view();
    let mut state = new(&view);
    for (change, index) in [(false, 3), (true, 5), (false, 100)] {
        let _ = pasted(&mut state, &view, &address(&view, change, index));
        let found = state.inner().look().and_then(|l| l.found());
        assert!(
            found.is_some_and(|f| f.place == 0 && f.change == change && f.index == index),
            "{change} {index}"
        );
    }
    let _ = pasted(&mut state, &view, &address(&view, false, 150));
    let look = state.inner().look().unwrap();
    assert!(look.found().is_none());
    assert_eq!(
        look.offered().map(|(_, d)| d).collect::<Vec<_>>(),
        [1_000, 10_000]
    );
}

/// Invariant: The look further goes on from where the first search ended, a chunk at a time, through the change chain too, and ends on a find.
/// Regression: The chunks skipped the change chain, or ended without a find that lay past the first hundred.
/// Owner: app
#[test]
fn the_look_further_finds_an_address_past_the_first_hundred() {
    let view = view();
    let mut state = new(&view);
    let _ = pasted(&mut state, &view, &address(&view, true, 150));
    let mut fx = press(&mut state, &view, Press::LookTo(1));
    let mut chunks = 0;
    while let Some(job) = fx.jobs.pop() {
        chunks += 1;
        assert!(chunks < 20);
        let m = run(job);
        fx = deliver(&mut state, &view, m);
    }
    let found = state.inner().look().and_then(|l| l.found());
    assert!(found.is_some_and(|f| f.change && f.index == 150));
    assert!(!state.inner().look().unwrap().running());
}

/// Invariant: Stop keeps the indices already looked at, and a chunk answered after a Stop or for an earlier look moves nothing and asks for nothing.
/// Regression: A chunk that came back after Stop moved the new look on from its own place.
/// Owner: app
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
    assert!(state.inner().look().unwrap().ended());
    let late = deliver(&mut state, &none, run(job));
    assert!(late.jobs.is_empty());
}

/// Invariant: Leaving the page stops a look under way where it is, for the address checked and for a row of a file's list: the text and the answer so far stay, the look is offered again and its late chunk is dropped.
/// Regression: The person came back to a Result card with no answer on it, or to a row that said it was looking when nothing was.
/// Owner: app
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

/// Invariant: With no wallet loaded nothing is searched and the page says to load one, rather than saying the address was not found.
/// Regression: An address checked with no wallet loaded read as a miss.
/// Owner: app
#[test]
fn nothing_is_searched_without_a_wallet() {
    let bare = TestView::device_on(Network::Testnet).with_selftest_passed();
    let a = address(&view(), false, 0);
    let mut state = new(&bare);
    let _ = pasted(&mut state, &bare, &a);
    assert!(state.inner().look().is_none() && state.inner().load_first());
}

/// Invariant: Text that holds a secret is refused naming it, and the field is emptied so nothing of it stays.
/// Regression: A pasted seed's words stayed in the field, or were checked as text.
/// Owner: app
#[test]
fn a_secret_is_refused_and_the_field_emptied() {
    let view = view();
    let mut state = new(&view);
    let _ = pasted(&mut state, &view, &address(&view, false, 0));
    assert!(state.holds().typed);
    let _ = pasted(&mut state, &view, WORDS);
    assert_eq!(state.inner().refusal(), Some(Why::Secret(Secret::Words)));
    assert!(state.inner().field().is_empty() && state.inner().look().is_none());
    assert!(!state.holds().typed);
}

/// Invariant: A private key that is the address of a payment link with a query is refused naming it, and the field is emptied.
/// Regression: The shared check does not split a link's address from its query, so the key was kept in the field.
/// Owner: app
#[test]
fn a_key_in_a_payment_link_is_refused() {
    let view = view();
    let mut state = new(&view);
    for link in [
        "bitcoin:5HueCGU8rMjxEXxiPuD5BDku4MkFqeZyd4dZ1jvhTVqvbTLvyTJ?amount=1",
        "bitcoin:5HueCGU8rMjxEXxiPuD5BDku4MkFqeZyd4dZ1jvhTVqvbTLvyTJ?label=a&amount=1",
    ] {
        let _ = pasted(&mut state, &view, link);
        assert_eq!(
            state.inner().refusal(),
            Some(Why::Secret(Secret::PrivateKey)),
            "{link}"
        );
        assert!(
            state.inner().field().is_empty() && !state.holds().typed,
            "{link}"
        );
    }
}

/// Invariant: After a lock the typed text is gone, whatever page the person was on.
/// Regression: A lock left an address, or a secret mistyped into the field, in the state.
/// Owner: app
#[test]
fn a_lock_wipes_the_typed_text() {
    let view = view();
    let mut state = new(&view);
    let _ = pasted(&mut state, &view, &address(&view, false, 0));
    assert!(state.holds().typed);
    state.at_lock();
    assert!(state.inner().field().is_empty());
    assert!(!state.holds().typed && !state.holds().session && !state.holds().kept);
}

/// Invariant: White space is no character of the field, Enter checks the text, and typing on the Address card after Back forgets the result.
/// Regression: A space typed into the field was taken, or an edited address kept the old result.
/// Owner: app
#[test]
fn the_field_takes_no_white_space_and_enter_checks() {
    let view = view();
    let mut state = new(&view);
    let a = address(&view, false, 2);
    let key = |state: &mut State, k: Key| {
        let _ = deliver(
            state,
            &view,
            FlowMsg::Own(CheckOwn::Field(FieldMsg::Key(k))),
        );
    };
    for c in a.chars() {
        key(&mut state, Key::Char(c));
        key(&mut state, Key::Char(' '));
    }
    assert_eq!(state.inner().field().secret().as_str(), a);
    key(&mut state, Key::Enter);
    assert!(state.inner().look().and_then(|l| l.found()).is_some());
    let _ = deliver(&mut state, &view, FlowMsg::Back);
    key(&mut state, Key::Backspace);
    assert!(state.inner().look().is_none());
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

/// Invariant: A file's answer that belongs to an earlier press is dropped: only the file last asked for is read.
/// Regression: A slow answer for the first file was read after the person had chosen another.
/// Owner: app
#[test]
fn a_file_answer_of_an_earlier_ask_is_dropped() {
    let (view, a, _) = with_files(view());
    let ids: Vec<FileId> = view
        .ctx()
        .view
        .session
        .inbox()
        .iter()
        .map(|f| f.id)
        .collect();
    let mut state = new(&view);
    let mut first = press(&mut state, &view, Press::File(a));
    let _ = press(&mut state, &view, Press::File(ids[1]));
    let (_, reply) = changed(first.changes.pop().unwrap());
    let text = address(&view, false, 1).into_bytes();
    let (late, _) = reply(Done::Session(session::Done::TakeFile(Ok(Bytes::new(text)))));
    let _ = deliver(&mut state, &view, late);
    assert!(state.inner().look().is_none() && state.inner().refusal().is_none());
}

/// Invariant: With a key loaded and no wallet, an address of the key's standard account (BIP-84 account 0, the published first receive address of the abandon-about words) is found and named as the key's account, not as a wallet; an address of no account is a miss.
/// Regression: A loaded key with no wallet was told to load a wallet, or its standard accounts were not searched.
/// Owner: app
#[test]
fn a_loaded_keys_standard_account_is_found() {
    let seed = faraday_testkit::TestSeed {
        name: "abandon",
        words: WORDS,
    };
    let view = TestView::device_on(Network::Mainnet)
        .with_selftest_passed()
        .with_key(seed);
    let mut state = new(&view);
    let _ = pasted(
        &mut state,
        &view,
        "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu",
    );
    let found = state.inner().look().and_then(|l| l.found());
    assert!(found.is_some_and(|f| f.account && !f.change && f.index == 0));
    assert!(!state.inner().load_first());
    // An address of no account is a miss, not an error.
    let _ = pasted(&mut state, &view, "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa");
    assert!(state.inner().look().is_some_and(|l| l.found().is_none()));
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

/// Invariant: A missed address draws the longer looks and no Stop; the look pressed draws Stop in their place, and when it finds the address the card says where and offers no look.
/// Regression: The page drew the looks of a find, or a look under way offered the looks again instead of Stop.
/// Owner: app
#[test]
fn the_looks_drawn_are_the_ones_that_can_be_pressed_and_a_find_ends_them() {
    let view = view();
    let mut state = new(&view);
    let _ = pasted(&mut state, &view, &address(&view, true, 150));
    let (presses, card) = drawn(&view, &state);
    assert_eq!(card, Some((false, "Not found".to_owned())));
    assert!(presses.contains(&Press::LookTo(1)) && presses.contains(&Press::LookTo(2)));
    assert!(!presses.contains(&Press::Stop));
    let mut fx = press(&mut state, &view, Press::LookTo(1));
    let (presses, _) = drawn(&view, &state);
    assert!(presses.contains(&Press::Stop));
    assert!(!presses.contains(&Press::LookTo(1)));
    while let Some(job) = fx.jobs.pop() {
        let m = run(job);
        fx = deliver(&mut state, &view, m);
    }
    let (presses, card) = drawn(&view, &state);
    assert!(card.is_some_and(|(found, head)| found && head.starts_with("Found in ")));
    assert!(
        !presses
            .iter()
            .any(|p| matches!(p, Press::LookTo(_) | Press::Stop))
    );
}

/// Invariant: A find in a loaded key's standard account says it is the key's account, and a file's text files are drawn to choose from while the field is empty, each pressing to read that file.
/// Regression: A key's account was worded as a wallet's, or the waiting files were not drawn once the field was empty.
/// Owner: app
#[test]
fn a_key_account_is_worded_as_the_keys_and_waiting_files_are_drawn() {
    let seed = faraday_testkit::TestSeed {
        name: "abandon",
        words: WORDS,
    };
    let view = TestView::device_on(Network::Mainnet)
        .with_selftest_passed()
        .with_key(seed);
    let mut state = new(&view);
    let _ = pasted(
        &mut state,
        &view,
        "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu",
    );
    let (_, card) = drawn(&view, &state);
    assert!(card.is_some_and(|(found, head)| found && head.starts_with("Found in key ")));
    let (view, text, _) = with_files(view);
    let (presses, _) = drawn(&view, &new(&view));
    assert!(presses.contains(&Press::File(text)));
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
        faraday_kernel::session::AddRefusal::Refused(faraday_keys::Refusal::Words(
            faraday_text::Text::of("x"),
        )),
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

/// Invariant: The answer to a Make is worded only in the check that asked it: a new check (a paste, a scan, Another) between the ask and a refusing answer drops the answer, and a Make pressed again clears the earlier refusal, so a made wallet is never drawn under "Not made yet".
/// Regression: A late refusal of the first find's Make was worded under the next check's field, and a refusal stayed on the page after a later Make succeeded.
/// Owner: app
#[test]
fn a_makes_answer_is_worded_in_its_own_check_and_a_new_make_clears_the_refusal() {
    let view = abandon();
    let mut state = new(&view);
    let _ = pasted(&mut state, &view, ABANDON_FIRST);
    let mut fx = press(&mut state, &view, Press::Way(crate::Way::Make));
    let (_, reply) = changed(fx.changes.pop().unwrap());
    // Another address is checked before the answer comes.
    let _ = pasted(&mut state, &view, "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa");
    let (late, _) = reply(refused());
    let _ = deliver(&mut state, &view, late);
    assert_eq!(state.inner().refusal(), None);
    // A refusal, then a Make that is pressed again: the refusal is gone with the press.
    let _ = pasted(&mut state, &view, ABANDON_FIRST);
    let mut fx = press(&mut state, &view, Press::Way(crate::Way::Make));
    let (_, reply) = changed(fx.changes.pop().unwrap());
    let (msg, _) = reply(refused());
    let _ = deliver(&mut state, &view, msg);
    assert_eq!(state.inner().refusal(), Some(Why::NotMade));
    let fx = press(&mut state, &view, Press::Way(crate::Way::Make));
    assert_eq!(fx.changes.len(), 1);
    assert_eq!(state.inner().refusal(), None);
}

/// Invariant: Make from a find is refused, as Explore's is, when the key of the account is no longer loaded: nothing is sent to the session and the page says to load a key.
/// Regression: Make added a "made here" wallet of a key that had left the session, with no check of the key or its first address.
/// Owner: app
#[test]
fn a_make_of_a_key_that_left_is_refused_before_the_session() {
    let with_key = abandon();
    let mut state = new(&with_key);
    let _ = pasted(&mut state, &with_key, ABANDON_FIRST);
    let without = TestView::device_on(Network::Mainnet).with_selftest_passed();
    let fx = press(&mut state, &without, Press::Way(crate::Way::Make));
    assert!(fx.changes.is_empty());
    assert!(matches!(
        state.inner().make_why(),
        Some(crate::explore::state::MakeWhy::NotLoaded)
    ));
}

/// Invariant: A find of a file's list, opened from its row, offers neither Open the wallet nor Make a wallet, and pressing them does nothing.
/// Regression: A row's find offered Open and Make, which `main` offered only on a check of one address.
/// Owner: app
#[test]
fn a_file_rows_find_offers_no_way_over() {
    let (view, a, _) = with_files(view());
    let first = address(&view, false, 5);
    let second = address(&view, true, 6);
    let mut state = new(&view);
    taking(
        &mut state,
        &view,
        a,
        format!("{first}\n{second}\n").into_bytes(),
    );
    let _ = press(&mut state, &view, Press::Row(0));
    assert!(row_look(&state, 0).found().is_some());
    let (presses, _) = drawn(&view, &state);
    assert!(!presses.contains(&Press::Way(crate::Way::Open)));
    assert!(!presses.contains(&Press::Way(crate::Way::Make)));
    let none = press(&mut state, &view, Press::Way(crate::Way::Open));
    assert!(none.outs.is_empty() && none.changes.is_empty());
}

/// Invariant: A find in a loaded wallet draws Open the wallet and presses to the kernel's open of that wallet; a find in a key's account no wallet is made from draws Make a wallet, which sends one AddWallet of that account, drawing no Open; a refused make is worded under the field, and the answer of a make that a leave came after is dropped.
/// Regression: A find offered no way over, or Make was offered for an account a wallet already is, or a late answer was worded as a refusal on the next check.
/// Owner: app
#[test]
fn a_find_opens_its_wallet_or_makes_one_of_its_account() {
    let view = view();
    let id = view.ctx().view.session.wallets()[0].id;
    let mut state = new(&view);
    let _ = pasted(&mut state, &view, &address(&view, false, 3));
    let (presses, _) = drawn(&view, &state);
    assert!(presses.contains(&Press::Way(crate::Way::Open)));
    assert!(!presses.contains(&Press::Way(crate::Way::Make)));
    let fx = press(&mut state, &view, Press::Way(crate::Way::Open));
    assert!(matches!(fx.outs.as_slice(), [crate::Out::OpenWallet(w)] if *w == id));
    // A press of a way the find does not offer does nothing.
    let none = press(&mut state, &view, Press::Way(crate::Way::Make));
    assert!(none.changes.is_empty() && none.outs.is_empty());

    let view = TestView::device_on(Network::Mainnet)
        .with_selftest_passed()
        .with_key(faraday_testkit::TestSeed {
            name: "abandon",
            words: WORDS,
        });
    let mut state = new(&view);
    let _ = pasted(
        &mut state,
        &view,
        "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu",
    );
    let (presses, _) = drawn(&view, &state);
    assert!(presses.contains(&Press::Way(crate::Way::Make)));
    assert!(!presses.contains(&Press::Way(crate::Way::Open)));
    let mut fx = press(&mut state, &view, Press::Way(crate::Way::Make));
    assert_eq!(fx.changes.len(), 1);
    let (change, reply) = changed(fx.changes.pop().unwrap());
    // The change is the wallet of the account found, made here.
    let found = state.inner().look().unwrap().found().unwrap().place;
    assert!(matches!(
        &change,
        AnyChange::Session(session::Change::AddWallet(add))
            if add.source == session::WalletSource::Made
                && same_account(&add.policy, state.inner().look().unwrap().policy_at(found).unwrap())
    ));
    let (msg, _) = reply(refused());
    let _ = deliver(&mut state, &view, msg);
    assert_eq!(state.inner().refusal(), Some(Why::NotMade));
    // A leave comes between the ask and its answer: the answer belongs to no ask.
    let _ = pasted(
        &mut state,
        &view,
        "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu",
    );
    let mut fx = press(&mut state, &view, Press::Way(crate::Way::Make));
    let (_, reply) = changed(fx.changes.pop().unwrap());
    let _ = seen(<Check as Feature>::notice(
        &mut state,
        &Notice::Left,
        &view.ctx(),
    ));
    let (late, _) = reply(refused());
    let _ = deliver(&mut state, &view, late);
    assert_eq!(state.inner().refusal(), None);
}

/// Invariant: A checked address opens the Result card, and Your choices names where its text came from (typed, scanned) and never the text; Back returns to the Address with the text kept, Continue there opens the same answer without checking again, and Done on the Result ends the flow.
/// Regression: Your choices showed the text checked, which may be a mistyped secret, or Back from the Result emptied the field and lost the answer.
/// Owner: app
#[test]
fn the_result_names_its_source_and_back_keeps_the_text() {
    use faraday_kernel::{Ending, StepFlow};

    use crate::{CheckStep, Source};

    let view = view();
    let a = address(&view, false, 3);
    let mut state = new(&view);
    let _ = pasted(&mut state, &view, &a);
    assert!(state.inner().step() == CheckStep::Result);
    assert!(StepFlow::answer(state.inner(), CheckStep::Address) == Some(Source::Typed));
    let _ = deliver(&mut state, &view, FlowMsg::Back);
    assert!(state.inner().step() == CheckStep::Address);
    assert_eq!(state.inner().field().secret().as_str(), a);
    let again = deliver(&mut state, &view, FlowMsg::Forward);
    assert!(again.jobs.is_empty() && state.inner().step() == CheckStep::Result);
    assert!(state.inner().look().and_then(|l| l.found()).is_some());
    let done = deliver(&mut state, &view, FlowMsg::Forward);
    assert!(matches!(
        done.outs.as_slice(),
        [crate::Out::Leave(Ending::Finished)]
    ));
    let _ = deliver(
        &mut state,
        &view,
        FlowMsg::Own(CheckOwn::Scanned(SecretText::of(&a))),
    );
    assert!(StepFlow::answer(state.inner(), CheckStep::Address) == Some(Source::Scanned));
}

/// Invariant: On the Result card no key changes the text checked or its answer; Escape there goes back from a row's answer to the file's list, and otherwise leaves the flow, as Escape on the Address card does.
/// Regression: Keys sent to Check an address while its Result was on show typed into the hidden field and dropped the answer under the card.
/// Owner: app
#[test]
fn keys_on_the_result_change_nothing_and_escape_goes_back_or_leaves() {
    use faraday_kernel::Ending;

    use crate::CheckStep;

    let key = |state: &mut State, view: &TestView, k: Key| {
        deliver(state, view, FlowMsg::Own(CheckOwn::Field(FieldMsg::Key(k))))
    };
    let view = view();
    let a = address(&view, false, 3);
    let mut state = new(&view);
    let _ = pasted(&mut state, &view, &a);
    let _ = key(&mut state, &view, Key::Char('x'));
    let _ = key(&mut state, &view, Key::Backspace);
    assert_eq!(state.inner().field().secret().as_str(), a);
    assert!(state.inner().look().and_then(|l| l.found()).is_some());
    let left = key(&mut state, &view, Key::Escape);
    assert!(matches!(
        left.outs.as_slice(),
        [crate::Out::Leave(Ending::Left)]
    ));
    assert!(state.inner().field().is_empty() && state.inner().step() == CheckStep::Address);

    let (view, file, _) = with_files(view);
    let first = address(&view, false, 5);
    let second = address(&view, true, 6);
    let mut state = new(&view);
    taking(
        &mut state,
        &view,
        file,
        format!("{first}\n{second}\n").into_bytes(),
    );
    let _ = press(&mut state, &view, Press::Row(0));
    let back = key(&mut state, &view, Key::Escape);
    assert!(back.outs.is_empty());
    assert!(state.inner().list().is_some_and(|l| l.shown.is_none()));
    assert!(state.inner().step() == CheckStep::Result);
}

/// Invariant: A find in the standard account of a loaded key draws Sign a message with this address, and its press asks the signing area to sign at the key's full path for that very address; a find in a wallet whose key is not loaded, and a row of a file's list, draw no Sign and a press of it sends nothing; nor does a find of a key held for its backup.
/// Regression: Check an address had no way to Sign a message, or offered it for an address no loaded key can sign, or sent a path other than the one the address was found at.
/// Owner: app
#[test]
fn a_find_of_a_loaded_keys_address_offers_sign_at_its_path() {
    let view = abandon();
    let mut state = new(&view);
    let _ = pasted(&mut state, &view, ABANDON_FIRST);
    let (presses, _) = drawn(&view, &state);
    assert!(presses.contains(&Press::Way(crate::Way::Sign)));
    let fx = press(&mut state, &view, Press::Way(crate::Way::Sign));
    match fx.outs.as_slice() {
        [crate::Out::SignMessage(session::MessageAt::Key { path, address, .. })] => {
            assert_eq!(path.to_string(), "84'/0'/0'/0/0");
            assert_eq!(address.as_str(), ABANDON_FIRST);
        }
        _ => panic!("Sign asks to sign at the key's path"),
    }

    // The Spending wallet's key is not loaded here: its address signs nothing.
    let watched = self::view();
    let mut state = new(&watched);
    let _ = pasted(&mut state, &watched, &address(&watched, true, 3));
    let (presses, _) = drawn(&watched, &state);
    assert!(!presses.contains(&Press::Way(crate::Way::Sign)));
    let none = press(&mut state, &watched, Press::Way(crate::Way::Sign));
    assert!(none.outs.is_empty() && none.changes.is_empty());

    // A key held for its backup signs nothing yet.
    let held = abandon().with_held_key();
    let mut state = new(&held);
    let _ = pasted(&mut state, &held, ABANDON_FIRST);
    let (presses, _) = drawn(&held, &state);
    assert!(!presses.contains(&Press::Way(crate::Way::Sign)));

    // A row of a file's list (two addresses: one alone is checked as typed) offers no Sign, as
    // it offers no way over.
    let (view, a, _) = with_files(abandon());
    let mut state = new(&view);
    taking(
        &mut state,
        &view,
        a,
        format!("{ABANDON_FIRST}\n1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa\n").into_bytes(),
    );
    let _ = press(&mut state, &view, Press::Row(0));
    let (presses, _) = drawn(&view, &state);
    assert!(!presses.contains(&Press::Way(crate::Way::Sign)));
}

/// The characters typed into the field, then Enter.
fn typed_and_entered(state: &mut State, view: &TestView, text: &str) {
    let keys = text.chars().map(Key::Char).chain([Key::Enter]);
    for k in keys {
        let _ = deliver(state, view, FlowMsg::Own(CheckOwn::Field(FieldMsg::Key(k))));
    }
}

/// Invariant: Of the clipboard and a held file only the one asked for last is read, and neither once the person typed and checked an address; a press on the field takes nothing back.
/// Regression: The clipboard's or a file's late answer took the place of the address checked since, so the answer on show was of another address than the one typed.
/// Owner: app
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

/// Invariant: An address not found is checked again by Continue once a key or a wallet came into the session, its source still named as it was.
/// Regression: Continue showed the old "Not found" for an address of the wallet or the key just loaded, until the text was typed again.
/// Owner: app
#[test]
fn an_address_is_checked_again_once_a_key_or_a_wallet_came() {
    let bare = |network| {
        TestView::device_on(network)
            .with_selftest_passed()
            // Not the Spending wallet's own key, whose account would hold the address.
            .with_key(faraday_testkit::test_seeds()[1])
    };
    let wallet = bare(Network::Testnet).with_loaded_wallet(spending());
    let key = bare(Network::Mainnet).with_key(ABANDON);
    let came_wallet = wallet.ctx().view.session.wallets()[0].id;
    let came_key = key.ctx().view.session.key_ids()[1];
    for (before, after, came, text) in [
        (
            bare(Network::Testnet),
            &wallet,
            session::Changed::WalletCame(came_wallet),
            address(&wallet, false, 0),
        ),
        (
            bare(Network::Mainnet),
            &key,
            session::Changed::KeyCame(came_key),
            ABANDON_FIRST.to_owned(),
        ),
    ] {
        let mut state = new(&before);
        let scanned = FlowMsg::Own(CheckOwn::Scanned(SecretText::of(&text)));
        let _ = deliver(&mut state, &before, scanned);
        assert!(state.inner().look().is_some_and(|l| l.found().is_none()));
        let _ = <Check as Feature>::notice(
            &mut state,
            &Notice::Shared(&Changed::Session(came)),
            &after.ctx(),
        );
        let _ = deliver(&mut state, after, FlowMsg::Back);
        let _ = deliver(&mut state, after, FlowMsg::Forward);
        assert!(state.inner().look().is_some_and(|l| l.found().is_some()));
        assert!(state.inner().source() == Some(&crate::Source::Scanned));
    }
}
