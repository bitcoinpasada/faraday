//! Make codex32 shares' worksheets as a person reads them against paper (`docs/CODEX32.md` §6.4,
//! §6.5, §7): the review's translation worksheet for BIP 93's second vector, the dice sheet in a
//! column beside the work on a wide window, the small panel's context tiles, and the worksheet's
//! view following the box typed in a timed move (§7.5), at once with motion off.

use faraday_codex_shares::{Cell, Press as S};
use faraday_port::event::{Input, Key};
use faraday_strings::EN;

use super::create_codex32::{on_keys, on_keys_from, on_the_way_from, sheet};
use super::{AppPress, Press, Run, chose_appearance, first_appearance, has, to_home};

/// The wide display and the Pi's panel.
const SIZES: [(u16, u16, u16); 2] = [(1280, 800, 160), (480, 640, 286)];
const SMALL: (u16, u16, u16) = (480, 640, 286);
const WIDE: (u16, u16, u16) = (1280, 800, 160);

/// BIP 93's second vector: shares A and C of the set `name`, 2 of 3, and the share D they make.
const SHARES: [&str; 3] = [
    "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm",
    "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn",
    "ms12namedll4f8jlh4e5vdvuldlfxu2jhdnlsm97xvenrxeg",
];

/// The booklet's second alphabet less its empty corner `×`: how a translation symbol is written.
const SYMBOLS: &str = "ℵαβΓΔεηΘΛμΞΠρΣΦΨΩ@#%¢¥€¤⊕†‡§¶♦♥";

fn tap(run: &mut Run, press: &Press) {
    run.touch(press);
    run.rest();
}

fn typing(run: &mut Run, text: &str) {
    for c in text.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
}

/// Wheels the page up, then down, until `press` is drawn, as a person finds a control.
fn bring(run: &mut Run, press: &Press) {
    run.wheel_until(&|p| p == press, -40);
    run.wheel_until(&|p| p == press, 40);
}

/// Wheels the page a notch at a time, down and then up, until `seen` holds, as a person scrolls
/// to a line.
fn wheel_to(run: &mut Run, seen: &dyn Fn(&Run) -> bool) {
    for dy in [40, -40] {
        for _ in 0..16 {
            if seen(run) {
                return;
            }
            run.input(Input::Wheel {
                at: faraday_port::values::Point { x: 240, y: 320 },
                dx: 0,
                dy,
            });
            run.rest();
        }
    }
}

/// The codex32 cards' cell under `is`, wherever drawn.
fn cell_is(is: impl Fn(Cell) -> bool) -> impl Fn(&Press) -> bool {
    move |p| match p {
        Press::App(AppPress::Device(faraday_device::Press::Keys(
            faraday_keys_area::Press::CodexShares(S::Cell(c)),
        ))) => is(*c),
        _ => false,
    }
}

/// A cell of the checksum worksheet alone, not of the string's boxes: the residue of `ms`, a sum
/// or a lookup row's.
fn worksheet_cell() -> impl Fn(&Press) -> bool {
    cell_is(|c| matches!(c, Cell::Hrp { .. } | Cell::Sum { .. } | Cell::Lookup { .. }))
}

/// Where each drawn cell under `is` stands: its press and its rectangle's left and top.
fn cells(run: &Run, is: &dyn Fn(&Press) -> bool) -> Vec<(Press, i32, i32)> {
    run.runtime
        .hits()
        .iter()
        .filter(|h| is(&h.press))
        .map(|h| (h.press.clone(), h.rect.x, h.rect.y))
        .collect()
}

/// The left edge of the drawn cell `press`, if drawn.
fn x_of(at: &[(Press, i32, i32)], press: &Press) -> Option<i32> {
    at.iter().find(|(p, _, _)| p == press).map(|c| c.1)
}

/// Shares A and C typed in on the Enter card, opened by the typed way.
fn typed_in(size: (u16, u16, u16)) -> Run {
    let mut run = on_the_way_from(on_keys(size), "name", 1);
    typing(&mut run, &SHARES[0][9..35]);
    typing(&mut run, &SHARES[1][9..35]);
    run
}

/// Invariant: The review's Share D tab draws the translation worksheet towards D of BIP 93's second vector: its head names Share D, A's and C's translation symbols are written in the booklet's second alphabet, and each sum cell a press opens reads the character of D at its box, the sum of A's and C's translated characters. At a wide window and on the Pi's panel.
/// Regression: The review had no translation worksheet (a derived share's tab drew nothing), or the sum row read other than the vector's share D, or the symbols drew as `?`.
/// Owner: app
#[test]
fn the_reviews_share_d_tab_is_bip93s_translation_worksheet() {
    let sum = cell_is(|c| matches!(c, Cell::TSum { .. }));
    for size in SIZES {
        let mut run = typed_in(size);
        tap(&mut run, &sheet(S::Next));
        assert!(
            has(&run, &sheet(S::Tab(0))),
            "the review's tabs at {size:?}"
        );
        // The tabs: Checksum · A, Checksum · C, Share D, Secret.
        tap(&mut run, &sheet(S::Tab(2)));
        assert!(
            run.texts().iter().any(|t| t == "Translation to Share D"),
            "the Share D tab's head at {size:?}: {:?}",
            run.texts()
        );
        let glyphs = run
            .texts()
            .iter()
            .filter(|t| t.chars().count() == 1 && SYMBOLS.contains(t.as_str()))
            .count();
        assert!(glyphs >= 2, "A's and C's symbols drawn: {:?}", run.texts());
        // On the small panel the sheet's head, with its tools, leaves the worksheet below the fold.
        run.wheel_until(&sum, 40);
        let drawn = cells(&run, &sum);
        assert!(!drawn.is_empty(), "the sum row is drawn at {size:?}");
        // Boxes of the data and the checksum, where D's character is neither A's nor C's: a sum
        // row copied from one input, or translated by a wrong symbol, reads otherwise.
        let mut picked = telling(&run, &sum);
        for dx in [40, -40] {
            for _ in 0..12 {
                if picked.len() >= 3 {
                    break;
                }
                let Some(&(_, x, y)) = cells(&run, &sum).first() else {
                    break;
                };
                run.input(Input::Wheel {
                    at: faraday_port::values::Point { x: x + 4, y: y + 4 },
                    dx,
                    dy: 0,
                });
                run.rest();
                picked = telling(&run, &sum);
            }
        }
        assert!(
            !picked.is_empty(),
            "a data box of the sum row is reached at {size:?}"
        );
        for (press, b) in picked.iter().take(3) {
            let want = char_at(2, *b).to_ascii_uppercase();
            run.scroll_to(press);
            tap(&mut run, press);
            assert!(
                run.texts().iter().any(|t| t.contains(" + ")
                    && t.to_ascii_uppercase().ends_with(&format!(" = {want}"))),
                "box {b} of D reads {want} at {size:?}: {:?}",
                run.texts()
            );
            run.input(Input::Back);
            run.rest();
        }
    }
}

/// Share `s`'s character at box `b` (from 1), of [`SHARES`].
fn char_at(s: usize, b: u8) -> char {
    SHARES[s].chars().nth(usize::from(b) - 1).unwrap_or('?')
}

/// The drawn sum cells of boxes 10 on whose character of D is neither A's nor C's, with the box.
fn telling(run: &Run, sum: &dyn Fn(&Press) -> bool) -> Vec<(Press, u8)> {
    cells(run, sum)
        .into_iter()
        .filter_map(|(press, _, _)| match press {
            Press::App(AppPress::Device(faraday_device::Press::Keys(
                faraday_keys_area::Press::CodexShares(S::Cell(Cell::TSum { b, .. })),
            ))) if b >= 10 && char_at(2, b) != char_at(0, b) && char_at(2, b) != char_at(1, b) => {
                Some((press, b))
            }
            _ => None,
        })
        .collect()
}

/// Invariant: On a wide window the dice sheet stands in a column at the right of the checksum worksheet while a character is rolled, and the faces of a character pressed move neither the sheet nor the worksheet; on the Pi's panel the two are not drawn together, the panel's tiles swapping them.
/// Regression: The dice sheet stood over the worksheet, pushing it down the page, so a person rolling could not see both, or a face pressed inside a character moved the page and the tracks (main 7285b52a3)
/// Owner: app
#[test]
fn the_dice_sheet_stands_beside_the_worksheet_on_a_wide_window() {
    let given = worksheet_cell();
    let dice = |p: &Press| *p == sheet(S::DiceSheet);
    let mut run = on_the_way_from(on_keys(WIDE), "cash", 0);
    for face in [1, 2, 1] {
        run.touch(&sheet(S::Face(face)));
    }
    run.rest();
    let work = cells(&run, &given);
    let column = cells(&run, &dice);
    assert!(!work.is_empty(), "the worksheet is drawn");
    assert_eq!(column.len(), 1, "the dice sheet is drawn");
    let right = work.iter().map(|c| c.1).max().unwrap_or(0);
    assert!(
        column[0].1 > right,
        "the dice sheet at x {} stands right of the worksheet's cells (to {right})",
        column[0].1
    );
    for face in [2, 1, 2, 1, 2] {
        run.touch(&sheet(S::Face(face)));
        run.rest();
        assert!(cells(&run, &given) == work, "a face moves no cell");
        assert!(cells(&run, &dice) == column, "a face moves no track");
    }

    let mut run = on_the_way_from(on_keys(SMALL), "cash", 0);
    run.touch(&sheet(S::Face(1)));
    run.rest();
    bring(&mut run, &sheet(S::Panel(0)));
    assert!(has(&run, &sheet(S::Panel(0))), "the Dice tile");
    run.scroll_where(dice);
    assert!(run.draws_where(dice), "the dice panel while rolling");
    run.scroll_where(&given);
    assert!(!run.draws_where(&given), "the worksheet waits on its tile");
    bring(&mut run, &sheet(S::Panel(1)));
    tap(&mut run, &sheet(S::Panel(1)));
    run.scroll_where(&given);
    assert!(
        run.draws_where(&given),
        "the Checksum tile shows the worksheet"
    );
    run.scroll_where(dice);
    assert!(!run.draws_where(dice), "and not the dice");
}

/// Invariant: On the Pi's panel the Enter card has a tile row, Checksum and String where the characters are typed: the string typed is shown first, Checksum shows the worksheet instead, and String the string again. A wide window has no tiles and shows both.
/// Regression: The small panel stacked the string over the worksheet over the pad, so the worksheet had a few rows of the panel, or a tile swapped nothing.
/// Owner: app
#[test]
fn the_small_panels_tiles_swap_the_context_panel() {
    let given = worksheet_cell();
    let typed = SHARES[0][9..15].to_ascii_uppercase();
    let shows_string = |run: &Run| {
        typed.chars().all(|c| {
            run.texts()
                .iter()
                .any(|t| t.to_ascii_uppercase() == c.to_string())
        })
    };
    let mut run = on_the_way_from(on_keys(SMALL), "name", 1);
    typing(&mut run, &SHARES[0][9..15]);
    bring(&mut run, &sheet(S::Panel(1)));
    assert!(has(&run, &sheet(S::Panel(1))), "the Checksum tile");
    assert!(has(&run, &sheet(S::Panel(2))), "the String tile");
    assert!(
        !has(&run, &sheet(S::Panel(0))),
        "no Dice tile for typed characters"
    );
    wheel_to(&mut run, &shows_string);
    assert!(shows_string(&run), "the string first: {:?}", run.texts());
    run.scroll_where(&given);
    assert!(!run.draws_where(&given), "the string alone");
    bring(&mut run, &sheet(S::Panel(1)));
    tap(&mut run, &sheet(S::Panel(1)));
    run.scroll_where(&given);
    assert!(run.draws_where(&given), "the Checksum tile's worksheet");
    bring(&mut run, &sheet(S::Panel(2)));
    tap(&mut run, &sheet(S::Panel(2)));
    run.scroll_where(&given);
    assert!(!run.draws_where(&given), "the String tile's string alone");
    wheel_to(&mut run, &shows_string);
    assert!(shows_string(&run), "the string again: {:?}", run.texts());

    let mut run = on_the_way_from(on_keys(WIDE), "name", 1);
    typing(&mut run, &SHARES[0][9..15]);
    assert!(!has(&run, &sheet(S::Panel(1))), "no tiles on a wide window");
    run.scroll_where(&given);
    assert!(run.draws_where(&given), "the worksheet with the string");
}

/// What a person sees of the worksheet after one more character: where its cells stood before
/// the key, 100 ms after it, and once it has settled.
struct Move {
    before: Vec<(Press, i32, i32)>,
    mid: Vec<(Press, i32, i32)>,
    end: Vec<(Press, i32, i32)>,
}

/// Types the characters of share A one at a time on the Pi's panel until one moves the
/// worksheet's view, and gives that move.
fn first_move(run: &mut Run) -> Option<Move> {
    let given = cell_is(|c| matches!(c, Cell::Given { .. }));
    for c in SHARES[0][9..35].chars() {
        let before = cells(run, &given);
        run.input(Input::Key(Key::Char(c)));
        run.fixtures.advance(100);
        run.settle();
        let mid = cells(run, &given);
        for _ in 0..6 {
            run.fixtures.advance(100);
            run.settle();
        }
        let end = cells(run, &given);
        let moved = before
            .iter()
            .any(|(p, x, _)| x_of(&end, p).is_some_and(|e| e != *x));
        if moved {
            return Some(Move { before, mid, end });
        }
    }
    None
}

/// The Checksum tile pressed and the page scrolled to the worksheet, as a person brings it up.
fn on_the_worksheet(run: &mut Run) {
    bring(run, &sheet(S::Panel(1)));
    tap(run, &sheet(S::Panel(1)));
    run.scroll_where(cell_is(|c| matches!(c, Cell::Given { .. })));
}

/// The device on the Pi's panel with Motion turned Off in Settings' Appearance, back on Home.
fn motion_off() -> Run {
    let mut run = Run::start_at(SMALL.0, SMALL.1, SMALL.2);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Settings),
    ))));
    run.rest();
    let mut off = first_appearance();
    off.motion = faraday_kernel::settings::Motion::Off;
    chose_appearance(&mut run, off);
    run.rest();
    to_home(&mut run);
    run
}

/// Invariant: On the Pi's panel, where the checksum worksheet is wider than its view, a character typed past the view's edge brings the box into view in a timed move: 100 ms after the key the cells stand part way between where they were and where they end. With motion off the first frame is where they end.
/// Regression: The view jumped to the box at once, so a person comparing with paper lost their place at every column; or under motion off it still glided.
/// Owner: app
#[test]
fn the_worksheet_follows_the_box_typed_in_a_timed_move() {
    let mut run = on_the_way_from(on_keys(SMALL), "name", 1);
    on_the_worksheet(&mut run);
    let m = first_move(&mut run).expect("a character typed past the view moves it");
    let part_way = m
        .before
        .iter()
        .any(|(p, x, _)| match (x_of(&m.mid, p), x_of(&m.end, p)) {
            (Some(mid), Some(end)) => (mid - x) * (end - mid) > 0,
            _ => false,
        });
    assert!(part_way, "a cell part way 100 ms in");

    let run = motion_off();
    let mut run = on_the_way_from(on_keys_from(run), "name", 1);
    on_the_worksheet(&mut run);
    let m = first_move(&mut run).expect("a character typed past the view moves it");
    assert!(m.mid == m.end, "with motion off the view is there at once");
}

/// Whether the eye's tooltip, brought up by the pointer resting on it, reads `words`: an icon
/// button names what a press does by its tooltip.
fn eye_says(run: &mut Run, words: &str) -> bool {
    let at = run
        .runtime
        .hits()
        .iter()
        .find(|h| h.press == sheet(S::Eye))
        .map(|h| faraday_port::values::Point {
            x: h.rect.x + h.rect.w / 2,
            y: h.rect.y + h.rect.h / 2,
        })
        .expect("the eye is drawn");
    run.input(Input::Hover(None));
    run.input(Input::Hover(Some(at)));
    for _ in 0..20 {
        run.fixtures.advance(50);
        run.settle();
    }
    let said = run.texts().iter().any(|t| t == words);
    run.input(Input::Hover(None));
    said
}

/// Invariant: Once the worksheet holds sheets an eye is drawn, worded for what a press does: a press masks every character the sheets show, and the next asks the device check before they show again. At a wide window and on the Pi's panel.
/// Regression: Nothing drew the eye, so typed characters stayed on the screen for as long as the worksheet was up (the commit that fixed it).
/// Owner: app
#[test]
fn the_eye_masks_the_sheets_and_asks_before_showing_them_again() {
    // The characters the sheet in view draws, as (letters, bullets): on the small panel the page
    // is wheeled down to the string first.
    let drawn = |run: &mut Run| {
        for _ in 0..40 {
            let texts = run.texts();
            if texts
                .iter()
                .any(|t| t == "•" || (t.chars().count() == 1 && t.chars().all(char::is_alphabetic)))
            {
                break;
            }
            let at = run.over_the_page(240, 320);
            run.input(Input::Wheel { at, dx: 0, dy: 40 });
            run.rest();
        }
        let texts = run.texts();
        let bullets = texts.iter().filter(|t| *t == "•").count();
        let letters = texts
            .iter()
            .filter(|t| t.chars().count() == 1 && t.chars().all(char::is_alphabetic))
            .count();
        (letters, bullets)
    };
    for size in SIZES {
        let mut run = typed_in(size);
        assert!(has(&run, &sheet(S::Eye)), "the eye at {size:?}");
        assert!(eye_says(&mut run, EN.tip_hide), "{size:?}");
        let (letters, bullets) = drawn(&mut run);
        assert!(
            letters > 0 && bullets == 0,
            "the characters show before the eye at {size:?}"
        );
        bring(&mut run, &sheet(S::Eye));
        tap(&mut run, &sheet(S::Eye));
        assert!(eye_says(&mut run, EN.tip_show), "{size:?}");
        let (_, bullets) = drawn(&mut run);
        assert!(
            bullets > 0,
            "the characters on the sheet in view are masked at {size:?}"
        );
        bring(&mut run, &sheet(S::Eye));
        tap(&mut run, &sheet(S::Eye));
        assert!(
            run.texts()
                .iter()
                .any(|t| t.starts_with("Before") && EN.devices_before.starts_with(t.as_str())),
            "the check asks before they show again at {size:?}: {:?}",
            run.texts()
        );
    }
}

/// Invariant: The first face rolled for a share's first character, before any box of the share holds one, is drawn as a secret, its die's row and, where the dice sheet stands, its track; masked by the eye nothing on the page is. At a wide window and on the Pi's panel.
/// Regression: The rolls and the bits were drawn as plain text, so a frame showing what makes a share was one the runtime could keep (the commit that fixed it).
/// Owner: app
#[test]
fn a_roll_on_the_dice_page_is_drawn_as_a_secret() {
    let secret = |run: &Run| {
        run.runtime
            .seen()
            .ink
            .is_some_and(|ink| ink.0.iter().any(|i| i.secret))
    };
    for size in SIZES {
        let mut run = on_the_way_from(on_keys(size), "cash", 0);
        assert!(!secret(&run), "nothing rolled yet at {size:?}");
        tap(&mut run, &sheet(S::Face(4)));
        assert!(secret(&run), "the roll at {size:?}");
        tap(&mut run, &sheet(S::Eye));
        assert!(!secret(&run), "masked at {size:?}");
    }
}
