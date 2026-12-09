//! Back up's copy item at its foot and on the map, Which copy was this? dating the copy matched,
//! and Show the descriptor's body, reached by the presses the product's screen draws from a
//! wallet's card (`backup_copy_scan`'s walk). The camera's read is sent as the scan feature's
//! messages, as the runtime sends it; the vault owner is not run here, so a plan change it is
//! given is read as it is handed over, and answered as a vault that keeps the plan answers it.

use faraday_app_test::{hits_of, seen};
use faraday_backup::board::{BoardPress, Chip, Thing, Zone};
use faraday_kernel::shared::AnyChange;
use faraday_kernel::vaults::{self, NoteEdit, PlanChange};
use faraday_kernel::{Carried, Ctx, Feature, route};
use faraday_plan::{At, What};
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_present::Pressed as _;
use faraday_strings::EN;

use super::backup_copy_scan::{
    ZEBRA_COMPACT, at_the_copy_with, drawn, hex, own, scan_reads, view, view_of,
};
use crate::{App, DeviceApp, Msg, Press};

/// The plan changes the app handed the vault owner since the last call, each answered as a vault
/// that keeps the wallet's plan answers it.
#[derive(Default)]
struct Owner {
    changes: Vec<PlanChange>,
}

impl Owner {
    /// Sends `msg` through the app as the runtime does, the vault owner's answers included.
    fn send(&mut self, state: &mut DeviceApp, msg: Msg, cx: &Ctx<'_>) {
        let mut waiting = vec![msg];
        while let Some(msg) = waiting.pop() {
            let fx = seen(route::<App>(state, msg, cx));
            waiting.extend(fx.thens);
            for change in fx.changes {
                let (any, reply) = faraday_app_test::changed(change);
                if let AnyChange::Vaults(vaults::Change::Plan(vaults::Plan(plan))) = any {
                    self.changes.push(*plan);
                    let done = faraday_kernel::shared::Done::Vaults(vaults::Done::Plan(Ok(())));
                    waiting.push(reply(done).0);
                }
            }
        }
    }

    /// Presses `p`, which the screen must draw.
    fn press(&mut self, state: &mut DeviceApp, cx: &Ctx<'_>, p: Press) {
        let (_, hits) = drawn(state, cx);
        assert!(hits.contains(&p), "the screen draws {}", p.kind());
        let Press::App(p) = p else {
            panic!("a press of the app")
        };
        self.send(state, Msg::from(p), cx);
    }

    /// The plan saves handed over, taken.
    fn saves(&mut self) -> Vec<vaults::PlanSave> {
        core::mem::take(&mut self.changes)
            .into_iter()
            .filter_map(|c| match c {
                PlanChange::Save(save) => Some(*save),
                PlanChange::Notes(_) => None,
            })
            .collect()
    }

    /// The things dated in the plan's notes, with their dates, taken.
    fn dated(&mut self) -> Vec<(At, What, String)> {
        core::mem::take(&mut self.changes)
            .into_iter()
            .filter_map(|c| match c {
                PlanChange::Notes(n) => match n.edit {
                    NoteEdit::Check { things, date } => Some(
                        things
                            .into_iter()
                            .map(|(at, w)| (at, w, String::from(date.as_str())))
                            .collect::<Vec<_>>(),
                    ),
                    _ => None,
                },
                PlanChange::Save(_) => None,
            })
            .flatten()
            .collect()
    }
}

/// Where each drawn hit of `p` is drawn: its left, top and height.
fn hits(state: &DeviceApp, cx: &Ctx<'_>, p: &Press) -> Vec<(i32, i32, i32)> {
    let (settings, _) = <faraday_settings::Settings as Feature>::start(&mut Carried::empty(), cx);
    faraday_app_test::with_show(|show| {
        let screen = crate::present::screen(state, &settings, None, &cx.view, show)
            .expect("the app presents a screen");
        hits_of((1366, 4000), |ui| faraday_present::draw(&screen, ui))
            .into_iter()
            .filter(|h| h.press == *p)
            .map(|h| (h.rect.x, h.rect.y, h.rect.h))
            .collect()
    })
}

/// A key typed on the keyboard, as the runtime routes it to the field typing goes to.
fn typed(owner: &mut Owner, state: &mut DeviceApp, cx: &Ctx<'_>, key: Key) {
    let (settings, _) = <faraday_settings::Settings as Feature>::start(&mut Carried::empty(), cx);
    let typed = Typed {
        key,
        by: KeyBy::Hardware,
    };
    let p = faraday_app_test::with_show(|show| {
        let screen = crate::present::screen(state, &settings, None, &cx.view, show)
            .expect("the app presents a screen");
        faraday_app_test::typed_press_of(
            (1366, 4000),
            |ui| faraday_present::draw(&screen, ui),
            typed,
        )
    })
    .expect("a field takes the key");
    let Press::App(p) = p else {
        panic!("a press of the app")
    };
    owner.send(state, Msg::from(p), cx);
}

/// Check my copy pressed, and the seed's words typed back on its check: the last letter makes the match.
fn type_the_words(owner: &mut Owner, state: &mut DeviceApp, cx: &Ctx<'_>) {
    owner.press(state, cx, super::back_up_continue());
    for c in ["bacon"; 24].join(" ").chars() {
        typed(owner, state, cx, Key::Char(c));
    }
}

/// How many of the drawn lines read Done.
fn dones(texts: &[String]) -> usize {
    texts.iter().filter(|t| *t == EN.backup_done).count()
}

/// Invariant: After three scans of a seed's SeedQR copy without a match, Keep the words only leaves the copy item's card and stands at the step's foot in Continue's row; pressed there, the seed's copy becomes its words, the plan saved with them goes to the vault, the item reads Done once its words were typed back, and the map's chip says the SeedQR drawn so far stays, drawn in part.
/// Regression: Keep the words only stayed among the card's presses whatever the scans, the foot carrying only Continue, and nothing on the map said a grid drawn in part was still at its place.
/// Owner: app
#[test]
fn keep_the_words_only_joins_the_foot_after_three_scans_without_a_match() {
    let view = view();
    let cx = view.ctx();
    let mut owner = Owner::default();
    let mut state = at_the_copy_with(
        &cx,
        &[
            BoardPress::Customize,
            BoardPress::Form(Zone::Paper(0), Thing::Seed(0), 1),
        ],
    );
    type_the_words(&mut owner, &mut state, &cx);
    let keep = own(faraday_backup::Press::CopyKeepWords);
    let forward = super::back_up_continue();
    for n in 1..=2 {
        scan_reads(&mut state, &cx, hex(ZEBRA_COMPACT));
        let kept = hits(&state, &cx, &keep);
        let on = hits(&state, &cx, &forward);
        assert_eq!(
            kept.len(),
            1,
            "after {n} misses Keep the words only is drawn once"
        );
        assert!(
            on.iter().all(|c| kept[0].1 + kept[0].2 <= c.1),
            "after {n} misses it is on the card, above the foot: {kept:?} {on:?}"
        );
    }
    scan_reads(&mut state, &cx, hex(ZEBRA_COMPACT));
    let (texts, _) = drawn(&state, &cx);
    assert!(
        texts.iter().any(|t| t == "3 scans without a match"),
        "{texts:?}"
    );
    let kept = hits(&state, &cx, &keep);
    let on = hits(&state, &cx, &forward);
    assert_eq!(kept.len(), 1, "the card no longer draws it: the foot does");
    assert!(
        on.iter().any(|c| c.1 == kept[0].1 && c.0 > kept[0].0),
        "it stands in Continue's row, before it: {kept:?} {on:?}"
    );
    let before = dones(&texts);
    let _ = owner.saves();
    owner.press(&mut state, &cx, keep.clone());
    let (texts, hits_now) = drawn(&state, &cx);
    assert_eq!(
        dones(&texts),
        before + 1,
        "the copy item reads Done: {texts:?}"
    );
    assert!(!hits_now.contains(&keep), "a done item offers it no more");
    assert!(
        texts.concat().contains("SeedQRdrawninpart"),
        "the map says the SeedQR at its place is drawn in part: {texts:?}"
    );
    let saved = owner.saves();
    let last = saved.last().expect("the plan is saved again");
    let words = faraday_plan::copy_forms_on(
        &faraday_plan::Mapped::of(faraday_app_test::test_compute(), &last.shape, &last.answers),
        0,
    );
    assert!(
        words.words && !words.seedqr,
        "the plan saved keeps the words alone"
    );
    assert!(
        last.answers.part.contains(&(0, 0)),
        "and the grid at place 1 drawn in part"
    );
}

/// Invariant: A match of a seed whose words the plan keeps at two places asks Which copy was this?, and the place named is dated today in the notes of the plan the vault keeps, the thing matched at that place and no other.
/// Regression: The answer to Which copy was this? was kept with the backup's marks alone, so the Backups list never said when that copy was last checked.
/// Owner: app
#[test]
fn which_copy_was_this_dates_the_copy_named() {
    // 2026-12-09, noon UTC: the clock checked.
    let view = view_of("Savings").with_checked_clock(1_796_817_600);
    let cx = view.ctx();
    let mut owner = Owner::default();
    let mut state = at_the_copy_with(
        &cx,
        &[
            BoardPress::Customize,
            BoardPress::Menu(Chip::Placed(Zone::Paper(0), Thing::Seed(0))),
            BoardPress::MenuVerb(faraday_backup::board::menu::Verb::Copy),
            BoardPress::MenuTo(Zone::Paper(1)),
        ],
    );
    let _ = owner.dated();
    type_the_words(&mut owner, &mut state, &cx);
    let (texts, hits_now) = drawn(&state, &cx);
    assert!(
        texts.iter().any(|t| t == EN.copy_check_which_copy),
        "{texts:?}"
    );
    let which = |p| own(faraday_backup::Press::CopyWhich(p));
    assert!(hits_now.contains(&which(0)) && hits_now.contains(&which(1)));
    assert!(
        owner.dated().is_empty(),
        "no copy is dated before it is named"
    );
    owner.press(&mut state, &cx, which(1));
    assert_eq!(
        owner.dated(),
        vec![(At::Place(1), What::words(0), String::from("2026-12-09"))],
        "the copy at the second place is dated today"
    );
    let (texts, _) = drawn(&state, &cx);
    assert!(!texts.iter().any(|t| t == EN.copy_check_which_copy));
}

/// Invariant: A match of a seed whose words the plan keeps at one place dates that copy at once, with no question.
/// Regression: Only a match asked about was ever dated.
/// Owner: app
#[test]
fn a_copy_kept_at_one_place_is_dated_at_its_match() {
    let view = view().with_checked_clock(1_796_817_600);
    let cx = view.ctx();
    let mut owner = Owner::default();
    let mut state = at_the_copy_with(&cx, &[]);
    let _ = owner.dated();
    type_the_words(&mut owner, &mut state, &cx);
    let (texts, _) = drawn(&state, &cx);
    assert!(!texts.iter().any(|t| t == EN.copy_check_which_copy));
    assert_eq!(
        owner.dated(),
        vec![(At::Place(0), What::words(0), String::from("2026-12-09"))]
    );
}

/// Invariant: Show the descriptor's item draws the wallet's descriptor row; its press opens the wallet's code (the sheet titled with the wallet) and the item reads Shown.
/// Regression: The item opened to its title alone, with no way to show the code and so no way to be done.
/// Owner: app
#[test]
fn show_the_descriptor_opens_the_wallets_code() {
    let view = view();
    let cx = view.ctx();
    let mut owner = Owner::default();
    let mut state = at_the_copy_with(
        &cx,
        &[
            BoardPress::Software,
            BoardPress::Customize,
            BoardPress::Off(Zone::Paper(0), Thing::Whole),
        ],
    );
    type_the_words(&mut owner, &mut state, &cx);
    // Each item in turn is passed by Continue until Show the descriptor's.
    let show = own(faraday_backup::Press::ShowDescriptor);
    let mut steps = 0;
    while !drawn(&state, &cx).1.contains(&show) {
        steps += 1;
        assert!(
            steps <= 4,
            "Show the descriptor's item is reached by Continue"
        );
        owner.press(&mut state, &cx, super::back_up_continue());
    }
    let (texts, _) = drawn(&state, &cx);
    assert!(texts.iter().any(|t| t == EN.backup_not_shown), "{texts:?}");
    assert!(texts.iter().any(|t| t == EN.descriptor_row_descriptor));
    owner.press(&mut state, &cx, own(faraday_backup::Press::ShowDescriptor));
    let (texts, hits_now) = drawn(&state, &cx);
    assert!(
        texts.iter().any(|t| t.contains("Spending")),
        "the wallet's code sheet, titled with the wallet: {texts:?}"
    );
    assert!(
        hits_now.iter().any(|h| matches!(
            h,
            Press::App(crate::AppPress::Device(faraday_device::Press::Scan(_)))
        )),
        "the code sheet is up"
    );
    assert!(
        texts.iter().any(|t| t == EN.backup_shown)
            && !texts.iter().any(|t| t == EN.backup_not_shown),
        "the item reads Shown: {texts:?}"
    );
}
