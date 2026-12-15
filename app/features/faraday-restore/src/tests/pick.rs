//! Restore's Keys takes its keys from the pick in Your choices (F351): each slot's question,
//! "Where does Key n come from?", over the keys the session holds; a key picked fills the slot
//! and stands as a row under Keys, and the card lists no key of its own.

use faraday_app_test::{TestView, seen};
use faraday_bip::keys::Fingerprint;
use faraday_kernel::{FlowMsg, StepFlow, route};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_present::{FlowPress, ShowFlow};
use faraday_testkit::{TestSeed, test_seeds};

use super::{
    DESCRIPTION, KEY, MULTI, ORDINARY, press, refusals, row_heads, scanned, slot_asked, started,
};
use crate::{Own, Press, Restore, State, Step};

/// The step's pick as drawn: its question, and each row's head, line and the press it takes
/// (none for a row drawn dimmed).
type Picked = (String, Vec<(String, String, Option<Press>)>);

fn pick_of(flow: &State, tv: &TestView) -> Option<Picked> {
    let cx = tv.ctx();
    faraday_app_test::with_show(|show| {
        let f = flow.inner();
        let pick = faraday_present::pick_of(f, StepFlow::at(f), &cx.view, show)?;
        let rows = pick
            .groups()
            .iter()
            .flat_map(|g| g.rows())
            .map(|row| {
                let press = match row.offered() {
                    Offered::Yes(FlowPress::Own(p)) => Some(p.clone()),
                    _ => None,
                };
                (
                    row.head().as_str().to_owned(),
                    row.line().as_str().to_owned(),
                    press,
                )
            })
            .collect();
        Some((pick.question().as_str().to_owned(), rows))
    })
}

/// Everything the card says in headings, and whether it draws any list of rows.
fn card_says(flow: &State, tv: &TestView) -> (Vec<String>, bool) {
    tv.showing(|view, show| {
        let (mut said, mut rows) = (Vec::new(), false);
        for block in ShowFlow::card(flow.inner(), view, show).0 {
            match block {
                Block::Heading(h) => said.push(h.as_str().to_owned()),
                Block::Rows(_) | Block::List { .. } => rows = true,
                _ => {}
            }
        }
        (said, rows)
    })
}

/// The row of the pick headed by `fp`'s fingerprint.
fn row_of(picked: &Picked, fp: Fingerprint) -> (String, Option<Press>) {
    let head = faraday_organisms::fp_text(fp.0);
    picked
        .1
        .iter()
        .find(|(h, _, _)| h == head.as_str())
        .map(|(_, line, press)| (line.clone(), press.clone()))
        .unwrap_or_else(|| panic!("the pick lists {}", head.as_str()))
}

/// Sends the press a pick row takes.
fn pick(flow: &mut State, tv: &TestView, p: Press) {
    let _ = seen(route::<Restore>(
        flow,
        FlowMsg::Own(Own::from(p)),
        &tv.ctx(),
    ));
}

fn fingerprints(tv: &TestView) -> Vec<Fingerprint> {
    tv.ctx()
        .view
        .session
        .keys()
        .all()
        .map(|k| k.fingerprint)
        .collect()
}

/// Invariant: A multisig's Keys asks "Where does Key 1 come from?" over the keys the session holds, each offered; a key picked fills Key 1 and stands under Keys in Your choices as "Key 1" with its fingerprint; the question then asks for Key 2, the key already in Key 1 drawn dimmed with "Here · Key 1", and the other key picked fills Key 2; the card draws the ways in and no list of keys or slots of its own.
/// Regression: Restore listed its slots and the session's keys on its own card, so a seed already loaded had to be typed again for its slot, or one key filled two slots (F351).
/// Owner: app
#[test]
fn keys_asks_where_each_key_comes_from_over_the_keys_held() {
    let [a, b, _] = test_seeds();
    let tv = TestView::device().with_key(a).with_key(b);
    let fps = fingerprints(&tv);
    let mut flow = started(&tv);
    let _ = press(&mut flow, &tv, MULTI, 0);
    let _ = seen(route::<Restore>(&mut flow, FlowMsg::Forward, &tv.ctx()));
    let _ = press(&mut flow, &tv, "I do not have it", 0);
    assert_eq!(flow.inner().at, Step::Seeds);
    let picked = pick_of(&flow, &tv).expect("Keys asks over the keys held");
    assert_eq!(picked.0, "Where does Key 1 come from?");
    assert_eq!(picked.1.len(), 2, "both keys are listed");
    let (said, rows) = card_says(&flow, &tv);
    assert!(!rows, "the card lists no key or slot: {said:?}");
    assert!(
        !said.iter().any(|h| h.starts_with("Where does")),
        "the pane asks the question, not the card: {said:?}"
    );
    let (_, first) = row_of(&picked, fps[0]);
    pick(
        &mut flow,
        &tv,
        first.expect("a key no slot holds is offered"),
    );
    assert_eq!(flow.inner().taken, vec![fps[0]]);
    let held = faraday_organisms::fp_text(fps[0].0);
    let under = row_heads(&flow, &tv);
    assert_eq!(under.len(), 1, "{under:?}");
    assert!(
        under[0].starts_with(&format!("Key 1 | {} | ", held.as_str())),
        "{under:?}"
    );
    let picked = pick_of(&flow, &tv).expect("Key 2 is asked");
    assert_eq!(picked.0, "Where does Key 2 come from?");
    let (line, none) = row_of(&picked, fps[0]);
    assert_eq!(line, "Here · Key 1");
    assert!(none.is_none(), "the key in Key 1 is not offered again");
    let (_, second) = row_of(&picked, fps[1]);
    pick(&mut flow, &tv, second.expect("the other key is offered"));
    assert_eq!(flow.inner().taken, vec![fps[0], fps[1]]);
    assert_eq!(row_heads(&flow, &tv).len(), 2);
    assert_eq!(
        pick_of(&flow, &tv).map(|p| p.0).as_deref(),
        Some("Where does Key 3 come from?")
    );
}

/// Invariant: With no key loaded the pick lists nothing and the card asks the question itself, "Where does Key 1 come from?", over the ways in.
/// Regression: Keys' question stood nowhere while nothing was loaded, so the ways in had nothing asking for them.
/// Owner: app
#[test]
fn with_nothing_loaded_the_card_asks_where_the_key_comes_from() {
    let tv = TestView::device();
    let mut flow = started(&tv);
    let _ = press(&mut flow, &tv, super::SINGLE, 0);
    let _ = press(&mut flow, &tv, "I have the seed", 0);
    assert_eq!(flow.inner().at, Step::Seeds);
    let picked = pick_of(&flow, &tv).expect("the step declares its pick");
    assert!(picked.1.is_empty(), "no key to list");
    let (said, rows) = card_says(&flow, &tv);
    assert!(!rows);
    assert!(
        said.iter().any(|h| h == "Where does Key 1 come from?"),
        "{said:?}"
    );
}

/// Invariant: A described wallet's Keys asks for Key 1 over the keys held: a key of no slot is drawn dimmed with the slots' words, the description's own key is offered and fills Key 1, and the question goes on to Key 2 with the card naming that key's fingerprint; a key whose fingerprint is a slot's but whose key at the slot's path is not the description's is refused when picked, and the slot stays empty.
/// Regression: A loaded seed whose fingerprint alone matched a described slot filled it, so the wallet made was not the description's, or a key of no slot was offered (main 2ba176adc).
/// Owner: app
#[test]
fn a_described_wallets_keys_take_only_the_descriptions_keys() {
    let [other, ..] = test_seeds();
    let tv = TestView::device()
        .with_key(TestSeed {
            name: "ordinary",
            words: ORDINARY,
        })
        .with_key(other);
    let fps = fingerprints(&tv);
    let mut flow = started(&tv);
    let _ = scanned(&mut flow, &tv, DESCRIPTION);
    let picked = pick_of(&flow, &tv).expect("Key 1 is asked");
    assert_eq!(picked.0, "Where does Key 1 come from?");
    let (line, none) = row_of(&picked, fps[1]);
    assert_eq!(line, faraday_strings::EN.app_not_wallet_key);
    assert!(none.is_none(), "a key of no slot is not offered");
    let (_, ours) = row_of(&picked, fps[0]);
    pick(
        &mut flow,
        &tv,
        ours.expect("the description's key is offered"),
    );
    assert!(refusals(&flow, &tv).is_empty());
    assert!(
        row_heads(&flow, &tv)[0].starts_with("Key 1 | bf459b98 | "),
        "{:?}",
        row_heads(&flow, &tv)
    );
    assert_eq!(
        pick_of(&flow, &tv).map(|p| p.0).as_deref(),
        Some("Where does Key 2 come from?")
    );
    assert_eq!(
        slot_asked(&flow, &tv).as_deref(),
        Some("Key 2 of the wallet c0344c97")
    );
    // The same fingerprint over another key: the slot is not this seed's.
    let ours_xpub = DESCRIPTION
        .split(']')
        .nth(1)
        .and_then(|k| k.split('/').next())
        .expect("the first key");
    let forged = DESCRIPTION.replacen(ours_xpub, KEY, 1);
    let mut flow = started(&tv);
    let _ = scanned(&mut flow, &tv, &forged);
    assert_eq!(flow.inner().at, Step::Seeds);
    let (_, offered) = row_of(&pick_of(&flow, &tv).expect("Key 1 is asked"), fps[0]);
    pick(
        &mut flow,
        &tv,
        offered.expect("its fingerprint is the slot's"),
    );
    assert!(
        flow.inner().taken.is_empty(),
        "the whole key is not the slot's"
    );
    assert_eq!(
        refusals(&flow, &tv),
        [faraday_strings::EN.app_not_wallet_key]
    );
    assert!(row_heads(&flow, &tv).is_empty());
}
