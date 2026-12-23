//! Seed XOR parts made on Back up (`docs/BACKUP-FLOW.md` §17.26, F276, F285), by the presses of
//! the seed's copy card and of the Seed XOR item: the split, Make new parts, Check my copy of a
//! part while the parts are here and once they are put away, and the keys no part is made of.

use faraday_app_test::{TestView, changed, test_compute};
use faraday_bip::bip39::Language;
use faraday_bip::keys::Network;
use faraday_kernel::session::{Change, Done, RecordRefusal, SetMade};
use faraday_kernel::shared::AnyChange;
use faraday_kernel::{AtLock, Ctx, Done as Answer, FlowMsg};
use faraday_keys::Keys;
use faraday_plan::Item;
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_vault::xor::XorFacts;

use super::{
    Held, Pressing, Run, Seen, begun_run, drawn, go_on, held, is_done, on, press_drawn, refused,
    tell, wallet_of,
};
use crate::{Out, Own, Press, Refusal};

const WORD: &str = "bacon";

fn own(p: Press) -> Pressing {
    FlowPress::Own(p)
}

/// The checklist's copy item open, the seed shown past the device check.
fn on_the_seed(cx: &Ctx<'_>) -> Run {
    let mut state = begun_run(cx);
    let _ = go_on(&mut state, cx);
    let _ = press_drawn(&mut state, cx, false, own(Press::Open(Item::Templates)));
    let _ = go_on(&mut state, cx);
    show(&mut state, cx);
    state
}

fn show(state: &mut Run, cx: &Ctx<'_>) {
    let fx = press_drawn(state, cx, false, own(Press::CopyShow));
    let [Out::Reveal(gate)] = fx.outs.as_slice() else {
        panic!("Show asks the device check")
    };
    crate::tests_copy::answer(state, cx, *gate);
}

fn typed(state: &mut Run, cx: &Ctx<'_>, text: &str) {
    for ch in text.chars() {
        let _ = tell(
            state,
            cx,
            Own::from(Press::CopyKey(Typed {
                key: Key::Char(ch),
                by: KeyBy::Hardware,
            })),
        );
    }
}

/// Whether the page says `text`, however it wraps it.
fn says(state: &Run, cx: &Ctx<'_>, text: &str) -> bool {
    let flat = |s: &str| s.split_whitespace().collect::<String>();
    flat(&drawn(state, cx, false).0.join(" ")).contains(&flat(text))
}

/// The set the split asks the session to record, the randomness given, and the session's answer
/// to it as the flow's own message.
fn split(
    state: &mut Run,
    cx: &Ctx<'_>,
    n: u8,
) -> (
    SetMade,
    impl FnOnce(Result<(), RecordRefusal>) -> Own + use<>,
) {
    let fx = press_drawn(state, cx, false, own(Press::MakeParts(0, n)));
    offered(fx, state, cx, 0x5a)
}

/// The parts of the split `fx` asked for, on randomness of `salt`: the set offered to the key, and
/// the session's answer to it as the flow's own message.
fn offered(
    fx: Seen,
    state: &mut Run,
    cx: &Ctx<'_>,
    salt: u8,
) -> (
    SetMade,
    impl FnOnce(Result<(), RecordRefusal>) -> Own + use<>,
) {
    let one = |mut fx: Seen| {
        assert_eq!(fx.changes.len(), 1, "one change asked");
        changed(fx.changes.remove(0))
    };
    let (any, reply) = one(fx);
    let AnyChange::Session(Change::Draw(draw)) = any else {
        panic!("the randomness is asked for")
    };
    let bytes = Bytes::new((0..draw.n).map(|b| b as u8 ^ salt).collect::<Vec<u8>>());
    let FlowMsg::Own(got) = reply(Answer::Session(Done::Draw(Ok(bytes)))).0 else {
        panic!("the flow's own message")
    };
    let (any, reply) = one(tell(state, cx, got));
    let AnyChange::Session(Change::RecordSet(record)) = any else {
        panic!("the set is offered to the key")
    };
    (record.made, move |kept| {
        match reply(Answer::Session(Done::RecordSet(kept))).0 {
            FlowMsg::Own(m) => m,
            _ => panic!("the flow's own message"),
        }
    })
}

/// The key's set split again into two parts on randomness of `salt`, and the session's Ok to it:
/// the new parts' fingerprints and the answer, not yet told.
pub(crate) fn split_kept(state: &mut Run, cx: &Ctx<'_>, salt: u8) -> (Vec<[u8; 4]>, Own) {
    let fx = tell(state, cx, Own::MakeParts { seed: 0, parts: 2 });
    let (made, reply) = offered(fx, state, cx, salt);
    let SetMade::XorAgain(facts) = made else {
        panic!("the key's set is replaced")
    };
    (facts.parts, reply(Ok(())))
}

/// The parts on show, by their words.
fn words(state: &Run) -> Vec<String> {
    let lines = state.inner().split().lines(0).unwrap_or_default();
    lines.iter().map(|l| l.as_str().to_owned()).collect()
}

fn part_line(template: &'static str, args: &[&str]) -> String {
    Text::fill(template, args).as_str().to_owned()
}

/// Invariant: A seed split on Back up shows its parts once its key has the set, the plan places them, and each part is checked by typing its words back: against the part, naming the word that differs, while the parts are here, and against its fingerprint once they are put away; the Seed XOR item is done when every part matched.
/// Regression: No press made the parts or checked one, so the item could never be done; or it read as done after the first part.
/// Owner: app
#[test]
fn a_seed_is_split_and_every_part_typed_back() {
    let view = TestView::device();
    let mut held = held("Spending", true, 0);
    let mut state;
    let answer;
    let facts;
    {
        let cx = on(&view, &held);
        state = on_the_seed(&cx);
        let (made, reply) = split(&mut state, &cx, 2);
        let SetMade::Xor(f) = made else {
            panic!("a first set")
        };
        assert_eq!(f.parts.len(), 2);
        assert!(
            words(&state).is_empty(),
            "nothing shown before the key has it"
        );
        (answer, facts) = (reply(Ok(())), f);
    }
    assert!(held.keys.set_xor(0, Some(facts.clone())));
    let cx = on(&view, &held);
    let _ = tell(&mut state, &cx, answer);
    let parts = words(&state);
    assert_eq!(parts.len(), 2);
    assert!(
        parts.iter().all(|p| says(&state, &cx, p)),
        "the parts are shown"
    );
    assert!(says(
        &state,
        &cx,
        &part_line(EN.paper_section_on_plan, &[""])
    ));
    let set = state.inner().answers().xor(0).map(|x| x.parts.clone());
    assert_eq!(set, Some(facts.parts));

    // Part 1, its last word wrong and then right: the parts stay while it is typed.
    let _ = press_drawn(&mut state, &cx, false, own(Press::PartCheck(0)));
    assert!(!says(&state, &cx, &parts[0]), "the check hides the parts");
    let (most, last) = parts[0].rsplit_once(' ').expect("words");
    let other = if last == "zoo" { "about" } else { "zoo" };
    typed(&mut state, &cx, &format!("{most} {other} "));
    let differs = part_line(EN.paper_section_word_differs, &["24", "1"]);
    assert!(says(&state, &cx, &differs));
    typed(&mut state, &cx, &format!("{last} "));
    assert!(says(
        &state,
        &cx,
        &part_line(EN.convert_copy_matches_part, &["1"])
    ));

    // Put away with part 2 not checked: said first, done at the second press.
    let _ = press_drawn(&mut state, &cx, false, own(Press::PartsAway));
    assert!(says(&state, &cx, EN.keygen_quiz_skipped));
    let _ = press_drawn(&mut state, &cx, false, own(Press::PartsAway));
    assert!(words(&state).is_empty() && !state.inner().split().holds().typed);

    // The seed's own copy, then the Seed XOR item: part 2 against its fingerprint.
    let _ = go_on(&mut state, &cx);
    typed(&mut state, &cx, &format!("{} ", [WORD; 24].join(" ")));
    assert!(is_done(&state, Item::Copy(0)));
    let _ = go_on(&mut state, &cx);
    assert!(!is_done(&state, Item::Parts(0)));
    let _ = press_drawn(&mut state, &cx, false, own(Press::PartCheck(1)));
    typed(&mut state, &cx, &format!("{} ", parts[0]));
    assert!(says(
        &state,
        &cx,
        &part_line(EN.backups_part_differs, &["2"])
    ));
    assert!(!is_done(&state, Item::Parts(0)));
    typed(&mut state, &cx, &format!("{} ", parts[1]));
    assert!(is_done(&state, Item::Parts(0)));
}

/// Invariant: Make new parts on a key with a set asks the session to replace it, and the plan keeps the old set's placed parts as old ones; where the session refuses the set, no part is shown and the plan stays as it was.
/// Regression: Make new parts did nothing, or changed the plan alone, so the key kept the old set and the next Back up took the new parts for old ones.
/// Owner: app
#[test]
fn make_new_parts_replaces_the_keys_set_and_keeps_the_old_parts() {
    let view = TestView::device();
    let held = held("Spending", true, 2);
    let cx = on(&view, &held);
    for kept in [Err(RecordRefusal::Moving), Ok(())] {
        let mut state = on_the_seed(&cx);
        assert!(says(&state, &cx, EN.paper_make_new_parts));
        let before = state.inner().answers().clone();
        let (made, reply) = split(&mut state, &cx, 3);
        let SetMade::XorAgain(XorFacts { parts }) = made else {
            panic!("the key's set is replaced")
        };
        let fx = tell(&mut state, &cx, reply(kept));
        let after = state.inner().answers();
        if kept.is_err() {
            assert_eq!(fx.notes.len(), 1);
            assert!(words(&state).is_empty() && *after == before);
        } else {
            assert_eq!(words(&state).len(), 3);
            assert_eq!(after.xor(0).map(|x| &x.parts), Some(&parts));
            assert_eq!(after.old_sets(0).count(), 1);
        }
    }
}

/// A single key wallet of the test seed's words written on `lang`'s list.
fn on_list(lang: Language) -> Held {
    let c = test_compute();
    let at = Language::English.index_of(WORD).expect("a word");
    let mut keys = Keys::on(Network::Mainnet, true);
    let words = [lang.word(at); 24].join(" ");
    let fp = keys.add_words(c, &words, "Key", None).expect("a key");
    let path = "m/84'/0'/0'".parse().expect("a path");
    let xpub = keys.xpub_at(c, 0, &path).expect("its xpub");
    let descriptor = format!("wpkh([{fp}/84h/0h/0h]{xpub}/<0;1>/*)");
    let wallet = wallet_of("Spending", &descriptor, Network::Mainnet);
    Held::of(keys, vec![wallet])
}

/// Invariant: No Seed XOR parts are offered or made of a key whose words are not on the English list, its first set included, since the parts are restored on that list alone.
/// Regression: The section offered the split for a key on another word list, and the press failed or made parts that restore no wallet (main c78a22348).
/// Owner: app
#[test]
fn a_key_on_another_word_list_is_given_no_parts() {
    let view = TestView::device();
    for (lang, given) in [(Language::English, true), (Language::Spanish, false)] {
        let held = on_list(lang);
        let cx = on(&view, &held);
        let mut state = on_the_seed(&cx);
        let offered = drawn(&state, &cx, false)
            .1
            .contains(&own(Press::MakeParts(0, 2)));
        assert_eq!(offered, given);
        assert_eq!(says(&state, &cx, EN.convert_not_given), !given);
        let why = refused(&mut state, &cx, || Own::MakeParts { seed: 0, parts: 2 });
        assert_eq!(why.is_none(), given);
        assert!(given || matches!(why, Some(Refusal::PartsEnglishOnly)));
    }
}

/// Invariant: A lock wipes the parts made here.
/// Regression: The parts' words stayed in the backup's state past a lock.
/// Owner: app
#[test]
fn a_lock_wipes_the_parts_made() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let mut state = on_the_seed(&cx);
    let (_, reply) = split(&mut state, &cx, 2);
    let _ = tell(&mut state, &cx, reply(Ok(())));
    assert_eq!(words(&state).len(), 2);
    AtLock::at_lock(&mut state);
    assert!(words(&state).is_empty());
}
