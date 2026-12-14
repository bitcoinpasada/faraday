//! An Electrum seed on Back up's board under Customize backup, as a person moves it
//! (`docs/KEY-FORMS.md` §8.4, `docs/BACKUP-FLOW.md` §10): its one copy by hand is Electrum's
//! words on paper, so its chip offers no BIP-39 form (words, SeedQR, a file) where it is placed
//! or copied, while a BIP-39 seed's chip keeps its own. The words are Electrum's own test case
//! (`tools/vectors/electrum/vectors.json`).

use faraday_backup::board::{BoardPress, Chip, Thing, Verb, Zone};
use faraday_present::{FlowPress, SessionPress};
use faraday_strings::EN;
use faraday_text::Text;

use super::electrum_copy::{backs_up, is, seek};
use super::electrum_words::{SEGWIT, add, on_the_electrum_form};
use super::{Run, back_up, back_up_continue, back_ups_plan_at, has};
use crate::{AppPress, Press};

/// A press of the board, as the flow's container carries it.
fn board(p: BoardPress) -> Press {
    back_up(FlowPress::Own(faraday_backup::Press::Board(Box::new(p))))
}

/// The board press a hit carries, where it is one.
fn board_press_of(p: &Press) -> Option<&BoardPress> {
    match p {
        Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::Backup(FlowPress::Own(faraday_backup::Press::Board(b))),
        ))) => Some(&**b),
        _ => None,
    }
}

/// The seed's chip on place 1's paper.
const ON_PAPER: Zone = Zone::Paper(0);

/// The form toggles drawn on the seed's chip on place 1's paper, by their place among its forms.
fn toggles(run: &Run) -> Vec<u8> {
    let mut out: Vec<u8> = run
        .runtime
        .hits()
        .iter()
        .filter_map(|h| match board_press_of(&h.press) {
            Some(BoardPress::Form(ON_PAPER, Thing::Seed(0), k)) => Some(*k),
            _ => None,
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The board opened for changes by **Customize backup**, the seed's chip on paper in view.
fn customise(run: &mut Run) {
    let customize = board(BoardPress::Customize);
    assert!(
        seek(run, &|p| *p == customize),
        "Customize backup: {:?}",
        run.texts()
    );
    run.touch(&customize);
    run.rest();
    let chip = board(BoardPress::Off(ON_PAPER, Thing::Seed(0)));
    assert!(
        seek(run, &|p| *p == chip),
        "the seed's chip on place 1's paper: {:?}",
        run.texts()
    );
}

/// Electrum's segwit words typed on Add a key, their wallet loaded from the key's details, its
/// Back up begun from the wallet's card and the plan's board opened for changes.
fn electrum_board() -> Run {
    let mut run = on_the_electrum_form(Run::start_at(1280, 800, 96));
    add(&mut run, SEGWIT, "");
    run.touch_where(is(|s| matches!(s, SessionPress::Key(_))));
    run.rest();
    run.touch_where(is(|s| matches!(s, SessionPress::ElectrumWallet(_))));
    run.rest();
    assert!(
        seek(&mut run, &backs_up),
        "the wallet's card offers Back up"
    );
    run.touch_where(backs_up);
    run.rest();
    customise(&mut run);
    run
}

/// The boxes the menu of the seed's chip on paper offers under `verb`: none where the menu has no
/// `verb`, which it offers only where there is a box to go to.
fn menu_boxes(run: &mut Run, verb: Verb) -> Vec<Zone> {
    let dots = board(BoardPress::Menu(Chip::Placed(ON_PAPER, Thing::Seed(0))));
    assert!(seek(run, &|p| *p == dots), "the chip's dots are drawn");
    run.touch(&dots);
    run.rest();
    assert!(
        has(run, &board(BoardPress::MenuClose)),
        "the chip's menu is open: {:?}",
        run.texts()
    );
    let verb = board(BoardPress::MenuVerb(verb));
    if has(run, &verb) {
        run.touch(&verb);
        run.rest();
    }
    let out = run
        .runtime
        .hits()
        .iter()
        .filter_map(|h| match board_press_of(&h.press) {
            Some(BoardPress::MenuTo(z)) => Some(*z),
            _ => None,
        })
        .collect();
    run.touch(&board(BoardPress::MenuClose));
    run.rest();
    out
}

/// Invariant: Under Customize backup an Electrum seed's chip on paper offers no form to choose (its words are its one copy there), and its Copy to… offers no stick's files; taken off and placed again from the list it comes back as that one form; the checklist then names no blank template, since the Starter has none of Electrum's words.
/// Regression: The board offered an Electrum seed BIP-39's forms (words, SeedQR, a file) when its chip was placed or its form changed, and the Templates item named the Starter's BIP-39 words template, so the plan kept a copy that restores another wallet or none.
/// Owner: app
#[test]
fn an_electrum_seeds_chip_offers_only_its_own_words_on_paper() {
    let mut run = electrum_board();
    run.watch_text();
    assert_eq!(toggles(&run), Vec::<u8>::new(), "no form to choose");
    let copy_to = menu_boxes(&mut run, Verb::Copy);
    assert!(
        !copy_to
            .iter()
            .any(|z| matches!(z, Zone::Files(..) | Zone::NewStick(_) | Zone::Empty(..))),
        "Copy to… offers no stick's files: {copy_to:?}"
    );
    // Taken off, then placed again from the list on place 1's paper.
    let off = board(BoardPress::Off(ON_PAPER, Thing::Seed(0)));
    assert!(seek(&mut run, &|p| *p == off));
    run.touch(&off);
    run.rest();
    assert!(!has(&run, &off), "the chip is off the paper");
    let listed = board(BoardPress::Chip(Chip::List(Thing::Seed(0))));
    assert!(seek(&mut run, &|p| *p == listed), "the list holds the seed");
    run.touch(&listed);
    run.rest();
    let paper = board(BoardPress::Zone(ON_PAPER));
    assert!(seek(&mut run, &|p| *p == paper), "place 1's paper");
    run.touch(&paper);
    run.rest();
    assert!(
        seek(&mut run, &|p| *p == off),
        "the chip is on the paper again"
    );
    assert_eq!(toggles(&run), Vec::<u8>::new(), "still no form to choose");
    // Make the checklist: no blank template is printed for Electrum's words.
    let forward = back_up_continue();
    assert!(seek(&mut run, &|p| *p == forward));
    run.touch(&forward);
    run.rest();
    let template = Text::fill(
        EN.item_title_print_blank,
        &["1", EN.item_title_template_inline],
    );
    assert!(
        !run.texts().iter().any(|t| t.contains(template.as_str())),
        "no blank template: {:?}",
        run.texts()
    );
}

/// Invariant: Beside an Electrum seed, a BIP-39 seed's chip on paper under Customize backup still offers its two forms, its words and its SeedQR.
/// Regression: Holding an Electrum seed to its own words took BIP-39's forms from every seed's chip.
/// Owner: app
#[test]
fn a_bip39_seeds_chip_keeps_its_words_and_seedqr() {
    let mut run = back_ups_plan_at((1280, 800, 96));
    customise(&mut run);
    assert_eq!(toggles(&run), vec![0, 1], "words and SeedQR to choose");
}
