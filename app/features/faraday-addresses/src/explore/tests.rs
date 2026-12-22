//! Explore's rules: what a path gives, the list and the search, the eyes and what a step change,
//! Hide, a leave and a lock leave of them, the paste, the wallet made and a late answer.

use faraday_app_test::{Seen, TestView, answer, changed, seen, work};
use faraday_bip::keys::Network;
use faraday_kernel::session;
use faraday_kernel::shared::Done;
use faraday_kernel::{AtLock, CodeOf, Feature, Notice};
use faraday_port::ask::Answer;
use faraday_testkit::{TestSeed, kits};
use faraday_text::secret::SecretText;
use faraday_text_field::Msg as FieldMsg;

use super::ExplorePress as X;
use super::find::FIND;
use crate::explore::{Eye, Tab};
use crate::{Addresses, Msg, Out, Press, State, Why};

const WORDS: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
/// The BIP-84 test vector's first receive address of the abandon-about words, then the second.
const FIRST: &str = "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu";
const SECOND: &str = "bc1qnjg0jd8228aq7egyzacy8cys3knf9xvrerkf9g";
/// Its first change address.
const CHANGE: &str = "bc1q8c6fshw2dlwun7ekn9qwf37cu2rn755upcp6el";

fn view() -> TestView {
    TestView::device_on(Network::Mainnet)
        .with_selftest_passed()
        .with_key(TestSeed {
            name: "abandon",
            words: WORDS,
        })
}

/// A desktop view, which has a clipboard.
fn desktop() -> TestView {
    TestView::demo().with_selftest_passed().with_key(TestSeed {
        name: "abandon",
        words: WORDS,
    })
}

fn press(state: &mut State, view: &TestView, p: X) -> Seen<Msg, Out> {
    seen(Addresses::update(
        state,
        Press::Explore(p).into(),
        &view.ctx(),
    ))
}

/// The device check's answer to the reveal `seen` asked, as the wallets area routes it, when it
/// asked one.
fn answered(state: &mut State, view: &TestView, seen: &Seen<Msg, Out>) {
    if let [Out::Reveal(gate)] = seen.outs.as_slice() {
        let answer = faraday_kernel::reveal::Answer::cleared(*gate);
        let _ = deliver(state, view, Msg::Revealed(answer));
    }
}

/// An eye pressed, and the device check's answer to its ask.
fn eye(state: &mut State, view: &TestView, e: Eye) {
    let seen = press(state, view, X::Eye(e));
    answered(state, view, &seen);
}

fn deliver(state: &mut State, view: &TestView, m: Msg) -> Seen<Msg, Out> {
    seen(Addresses::update(state, m, &view.ctx()))
}

fn notice(state: &mut State, view: &TestView, n: Notice<'_>) -> Seen<Msg, Out> {
    seen(Addresses::notice(state, &n, &view.ctx()))
}

/// The page opened on its first page, as its opener does.
fn opened(view: &TestView) -> State {
    let mut state = State::new();
    let _ = press(&mut state, view, X::Page(Tab::Path));
    state
}

fn typed(state: &mut State, view: &TestView, text: &str) {
    for c in text.chars() {
        let m = Msg::PathField(FieldMsg::Key(faraday_port::event::Key::Char(c)));
        let _ = deliver(state, view, m);
    }
}

/// Every labelled value the page shows, secrets included, address groups closed up.
fn shown(view: &TestView, state: &State) -> Vec<(String, String)> {
    view.showing(|v, s| {
        let m = Addresses::present_explore(state, v, s);
        m.items
            .iter()
            .flat_map(|i| match i {
                crate::explore::present::Item::Fact { label, value, .. }
                | crate::explore::present::Item::Address { label, value, .. } => {
                    vec![((*label).to_owned(), value.as_str().replace(' ', ""))]
                }
                crate::explore::present::Item::Found { label, address, .. } => {
                    vec![(label.as_str().to_owned(), address.as_str().to_owned())]
                }
                crate::explore::present::Item::Table { lines, .. } => lines
                    .iter()
                    .map(|l| {
                        (
                            l.index.as_str().to_owned(),
                            l.address.as_str().replace(' ', ""),
                        )
                    })
                    .collect(),
                crate::explore::present::Item::Secret { label, value } => {
                    vec![(label.as_str().to_owned(), value.as_str().to_owned())]
                }
                _ => Vec::new(),
            })
            .collect()
    })
}

fn has(rows: &[(String, String)], needle: &str) -> bool {
    rows.iter().any(|(_, v)| v.contains(needle))
}

/// The presses the page draws, in the order drawn.
fn drawn(view: &TestView, state: &State) -> Vec<Press> {
    view.showing(|v, s| {
        let m = Addresses::present_explore(state, v, s);
        faraday_app_test::hits_of((480, 4000), |ui| Addresses::draw_explore(&m, ui))
            .into_iter()
            .map(|h| h.press)
            .collect()
    })
}

fn run_all(state: &mut State, view: &TestView, mut fx: Seen<Msg, Out>) {
    let mut n = 0;
    while let Some(job) = fx.jobs.pop() {
        n += 1;
        assert!(n < 200);
        let (_, m) = work(job);
        fx = deliver(state, view, m);
    }
}

/// Invariant: Opened, Explore gives the first BIP-84 receive address of a loaded key at the first preset and the published second one at a typed path, an index step moves the last level, and a path that is no path gives no address and says why.
/// Regression: The reading was worked out for the key's path before the one typed, or a typed path was read without its `h` or `'`.
/// Owner: app
#[test]
fn a_path_gives_the_published_addresses() {
    let view = view();
    let mut state = opened(&view);
    assert!(has(&shown(&view, &state), FIRST));
    typed(&mut state, &view, "");
    let _ = press(&mut state, &view, X::Index(1));
    assert!(has(&shown(&view, &state), SECOND));
    let _ = press(&mut state, &view, X::Index(-1));
    assert!(has(&shown(&view, &state), FIRST));
    typed(&mut state, &view, "/");
    assert!(!has(&shown(&view, &state), FIRST));
    assert!(drawn(&view, &state).contains(&Press::Explore(X::Preset(0))));
}

/// Invariant: Explore draws the address, the public key and the extended key at the path each as a row that opens its code, and a row's press asks for that value as the page reads it now; a path that reads nothing offers no code and asks for none.
/// Regression: A value is drawn as a fact that offers no code, or the press shows the code of the reading before an index step.
/// Owner: app
#[test]
fn each_value_at_the_path_opens_its_code() {
    let view = view();
    let mut state = opened(&view);
    let presses = drawn(&view, &state);
    for of in [CodeOf::Address, CodeOf::PublicKey, CodeOf::ExtendedKey] {
        assert!(presses.contains(&Press::Explore(X::Code(of))), "{of:?}");
    }
    let code = |state: &mut State| {
        press(state, &view, X::Code(CodeOf::Address))
            .outs
            .into_iter()
            .map(|o| match o {
                Out::Code(CodeOf::Address, text) => text.as_str().to_owned(),
                _ => String::new(),
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(code(&mut state), [FIRST]);
    let _ = press(&mut state, &view, X::Index(1));
    assert_eq!(code(&mut state), [SECOND]);
    let xpub = press(&mut state, &view, X::Code(CodeOf::ExtendedKey)).outs;
    assert!(
        matches!(xpub.as_slice(), [Out::Code(CodeOf::ExtendedKey, t)] if t.as_str().starts_with("xpub"))
    );
    typed(&mut state, &view, "/");
    assert!(code(&mut state).is_empty());
    assert!(
        !drawn(&view, &state)
            .iter()
            .any(|p| matches!(p, Press::Explore(X::Code(_))))
    );
}

/// Invariant: The Addresses page lists ten addresses of the path's account from the first index on the chosen chain, and stepping and the change chain move the list; a multisig path has no account and no list.
/// Regression: The list showed the receive chain on the change press, or a step past the last page wrapped.
/// Owner: app
#[test]
fn the_list_pages_over_the_accounts_chains() {
    let view = view();
    let mut state = opened(&view);
    let _ = press(&mut state, &view, X::Page(Tab::Addresses));
    let rows = shown(&view, &state);
    assert!(has(&rows, FIRST) && has(&rows, SECOND));
    let _ = press(&mut state, &view, X::Chain(true));
    assert!(has(&shown(&view, &state), CHANGE));
    let _ = press(&mut state, &view, X::Step(1));
    assert!(!has(&shown(&view, &state), CHANGE));
    let _ = press(&mut state, &view, X::Page(Tab::Path));
    let _ = press(&mut state, &view, X::Preset(4));
    let _ = press(&mut state, &view, X::Page(Tab::Addresses));
    assert!(shown(&view, &state).iter().all(|(l, _)| l != "Receive"));
}

fn search_for(state: &mut State, view: &TestView, text: &str) -> Seen<Msg, Out> {
    let _ = press(state, view, X::Page(Tab::Find));
    for c in text.chars() {
        let m = Msg::QueryField(FieldMsg::Key(faraday_port::event::Key::Char(c)));
        let _ = deliver(state, view, m);
    }
    press(state, view, X::Search)
}

/// Invariant: A search of the account for part of an address goes through its chunks and lists the address where it lies, receive or change, and a whole address ends it there.
/// Regression: A match on the change chain was skipped, or the search went on past a whole address.
/// Owner: app
#[test]
fn a_search_finds_the_address_in_its_chain() {
    let view = view();
    let mut state = opened(&view);
    let fx = search_for(&mut state, &view, CHANGE);
    run_all(&mut state, &view, fx);
    let s = state.explore().search().unwrap();
    assert_eq!(s.matched, 1);
    assert!(s.found[0].change && s.found[0].index == 0);
    assert!(!s.running());
    let mut state = opened(&view);
    let fx = search_for(&mut state, &view, "qnjg0jd8");
    run_all(&mut state, &view, fx);
    assert!(
        state
            .explore()
            .search()
            .unwrap()
            .found
            .iter()
            .any(|m| !m.change && m.index == 1)
    );
}

/// Invariant: A found address is handed to the page whole with the bytes of it that are the text searched for, in either case for a bech32 address, so the part that matched is drawn marked.
/// Regression: A found address's matching part was not marked: the page drew the address as one text, so the person could not see where the text lay in it (main 254930c64).
/// Owner: app
#[test]
fn a_found_address_names_the_part_that_matched() {
    let view = view();
    let found = |query: &str| {
        let mut state = opened(&view);
        let fx = search_for(&mut state, &view, query);
        run_all(&mut state, &view, fx);
        view.showing(|v, s| {
            Addresses::present_explore(&state, v, s)
                .items
                .iter()
                .filter_map(|i| match i {
                    crate::explore::present::Item::Found { address, mark, .. } => {
                        Some((address.as_str().to_owned(), *mark))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        })
    };
    let part = &CHANGE[20..27];
    let one = found(part);
    assert_eq!(one.len(), 1);
    let (address, (from, to)) = &one[0];
    assert_eq!(address, CHANGE);
    assert_eq!(&address[*from..*to], part);
    // Typed in capitals, a bech32 address still marks where it lies.
    let (address, (from, to)) = &found(&part.to_ascii_uppercase())[0];
    assert_eq!(address[*from..*to].to_ascii_lowercase(), part);
    // The whole address marks the whole address.
    let (address, (from, to)) = &found(CHANGE)[0];
    assert_eq!((*from, *to), (0, address.len()));
}

/// Invariant: A chunk of a search that was answered after a letter was typed, a depth chosen, a Stop or a leave moves nothing and asks for nothing.
/// Regression: A late chunk went on with the new search from the old one's place.
/// Owner: app
#[test]
fn a_late_chunk_of_a_search_is_dropped() {
    let view = view();
    let mut state = opened(&view);
    let mut fx = search_for(&mut state, &view, "zzzz");
    let late = work(fx.jobs.pop().unwrap()).1;
    let typed_after = deliver(
        &mut state,
        &view,
        Msg::QueryField(FieldMsg::Key(faraday_port::event::Key::Char('q'))),
    );
    assert_eq!(typed_after.stops, [FIND]);
    assert!(state.explore().search().is_none());
    let after = deliver(&mut state, &view, late);
    assert!(after.jobs.is_empty() && state.explore().search().is_none());
    // A running search pressed again stops where it is, and its chunk then is dropped.
    let mut fx = press(&mut state, &view, X::Search);
    let chunk = work(fx.jobs.pop().unwrap()).1;
    let stopped = press(&mut state, &view, X::Search);
    assert_eq!(stopped.stops, [FIND]);
    let after = deliver(&mut state, &view, chunk);
    assert!(after.jobs.is_empty());
    let s = state.explore().search().unwrap();
    assert!(!s.running() && s.next == 0);
}

/// Invariant: The xprv eye shows the root's and the account's extended private keys; going to the Addresses page and Hide (which a page left sends) each take them off the page, and the key's words are lent for the eye of the secret.
/// Regression: An opened eye stayed open across a step change or at Hide.
/// Owner: app
#[test]
fn an_open_eye_closes_at_a_step_change_and_hide() {
    let view = view();
    let mut state = opened(&view);
    assert!(!has(&shown(&view, &state), "xprv"));
    eye(&mut state, &view, Eye::Xprv);
    assert!(has(&shown(&view, &state), "xprv"));
    let _ = press(&mut state, &view, X::Page(Tab::Addresses));
    let _ = press(&mut state, &view, X::Page(Tab::Path));
    assert!(!has(&shown(&view, &state), "xprv"));
    eye(&mut state, &view, Eye::Secret);
    assert!(has(&shown(&view, &state), "abandon abandon"));
    let _ = notice(&mut state, &view, Notice::Hide);
    assert!(!has(&shown(&view, &state), "abandon abandon"));
}

/// Invariant: After a lock the typed path and search, the keys on show and the search's answers are gone and the page draws nothing of them.
/// Regression: A lock left an opened extended private key or a typed path in Explore's state.
/// Owner: app
#[test]
fn a_lock_wipes_what_explore_holds() {
    let view = view();
    let mut state = opened(&view);
    typed(&mut state, &view, "1");
    eye(&mut state, &view, Eye::Xprv);
    eye(&mut state, &view, Eye::Secret);
    let _ = search_for(
        &mut state,
        &view,
        "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn",
    );
    assert!(state.explore().search().is_some());
    assert!(state.holds().typed);
    state.at_lock();
    assert!(state.explore().search().is_none());
    assert!(!state.explore().shown().any());
    assert!(state.explore().path_field().is_empty());
    assert!(!state.holds().typed);
}

/// Invariant: Leaving the page stops a search under way, whose later answer is dropped, and keeps what was typed until a lock.
/// Regression: A search's chunk from before a leave went on into the page opened next, or what was typed was gone on return.
/// Owner: app
#[test]
fn leaving_ends_a_search_and_keeps_what_was_typed() {
    let view = view();
    let mut state = opened(&view);
    let mut fx = search_for(&mut state, &view, "zzzz");
    let chunk = work(fx.jobs.pop().unwrap()).1;
    typed(&mut state, &view, "1");
    let left = notice(&mut state, &view, Notice::Left);
    assert!(left.stops.contains(&FIND));
    assert!(!(state.explore().path_field().is_empty() && state.explore().query_field().is_empty()));
    assert!(state.explore().search().is_none());
    let after = deliver(&mut state, &view, chunk);
    assert!(after.jobs.is_empty() && state.explore().search().is_none());
}

fn paste(state: &mut State, view: &TestView, text: &str) {
    let _ = press(state, view, X::Page(Tab::Find));
    let mut fx = press(state, view, X::Paste);
    let ask = fx.asks.pop().unwrap();
    let m = answer(ask, Answer::Clipboard(Ok(SecretText::of(text))));
    let _ = deliver(state, view, m);
}

/// Invariant: A paste into the search is reduced to its address from a payment link and taken; empty, a secret, text of other characters and text over ninety characters are each refused with their words and the search cleared.
/// Regression: A pasted seed's words went into the search box, a link was searched whole, or a private key that was the address of a payment link with a query went into the box.
/// Owner: app
#[test]
fn a_paste_into_the_search_is_checked() {
    let view = desktop();
    let mut state = opened(&view);
    paste(&mut state, &view, "bitcoin:tb1qxyz?amount=1");
    assert_eq!(state.explore().query_field().secret().as_str(), "tb1qxyz");
    assert!(state.explore().note().is_none());
    paste(&mut state, &view, "  ");
    assert_eq!(state.explore().note(), Some(Why::PastedNothing));
    for link in [
        "bitcoin:5HueCGU8rMjxEXxiPuD5BDku4MkFqeZyd4dZ1jvhTVqvbTLvyTJ?amount=1",
        "bitcoin:5HueCGU8rMjxEXxiPuD5BDku4MkFqeZyd4dZ1jvhTVqvbTLvyTJ?label=a&amount=1",
    ] {
        paste(&mut state, &view, link);
        assert!(
            matches!(state.explore().note(), Some(Why::Secret(_))),
            "{link}"
        );
        assert!(
            !state
                .explore()
                .query_field()
                .secret()
                .as_str()
                .contains("5HueCG"),
            "{link}"
        );
    }
    paste(&mut state, &view, WORDS);
    assert!(matches!(state.explore().note(), Some(Why::Secret(_))));
    paste(&mut state, &view, "not an address");
    assert_eq!(state.explore().note(), Some(Why::NotSearchable));
    paste(&mut state, &view, &"a".repeat(91));
    assert_eq!(state.explore().note(), Some(Why::NotSearchable));
}

/// Invariant: Make a wallet is offered at a standard account of a loaded key and sends one AddWallet that, answered, shows the wallet made; it is not offered at the other network's coin type, and an answer to an earlier ask is dropped.
/// Regression: A wallet was offered at a path that is no standard account, or an answer after a leave was taken as the made wallet.
/// Owner: app
#[test]
fn a_wallet_is_made_only_at_a_standard_account() {
    let spending = kits().into_iter().find(|k| k.id == "spending").unwrap();
    let view = TestView::device_on(Network::Testnet)
        .with_selftest_passed()
        .with_loaded_wallet(spending)
        .with_key(TestSeed {
            name: "abandon",
            words: WORDS,
        });
    let id = view.ctx().view.session.wallets()[0].id;
    let mut state = opened(&view);
    assert!(drawn(&view, &state).contains(&Press::Explore(X::Make)));
    let mut fx = press(&mut state, &view, X::Make);
    assert_eq!(fx.changes.len(), 1);
    let (_, reply) = changed(fx.changes.pop().unwrap());
    let (made, _) = reply(Done::Session(session::Done::AddWallet(Ok(id))));
    let _ = deliver(&mut state, &view, made);
    assert!(state.explore().made().is_some_and(|m| m.id == id));
    // A leave keeps what was made for the page shown again; the answer to a make asked before a
    // leave belongs to no ask, so its refusal is never shown.
    let _ = notice(&mut state, &view, Notice::Left);
    assert!(state.explore().made().is_some_and(|m| m.id == id));
    let _ = press(&mut state, &view, X::Page(Tab::Path));
    let mut fx = press(&mut state, &view, X::Make);
    let (_, reply) = changed(fx.changes.pop().unwrap());
    let _ = notice(&mut state, &view, Notice::Left);
    let (late, _) = reply(Done::Session(session::Done::AddWallet(Err(
        session::AddRefusal::Refused(faraday_keys::Refusal::Words(faraday_text::Text::of("x"))),
    ))));
    let _ = deliver(&mut state, &view, late);
    assert!(state.explore().make_error().is_none());
    // The coin type of the other network is no standard account of this one.
    let other = Msg::PathField(FieldMsg::Fill(SecretText::of("84h/0h/0h/0/0")));
    let _ = deliver(&mut state, &view, other);
    assert!(!drawn(&view, &state).contains(&Press::Explore(X::Make)));
    let none = press(&mut state, &view, X::Make);
    assert!(none.changes.is_empty());
}

/// The buttons of the script row, as drawn: each label with the press it makes.
fn script_buttons(view: &TestView, state: &State) -> Vec<(String, X)> {
    view.showing(|v, s| {
        let m = Addresses::present_explore(state, v, s);
        m.items
            .iter()
            .filter_map(|i| match i {
                crate::explore::present::Item::Buttons(b) => Some(b),
                _ => None,
            })
            .flatten()
            .filter(|b| matches!(b.press, X::Script(_)))
            .map(|b| (b.label.as_str().to_owned(), b.press.clone()))
            .collect()
    })
}

/// The labels of the script buttons drawn chosen.
fn chosen_scripts(view: &TestView, state: &State) -> Vec<String> {
    view.showing(|v, s| {
        let m = Addresses::present_explore(state, v, s);
        m.items
            .iter()
            .filter_map(|i| match i {
                crate::explore::present::Item::Buttons(b) => Some(b),
                _ => None,
            })
            .flatten()
            .filter(|b| matches!(b.press, X::Script(_)) && b.chosen)
            .map(|b| b.label.as_str().to_owned())
            .collect()
    })
}

/// Invariant: At a path that names no script, each script button drawn sets the script it is named for: its address is of that script and it is the one drawn chosen.
/// Regression: The buttons were drawn in one order and pressed in another, so Taproot set Nested SegWit and Legacy set Taproot.
/// Owner: app
#[test]
fn a_script_button_sets_the_script_it_names() {
    let view = view();
    let mut state = opened(&view);
    let other = Msg::PathField(FieldMsg::Fill(SecretText::of("0h/0h/0h/0/0")));
    let _ = deliver(&mut state, &view, other);
    let buttons = script_buttons(&view, &state);
    assert_eq!(buttons.len(), 4);
    for (label, prefix) in [
        ("Legacy", "1"),
        ("Nested SegWit", "3"),
        ("Native SegWit", "bc1q"),
        ("Taproot", "bc1p"),
    ] {
        let (_, p) = buttons.iter().find(|(l, _)| l == label).unwrap();
        let _ = press(&mut state, &view, p.clone());
        let rows = shown(&view, &state);
        assert!(
            rows.iter()
                .any(|(l, v)| l == "Address" && v.starts_with(prefix)),
            "{label}: {rows:?}"
        );
        assert!(drawn(&view, &state).contains(&Press::Explore(p.clone())));
        assert_eq!(chosen_scripts(&view, &state), [label], "{label}");
    }
}

/// Invariant: A paste is checked for a secret as a whole before a payment link is cut to its address.
/// Regression: A link whose message held seed words was taken, and no secret was reported.
/// Owner: app
#[test]
fn a_secret_in_a_payment_links_message_is_refused() {
    let view = desktop();
    let mut state = opened(&view);
    paste(
        &mut state,
        &view,
        &format!("bitcoin:tb1qxyz?message={WORDS}"),
    );
    assert!(matches!(state.explore().note(), Some(Why::Secret(_))));
    assert!(state.explore().query_field().is_empty());
}

/// Invariant: The made wallet's note opens the wallet it names, and the page's own Open opens the wallet of the account shown; with no wallet made the note's Open sends nothing, and when the path moves to an account a wallet of which exists each button opens its own.
/// Regression: The note's Open sent the wallet of the path shown now, so after a path change it opened another wallet than the note named.
/// Owner: app
#[test]
fn the_made_wallet_is_opened_from_explore() {
    let kit = |id: &str| kits().into_iter().find(|k| k.id == id).unwrap();
    let view = TestView::device_on(Network::Testnet)
        .with_selftest_passed()
        .with_loaded_wallet(kit("spending"))
        .with_loaded_wallet(kit("savings"))
        .with_key(faraday_testkit::test_seeds().into_iter().next().unwrap());
    let id_of = |name: &str| {
        let cx = view.ctx();
        cx.view
            .session
            .wallets()
            .iter()
            .find(|w| w.name.as_str() == name)
            .unwrap()
            .id
    };
    let (of_account, made_id) = (id_of("Spending"), id_of("Savings"));
    let mut state = opened(&view);
    assert!(
        press(&mut state, &view, X::OpenMade).outs.is_empty(),
        "nothing is made yet"
    );
    let fill = |state: &mut State, path: &str| {
        let m = Msg::PathField(FieldMsg::Fill(SecretText::of(path)));
        let _ = deliver(state, &view, m);
    };
    fill(&mut state, "86h/1h/0h/0/0");
    let mut fx = press(&mut state, &view, X::Make);
    let (_, reply) = changed(fx.changes.pop().unwrap());
    let (made, _) = reply(Done::Session(session::Done::AddWallet(Ok(made_id))));
    let _ = deliver(&mut state, &view, made);
    assert!(drawn(&view, &state).contains(&Press::Explore(X::OpenMade)));
    // The path moves to the account the spending wallet is of: its page button opens that wallet, the
    // note still opens the wallet it names.
    fill(&mut state, "84h/1h/0h/0/0");
    assert!(drawn(&view, &state).contains(&Press::Explore(X::OpenWallet)));
    let fx = press(&mut state, &view, X::OpenWallet);
    assert!(matches!(fx.outs.as_slice(), [Out::OpenWallet(w)] if *w == of_account));
    let fx = press(&mut state, &view, X::OpenMade);
    assert!(matches!(fx.outs.as_slice(), [Out::OpenWallet(w)] if *w == made_id));
}

/// The line and share of each progress bar Explore's page declares.
fn bars(view: &TestView, state: &State) -> Vec<(String, f32)> {
    view.showing(|v, s| {
        Addresses::present_explore(state, v, s)
            .items
            .iter()
            .filter_map(|i| match i {
                crate::explore::present::Item::Progress(t, done) => {
                    Some((t.as_str().to_owned(), *done))
                }
                _ => None,
            })
            .collect()
    })
}

/// Invariant: A search draws how far it has looked as a line "Searched N of M" with Material's determinate bar filled by N of M, from its first chunk to its end, and a page with no search draws none.
/// Regression: The bar is missing, or its fill is not the share of the depth the line counts.
/// Owner: app
#[test]
fn a_search_draws_a_bar_filled_by_how_far_it_has_looked() {
    let view = view();
    let mut state = opened(&view);
    assert!(bars(&view, &state).is_empty());
    let mut fx = search_for(&mut state, &view, "zzzz");
    let first = work(fx.jobs.pop().unwrap()).1;
    let fx = deliver(&mut state, &view, first);
    let counted = |state: &State| {
        let all = bars(&view, state);
        let [(line, done)] = all.as_slice() else {
            panic!("one bar: {all:?}")
        };
        let words: Vec<&str> = line.split(' ').collect();
        let n: f32 = words[1].parse().expect("N");
        let of: f32 = words[3].parse().expect("M");
        assert!(n > 0.0, "{line}");
        assert!((done - n / of).abs() < 1e-6, "{line}: {done}");
        *done
    };
    let early = counted(&state);
    run_all(&mut state, &view, fx);
    let end = counted(&state);
    assert!(end >= early && (end - 1.0).abs() < 1e-6, "{early} {end}");
}

/// Invariant: On the addresses page every address of the list is drawn with its index, and each address has a drawn Private key (WIF) button whose press opens that key and a second press closes it.
/// Regression: The list drawn as a table with no visible control for the key, so it opened only from a press on the row.
/// Owner: app
#[test]
fn an_addresses_key_button_opens_and_closes_its_key() {
    let view = view();
    let mut state = opened(&view);
    let _ = press(&mut state, &view, X::Page(Tab::Addresses));
    let texts: Vec<String> = view.showing(|v, s| {
        let m = Addresses::present_explore(&state, v, s);
        faraday_app_test::texts_of((480, 4000), |ui| Addresses::draw_explore(&m, ui))
    });
    let drawn = texts.join("").replace(' ', "");
    assert!(drawn.contains(FIRST) && drawn.contains(SECOND), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Private key (WIF)"), "{texts:?}");
    let row = drawn_row_press(&view, &state, 0);
    let seen = deliver(&mut state, &view, Msg::Press(row.clone()));
    answered(&mut state, &view, &seen);
    assert!(
        shown(&view, &state)
            .iter()
            .any(|(l, _)| l.ends_with("Private key (WIF)")),
        "{:?}",
        shown(&view, &state)
    );
    let _ = deliver(&mut state, &view, Msg::Press(row));
    assert!(
        !shown(&view, &state)
            .iter()
            .any(|(l, _)| l.ends_with("Private key (WIF)"))
    );
}

/// The press of the `n`th row of the addresses table the page draws.
fn drawn_row_press(view: &TestView, state: &State, n: u32) -> Press {
    drawn(view, state)
        .into_iter()
        .filter(|p| matches!(p, Press::Explore(X::Eye(Eye::Row(..)))))
        .nth(n as usize)
        .expect("a row press")
}

/// Invariant: An eye pressed before the page was left, or before the page moved to another path, opens nothing when the device check answers after.
/// Regression: The late answer opened the extended private keys on a page the person had left, so they stood there when it was opened again, or opened the key of the path stepped to and never asked for.
/// Owner: app
#[test]
fn an_eyes_late_answer_opens_nothing() {
    let view = view();
    let mut state = opened(&view);
    let asked = press(&mut state, &view, X::Eye(Eye::Xprv));
    let _ = notice(&mut state, &view, Notice::Left);
    let _ = notice(&mut state, &view, Notice::Hide);
    answered(&mut state, &view, &asked);
    assert!(!state.explore().shown().any());
    let asked = press(&mut state, &view, X::Eye(Eye::Wif));
    let _ = press(&mut state, &view, X::Index(1));
    answered(&mut state, &view, &asked);
    assert!(!state.explore().shown().any());
}

/// Invariant: The clipboard's answer to a paste is dropped once the person typed in the search box or searched.
/// Regression: The late paste took the place of the text typed since and ended the search under way for it.
/// Owner: app
#[test]
fn a_late_paste_never_replaces_a_newer_search() {
    let view = desktop();
    for typed_after in [true, false] {
        let mut state = opened(&view);
        if !typed_after {
            let _ = search_for(&mut state, &view, "zzzz");
            let _ = press(&mut state, &view, X::Search);
        }
        let ask = press(&mut state, &view, X::Paste).asks.pop().unwrap();
        if typed_after {
            for c in "zzzz".chars() {
                let key = FieldMsg::Key(faraday_port::event::Key::Char(c));
                let _ = deliver(&mut state, &view, Msg::QueryField(key));
            }
        } else {
            let _ = press(&mut state, &view, X::Search);
        }
        let late = answer(ask, Answer::Clipboard(Ok(SecretText::of("tb1qxyz"))));
        let _ = deliver(&mut state, &view, late);
        assert_eq!(state.explore().query_field().secret().as_str(), "zzzz");
        assert!(typed_after || state.explore().search().is_some_and(|s| s.running()));
    }
}

/// Invariant: A press on the search box puts typing there and does nothing else, whatever key was typed last in it.
/// Regression: The press read the box's last key again, so after Enter it stopped the search and after Escape it went back to the path page.
/// Owner: app
#[test]
fn a_press_on_the_search_box_repeats_no_key() {
    let view = view();
    let mut state = opened(&view);
    let _ = search_for(&mut state, &view, "zzzz");
    let on_box = || X::QueryBox(faraday_text_field::Press::Field);
    let enter = |k| Msg::QueryField(FieldMsg::Key(k));
    let _ = press(&mut state, &view, X::Search);
    let _ = deliver(&mut state, &view, enter(faraday_port::event::Key::Enter));
    assert!(press(&mut state, &view, on_box()).stops.is_empty());
    assert!(state.explore().search().is_some_and(|s| s.running()));
    let _ = deliver(&mut state, &view, enter(faraday_port::event::Key::Escape));
    let _ = press(&mut state, &view, X::Page(Tab::Find));
    let _ = press(&mut state, &view, on_box());
    assert!(state.explore().tab() == Tab::Find);
}

/// Invariant: Why a wallet was not made is said of the account it was asked at, until the next press; the refusal of an ask made at another path is not said.
/// Regression: "Not made yet" stayed under another account the person had gone on to, whose wallet was never asked for.
/// Owner: app
#[test]
fn a_refused_make_is_said_of_its_own_account_alone() {
    let view = view();
    let mut state = opened(&view);
    let refusal = || {
        Done::Session(session::Done::AddWallet(Err(session::AddRefusal::Refused(
            faraday_keys::Refusal::Moving,
        ))))
    };
    let ask = |state: &mut State| {
        let mut fx = press(state, &view, X::Make);
        changed(fx.changes.pop().unwrap()).1
    };
    let reply = ask(&mut state);
    let _ = deliver(&mut state, &view, reply(refusal()).0);
    assert!(state.explore().make_error().is_some());
    let _ = press(&mut state, &view, X::Preset(1));
    assert!(state.explore().make_error().is_none());
    let reply = ask(&mut state);
    let _ = press(&mut state, &view, X::Preset(0));
    let _ = deliver(&mut state, &view, reply(refusal()).0);
    assert!(state.explore().make_error().is_none());
}

/// Invariant: When the key explored leaves the session Explore goes on with the first key loaded, showing its address and nothing of the key that left.
/// Regression: Explore asked for a key to be loaded while another one was, with no way to choose it on a narrow page.
/// Owner: app
#[test]
fn a_key_that_leaves_hands_explore_to_the_first_one_loaded() {
    let two = view().with_key(faraday_testkit::test_seeds()[0]);
    let gone = two.ctx().view.session.key_ids()[1];
    let one = view();
    let mut state = opened(&two);
    let _ = press(&mut state, &two, X::Key(1));
    assert!(!has(&shown(&two, &state), FIRST));
    eye(&mut state, &two, Eye::Xprv);
    let change = faraday_kernel::shared::Changed::Session(session::Changed::KeyGone(gone));
    let _ = notice(&mut state, &one, Notice::Shared(&change));
    let rows = shown(&one, &state);
    assert!(has(&rows, FIRST) && !has(&rows, "xprv"));
}

/// Invariant: The path box holds the path the page reads, before it is touched as after a key typed in it.
/// Regression: The box was drawn empty over the first preset's address, and the first digit typed was added to a path the person could not see.
/// Owner: app
#[test]
fn the_path_box_holds_the_path_that_is_read() {
    let view = view();
    let mut state = opened(&view);
    for keys in ["", "7"] {
        typed(&mut state, &view, keys);
        let drawn = view.showing(|v, s| {
            Addresses::present_explore(&state, v, s)
                .items
                .iter()
                .find_map(|i| match i {
                    crate::explore::present::Item::Field { typed, .. } => {
                        Some(typed.clone().into_owned())
                    }
                    _ => None,
                })
        });
        assert_eq!(drawn, Some(state.explore().path_text(0)));
    }
}
