//! The flow's cards as a person sees them: each press here is a button the presented screen
//! draws.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{AtLock, Feature, route};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_port::event::Key;
use faraday_present::Present;
use faraday_strings::EN;

use crate::{Card, CodexShares, Msg, Press, State};

/// Each block the screen draws, looking into an info block, the column beside the work and the
/// context panel shown (the one a small panel stands under its tiles).
fn walk<'a, 's>(blocks: &'a [Block<'s, Press>], out: &mut Vec<&'a Block<'s, Press>>) {
    for b in blocks {
        out.push(b);
        match b {
            Block::Info(inner, _) => walk(std::slice::from_ref(&**inner), out),
            Block::Beside(c) => walk(&c.0, out),
            Block::Panels(p) => {
                if let Some((_, c)) = p.panels.iter().find(|(t, _)| t.on) {
                    walk(&c.0, out);
                }
            }
            _ => {}
        }
    }
}

/// The buttons the screen draws, its tabs and its context panels' tiles among them: label, what
/// a press offers.
fn buttons(state: &State, view: &TestView) -> Vec<(String, Offered<Press>)> {
    view.showing(|view, show| {
        let model = <CodexShares as Present>::present(state, view, show);
        let mut all = Vec::new();
        walk(&model.blocks.0, &mut all);
        all.into_iter()
            .flat_map(|b| match b {
                Block::Buttons(items) => items
                    .iter()
                    .map(|i| (i.label.as_str().to_owned(), i.offered.clone()))
                    .collect::<Vec<_>>(),
                Block::Tabs(t) => t
                    .items
                    .iter()
                    .map(|i| (i.label.as_str().to_owned(), i.offered.clone()))
                    .collect(),
                Block::Panels(p) => p
                    .panels
                    .iter()
                    .map(|(t, _)| (t.label.as_str().to_owned(), t.offered.clone()))
                    .collect(),
                _ => Vec::new(),
            })
            .collect()
    })
}

/// The first part the screen draws that `pick` takes.
fn part<R>(
    state: &State,
    view: &TestView,
    pick: impl Fn(&faraday_organisms::content::Organism<'_, Press>) -> Option<R>,
) -> Option<R> {
    view.showing(|view, show| {
        let model = <CodexShares as Present>::present(state, view, show);
        let mut all = Vec::new();
        walk(&model.blocks.0, &mut all);
        all.into_iter().find_map(|b| match b {
            Block::Part(o) => pick(o),
            _ => None,
        })
    })
}

/// Presses the button the screen labels `label`; false where it is dimmed.
fn tap(state: &mut State, view: &TestView, label: &str) -> bool {
    let found = buttons(state, view)
        .into_iter()
        .find(|(l, _)| l == label)
        .unwrap_or_else(|| panic!("no button {label} on the screen"));
    match found.1 {
        Offered::Yes(p) | Offered::Refused(p, _) => {
            let _ = seen(route::<CodexShares>(state, Msg::from(p), &view.ctx()));
            true
        }
        Offered::No => false,
    }
}

/// Invariant: The Scheme card's Length and Continue are buttons the screen draws, and a press on them sets the length and opens the Identifier card.
/// Regression: A card's controls are drawn with presses the flow does not take, so the card cannot be used from the screen.
/// Owner: app
#[test]
fn the_scheme_card_is_worked_from_its_buttons() {
    let view = TestView::device();
    let mut s = State::new();
    assert!(tap(&mut s, &view, EN.codex32_chars_74));
    assert_eq!(s.make().length().chars(), 74);
    assert!(tap(&mut s, &view, EN.keygen_continue));
    assert_eq!(s.make().open(), Some(Card::Identifier));
}

/// Invariant: Continue is dimmed on the Identifier card until four characters are typed.
/// Regression: The screen offers Continue with a short identifier, so the press is refused with no sign why.
/// Owner: app
#[test]
fn continue_is_dimmed_until_the_identifier_is_four_characters() {
    let view = TestView::device();
    let mut s = State::new();
    assert!(tap(&mut s, &view, EN.keygen_continue));
    assert!(!tap(&mut s, &view, EN.keygen_continue));
    for c in "name".chars() {
        let _ = seen(CodexShares::update(
            &mut s,
            Msg::Key(Key::Char(c)),
            &view.ctx(),
        ));
    }
    assert!(tap(&mut s, &view, EN.keygen_continue));
    assert_eq!(s.make().open(), Some(Card::Entropy));
}

/// Invariant: The Characters card with the dice way offers the dice's pad and no computer roller: the person's own dice are the entry (`docs/CODEX32.md` §1 item 27, F260).
/// Regression: The five-dice roller's Roll, Stop and reaches were drawn over codex32's dice entry, which `main` had removed, so a set could be made from this computer's rolls.
/// Owner: app
#[test]
fn the_dice_way_offers_no_roller() {
    let view = TestView::device();
    let mut s = State::new();
    assert!(tap(&mut s, &view, EN.keygen_continue));
    for c in "name".chars() {
        let _ = seen(CodexShares::update(
            &mut s,
            Msg::Key(Key::Char(c)),
            &view.ctx(),
        ));
    }
    assert!(tap(&mut s, &view, EN.keygen_continue));
    assert!(tap(&mut s, &view, EN.codex32_roll_dice));
    assert!(tap(&mut s, &view, EN.keygen_continue));
    assert_eq!(s.make().open(), Some(Card::Enter));
    let labels: Vec<String> = buttons(&s, &view).into_iter().map(|(l, _)| l).collect();
    assert!(!labels.is_empty(), "the Characters card is drawn");
    let roller = [EN.roller_roll, EN.roller_stop, EN.roller_to_the_end];
    assert!(
        labels.iter().all(|l| !roller.contains(&l.as_str())),
        "no roller on the dice way: {labels:?}"
    );
}

/// Invariant: The Enter card draws a key per die face as a pad, a press on one is a secret press that reaches the flow as a withheld `Typed` message, and it enters a roll.
/// Regression: The pad's faces are not drawn, or a face goes to the flow as a loggable `Press`.
/// Owner: app
#[test]
fn a_face_on_the_pad_enters_a_roll_as_a_typed_press() {
    use faraday_organisms::Face;
    let view = TestView::device();
    let mut s = State::new();
    assert!(tap(&mut s, &view, EN.keygen_continue));
    for c in "name".chars() {
        let _ = seen(CodexShares::update(
            &mut s,
            Msg::Key(Key::Char(c)),
            &view.ctx(),
        ));
    }
    assert!(tap(&mut s, &view, EN.keygen_continue));
    assert!(tap(&mut s, &view, EN.codex32_roll_dice));
    assert!(tap(&mut s, &view, EN.keygen_continue));
    let faces: Vec<Press> = view.showing(|view, show| {
        let model = <CodexShares as Present>::present(&s, view, show);
        model
            .blocks
            .0
            .iter()
            .filter_map(|b| match b {
                Block::Pad(faraday_organisms::PadModel::Dice { faces, .. }) => Some(
                    faces
                        .iter()
                        .map(|f: &Face<Press>| f.press.clone())
                        .collect::<Vec<_>>(),
                ),
                _ => None,
            })
            .flatten()
            .collect()
    });
    let three = faces
        .into_iter()
        .find(|p| *p == Press::Face(3))
        .expect("the pad draws a key for the face 3");
    let msg = Msg::from(three);
    assert!(matches!(msg, Msg::Typed(_)));
    let before = s.make().seq_len();
    let _ = seen(route::<CodexShares>(&mut s, msg, &view.ctx()));
    assert_eq!(s.make().seq_len(), before + 1);
}

/// Invariant: The Sheets card draws a tab for each worksheet and Continue; the Strings card draws Skip, asked twice, and Continue; the Made card draws Check on another device, Lock in and, once the key is loaded, Done, which ends the flow. Each is worked from the buttons the screen draws.
/// Regression: A card past Enter is drawn with a control the flow does not take, so the strings cannot be reached, skipped or locked in from the screen.
/// Owner: app
#[test]
fn the_sheets_strings_and_made_cards_are_worked_from_their_buttons() {
    let view = TestView::device().with_selftest_passed();
    let mut s = crate::tests::made_flow();
    // Sheets: the flow shows the sheets once the strings are made; its tabs are drawn.
    assert!(tap(&mut s, &view, EN.keygen_continue));
    assert_eq!(s.make().open(), Some(Card::Sheets));
    let tabs: Vec<String> = buttons(&s, &view)
        .into_iter()
        .filter(|(_, o)| matches!(o, Offered::Yes(Press::Tab(_))))
        .map(|(l, _)| l)
        .collect();
    assert!(tabs.len() >= 2);
    assert!(tap(&mut s, &view, &tabs[1]));
    assert!(tap(&mut s, &view, EN.keygen_continue));
    assert_eq!(s.make().open(), Some(Card::Strings));
    // Strings: each string is skipped (a first press asks, a second skips), then Continue.
    let n = s.make().strings().map_or(0, <[_]>::len);
    for _ in 0..n {
        assert!(tap(&mut s, &view, EN.codex32_skip));
        assert!(tap(&mut s, &view, EN.codex32_skip));
    }
    assert_eq!(s.make().open(), Some(Card::Made));
    // Made: Check opens, Lock in asks the session for the key, the answer loads it, Done ends.
    assert!(tap(&mut s, &view, EN.codex32_check_on_another));
    assert!(s.make().check_open());
    let _ = tap(&mut s, &view, EN.keygen_lock_button);
    assert!(!s.make().locked());
    let _ = seen(CodexShares::update(
        &mut s,
        Msg::Loaded(Ok(None)),
        &view.ctx(),
    ));
    assert!(s.make().locked());
    // The cards' own Done buttons share the label: the Made card's is the one that asks Next.
    let done = buttons(&s, &view)
        .into_iter()
        .find_map(|(l, o)| match o {
            Offered::Yes(Press::Next) if l == EN.keygen_done => Some(Press::Next),
            _ => None,
        })
        .expect("the loaded key's card draws Done");
    let _ = seen(route::<CodexShares>(&mut s, Msg::from(done), &view.ctx()));
    assert!(!s.open());
    assert!(!s.make().locked(), "Done drops what the flow held");
}

/// Gets the Enter card of a dice flow open on the screen.
fn dice_entry(view: &TestView) -> State {
    let mut s = State::new();
    assert!(tap(&mut s, view, EN.keygen_continue));
    for c in "name".chars() {
        let _ = seen(CodexShares::update(
            &mut s,
            Msg::Key(Key::Char(c)),
            &view.ctx(),
        ));
    }
    assert!(tap(&mut s, view, EN.keygen_continue));
    assert!(tap(&mut s, view, EN.codex32_roll_dice));
    s
}

/// Invariant: The Characters card with the dice way draws a button per die size and per die colour; a press on d8 sets the dice's faces, and once the Enter card is open its dice sheet's head row is a press that opens and closes the sheet.
/// Regression: The dice chooser and the dice sheet are not drawn, so the dice cannot be chosen and the sheet cannot be opened from the screen.
/// Owner: app
#[test]
fn the_dice_are_chosen_and_the_dice_sheet_is_opened_from_the_screen() {
    use faraday_organisms::content::Organism;
    let view = TestView::device();
    let mut s = dice_entry(&view);
    assert!(tap(&mut s, &view, "d8"));
    assert_eq!(s.make().dice_choice().faces, 8);
    assert!(tap(&mut s, &view, EN.keygen_continue));
    let toggle = |s: &State| -> Press {
        part(s, &view, |o| match o {
            Organism::DiceSheet(m) => Some(m.toggle.clone()),
            _ => None,
        })
        .expect("the entry draws the dice sheet")
    };
    let was = s.make().dice_sheet_open();
    let head = toggle(&s);
    let _ = seen(route::<CodexShares>(&mut s, Msg::from(head), &view.ctx()));
    assert_ne!(s.make().dice_sheet_open(), was);
}

/// Invariant: Under the String tile, a press on a box of the string-box row opens that box's working as a dialog the screen draws, and its Done button closes it.
/// Regression: A cell's working is never shown, or cannot be closed from the screen.
/// Owner: app
#[test]
fn a_box_of_the_string_row_opens_its_working_and_done_closes_it() {
    use faraday_organisms::content::Organism;
    use faraday_organisms::worksheet::Spot;
    let view = TestView::device();
    let mut s = dice_entry(&view);
    assert!(tap(&mut s, &view, EN.keygen_continue));
    // While a character is rolled the dice stand first; the String tile shows the string.
    assert!(tap(&mut s, &view, EN.codex32_tile_string));
    let press = part(&s, &view, |o| match o {
        Organism::StringBoxes(m) => m.press.map(|p| p(0, Spot::Given(4))),
        _ => None,
    })
    .expect("the entry draws the string boxes");
    let _ = seen(route::<CodexShares>(&mut s, Msg::from(press), &view.ctx()));
    let shown = view.showing(|view, show| {
        <CodexShares as Present>::present(&s, view, show)
            .cell
            .is_some()
    });
    assert!(shown, "the working is drawn once a box is pressed");
    let done = view.showing(|view, show| {
        <CodexShares as Present>::present(&s, view, show)
            .cell
            .and_then(|d| {
                d.sheet
                    .foot
                    .items
                    .iter()
                    .find(|b| b.label.as_str() == EN.codex32_done_button)
                    .map(|b| b.offered.clone())
            })
    });
    let Some(Offered::Yes(close)) = done else {
        panic!("the dialog draws Done")
    };
    let _ = seen(route::<CodexShares>(&mut s, Msg::from(close), &view.ctx()));
    assert!(s.make().cell().is_none());
}

/// Invariant: Every card draws Cancel until the key is loaded, and a press on it puts the worksheet away with the rolls, strings and shares it held.
/// Regression: The worksheet is drawn with no way out, so a person who changes their mind can only lock the device, and what was rolled stays held.
/// Owner: app
#[test]
fn cancel_is_drawn_and_drops_what_the_worksheet_held() {
    let view = TestView::device();
    let mut s = dice_entry(&view);
    assert!(tap(&mut s, &view, EN.keygen_continue));
    let _ = seen(route::<CodexShares>(
        &mut s,
        Msg::Typed(Press::Face(2)),
        &view.ctx(),
    ));
    assert!(s.make().seq_len() > 0 && s.holds().any());
    assert!(tap(&mut s, &view, EN.flow_cancel));
    assert_eq!(s.make().seq_len(), 0);
    assert!(!s.make().entered_any());
    assert!(!s.holds().any());
}

/// The facts the screen draws: label, value.
fn facts(state: &State, view: &TestView) -> Vec<(String, String)> {
    view.showing(|view, show| {
        let model = <CodexShares as Present>::present(state, view, show);
        let mut all = Vec::new();
        walk(&model.blocks.0, &mut all);
        all.into_iter()
            .filter_map(|b| match b {
                Block::Fact { label, value, .. } => {
                    Some((label.as_str().to_owned(), value.as_str().to_owned()))
                }
                _ => None,
            })
            .collect()
    })
}

/// Invariant: A set rolled with dice shows, on the Sheets card's Dice tab of a share, a row per box with that box's die pairs, its bits and the character it gave.
/// Regression: The review's Dice tabs drew no rows, so the rolls behind a share could not be checked against the paper (`main`'s dice review).
/// Owner: app
#[test]
fn the_dice_tab_shows_each_boxs_pairs_and_character() {
    let view = TestView::device();
    let mut s = dice_entry(&view);
    assert!(tap(&mut s, &view, EN.keygen_continue));
    assert_eq!(s.make().open(), Some(Card::Enter));
    // Faces as a person enters them: 3, then 1 and 2 by turns.
    let mut faces = [3u8].into_iter().chain([1u8, 2].into_iter().cycle());
    for _ in 0..4000 {
        if s.make().strings().is_some() {
            break;
        }
        let face = faces.next().unwrap_or(1);
        let _ = seen(route::<CodexShares>(
            &mut s,
            Msg::from(Press::Face(face)),
            &view.ctx(),
        ));
    }
    assert!(s.make().strings().is_some(), "the rolls made the set");
    assert!(tap(&mut s, &view, EN.keygen_continue));
    assert_eq!(s.make().open(), Some(Card::Sheets));
    let dice_a = faraday_text::Text::fill(EN.codex32_tab_dice, &["A"]);
    assert!(tap(&mut s, &view, &dice_a));
    let rows = facts(&s, &view);
    let first = faraday_text::Text::fill(EN.codex32_box, &["10"]);
    let (_, value) = rows
        .iter()
        .find(|(l, _)| *l == *first)
        .expect("the Dice tab draws a row for box 10");
    // Each of the five dice's pairs, its bit, then the five bits and the character.
    assert!(value.starts_with("1:3"), "{value}");
    assert!(value.contains("  5:"), "{value}");
    assert!(value.contains(" \u{2192} "), "{value}");
    assert!(rows.len() > 10, "a row for every box of the share");
}
