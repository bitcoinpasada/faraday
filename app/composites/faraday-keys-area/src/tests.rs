//! What the keys area routes to its children and lifts back from them.

use faraday_app_test::{TestView, seen};
use faraday_forms::Form;
use faraday_kernel::{AtLock, Carried, Ctx, Ending, Feature, FlowMsg, Gate, Route, ScanFor, route};
use faraday_key_making::{Press as Making, Way};
use faraday_keygen::{Own, Press as KeyPress, Start, Step};
use faraday_port::event::Key;
use faraday_text::secret::SecretText;

use faraday_kernel::session::OwnSource;
use faraday_organisms::content::Block;
use faraday_randomness::Press;
use faraday_strings::EN;

use crate::update::keygen_out;
use crate::{Ask, Asker, Body, Keys, Msg, Out, Page, State, body};

// Marked again so the layer lint reads it as test-only.
#[cfg(test)]
mod krux_dice;

/// Invariant: A message to New key reaches it through the keys area and changes what it draws, and a lock wipes what was entered.
/// Regression: The keys area leaves New key's line at `false`, so presses on its cards do nothing and the entries are not wiped by a lock.
/// Owner: app
#[test]
fn a_message_reaches_new_key_and_a_lock_wipes_it() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    assert_eq!(state.keygen.inner().at_step(), Step::Start);
    let own = |own| Msg::KeyGen(FlowMsg::Own(own));
    let _ = Keys::update(
        &mut state,
        own(Own::Press(KeyPress::Start(
            Start::Make(Form::Words).index(),
        ))),
        &cx,
    );
    assert_eq!(state.keygen.inner().at_step(), Step::Length);
    let making = |p| own(Own::Press(KeyPress::Making(p)));
    let _ = Keys::update(&mut state, making(Making::Words(12)), &cx);
    let _ = Keys::update(&mut state, making(Making::Way(Way::Coins.index())), &cx);
    let _ = Keys::update(&mut state, Msg::KeyGen(FlowMsg::Forward), &cx);
    let _ = Keys::update(&mut state, making(Making::Flip(false)), &cx);
    assert!(state.keygen.inner().making().entered_any());
    AtLock::at_lock(&mut state);
    assert!(!state.keygen.inner().making().entered_any());
}

/// Invariant: A lock wipes what was typed on Add a key.
/// Regression: The composite's lock does not reach Add a key, so the next person reads a key's words typed there.
/// Owner: app
#[test]
fn a_lock_wipes_add_a_key() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let _ = Keys::update(
        &mut state,
        Msg::AddKey(faraday_add_key::Msg::Key(Key::Char('a'))),
        &cx,
    );
    assert!(state.holds().typed);
    state.at_lock();
    assert!(!state.holds().any());
    assert!(!state.add_key.typed());
}

/// Invariant: Choosing Make codex32 shares in New key opens the worksheet over the page, a character typed reaches it, and a lock closes it and wipes what it held.
/// Regression: The keys area leaves the worksheet unbuilt or never begins it, so the choice opens nothing and typed characters or a finished set survive a lock.
/// Owner: app
#[test]
fn a_message_reaches_the_codex32_worksheet_and_a_lock_wipes_it() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    assert!(!state.codex_shares.open());
    // The choice on New key's Start card, as the person presses it, and what it sends on.
    let mut waiting = vec![Msg::KeyGen(FlowMsg::Own(Own::Press(KeyPress::Start(
        Start::Make(Form::Codex32).index(),
    ))))];
    while let Some(msg) = waiting.pop() {
        waiting.extend(seen(Keys::update(&mut state, msg, &cx)).thens);
    }
    assert!(state.codex_shares.open());
    let _ = Keys::update(
        &mut state,
        Msg::CodexShares(faraday_codex_shares::Press::Next.into()),
        &cx,
    );
    let _ = Keys::update(
        &mut state,
        Msg::CodexShares(faraday_codex_shares::Msg::Key(Key::Char('a'))),
        &cx,
    );
    assert_eq!(state.codex_shares.make().identifier().as_str(), "a");
    state.at_lock();
    assert_eq!(state.codex_shares.make().identifier().as_str(), "");
    assert!(!state.codex_shares.open());
}

/// Invariant: Continue on the Entropy card's Type shares by hand closes the worksheet and opens Add a key.
/// Regression: The hand-over is dropped by the keys area, so the way is drawn and its Continue shows nothing.
/// Owner: app
#[test]
fn type_shares_by_hand_opens_add_a_key_and_closes_the_worksheet() {
    use faraday_codex_shares::Press as Sheet;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let mut opened = false;
    let mut waiting = vec![Msg::OpenCodex32];
    waiting.extend([Sheet::Next.into()].map(Msg::CodexShares));
    for c in "name".chars() {
        waiting.push(Msg::CodexShares(faraday_codex_shares::Msg::Key(Key::Char(
            c,
        ))));
    }
    waiting.extend([Sheet::Next, Sheet::Way(2), Sheet::Next].map(|p| Msg::CodexShares(p.into())));
    waiting.reverse();
    while let Some(msg) = waiting.pop() {
        let fx = seen(Keys::update(&mut state, msg, &cx));
        opened |= fx.outs.iter().any(|o| matches!(o, Out::Open(Page::Entry)));
        waiting.extend(fx.thens);
    }
    assert!(opened);
    assert!(!state.codex_shares.open());
}

/// Invariant: Make codex32 shares and Make SLIP-39 shares pressed in Tools, and New key for a wallet's codex32 slot, while the worksheet holds a typed character open New key's page with the ask up and the character in; Keep going leaves it in, and Discard drops it and opens what was pressed, the slot's worksheet for the slot.
/// Regression: The tile began a fresh worksheet over the one half filled, or opened New key's page and not the shares pressed (`main`'s `keygen_open_on`, `keygen_holds_entries`).
/// Owner: app
#[test]
fn new_key_asked_for_again_asks_before_the_worksheet_loses_its_characters() {
    use faraday_codex_shares::Press as Sheet;
    let view = TestView::device();
    let cx = view.ctx();
    let send = |state: &mut crate::State, msg: Msg| {
        let mut opened = false;
        let mut waiting = vec![msg];
        while let Some(msg) = waiting.pop() {
            let fx = seen(Keys::update(state, msg, &cx));
            opened |= fx.outs.iter().any(|o| matches!(o, Out::Open(Page::KeyGen)));
            waiting.extend(fx.thens);
        }
        opened
    };
    let press = |p: Sheet| Msg::CodexShares(p.into());
    let tiles: [fn() -> Msg; 3] = [
        || Msg::NewCodex32,
        || Msg::NewShares,
        || Msg::Codex32ForWallet,
    ];
    for tile in tiles {
        let mut state = Keys::start(&mut Carried::empty(), &cx).0;
        send(&mut state, Msg::NewCodex32);
        send(&mut state, press(Sheet::Next));
        for c in "cash".chars() {
            send(
                &mut state,
                Msg::CodexShares(faraday_codex_shares::Msg::Key(Key::Char(c))),
            );
        }
        for p in [Sheet::Next, Sheet::Way(1), Sheet::Next] {
            send(&mut state, press(p));
        }
        send(
            &mut state,
            Msg::CodexShares(faraday_codex_shares::Msg::Key(Key::Char('q'))),
        );
        assert!(send(&mut state, tile()), "New key's page opens");
        assert!(state.codex_shares.asking() && state.codex_shares.make().entered_any());
        send(&mut state, press(Sheet::Keep));
        assert!(!state.codex_shares.asking() && state.codex_shares.make().entered_any());
        send(&mut state, tile());
        assert!(
            send(&mut state, press(Sheet::Discard)),
            "what was pressed opens"
        );
        assert!(
            !state.codex_shares.make().entered_any(),
            "the character is gone"
        );
        let codex32 = !matches!(tile(), Msg::NewShares);
        assert_eq!(state.codex_shares.open(), codex32);
        let slot = matches!(tile(), Msg::Codex32ForWallet);
        assert_eq!(state.codex_shares.make().for_wallet(), slot);
    }
}

/// Invariant: Make the rest pressed on the strings of one set while the codex32 cards hold another set's characters asks first, and Add a key's page left for the ask's page leaves it up; Keep going keeps the characters, and Discard brings the cards up on the set just typed.
/// Regression: Leaving Add a key took the ask away with what it was for, so the cards of the old set came up with no question and the person who had typed one set wrote down strings of another.
/// Owner: app
#[test]
fn the_rest_of_another_set_asks_before_the_one_begun_goes() {
    use faraday_add_key::{More, Msg as Add, Press as AddPress};
    use faraday_codex_shares::Press as Sheet;
    // BIP 93's vector 2, shares A and C.
    const NAME: [&str; 2] = [
        "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm",
        "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn",
    ];
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let sheet = |p: Sheet| Msg::CodexShares(p.into());
    let key = |c| Msg::CodexShares(faraday_codex_shares::Msg::Key(Key::Char(c)));
    for discard in [false, true] {
        let mut state = Keys::start(&mut Carried::empty(), &cx).0;
        let mut begin = vec![Msg::NewCodex32, sheet(Sheet::Next)];
        begin.extend("cash".chars().map(key));
        begin.extend([Sheet::Next, Sheet::Way(1), Sheet::Next].map(sheet));
        begin.push(key('q'));
        for msg in begin {
            let _ = settle(&mut state, msg, &cx);
        }
        let _ = settle(&mut state, Msg::OpenForm(Form::Codex32.code()), &cx);
        let typed = |state: &mut State, text: &str| {
            for c in text.chars() {
                let _ = settle(state, Msg::AddKey(Add::Key(Key::Char(c))), &cx);
            }
            settle(state, Msg::AddKey(Add::Key(Key::Enter)), &cx)
        };
        let _ = typed(&mut state, NAME[0]);
        let rest = Msg::AddKey(Add::Press(AddPress::More(More::Rest)));
        let _ = settle(&mut state, rest, &cx);
        let opened = typed(&mut state, NAME[1]);
        assert!(
            opened.iter().any(|o| matches!(o, Out::Open(Page::KeyGen))),
            "New key's page opens"
        );
        // The product says so of the page the press was on, once the other is up.
        let _ = settle(&mut state, Msg::PageLeft(Page::Entry), &cx);
        assert!(state.codex_shares.asking(), "asked first");
        let answer = if discard { Sheet::Discard } else { Sheet::Keep };
        let _ = settle(&mut state, sheet(answer), &cx);
        assert!(!state.codex_shares.asking());
        assert_eq!(
            state.codex_shares.make().identifier().as_str(),
            if discard { "name" } else { "cash" }
        );
        assert!(state.codex_shares.open());
    }
}

/// The labels of the sources the Add randomness page draws as chosen, and whether it draws Add.
fn randomness_drawn(state: &crate::State, view: &TestView) -> (Vec<String>, bool) {
    view.showing(|view, show| {
        let Body::Randomness(model) = body(state, Page::Randomness, view, show) else {
            panic!("not the Randomness body");
        };
        let mut chosen = Vec::new();
        let mut add = false;
        for block in &model.0.0 {
            if let Block::Buttons(items) = block {
                for item in items {
                    if item.chosen {
                        chosen.push(item.label.as_str().to_owned());
                    }
                    add |= item.label.as_str() == EN.own_add;
                }
            }
        }
        (chosen, add)
    })
}

fn randomness(state: &mut crate::State, view: &TestView, press: faraday_randomness::Press) {
    let _ = seen(Keys::update(
        state,
        Msg::Press(crate::Press::Randomness(press)),
        &view.ctx(),
    ));
}

/// Invariant: A lock wipes the rolls the person had entered on Add randomness: the page is drawn with no source chosen and no batch to add.
/// Regression: The composite kept the randomness child's state across a lock and the batch was still there afterwards.
/// Owner: app
#[test]
fn a_lock_wipes_what_add_randomness_held() {
    let view = TestView::device();
    let mut state = Keys::start(&mut Carried::empty(), &view.ctx()).0;
    randomness(&mut state, &view, Press::Source(OwnSource::Dice));
    randomness(&mut state, &view, Press::Typing(false));
    randomness(&mut state, &view, Press::Roll(3));
    assert!(randomness_drawn(&state, &view).1);
    faraday_kernel::AtLock::at_lock(&mut state);
    assert_eq!(randomness_drawn(&state, &view), (Vec::new(), false));
}

/// Invariant: Add randomness offers Camera beside the other sources where a camera is attached, and a press of it turns the camera on for the page.
/// Regression: Camera was left out and refused though the page is opened by a press and its frames are routed to it, so a person with a camera could not add a picture.
/// Owner: app
#[test]
fn add_randomness_offers_the_camera_attached() {
    use faraday_port::camera::{CameraId, CameraInfo};
    let view = TestView::device().with_cameras(vec![CameraInfo {
        id: CameraId(faraday_port::Text::of("cam")),
        name: faraday_port::Text::of("Camera"),
    }]);
    let mut state = Keys::start(&mut Carried::empty(), &view.ctx()).0;
    let labels: Vec<String> = view.showing(|view, show| {
        let Body::Randomness(model) = body(&state, Page::Randomness, view, show) else {
            panic!("not the Randomness body");
        };
        model
            .0
            .0
            .iter()
            .filter_map(|b| match b {
                Block::Buttons(items) => Some(
                    items
                        .iter()
                        .map(|i| i.label.as_str().to_owned())
                        .collect::<Vec<_>>(),
                ),
                _ => None,
            })
            .flatten()
            .collect()
    });
    assert!(labels.iter().any(|l| l == EN.own_source_dice));
    assert!(labels.iter().any(|l| l == EN.own_source_camera));
    let press = Msg::from(crate::Press::Randomness(Press::Source(OwnSource::Camera)));
    assert!(Keys::refuses(&state, &press, &view.ctx().view).is_none());
    let asked = seen(Keys::update(&mut state, press, &view.ctx()));
    assert!(!asked.asks.is_empty(), "the camera is asked for");
}

const ABANDON: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about ";

/// Invariant: A key added on Add a key, or its words taken as given where the seed is loaded already, ends the page, and the form clears with it.
/// Regression: The composite dropped Add a key's `Out::Added`, so after a key was added the page stayed on Add a key, and words of a seed loaded already vanished with nothing said.
/// Owner: app
#[test]
fn a_key_added_on_add_a_key_ends_the_page() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    for c in ABANDON.chars() {
        let _ = Keys::update(
            &mut state,
            Msg::AddKey(faraday_add_key::Msg::Key(Key::Char(c))),
            &cx,
        );
    }
    let sent = Keys::update(
        &mut state,
        Msg::AddKey(faraday_add_key::Msg::Key(Key::Enter)),
        &cx,
    );
    assert_eq!(seen(sent).changes.len(), 1, "the key is sent");
    let loaded = faraday_bip::keys::Fingerprint([1, 2, 3, 4]);
    let fx = Keys::update(
        &mut state,
        Msg::AddKey(faraday_add_key::Msg::Added(Err(
            faraday_keys::Refusal::Duplicate(loaded),
        ))),
        &cx,
    );
    assert!(matches!(
        seen(fx).outs.as_slice(),
        [Out::Leave(Ending::Finished)]
    ));
    assert!(!state.add_key.typed());
}

/// Invariant: New key's choice of a key already held opens Add a key on that form.
/// Regression: The composite dropped New key's `Out::AddKey`, so the choice did nothing.
/// Owner: app
#[test]
fn a_key_already_held_opens_add_a_key_on_its_form() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    assert_eq!(state.add_key.form(), Form::Words);
    let Route::To(msg) = keygen_out(faraday_keygen::Out::AddKey(Form::Slip39.code())) else {
        panic!("the choice is not routed");
    };
    let fx = Keys::update(&mut state, msg, &cx);
    assert!(matches!(seen(fx).outs.as_slice(), [Out::Open(Page::Entry)]));
    assert_eq!(state.add_key.form(), Form::Slip39);
}

/// Runs a message and every message it queues, as the runtime does, and gives what went up.
fn settle(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Vec<Out> {
    let mut outs = Vec::new();
    let mut waiting = vec![msg];
    while let Some(msg) = waiting.pop() {
        let fx = seen(Keys::update(state, msg, cx));
        outs.extend(fx.outs);
        waiting.extend(fx.thens);
    }
    outs
}

/// New key at the step where the made words wait to be shown.
fn new_key_made(state: &mut State, cx: &Ctx<'_>) {
    let own = |own| Msg::KeyGen(FlowMsg::Own(own));
    let making = |p| own(Own::Press(KeyPress::Making(p)));
    let _ = settle(
        state,
        own(Own::Press(KeyPress::Start(
            Start::Make(Form::Words).index(),
        ))),
        cx,
    );
    let _ = settle(state, making(Making::Words(12)), cx);
    // This device's generator: the one way whose words stay behind Show words.
    let _ = settle(state, making(Making::Way(Way::Device.index())), cx);
    let _ = settle(state, Msg::KeyGen(FlowMsg::Forward), cx);
    let _ = settle(state, making(Making::Draw), cx);
    let drawn = faraday_key_making::Msg::Drawn(Ok(faraday_port::bytes::Bytes::new(vec![9; 32])));
    let _ = settle(state, own(Own::Making(drawn)), cx);
    let _ = settle(state, Msg::KeyGen(FlowMsg::Forward), cx);
    assert_eq!(state.keygen.inner().at_step(), Step::Key);
}

/// The Show press, and the gate the device check is asked under.
fn show_asked(state: &mut State, cx: &Ctx<'_>) -> Gate {
    let show = Msg::KeyGen(FlowMsg::Own(Own::Press(KeyPress::Making(Making::Show))));
    match settle(state, show, cx).as_slice() {
        [Out::Reveal(gate)] => *gate,
        _ => panic!("one reveal asked"),
    }
}

/// Add a key on its Xprv form, with the scan it asks for up. Add a key draws no Scan yet, so
/// the ask is the message its press will send (`Out::Scan`, lifted by the area), not a press.
fn add_key_scanning(state: &mut State, cx: &Ctx<'_>) {
    open_xprv(state, cx);
    let ask = Msg::Asked(Ask::Scan(Asker::AddKey, ScanFor::AddKey));
    assert!(matches!(
        settle(state, ask, cx).as_slice(),
        [Out::Scan(ScanFor::AddKey)]
    ));
}

/// Add a key shown on its Xprv form, with nothing typed.
fn open_xprv(state: &mut State, cx: &Ctx<'_>) {
    let _ = settle(
        state,
        Msg::AddKey(faraday_add_key::Msg::Form(Form::Xprv.code())),
        cx,
    );
}

/// Invariant: The device check's answer to a Show on New key shows the words, only for the gate that was asked, and a lock or leaving the page between the ask and the answer drops it.
/// Regression: The keys area lifted New key's reveal and dropped the answer, so the words never showed; or kept the ask across a lock so a late answer was taken.
/// Owner: app
#[test]
fn the_device_checks_answer_shows_the_words_of_the_child_that_asked() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    new_key_made(&mut state, &cx);
    let gate = show_asked(&mut state, &cx);
    assert!(!state.keygen.inner().words_shown());
    // An answer for another gate is not this ask's.
    let _ = settle(&mut state, Msg::Cleared(Gate::app(2)), &cx);
    assert!(!state.keygen.inner().words_shown());
    let _ = settle(&mut state, Msg::Cleared(gate), &cx);
    assert!(state.keygen.inner().words_shown());
    // Answered once: the mark is gone.
    assert!(state.asked.cleared(gate).is_none());
    // Hide them, ask again, and leave the page: the ask is dropped.
    let show = || Msg::KeyGen(FlowMsg::Own(Own::Press(KeyPress::Making(Making::Show))));
    let _ = settle(&mut state, show(), &cx);
    assert!(!state.keygen.inner().words_shown());
    let again = show_asked(&mut state, &cx);
    // The page is left as the product leaves it (`Msg::Left`): the late answer shows nothing.
    let _ = settle(&mut state, Msg::Left, &cx);
    let _ = settle(&mut state, Msg::Cleared(again), &cx);
    assert!(!state.keygen.inner().words_shown());
}

/// Invariant: A lock between the device check's ask and its answer drops the answer.
/// Regression: The ask survived a lock, so an answer after it was given to a child that had been wiped.
/// Owner: app
#[test]
fn a_lock_between_the_ask_and_the_answer_drops_it() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    new_key_made(&mut state, &cx);
    let gate = show_asked(&mut state, &cx);
    state.at_lock();
    let _ = settle(&mut state, Msg::Cleared(gate), &cx);
    assert!(!state.keygen.inner().words_shown());
}

/// Vanity on its Passphrase dial, the search asked through the keys area and answered with a find.
fn vanity_found(state: &mut State, cx: &Ctx<'_>) {
    use faraday_kernel::session::{self, SearchFound, Searched};
    use faraday_vanity::{FieldMsg, Own as VOwn, Press as VPress};
    let own = |m| Msg::Vanity(FlowMsg::Own(m));
    let _ = settle(state, own(VOwn::Press(VPress::Dial(0))), cx);
    let _ = settle(state, own(VOwn::Press(VPress::Script(2))), cx);
    let _ = settle(state, own(VOwn::Field(FieldMsg::Key(Key::Char('q')))), cx);
    let enter = own(VOwn::Field(FieldMsg::Key(Key::Enter)));
    let mut fx = seen(Keys::update(state, enter, cx));
    assert_eq!(fx.changes.len(), 1, "the search is asked");
    let (_, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let found = faraday_kernel::shared::Done::Session(session::Done::Search(Searched::Found(
        SearchFound {
            counter: 6,
            account: 0,
            address: faraday_port::Text::of("bc1qqfound"),
            suffix: SecretText::of("ZZ"),
        },
    )));
    let (m, _) = reply(found);
    let _ = settle(state, m, cx);
    assert!(state.vanity.inner().suffix_held());
}

/// Vanity's Show pressed, and the gate the device check is asked under.
fn vanity_show_asked(state: &mut State, cx: &Ctx<'_>) -> Gate {
    let show = Msg::Vanity(FlowMsg::Own(faraday_vanity::Own::Press(
        faraday_vanity::Press::Show,
    )));
    match settle(state, show, cx).as_slice() {
        [Out::Reveal(gate)] => *gate,
        _ => panic!("one reveal asked"),
    }
}

/// Invariant: The device check's answer to a Show on Vanity's find shows the suffix, only for the gate that was asked, and leaving the page between the ask and the answer drops it.
/// Regression: The keys area lifted Vanity's reveal and dropped the answer, so the suffix never showed; or kept the ask after the page was left so a late answer was taken.
/// Owner: app
#[test]
fn the_device_checks_answer_shows_the_suffix_of_the_vanity_find_that_asked() {
    let view = TestView::device().with_key(faraday_testkit::test_seeds()[0]);
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    vanity_found(&mut state, &cx);
    let gate = vanity_show_asked(&mut state, &cx);
    assert!(!state.vanity.inner().suffix_shown());
    // An answer for another gate is not this ask's.
    let _ = settle(&mut state, Msg::Cleared(Gate::app(gate.get() + 1)), &cx);
    assert!(!state.vanity.inner().suffix_shown());
    let _ = settle(&mut state, Msg::Cleared(gate), &cx);
    assert!(state.vanity.inner().suffix_shown());
    // Hide it, ask again, and leave the page: the late answer shows nothing.
    let hide = Msg::Vanity(FlowMsg::Own(faraday_vanity::Own::Press(
        faraday_vanity::Press::Show,
    )));
    assert!(settle(&mut state, hide, &cx).is_empty());
    assert!(!state.vanity.inner().suffix_shown());
    let again = vanity_show_asked(&mut state, &cx);
    let _ = settle(&mut state, Msg::Left, &cx);
    // Back on the page with a new find on the same key: the late answer is not its ask.
    let fp = cx
        .view
        .session
        .keys()
        .info(0)
        .map(|i| i.fingerprint)
        .expect("a key");
    let pick = faraday_vanity::Own::Press(faraday_vanity::Press::Key(fp));
    let _ = settle(&mut state, Msg::Vanity(FlowMsg::Own(pick)), &cx);
    vanity_found(&mut state, &cx);
    let _ = settle(&mut state, Msg::Cleared(again), &cx);
    assert!(!state.vanity.inner().suffix_shown());
}

/// Invariant: A scan's text reaches the child that asked for the scan and no other, and a lock or leaving the page between the ask and the text drops it.
/// Regression: The keys area dropped the scan's text, or gave it to every child, or kept the ask across a lock so the text of a scan nobody was waiting for landed in Add a key.
/// Owner: app
#[test]
fn a_scans_text_reaches_the_child_that_asked_and_no_other() {
    let view = TestView::device();
    let cx = view.ctx();
    let text = || SecretText::of("xprv-scanned");
    // Add a key asked: it takes the text.
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    add_key_scanning(&mut state, &cx);
    assert!(!state.add_key.typed());
    let _ = settle(&mut state, Msg::Scanned(text()), &cx);
    assert!(state.add_key.typed());
    // A lock between the ask and the text drops it: Add a key is shown again after the lock, as
    // it is when the person returns, so only the dropped ask keeps the text out.
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    add_key_scanning(&mut state, &cx);
    state.at_lock();
    open_xprv(&mut state, &cx);
    let _ = settle(&mut state, Msg::Scanned(text()), &cx);
    assert!(!state.add_key.typed());
    // New key asked and Add a key did not: Add a key is told nothing.
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    open_xprv(&mut state, &cx);
    let scan = Msg::Asked(Ask::Scan(Asker::KeyGen, ScanFor::Key));
    let outs = settle(&mut state, scan, &cx);
    assert!(matches!(outs.as_slice(), [Out::Scan(ScanFor::Key)]));
    let _ = settle(&mut state, Msg::Scanned(text()), &cx);
    assert!(!state.add_key.typed());
    // Leaving the page (as the product leaves it) drops a scan's text too.
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    add_key_scanning(&mut state, &cx);
    let _ = settle(&mut state, Msg::Left, &cx);
    open_xprv(&mut state, &cx);
    let _ = settle(&mut state, Msg::Scanned(text()), &cx);
    assert!(!state.add_key.typed());
}

/// Invariant: One ask is open at a time and the newest wins, as on `main`: another child's ask replaces the open one and the older gate's late answer shows nothing; the Devices sheet's Cancel ends the ask, and a later Show is answered.
/// Regression: A stale record refused every other child's ask until a lock, so a cancelled Show locked the area's other reveals out; or a replaced ask's late answer opened the words.
/// Owner: app
#[test]
fn the_newest_ask_wins_and_a_cancel_ends_it() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    new_key_made(&mut state, &cx);
    let first = show_asked(&mut state, &cx);
    // Another child asks: it goes up and replaces the Show. Krux's page draws no Show yet, so the
    // ask is the message its press will send, injected as the area receives it.
    let other = settle(
        &mut state,
        Msg::Asked(Ask::Reveal(Asker::Krux, Gate::app(9))),
        &cx,
    );
    assert!(matches!(other.as_slice(), [Out::Reveal(_)]));
    let _ = settle(&mut state, Msg::Cleared(first), &cx);
    assert!(!state.keygen.inner().words_shown());
    // Show again, then the sheet is put away without an answer: nothing is open, and the next
    // Show is answered.
    let second = show_asked(&mut state, &cx);
    let _ = settle(&mut state, Msg::Dropped, &cx);
    let _ = settle(&mut state, Msg::Cleared(second), &cx);
    assert!(!state.keygen.inner().words_shown());
    let third = show_asked(&mut state, &cx);
    let _ = settle(&mut state, Msg::Cleared(third), &cx);
    assert!(state.keygen.inner().words_shown());
}

/// Invariant: Leaving another page of the keys area keeps what Add a key holds and the scan it asked for, and drops what another child asked.
/// Regression: Leaving New key forgot Add a key's scan or its half-typed words, or an answer asked before the page was left showed New key's words after it.
/// Owner: app
#[test]
fn leaving_another_page_keeps_add_a_keys_scan_and_drops_the_other_asks() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    new_key_made(&mut state, &cx);
    let gate = show_asked(&mut state, &cx);
    add_key_scanning(&mut state, &cx);
    let send = |state: &mut State, msg: Msg| {
        let mut waiting = vec![msg];
        while let Some(msg) = waiting.pop() {
            waiting.extend(seen(route::<Keys>(state, msg, &cx)).thens);
        }
    };
    send(&mut state, Msg::PageLeft(Page::KeyGen));
    send(&mut state, Msg::Cleared(gate));
    assert!(!state.keygen.inner().words_shown());
    send(&mut state, Msg::Scanned(SecretText::of("xprv-scanned")));
    assert!(state.add_key.typed(), "the scan was still Add a key's");
    send(&mut state, Msg::PageLeft(Page::KeyGen));
    assert!(
        state.add_key.typed(),
        "the words stay while Add a key was not left"
    );
}

const CONVERT_WORDS: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// Convert a seed on the one key held, made to Words and its Show asked.
fn convert_made(view: &TestView, state: &mut State) -> Gate {
    let cx = view.ctx();
    let fp = cx
        .view
        .session
        .keys()
        .all()
        .next()
        .map(|k| k.fingerprint)
        .expect("a key");
    let own = |p| Msg::Convert(FlowMsg::Own(faraday_convert::Own::Press(p)));
    let _ = settle(state, own(faraday_convert::Press::Key(fp)), &cx);
    let words = faraday_convert::Target::Words.place();
    let _ = settle(state, own(faraday_convert::Press::To(words)), &cx);
    match settle(state, own(faraday_convert::Press::Show), &cx).as_slice() {
        [Out::Reveal(gate)] => *gate,
        _ => panic!("one reveal asked"),
    }
}

/// Invariant: A message to Convert a seed reaches it through the keys area, its Show is asked of the device check and shows the value only for the answer given to it, and a lock leaves it nothing of the value.
/// Regression: The keys area leaves Convert's line at `false`, so presses on its cards do nothing; or the device check's answer is not given to Convert, so the value never shows; or a lock leaves the value held.
/// Owner: app
#[test]
fn a_message_reaches_convert_and_a_lock_wipes_it() {
    let view = TestView::device().with_key(faraday_testkit::TestSeed {
        name: "Test key",
        words: CONVERT_WORDS,
    });
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let gate = convert_made(&view, &mut state);
    assert!(state.convert.inner().holds_value());
    assert!(state.convert.inner().shown().is_none());
    let _ = settle(&mut state, Msg::Cleared(gate), &cx);
    assert_eq!(state.convert.inner().shown(), Some(CONVERT_WORDS));
    AtLock::at_lock(&mut state);
    assert!(!state.convert.inner().holds_value());
    assert!(state.convert.inner().shown().is_none());
}

/// Invariant: On Convert a seed, Back from To and then the mouse's forward button is on To again.
/// Regression: The keys area sent Convert the identifiers other sets carry ahead of every message, and the flow forgot the step Back had left, so the forward button did nothing (the commit that fixed it).
/// Owner: app
#[test]
fn forward_again_after_back_reopens_converts_step() {
    use faraday_convert::Step as At;
    use faraday_kernel::StepFlow as _;
    let view = TestView::device().with_key(faraday_testkit::TestSeed {
        name: "Test key",
        words: CONVERT_WORDS,
    });
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let key = cx.view.session.keys().all().next().expect("a key");
    let press = faraday_convert::Press::Key(key.fingerprint);
    let own = Msg::Convert(FlowMsg::Own(faraday_convert::Own::Press(press)));
    let _ = settle(&mut state, own, &cx);
    if state.convert.inner().at() == At::From {
        let _ = settle(&mut state, Msg::Convert(FlowMsg::Forward), &cx);
    }
    assert_eq!(state.convert.inner().at(), At::To);
    let _ = settle(&mut state, Msg::Convert(FlowMsg::Back), &cx);
    assert_eq!(state.convert.inner().at(), At::From);
    let _ = settle(&mut state, Msg::Convert(FlowMsg::ForwardAgain), &cx);
    assert_eq!(state.convert.inner().at(), At::To);
}

/// Invariant: A codex32 set Convert a seed makes through the keys area whose draw lands on an identifier the backup in progress places takes another.
/// Regression: Nothing gave Convert the plan's identifiers, so the shares of the two sets carried one name and could be mixed (main d3498f6d9)
/// Owner: app
#[test]
fn a_set_convert_makes_takes_no_identifier_of_the_plan() {
    use faraday_convert::{Own as Made, Press as To, Target};
    let view = TestView::device()
        .with_selftest_passed()
        // BIP 93's third vector's three shares: a codex32 set is made of a codex32 key.
        .with_codex32_key(&[
            "ms13casha320zyxwvutsrqpnmlkjhgfedca2a8d0zehn8a0t",
            "ms13cashcacdefghjklmnpqrstuvwxyz023949xq35my48dr",
            "ms13cashd0wsedstcdcts64cd7wvy4m90lm28w4ffupqs7rm",
        ]);
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    state.plan_carries(vec![*b"name"]);
    let key = cx.view.session.keys().all().next().expect("a key");
    let own = |own| Msg::Convert(FlowMsg::Own(own));
    let codex32 = To::To(Target::Codex32.place());
    for press in [To::Key(key.fingerprint), codex32, To::K(1), To::N(1)] {
        let _ = settle(&mut state, own(Made::Press(press)), &cx);
    }
    // The draw: a 16-byte share's symbols, then five bits each that spell `name`.
    let mut asked = seen(Keys::update(
        &mut state,
        Msg::Convert(FlowMsg::Forward),
        &cx,
    ));
    let need = faraday_bip::codex32::symbols_for(16);
    let mut bytes = vec![7u8; faraday_keys::codex32_random_len(2)];
    bytes[need..need + 4].copy_from_slice(&[19, 29, 27, 25]);
    let drawn = faraday_kernel::session::Done::Draw(Ok(faraday_port::bytes::Bytes::new(bytes)));
    assert_eq!(asked.changes.len(), 1, "one draw");
    let answer = faraday_app_test::done(
        asked.changes.remove(0),
        faraday_kernel::Done::Session(drawn),
    );
    let _ = settle(&mut state, answer, &cx);
    let outs = settle(&mut state, own(Made::Press(To::Show)), &cx);
    let [Out::Reveal(gate)] = outs.as_slice() else {
        panic!("one reveal asked");
    };
    let _ = settle(&mut state, Msg::Cleared(*gate), &cx);
    let shown = state.convert.inner().shown().expect("a share is shown");
    let share = &shown[shown.find("ms1").expect("a codex32 string")..];
    let share = faraday_bip::codex32::Codex32::parse(share).expect("a share");
    assert_eq!(share.threshold(), 2);
    assert_ne!(share.identifier(), *b"name");
}

/// Invariant: Convert's Save reaches the device composite as the keys area's own Secret out, carrying the secret under Convert's file name, and the value stays in Convert.
/// Regression: The keys area dropped Convert's offer (a missing arm), so Save did nothing on the device.
/// Owner: app
#[test]
fn convert_s_save_goes_up_as_the_keys_area_s_secret() {
    let view = TestView::device().with_key(faraday_testkit::TestSeed {
        name: "Test key",
        words: CONVERT_WORDS,
    });
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let _ = convert_made(&view, &mut state);
    let save = Msg::Convert(FlowMsg::Own(faraday_convert::Own::Press(
        faraday_convert::Press::Save,
    )));
    let mut outs = settle(&mut state, save, &cx);
    let Some(Out::Secret(secret)) = outs.pop() else {
        panic!("the secret goes up");
    };
    assert!(outs.is_empty());
    assert!(secret.name.as_str().ends_with("-words.txt"));
    assert_eq!(&secret.bytes.expose()[..], CONVERT_WORDS.as_bytes());
    assert!(state.convert.inner().holds_value());
}

/// Invariant: Words typed for a spend short of a key stay that spend's when a form is chosen from the scan, and Convert's Add a key opened after them takes any key, with nothing typed in it.
/// Regression: Add a key begun for a spend stayed begun for its wallet when Convert opened it, so it refused every other key; or the scan's Type the words instead let a spend's slot take any key.
/// Owner: app
/// Slow (over 0.1 s): the loaded wallet derives its keys.
#[test]
fn add_a_key_begun_for_a_spend_is_the_spends_alone() {
    let view = TestView::demo().with_loaded_wallet(faraday_testkit::kits()[0].clone());
    let cx = view.ctx();
    let wallet = cx.view.session.wallets()[0].id;
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let form = faraday_forms::Form::Words.code();
    let begin = Msg::ForSpend {
        wallet,
        form,
        part: None,
    };
    let _ = settle(&mut state, begin, &cx);
    assert!(state.add_key.for_spend());
    let scan = Msg::Asked(Ask::Scan(Asker::AddKey, ScanFor::AddKey));
    let _ = settle(&mut state, scan, &cx);
    let _ = settle(&mut state, Msg::TypeWords, &cx);
    assert!(state.add_key.for_spend(), "still the spend's");

    let _ = Keys::update(&mut state, Msg::Key(Page::Entry, Key::Char('a')), &cx);
    assert!(state.add_key.typed());
    let add = faraday_convert::Press::Ways(faraday_ways_in::Press::AddAKey);
    let outs = settle(
        &mut state,
        Msg::Convert(FlowMsg::Own(faraday_convert::Own::Press(add))),
        &cx,
    );
    assert!(matches!(outs.as_slice(), [Out::Open(Page::Entry)]));
    assert!(state.add_key.for_itself());
    assert!(!state.add_key.typed());
}

/// Invariant: Tools' Restore from SLIP-39 shares, Codex32 and Seed XOR tiles open Add a key for itself, after Add a key was begun for a spend and left: the key typed there goes to the session, not to the spend's wallet.
/// Regression: The tiles opened the form over what Add a key was begun for, so a key typed from Tools went to the spend's slot and was refused as another wallet's.
/// Owner: app
/// Slow (over 0.1 s): the loaded wallet derives its keys, and three tiles are pressed.
#[test]
fn a_tools_form_tile_opens_add_a_key_for_itself_after_a_spend_left_it() {
    let view = TestView::demo().with_loaded_wallet(faraday_testkit::kits()[0].clone());
    let cx = view.ctx();
    let wallet = cx.view.session.wallets()[0].id;
    for tool in [
        faraday_kernel::Tool::RestoreSlip39,
        faraday_kernel::Tool::Codex32,
        faraday_kernel::Tool::SeedXor,
    ] {
        let mut state = Keys::start(&mut Carried::empty(), &cx).0;
        let begin = Msg::ForSpend {
            wallet,
            form: Form::Words.code(),
            part: None,
        };
        let _ = settle(&mut state, begin, &cx);
        assert!(state.add_key.for_spend(), "{tool:?}");
        let tile = Msg::for_tool(tool).expect("a tile of the area");
        let outs = settle(&mut state, tile, &cx);
        assert!(
            matches!(outs.as_slice(), [Out::Open(Page::Entry)]),
            "{tool:?}"
        );
        assert!(state.add_key.for_itself(), "{tool:?}");
    }
}

/// Invariant: A key's details open Child seeds and passwords, Convert a seed and Vanity address with that key picked, each on its own page, and a tool the area does not hold opens nothing.
/// Regression: An offer of a key's details opens its tool on the key card with no key picked, or opens the wrong page.
/// Owner: app
#[test]
fn a_keys_details_open_its_tools_with_the_key_picked() {
    use faraday_kernel::Tool;
    let view = TestView::device().with_key(faraday_testkit::TestSeed {
        name: "Test key",
        words: CONVERT_WORDS,
    });
    let cx = view.ctx();
    let fp = cx
        .view
        .session
        .keys()
        .first()
        .map(|k| k.fingerprint)
        .expect("a key");
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let outs = settle(&mut state, Msg::OpenOn(Tool::Bip85, fp.0), &cx);
    assert!(matches!(outs.as_slice(), [Out::Open(Page::Bip85)]));
    assert_eq!(state.bip85.inner().key(), Some(fp.0));
    let outs = settle(&mut state, Msg::OpenOn(Tool::Convert, fp.0), &cx);
    assert!(matches!(outs.as_slice(), [Out::Open(Page::Convert)]));
    assert!(faraday_kernel::StepFlow::at(state.convert.inner()) == faraday_convert::Step::To);
    let outs = settle(&mut state, Msg::OpenOn(Tool::Vanity, fp.0), &cx);
    assert!(matches!(outs.as_slice(), [Out::Open(Page::Vanity)]));
    assert!(state.vanity.inner().at_step() == faraday_vanity::Step::Dial);
    assert!(settle(&mut state, Msg::OpenOn(Tool::Explore, fp.0), &cx).is_empty());
}

/// Invariant: A message for Child keys reaches it and changes what it holds, a value derived under the device check's answer is held, and a lock wipes it.
/// Regression: The keys area leaves Child keys marked as not built, so a key picked is dropped and a derived value survives a lock.
/// Owner: app
#[test]
fn a_message_reaches_child_keys_and_a_lock_wipes_it() {
    use faraday_bip85::{Own as BipOwn, Press as BipPress};
    let view = TestView::device().with_key(faraday_testkit::test_seeds()[0]);
    let cx = view.ctx();
    let fp = cx.view.session.keys().first().map(|k| k.fingerprint.0);
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let own = |p| Msg::Bip85(FlowMsg::Own(BipOwn::Press(p)));
    let _ = Keys::update(&mut state, own(BipPress::Pick(fp.unwrap_or_default())), &cx);
    assert_eq!(state.bip85.inner().key(), fp);
    for _ in 0..3 {
        let _ = Keys::update(&mut state, Msg::Bip85(FlowMsg::Forward), &cx);
    }
    let mut waiting = vec![own(BipPress::Show)];
    let mut gate = None;
    while let Some(msg) = waiting.pop() {
        let fx = seen(Keys::update(&mut state, msg, &cx));
        for m in fx.thens {
            if let Msg::Asked(Ask::Reveal(_, g)) = &m {
                gate = Some(*g);
            }
            waiting.push(m);
        }
    }
    let _ = Keys::update(&mut state, Msg::Cleared(gate.expect("the eye asks")), &cx);
    assert!(state.bip85.inner().shown());
    assert!(state.holds().typed);
    state.at_lock();
    assert!(!state.bip85.inner().shown());
}

/// Invariant: A message to Vanity reaches it through the keys area and changes what it holds, and a lock wipes the passphrase suffix of a find.
/// Regression: The keys area left Vanity's line at `false`, so presses did nothing and a find's passphrase survived a lock.
/// Owner: app
#[test]
fn a_message_reaches_vanity_and_a_lock_wipes_it() {
    use faraday_vanity::{FieldMsg, Own as VOwn, Press as VPress};
    let view = TestView::device()
        .with_key(faraday_testkit::test_seeds()[0])
        .with_held_key();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let vanity = |own| Msg::Vanity(FlowMsg::Own(own));
    let _ = Keys::update(&mut state, vanity(VOwn::Press(VPress::Dial(0))), &cx);
    let _ = Keys::update(&mut state, vanity(VOwn::Press(VPress::Script(2))), &cx);
    let key = |k| vanity(VOwn::Field(FieldMsg::Key(k)));
    let _ = Keys::update(&mut state, key(Key::Char('q')), &cx);
    let mut asked = seen(Keys::update(&mut state, key(Key::Enter), &cx));
    assert!(state.vanity.inner().searching());
    // The session's search job answers with a find.
    assert_eq!(asked.changes.len(), 1);
    let (_, reply) = faraday_app_test::changed(asked.changes.remove(0));
    let (found, _) = reply(faraday_kernel::shared::Done::Session(
        faraday_kernel::session::Done::Search(faraday_kernel::session::Searched::Found(
            faraday_kernel::session::SearchFound {
                counter: 0,
                account: 0,
                address: faraday_port::Text::of("bc1qqfound"),
                suffix: SecretText::of("ZZ"),
            },
        )),
    ));
    let _ = Keys::update(&mut state, found, &cx);
    assert!(!state.vanity.inner().searching());
    assert!(state.vanity.inner().suffix_held());
    assert!(state.holds().typed);
    state.at_lock();
    assert!(!state.vanity.inner().suffix_held());
    assert!(!state.holds().any());
}

/// Invariant: A message to Krux codes reaches it through the keys area, its scan ask goes up, the code scanned opens a read, and a lock closes the read.
/// Regression: The keys area left Krux's line at `false`, so its presses did nothing and a code read there survived a lock.
/// Owner: app
#[test]
fn a_message_reaches_krux_and_a_lock_wipes_it() {
    use faraday_krux::{Own as KOwn, Press as KPress};
    // Krux's version 20 code (`tools/vectors/kef/krux_codes.json`) as the scanner reads it.
    const CODE: &str = "S*VS6+0.7RT-$XFK16VWY16TJ4A*9V9DD/C/$KUZDRI+LMQZ4YT8BSP5W92TT";
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let krux = |own| Msg::Krux(FlowMsg::Own(own));
    let scan = settle(&mut state, krux(KOwn::Press(KPress::Scan)), &cx);
    assert!(matches!(scan.as_slice(), [Out::Scan(ScanFor::Krux)]));
    let _ = settle(&mut state, Msg::Scanned(SecretText::of(CODE)), &cx);
    assert!(state.krux.inner().read().is_some());
    state.at_lock();
    assert!(!state.holds().any());
    assert!(state.krux.inner().read().is_none());
}

/// Invariant: The device check's answer reaches Krux codes through the keys area and opens the eye over the note an open gave, the answer to Krux's own ask alone.
/// Regression: The keys area handed Krux the gate in a form its reveal part does not take, so the note stayed masked after the check passed.
/// Owner: app
#[test]
fn the_device_checks_answer_opens_the_krux_notes_eye() {
    use faraday_kernel::session::{Done, KefOpened};
    use faraday_krux::{Own as KOwn, Press as KPress, Slot};
    use faraday_port::bytes::Bytes;
    use faraday_port::event::{KeyBy, Typed};
    const CODE: &str = "S*VS6+0.7RT-$XFK16VWY16TJ4A*9V9DD/C/$KUZDRI+LMQZ4YT8BSP5W92TT";
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let krux = |own| Msg::Krux(FlowMsg::Own(own));
    let _ = settle(&mut state, krux(KOwn::Press(KPress::Scan)), &cx);
    let _ = settle(&mut state, Msg::Scanned(SecretText::of(CODE)), &cx);
    let typed = Typed {
        key: Key::Char('p'),
        by: KeyBy::Hardware,
    };
    let _ = settle(
        &mut state,
        krux(KOwn::Press(KPress::Key(Slot::Read, typed))),
        &cx,
    );
    let mut open = seen(Keys::update(
        &mut state,
        krux(KOwn::Press(KPress::Open)),
        &cx,
    ));
    assert_eq!(open.changes.len(), 1, "Open asks the session");
    let opened = faraday_app_test::done(
        open.changes.remove(0),
        faraday_kernel::Done::Session(Done::OpenKef(Ok(KefOpened {
            plaintext: Bytes::new(b"buy milk".to_vec()),
            retried: false,
        }))),
    );
    let _ = settle(&mut state, opened, &cx);
    assert!(!state.krux.inner().contents_shown());
    let asked = settle(&mut state, krux(KOwn::Press(KPress::Eye)), &cx);
    let gate = match asked.as_slice() {
        [Out::Reveal(g)] => *g,
        other => panic!("the eye asks the device check: {}", other.len()),
    };
    let _ = settle(&mut state, Msg::Cleared(Gate::app(gate.get() + 1)), &cx);
    assert!(!state.krux.inner().contents_shown());
    let _ = settle(&mut state, Msg::Cleared(gate), &cx);
    assert!(state.krux.inner().contents_shown());
}

/// Invariant: A key typed on a page of the keys area reaches the field of that page's feature: Add a key's words, Child keys' index and Vanity's Characters take it, and a page with no field (Key file tool, New key with no worksheet open) takes nothing.
/// Regression: The area had no arm for a typed key, so a character typed on a keys page reached no field and no field of the area could be typed in on the device.
/// Owner: app
#[test]
fn a_key_typed_on_a_keys_page_reaches_its_field() {
    use faraday_bip85::{Own as BipOwn, Press as BipPress};
    use faraday_vanity::{Own as VOwn, Press as VPress};
    let view = TestView::device().with_key(faraday_testkit::test_seeds()[0]);
    let cx = view.ctx();
    let fp = cx.view.session.keys().first().map(|k| k.fingerprint.0);
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let typed = |state: &mut State, page, c| {
        let _ = Keys::update(state, Msg::Key(page, Key::Char(c)), &cx);
    };

    let on_field = |c| faraday_port::event::Typed {
        key: Key::Char(c),
        by: faraday_port::event::KeyBy::Hardware,
    };
    typed(&mut state, Page::KefTool, 'a');
    typed(&mut state, Page::KeyGen, 'a');
    assert!(!state.add_key.typed());
    assert!(!state.codex_shares.open());
    typed(&mut state, Page::Entry, 'a');
    assert!(state.add_key.typed());

    let own = |p| Msg::Bip85(FlowMsg::Own(BipOwn::Press(p)));
    // Picking the key goes on by itself (one choice); one Forward then reaches the index.
    let _ = Keys::update(&mut state, own(BipPress::Pick(fp.unwrap_or_default())), &cx);
    let _ = Keys::update(&mut state, Msg::Bip85(FlowMsg::Forward), &cx);
    let seven = BipPress::FieldKey(on_field('7')).into();
    let _ = Keys::update(&mut state, Msg::Bip85(FlowMsg::Own(seven)), &cx);
    assert_eq!(state.bip85.inner().index(), Some(7));

    let vanity = |own| Msg::Vanity(FlowMsg::Own(own));
    let _ = Keys::update(&mut state, vanity(VOwn::Press(VPress::Dial(0))), &cx);
    let _ = Keys::update(&mut state, vanity(VOwn::Press(VPress::Script(2))), &cx);
    let fixed = state.vanity.inner().prefix_text().to_owned();
    let x = VPress::FieldKey(on_field('x')).into();
    let _ = Keys::update(&mut state, vanity(x), &cx);
    assert_eq!(state.vanity.inner().prefix_text(), format!("{fixed}x"));
}

/// Add a key begun for Restore's open slot, as the device composite begins it.
fn for_a_slot() -> Msg {
    Msg::ForSlot(
        faraday_add_key::Begin {
            opening: faraday_ways_in::Opening::RestoreSlot,
            wanted: None,
            wants: faraday_ways_in::Wants::Seeds {
                taken: vec![],
                room: true,
            },
            wallet: None,
            back: faraday_add_key::Back::Restore,
            string: None,
        },
        None,
    )
}

/// Invariant: A key a stick brought for Add a key begun on a wallet's row leaves the person on the page the pull showed again, the one the row was pressed on, and the slot is asked for no more.
/// Regression: The key brought opened Wallets, or ended the page the person is on.
/// Owner: app
/// Slow (over 0.1 s): the loaded wallet derives its keys.
#[test]
fn a_key_a_stick_brings_for_a_wallets_row_opens_no_other_page() {
    let view = TestView::demo().with_loaded_wallet(faraday_testkit::kits()[0].clone());
    let cx = view.ctx();
    let wallet = &cx.view.session.wallets()[0];
    let slot = faraday_kernel::session::one_empty_slot(&wallet.policy, |_| false);
    let slot = slot.or_else(|| wallet.policy.keys().first().and_then(|k| k.stated()));
    let slot = slot.expect("a key with its origin");
    let fingerprint = slot.0;
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let begun = faraday_add_key::Begin::for_empty_slot(wallet.id, slot);
    let outs = settle(&mut state, Msg::ForSlot(begun, None), &cx);
    assert!(matches!(outs.as_slice(), [Out::Open(Page::Entry)]));
    assert!(state.add_key.for_empty_slot(), "begun for the slot");
    let brought = faraday_add_key::Added {
        fingerprint,
        key: None,
    };
    let outs = settle(&mut state, Msg::Brought(Some(brought)), &cx);
    assert!(outs.is_empty());
    assert!(state.add_key.for_itself());
}

/// The words typed and Enter pressed on Add a key, and the session's answer that the seed is
/// loaded already: what goes up.
fn added_again(
    state: &mut State,
    cx: &Ctx<'_>,
    loaded: faraday_bip::keys::Fingerprint,
) -> Vec<Out> {
    for c in ABANDON.chars() {
        let _ = Keys::update(
            state,
            Msg::AddKey(faraday_add_key::Msg::Key(Key::Char(c))),
            cx,
        );
    }
    let _ = Keys::update(
        state,
        Msg::AddKey(faraday_add_key::Msg::Key(Key::Enter)),
        cx,
    );
    let fx = Keys::update(
        state,
        Msg::AddKey(faraday_add_key::Msg::Added(Err(
            faraday_keys::Refusal::Duplicate(loaded),
        ))),
        cx,
    );
    seen(fx).outs
}

/// Invariant: Add a key begun for Restore's slot opens its page and sends the key it adds back up for the slot, also after its page was left and shown again.
/// Regression: Leaving the page dropped the slot's begin, so the person coming back added a key that never reached the slot.
/// Owner: app
#[test]
fn add_a_key_for_a_slot_sends_its_key_back_after_a_leave() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let loaded = faraday_bip::keys::Fingerprint([1, 2, 3, 4]);
    let opened = seen(Keys::update(&mut state, for_a_slot(), &cx));
    assert!(matches!(opened.outs.as_slice(), [Out::Open(Page::Entry)]));
    let outs = added_again(&mut state, &cx, loaded);
    assert!(
        matches!(outs.as_slice(), [Out::Took(a)] if a.fingerprint == loaded),
        "the key goes back to the slot"
    );
    let _ = Keys::update(&mut state, Msg::Left, &cx);
    let outs = added_again(&mut state, &cx, loaded);
    assert!(
        matches!(outs.as_slice(), [Out::Took(a)] if a.fingerprint == loaded),
        "after Left the key still goes back to the slot"
    );
}

/// Invariant: A key typed on Add a key begun for Spend from a backup goes back to the tab.
/// Regression: The typed seed only closed Add a key, so the tab that asked for the words never had it.
/// Owner: app
#[test]
fn add_a_key_for_spend_from_a_backup_sends_its_key_back_to_the_tab() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let loaded = faraday_bip::keys::Fingerprint([1, 2, 3, 4]);
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let _ = Keys::update(&mut state, Msg::words_for_spend(), &cx);
    let outs = added_again(&mut state, &cx, loaded);
    assert!(matches!(outs.as_slice(), [Out::SpendTook(a)] if a.fingerprint == loaded));
}

/// Invariant: A part of a key Spend from a backup's scanner read is in Add a key's form for it: a first share waits there for the rest and the one that completes the key sends it, and a whole codex32 string is sent at once. The key goes back to the tab.
/// Regression: The scanner dropped a share or a codex32 string without a word, so a backup written as one could only be typed.
/// Owner: app
#[test]
fn a_part_read_for_spend_from_a_backup_is_in_its_form_and_its_key_goes_back() {
    const A: &str = "shadow pistol academic always adequate wildlife fancy gross oasis cylinder mustang wrist rescue view short owner flip making coding armed";
    const B: &str = "shadow pistol academic acid actress prayer class unknown daughter sweater depict flip twice unkind craft early superior advocate guest smoking";
    const WHOLE: &str = "ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw";
    use faraday_forms::Form;
    let view = TestView::device()
        .with_selftest_passed()
        .with_key(faraday_testkit::test_seeds()[0]);
    let cx = view.ctx();
    let loaded = cx.view.session.keys().first().map(|k| k.fingerprint);
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let part = |form: Form, text: &str| Msg::SpendPart(form.code(), SecretText::of(text));
    let sent = |state: &mut State, msg: Msg| {
        let fx = seen(Keys::update(state, msg, &cx));
        fx.changes.len()
    };
    assert_eq!(sent(&mut state, part(Form::Slip39, &A.to_uppercase())), 0);
    for c in B.chars() {
        assert_eq!(
            sent(
                &mut state,
                Msg::AddKey(faraday_add_key::Msg::Key(Key::Char(c)))
            ),
            0
        );
    }
    let enter = || Msg::AddKey(faraday_add_key::Msg::Key(Key::Enter));
    let mut adds = sent(&mut state, enter());
    if adds == 0 {
        // The set is whole: Enter on the empty line puts the key together.
        adds = sent(&mut state, enter());
    }
    assert_eq!(adds, 1, "the second share makes the key");

    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    assert_eq!(sent(&mut state, part(Form::Codex32, WHOLE)), 1);
    let done = faraday_add_key::Msg::Added(Ok(faraday_kernel::KeyId::minted(0)));
    let outs = seen(Keys::update(&mut state, Msg::AddKey(done), &cx)).outs;
    assert!(
        matches!(outs.as_slice(), [Out::SpendTook(a)] if Some(a.fingerprint) == loaded),
        "{}",
        outs.len()
    );
}

/// A shelf holding one open vault, for a view that shows a made Secure Boot record.
struct Shelf(
    faraday_keys::vault::OpenVaults,
    faraday_keys::vault::VaultId,
);

impl faraday_kernel::vaults::Read for Shelf {
    fn open(&self) -> &faraday_keys::vault::OpenVaults {
        &self.0
    }
    fn current(&self) -> Option<faraday_keys::vault::VaultId> {
        Some(self.1)
    }
    fn edits(&self) -> faraday_kernel::Edits {
        faraday_kernel::Edits::NONE
    }
}

/// Make Secure Boot keys through the keys area, as the backup flow's Make asks: the draw
/// answered, the job run, and the keys taken from the message the job ends in.
fn secure_boot_made(state: &mut State, cx: &Ctx<'_>) -> faraday_secure_boot::Built {
    use faraday_kernel::session::{self, Change};
    use faraday_kernel::shared::{AnyChange, Done};
    let make = Msg::SecureBoot(faraday_secure_boot::Msg::Make {
        by: faraday_kernel::Waiting::default().begin(),
        owner: faraday_port::Text::of("Test owner"),
    });
    let mut fx = seen(Keys::update(state, make, cx));
    assert!(!fx.changes.is_empty(), "the draw is asked");
    let (any, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let AnyChange::Session(Change::Draw(_)) = any else {
        panic!("a draw asked of the session")
    };
    let drawn = faraday_port::bytes::Bytes::new(vec![0x5a; 64]);
    let (msg, _) = reply(Done::Session(session::Done::Draw(Ok(drawn))));
    let mut fx = seen(Keys::update(state, msg, cx));
    let job = fx.jobs.pop().expect("the keys are made on the pool");
    let (_, msg) = faraday_app_test::work(job);
    let Msg::SecureBoot(faraday_secure_boot::Msg::Made(_, made)) = msg else {
        panic!("the job ends in the keys")
    };
    match *made {
        Ok(built) => built,
        Err(e) => panic!("keys made: {e:?}"),
    }
}

/// Whether the Secure Boot keys sheet is drawn over the page.
fn secure_boot_up(state: &State, cx: &Ctx<'_>) -> bool {
    faraday_app_test::with_show(|show| {
        matches!(
            crate::over(state, &cx.view, show).as_slice(),
            [(_, crate::Over::SecureBoot(_))]
        )
    })
}

/// Invariant: The Secure Boot keys sheet over a vault's record is drawn over the page while it is open; its Back up first goes up to the backup flow, its enrolment hold with no clock set goes up to Set the time, and Back to the vault takes it down.
/// Regression: The keys area left Secure Boot keys switched off, so the sheet over a record never came up and its Back up first and Set the time were dropped.
/// Owner: app
/// Slow (over 0.1 s): it makes real Secure Boot keys.
#[test]
fn the_secure_boot_keys_sheet_comes_up_and_its_presses_go_up() {
    let made = TestView::device();
    let mut cx = made.ctx();
    cx.view.clock.set = true;
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let built = secure_boot_made(&mut state, &cx);

    let (mut store, id) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
    store.insert(id, &built.record).expect("kept");
    let owner: [u8; 16] = built.subject.clone().try_into().expect("a GUID");
    let view = TestView::device().with_vaults(Box::new(Shelf(store, id)));
    let cx = view.ctx();
    let subject = faraday_secure_boot::Subject { vault: id, owner };
    let press = |p| Msg::from(crate::Press::SecureBoot(p));
    assert!(!secure_boot_up(&state, &cx));

    // The keys wait for their backup: Back up first opens it.
    let open = |waits: bool| {
        let backup = waits.then_some(faraday_secure_boot::Backup {
            written: 0,
            places: 2,
            all: false,
        });
        Msg::SecureBoot(faraday_secure_boot::Msg::Open(subject.clone(), backup))
    };
    let _ = settle(&mut state, open(true), &cx);
    assert!(secure_boot_up(&state, &cx));
    let outs = settle(&mut state, press(faraday_secure_boot::Press::BackUp), &cx);
    assert!(
        matches!(outs[..], [Out::BackUpSecureBoot(of)] if of == owner),
        "{outs:?}"
    );
    assert!(
        !secure_boot_up(&state, &cx),
        "the flow's page opens in the sheet's place"
    );

    // No clock set: the enrolment hold asks for Set the time and writes nothing.
    let _ = settle(&mut state, open(false), &cx);
    let outs = settle(&mut state, press(faraday_secure_boot::Press::Enrol), &cx);
    assert!(matches!(outs[..], [Out::SetTime]), "{outs:?}");

    let _ = settle(&mut state, press(faraday_secure_boot::Press::Close), &cx);
    assert!(!secure_boot_up(&state, &cx));
}

/// Invariant: Shares made by hand, typed on Add a key's codex32 form once the worksheet hands over, open the worksheet again on what they make: the rest of the set, with the strings in all the Scheme card had.
/// Regression: The form opened with nothing pressed, so the shares typed loaded the key and the rest was never made; or the Scheme card's count was lost.
/// Owner: app
#[test]
fn shares_made_by_hand_come_back_to_the_worksheet_for_the_rest() {
    use faraday_codex_shares::Press as Sheet;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = Keys::start(&mut Carried::empty(), &cx).0;
    let sheet = |k| Msg::CodexShares(faraday_codex_shares::Msg::Key(Key::Char(k)));
    let line = |k| Msg::AddKey(faraday_add_key::Msg::Key(k));
    let mut waiting = vec![Msg::OpenCodex32];
    // Any 3 of 5, which is not what three strings typed would start on by themselves.
    waiting.extend([Sheet::Split(1), Sheet::Next].map(|p| Msg::CodexShares(p.into())));
    waiting.extend("name".chars().map(sheet));
    waiting.extend([Sheet::Next, Sheet::Way(2), Sheet::Next].map(|p| Msg::CodexShares(p.into())));
    // BIP 93's vector 3: three strings of a set of 3.
    for string in [
        "ms13casha320zyxwvutsrqpnmlkjhgfedca2a8d0zehn8a0t",
        "ms13cashcacdefghjklmnpqrstuvwxyz023949xq35my48dr",
        "ms13cashd0wsedstcdcts64cd7wvy4m90lm28w4ffupqs7rm",
    ] {
        waiting.extend(string.chars().map(|c| line(Key::Char(c))));
        waiting.push(line(Key::Enter));
    }
    waiting.reverse();
    let mut opened = None;
    while let Some(msg) = waiting.pop() {
        let fx = seen(Keys::update(&mut state, msg, &cx));
        assert!(fx.changes.is_empty(), "no key is loaded");
        opened = fx
            .outs
            .iter()
            .find_map(|o| match o {
                Out::Open(page) => Some(*page),
                _ => None,
            })
            .or(opened);
        waiting.extend(fx.thens);
    }
    let make = state.codex_shares.make();
    assert!(state.codex_shares.open() && opened == Some(Page::KeyGen));
    assert_eq!(make.given_kind(), Some(faraday_codex_shares::Given::Rest));
    assert_eq!(make.k_n(), (3, 5));
}
