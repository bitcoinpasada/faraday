//! The visit's screens: what the page and each sheet draw, and that every control drawn does
//! what it says.

use faraday_app_test::{TestView, hits_of};
use faraday_kernel::session::FileKind;
use faraday_kernel::{Feature, route};
use faraday_port::storage::{StickId, StickInfo, StickMake};
use faraday_present::Present;
use faraday_text::Text;

use crate::state::{NameTaken, Sheet, Taken};
use crate::{Msg, Press, State, StickVisit};

fn stick(files: &[(&str, u64)]) -> StickInfo {
    StickInfo {
        id: StickId(Text::of("a")),
        label: Text::of("a"),
        boot: true,
        serial: None,
        files: files.iter().map(|(n, s)| (Text::of(n), *s)).collect(),
        vaults: Vec::new(),
        make: StickMake::default(),
    }
}

fn view() -> TestView {
    TestView::device()
        .with_sticks(vec![stick(&[("a.txt", 10), ("b.psbt", 20)])])
        .with_outbox_named("x.txt")
        .with_inbox_file("i.txt", FileKind::Text)
}

/// A state after the stick arrived: what a visit ticks on its own is ticked.
fn arrived(view: &TestView) -> State {
    let mut state = State::new(None);
    let _ = StickVisit::notice(
        &mut state,
        &faraday_kernel::Notice::Facts(faraday_kernel::FactsChanged::Sticks),
        &view.ctx(),
    );
    state
}

/// The presses of the top layer drawn, at this size: the sheet on show, else the two cards one
/// under the other, as the Files page stands them on a small panel.
pub(crate) fn drawn(state: &State, view: &TestView, size: (u16, u16)) -> Vec<Press> {
    view.showing(|v, show| {
        let sheet = crate::sheet(state, v, show);
        let (faraday, stick) = StickVisit::present(state, v, show).into_cards();
        let hits = hits_of(size, |ui| {
            let w = f32::from(size.0);
            if let Some((_, dialog)) = &sheet {
                faraday_organisms::sheet::dialog(dialog, ui, (0.0, w, f32::from(size.1)));
            } else {
                let y = faraday_organisms::content::draw(&faraday, ui, (0.0, 0.0, w));
                faraday_organisms::content::draw(&stick, ui, (0.0, y, w));
            }
        });
        let top = hits.iter().map(|h| h.layer).max().unwrap_or(0);
        hits.into_iter()
            .filter(|h| h.layer == top)
            .map(|h| h.press)
            .collect()
    })
}

type Snap = (
    Vec<Text>,
    Vec<Text>,
    Vec<Text>,
    usize,
    Option<(StickId, Text)>,
    Option<Sheet>,
);

fn snap(s: &State) -> Snap {
    (
        s.out.clone(),
        s.inn.clone(),
        s.from_inbox.clone(),
        s.shown,
        s.menu.clone(),
        s.sheet,
    )
}

/// Invariant: Every control the visit's two cards draw, on a wide panel and a small one, does what its label says: it changes what is ticked, the stick shown, the menu or the sheet, or it asks the session or the disk process.
/// Regression: A button was drawn whose press the feature ignored, so a tap did nothing.
/// Owner: app
#[test]
fn every_control_the_page_draws_does_something() {
    let v = view();
    let a = || StickId(Text::of("a"));
    let out = v.ctx().view.session.outbox()[0].id;
    let inbox = v.ctx().view.session.inbox()[0].id;
    for size in [(1400, 3000), (480, 3000)] {
        let presses = drawn(&arrived(&v), &v, size);
        for want in [
            Press::Out(out),
            Press::Inbox(inbox),
            Press::In(a(), Text::of("a.txt")),
            Press::Copy(a()),
            Press::Write(a()),
            Press::OutAll,
            Press::InAll(a()),
        ] {
            assert!(presses.contains(&want), "{size:?} draws every control");
        }
        for p in presses {
            let mut state = arrived(&v);
            let before = snap(&state);
            let s = faraday_app_test::seen(route::<StickVisit>(
                &mut state,
                Msg::Press(p.clone()),
                &v.ctx(),
            ));
            assert!(
                snap(&state) != before || !s.order.is_empty(),
                "a press does something"
            );
        }
    }
}

/// Invariant: With a stick in and a key or secret held, the page draws the Lock card with Lock and no Import or Write.
/// Regression: The stick's files were drawn over a session that must lock first.
/// Owner: app
#[test]
fn a_stick_in_with_a_secret_held_draws_lock_and_no_import() {
    let held = faraday_kernel::Holds {
        kept: true,
        ..faraday_kernel::Holds::NONE
    };
    let v = view().with_holds(held);
    let presses = drawn(&arrived(&v), &v, (1400, 3000));
    assert!(presses.contains(&Press::Lock));
    let acts = |p: &Press| matches!(p, Press::Copy(_) | Press::Write(_));
    assert!(!presses.iter().any(acts));
}

/// Invariant: The Already on the stick sheet draws Replace, Keep both and Cancel, and only those take presses while it stands.
/// Regression: The sheet's buttons were drawn with the page's presses still taken beside them.
/// Owner: app
#[test]
fn the_taken_sheet_takes_only_its_own_presses() {
    let v = view();
    let mut state = arrived(&v);
    let a = || StickId(Text::of("a"));
    state.sheet = Some(Sheet::Taken);
    state.taken_on = Some(a());
    state.taken = vec![Taken {
        name: Text::of("x.txt"),
        keep_as: Text::of("x-2.txt"),
    }];
    let presses = drawn(&state, &v, (1400, 3000));
    assert!(presses.contains(&Press::Replace(a())) && presses.contains(&Press::KeepBoth(a())));
    assert!(!presses.contains(&Press::Write(a())));
}

/// Invariant: The name-taken sheet draws the Overwrite hold only when the hash of the file on the stick is known, and always Save beside and Cancel.
/// Regression: Overwrite was offered over a file that could not be read, which destroys a vault that may be another.
/// Owner: app
#[test]
fn name_taken_draws_overwrite_only_with_the_hash() {
    let v = view();
    for (sha, hold) in [
        (None, false),
        (Some(faraday_port::storage::Sha256([1; 32])), true),
    ] {
        let mut state = arrived(&v);
        state.sheet = Some(Sheet::NameTaken);
        state.names.push_back(NameTaken {
            stick: StickId(Text::of("a")),
            name: Text::of("v.kdbx"),
            on_stick: Text::of("v.kdbx"),
            sha,
            sent: None,
            id: faraday_kernel::FileId::minted(1),
            inbox: false,
            beside: Text::of("v-2.kdbx"),
            other: None,
        });
        let presses = drawn(&state, &v, (1400, 3000));
        let overwrite = |p: &Press| matches!(p, Press::Overwrite(..));
        let beside = |p: &Press| matches!(p, Press::Beside(..));
        assert_eq!(presses.iter().any(overwrite), hold);
        assert!(presses.iter().any(beside) && presses.contains(&Press::Cancel));
    }
}

/// The tag of the row of `name` in each of the visit's two cards, In Faraday's and the stick's.
fn tags(state: &State, view: &TestView, name: &str) -> [Option<String>; 2] {
    use faraday_organisms::content::{Block, Content};
    let tag = |card: &Content<'_, Press>| {
        let rows = card.0.iter().filter_map(|b| match b {
            Block::MoreRows(rows) => Some(rows),
            _ => None,
        });
        let row = rows.flatten().find(|r| r.row.headline.as_str() == name)?;
        let (tag, _) = row.row.trailing.as_ref()?;
        Some(tag.as_str().to_owned())
    };
    view.showing(|v, show| {
        let (faraday, stick) = StickVisit::present(state, v, show).into_cards();
        [tag(&faraday), tag(&stick)]
    })
}

/// Invariant: A file waiting in Faraday is tagged as on the stick only while the stick lists the very file, at its size: a later file of the name of one written is tagged as any other that waits, and so is one whose namesake the stick no longer lists; the stick's row is tagged as in Faraday only while Faraday holds that file.
/// Regression: The mark was kept by name, so a new file under a written file's name was drawn as on the stick already though the stick held the old one, and a written file was still drawn as in Faraday, which no longer had it.
/// Owner: app
#[test]
fn a_file_is_tagged_on_the_stick_only_while_it_is_that_file() {
    let v = |files: &[(&str, u64)], outbox: &[&str]| {
        let view = TestView::device().with_sticks(vec![stick(files)]);
        outbox.iter().fold(view, |v, n| v.with_outbox_named(n))
    };
    let on = [("x.txt", 5)];
    let both = ["y.txt", "x.txt"];
    // x.txt, the second file the session holds, is written, and the stick then lists it.
    let before = v(&[], &both);
    let mut state = arrived(&before);
    let mut send =
        |msg| faraday_app_test::seen(route::<StickVisit>(&mut state, msg, &before.ctx()));
    let _ = send(Msg::Press(Press::Out(
        before.ctx().view.session.outbox()[0].id,
    )));
    let mut write = send(Msg::Press(Press::Write(StickId(Text::of("a")))));
    let mut sent = send(crate::tests::answered(write.changes.remove(0), b"bytes"));
    let _ = send(crate::tests::write_answered(sent.asks.remove(0)));
    let [here, there] = tags(&state, &v(&on, &both), "x.txt");
    let [waits, _] = tags(&state, &v(&on, &both), "y.txt");
    assert!(here != waits && there.is_some());
    // Another x.txt, the only file there is now: the one written has left Faraday.
    let now = tags(&state, &v(&on, &["x.txt"]), "x.txt");
    assert_eq!(now, [waits.clone(), None]);
    // The stick no longer lists it, or lists it at another size.
    for files in [&[][..], &[("x.txt", 6)][..]] {
        let [here, _] = tags(&state, &v(files, &both), "x.txt");
        assert_eq!(here, waits);
    }
}

/// What the page's Outbox rows say: each row's headline, its trailing tag and whether it has a press.
fn outbox_rows(state: &State, view: &TestView) -> Vec<(String, String, bool)> {
    view.showing(|v, show| {
        let model = crate::present::faraday(
            state,
            v,
            show.strings(),
            v.facts.sticks.listed.first(),
            true,
        );
        model
            .0
            .iter()
            .filter_map(|b| match b {
                faraday_organisms::content::Block::MoreRows(rows) => Some(rows),
                _ => None,
            })
            .flatten()
            .map(|r| &r.row)
            .map(|r| {
                (
                    r.headline.as_str().to_owned(),
                    r.trailing
                        .as_ref()
                        .map(|(t, _)| t.as_str().to_owned())
                        .unwrap_or_default(),
                    !matches!(r.offered, faraday_organisms::Offered::No),
                )
            })
            .collect()
    })
}

fn select_all_label(state: &State, view: &TestView) -> String {
    view.showing(|v, show| {
        let model = crate::present::faraday(
            state,
            v,
            show.strings(),
            v.facts.sticks.listed.first(),
            true,
        );
        model
            .0
            .iter()
            .filter_map(|b| match b {
                faraday_organisms::content::Block::Buttons(bs) => Some(bs),
                _ => None,
            })
            .flatten()
            .map(|b| b.label.as_str().to_owned())
            .find(|l| l.contains("elect all"))
            .unwrap_or_default()
    })
}

/// Invariant: A file held in a backup is drawn with no press and a tag of its own, not the one of a file that is ready; and Select all reads as its opposite once every other file is ticked, as pressing it would clear them.
/// Regression: The row said Ready on a file that cannot be ticked, and the button said Select all although pressing it cleared the ticks.
/// Owner: app
#[test]
fn a_file_in_a_backup_is_drawn_tagged_and_not_counted_by_select_all() {
    let v = TestView::device()
        .with_sticks(vec![stick(&[])])
        .with_outbox_named("kept.gpg")
        .with_outbox_named("free.psbt")
        .with_held_files(&["kept.gpg"]);
    let mut state = arrived(&v);
    let rows = outbox_rows(&state, &v);
    let kept = rows.iter().find(|r| r.0 == "kept.gpg").expect("row");
    let free = rows.iter().find(|r| r.0 == "free.psbt").expect("row");
    assert!(!kept.2 && free.2 && kept.1 != free.1);
    let every = select_all_label(&state, &v);
    let free = v.ctx().view.session.outbox()[1].id;
    let _ = route::<StickVisit>(&mut state, Msg::Press(Press::Out(free)), &v.ctx());
    assert_ne!(every, select_all_label(&state, &v), "one is unticked");
}
