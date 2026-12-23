//! What the Files page does with a file's menu, its Rename popup and what the session answers.

use faraday_app_test::{TestView, changed, done, hits_of, seen};
use faraday_kernel::session::{self, FileKind};
use faraday_kernel::shared::{AnyChange, Change, Changed, Done};
use faraday_kernel::{AtLock, Carried, Feature, FileId, Notice, route};
use faraday_port::event::Key;
use faraday_present::Drawn;

use crate::names::{NameRefusal, checked};
use crate::{Body, Files, FilesPress, Msg, Offer, Out, Over, Page, Press, State, body, over};

mod add_signatures;
mod add_to_vault;
mod after_import;
mod for_key;
mod gpg_restore_offer;
mod make_wallet;
mod rows_say;
mod scanned_hold;
mod together_load;
mod vault_offers;
mod visit_loads;

type Fx = faraday_app_test::Seen<Msg, Out>;

fn start(view: &TestView) -> State {
    Files::start(&mut Carried::empty(), &view.ctx()).0
}

fn send(state: &mut State, view: &TestView, msg: Msg) -> Fx {
    seen(route::<Files>(state, msg, &view.ctx()))
}

fn press(state: &mut State, view: &TestView, press: FilesPress) -> Fx {
    send(state, view, Msg::Press(Press::Files(press)))
}

fn type_in(state: &mut State, view: &TestView, text: &str) {
    for c in text.chars() {
        let _ = send(state, view, Msg::Key(Key::Char(c)));
    }
}

fn clear_name(state: &mut State, view: &TestView) {
    for _ in 0..64 {
        let _ = send(state, view, Msg::Key(Key::Backspace));
    }
}

/// Whether the Rename popup is drawn: it alone has the Rename button.
fn rename_open(state: &State, view: &TestView) -> bool {
    sheet_presses(state, view).contains(&Press::Files(FilesPress::RenameGo))
}

/// Whether a file's menu is drawn: only it draws Details.
fn menu_open(state: &State, view: &TestView, id: FileId) -> bool {
    sheet_presses(state, view).contains(&Press::Files(FilesPress::Details(id)))
}

/// Whether a press was refused: the route gave its refusal (`Fx::Refused`).
fn refused(fx: &Fx) -> bool {
    !fx.refused.is_empty()
}

/// The ids of the Outbox's files, in order.
fn outbox(view: &TestView) -> Vec<FileId> {
    view.ctx()
        .view
        .session
        .outbox()
        .iter()
        .map(|f| f.id)
        .collect()
}

fn inbox(view: &TestView) -> Vec<FileId> {
    view.ctx()
        .view
        .session
        .inbox()
        .iter()
        .map(|f| f.id)
        .collect()
}

/// The renames the session was asked for in these effects: the file and the name.
fn renames(fx: Fx) -> Vec<(FileId, String)> {
    fx.changes
        .into_iter()
        .filter_map(|c| match changed(c).0 {
            AnyChange::Session(session::Change::RenameFile(r)) => {
                Some((r.file, r.name.as_str().to_owned()))
            }
            _ => None,
        })
        .collect()
}

/// Opens the Rename popup of Outbox file `id` as a person does: the menu, then Rename.
fn open_rename(state: &mut State, view: &TestView, id: FileId) {
    let _ = press(state, view, FilesPress::Menu(id));
    let _ = press(state, view, FilesPress::Rename(id));
}

/// Invariant: Rename keeps the refusals `main` had (an empty stem, a leading dot, a control character, any of `/ \ : * ? " < > |`, more than 255 characters with the extension) and refuses the names Windows keeps for devices whatever follows their first dot, and takes every other name.
/// Regression: The session's rename took any name, so a name no stick could hold reached the stick.
/// Owner: app
#[test]
fn a_name_is_refused_where_main_refused_it_and_for_windows_devices() {
    let refused = |stem: &str, ext: &str| checked(stem, ext).err();
    assert_eq!(refused("", ".txt"), Some(NameRefusal::Empty));
    assert_eq!(refused("   ", ".txt"), Some(NameRefusal::Empty));
    assert_eq!(refused(".hidden", ""), Some(NameRefusal::Dot));
    for bad in [
        "a/b", "a\\b", "a:b", "a*b", "a?b", "a\"b", "a<b", "a>b", "a|b", "a\u{7}b", "a\nb",
    ] {
        assert_eq!(
            refused(bad, ".txt"),
            Some(NameRefusal::Character),
            "{bad:?}"
        );
    }
    let long = "x".repeat(252);
    assert_eq!(refused(&long, ".txt"), Some(NameRefusal::Long));
    assert!(checked(&"x".repeat(251), ".txt").is_ok());
    for device in ["CON", "con", "NUL", "aux", "PRN", "COM1", "lpt9", "CON "] {
        assert_eq!(
            refused(device, ".kdbx"),
            Some(NameRefusal::Device),
            "{device}"
        );
    }
    assert_eq!(refused("con.backup", ".txt"), Some(NameRefusal::Device));
    for fine in ["COM0", "COM10", "CONSOLE", "console", "my con", "a.b"] {
        assert!(checked(fine, ".txt").is_ok(), "{fine}");
    }
    assert_eq!(checked("  note ", ".txt").as_deref(), Ok("note.txt"));
}

/// Invariant: Rename of a file waiting for the stick opens its name without the extension, and Enter after typing asks the session to give the file that name with its extension, once.
/// Regression: The popup took the whole name, so a vault renamed from `a.kdbx` to `b` lost its extension.
/// Owner: app
#[test]
fn rename_keeps_the_extension_and_asks_the_session_once() {
    let view = TestView::device().with_outbox_named("note.txt");
    let mut state = start(&view);
    let id = outbox(&view)[0];
    open_rename(&mut state, &view, id);
    clear_name(&mut state, &view);
    type_in(&mut state, &view, "memo");
    let fx = send(&mut state, &view, Msg::Key(Key::Enter));
    assert_eq!(renames(fx), vec![(id, "memo.txt".to_owned())]);
}

/// Invariant: A name that is refused, unchanged or another file's (letters of either case) asks the session for nothing and leaves the popup up for the person to change.
/// Regression: Enter sent every typed name, and a name another file had replaced it.
/// Owner: app
#[test]
fn a_refused_name_asks_nothing_and_the_popup_stays() {
    let view = TestView::device()
        .with_outbox_named("a.txt")
        .with_outbox_named("b.txt");
    let mut state = start(&view);
    let a = outbox(&view)[0];
    open_rename(&mut state, &view, a);
    for typed in ["", ".x", "a/b", "CON", "B", "a"] {
        clear_name(&mut state, &view);
        type_in(&mut state, &view, typed);
        let fx = send(&mut state, &view, Msg::Key(Key::Enter));
        assert!(renames(fx).is_empty(), "{typed:?}");
        assert!(rename_open(&state, &view), "{typed:?}");
    }
}

/// Invariant: The session's answer to a rename is taken only for the rename the popup asked last: an answer that comes after the popup was closed, or after another was asked, changes nothing, and the answer to the live ask closes the popup.
/// Regression: A late answer closed the popup of a different rename, or showed its refusal under the wrong name.
/// Owner: app
#[test]
fn a_late_answer_to_a_rename_is_dropped() {
    let view = TestView::device()
        .with_outbox_named("a.txt")
        .with_outbox_named("b.txt");
    let mut state = start(&view);
    let [a, b] = [outbox(&view)[0], outbox(&view)[1]];
    let answer = |change| done(change, Done::Session(session::Done::RenameFile(Ok(()))));
    open_rename(&mut state, &view, a);
    type_in(&mut state, &view, "1");
    let first = send(&mut state, &view, Msg::Key(Key::Enter))
        .changes
        .remove(0);
    // The popup is closed, then another is opened and asked.
    let _ = send(&mut state, &view, Msg::Key(Key::Escape));
    assert!(!rename_open(&state, &view));
    open_rename(&mut state, &view, b);
    type_in(&mut state, &view, "2");
    let second = send(&mut state, &view, Msg::Key(Key::Enter))
        .changes
        .remove(0);
    // The first answer comes late: nothing changes.
    let _ = send(&mut state, &view, answer(first));
    assert!(rename_open(&state, &view));
    assert_eq!(
        sheet_text(&state, &view).headline.as_deref(),
        Some(
            faraday_strings::EN
                .rename_title
                .replace("{}", "b.txt")
                .as_str()
        ),
        "the popup drawn is still the second file's"
    );
    // The answer to the live ask closes its popup.
    let _ = send(&mut state, &view, answer(second));
    assert!(!rename_open(&state, &view));
}

/// Invariant: A rename the session took of a file For the stick reaches the stick visit, with the names before and after, though the popup was closed meanwhile; one it refused does not.
/// Regression: Files told nobody of a rename, so a vault renamed For the stick went over its copy there under the old name.
/// Owner: app
#[test]
fn a_rename_is_told_to_the_stick_visit() {
    let view = TestView::device().with_outbox_named("a.txt");
    let told = |answer: session::Done| {
        let mut state = start(&view);
        open_rename(&mut state, &view, outbox(&view)[0]);
        type_in(&mut state, &view, "1");
        let asked = send(&mut state, &view, Msg::Key(Key::Enter))
            .changes
            .remove(0);
        let _ = send(&mut state, &view, Msg::Key(Key::Escape));
        let after = send(&mut state, &view, done(asked, Done::Session(answer)));
        after.thens.into_iter().find_map(|m| match m {
            Msg::StickVisit(faraday_stick_visit::Msg::OutRenamed { from, to }) => {
                Some((from.as_str().to_owned(), to.as_str().to_owned()))
            }
            _ => None,
        })
    };
    let took = told(session::Done::RenameFile(Ok(())));
    assert_eq!(took, Some(("a.txt".to_owned(), "a1.txt".to_owned())));
    let refused = session::Done::RenameFile(<session::RenameFile as Change>::fault());
    assert!(told(refused).is_none());
}

/// Invariant: When the session does not take a name the popup stays up with the session's words, and changing the name takes the words away.
/// Regression: A rename the session refused closed the popup as if it had worked.
/// Owner: app
#[test]
fn a_rename_the_session_refuses_keeps_the_popup_and_says_why() {
    let view = TestView::device().with_outbox_named("a.txt");
    let mut state = start(&view);
    let a = outbox(&view)[0];
    open_rename(&mut state, &view, a);
    type_in(&mut state, &view, "x");
    let ask = send(&mut state, &view, Msg::Key(Key::Enter))
        .changes
        .remove(0);
    let refusal = Done::Session(session::Done::RenameFile(
        <session::RenameFile as Change>::fault(),
    ));
    let _ = send(&mut state, &view, done(ask, refusal));
    let shown = sheet_text(&state, &view).field_error;
    assert!(shown.is_some_and(|t| !t.is_empty()));
    type_in(&mut state, &view, "y");
    assert!(rename_open(&state, &view));
    assert!(sheet_text(&state, &view).field_error.is_none());
}

/// Invariant: Only a file waiting for the stick can be renamed, and a press for a file the session no longer holds is refused: the menu acts on the file it was opened for, never on whatever is at its place.
/// Regression: `main`'s menu acted on a place in a list, and a rename went to the file that had moved into it.
/// Owner: app
#[test]
fn a_press_for_a_file_that_is_gone_or_cannot_be_renamed_is_refused() {
    let view = TestView::device()
        .with_outbox_named("a.txt")
        .with_inbox_file("in.psbt", FileKind::Psbt);
    let mut state = start(&view);
    let mut refused = |p: FilesPress| refused(&press(&mut state, &view, p));
    let (out, inn, gone) = (outbox(&view)[0], inbox(&view)[0], FileId::minted(9999));
    assert!(!refused(FilesPress::Rename(out)));
    assert!(refused(FilesPress::Rename(inn)));
    assert!(refused(FilesPress::Rename(gone)));
    assert!(!refused(FilesPress::Menu(inn)));
    assert!(refused(FilesPress::Menu(gone)));
    assert!(refused(FilesPress::Details(gone)));
    assert!(refused(FilesPress::Remove(gone)));
}

/// Invariant: Remove asks the session to remove that file, closes the menu, and a refusal of the session is told in its words.
/// Regression: Remove closed the menu and did nothing, or removed the file at its place.
/// Owner: app
#[test]
fn remove_asks_the_session_for_that_file_and_closes_the_menu() {
    let view = TestView::device().with_inbox_file("in.psbt", FileKind::Psbt);
    let mut state = start(&view);
    let id = inbox(&view)[0];
    let _ = press(&mut state, &view, FilesPress::Menu(id));
    let mut fx = press(&mut state, &view, FilesPress::Remove(id));
    assert!(!menu_open(&state, &view, id));
    let ask = fx.changes.remove(0);
    let (any, _) = changed(ask);
    assert!(matches!(
        any,
        AnyChange::Session(session::Change::RemoveFile(session::RemoveFile(f))) if f == id
    ));
}

/// Invariant: The navigation's message that the Files page was left takes down the file's sheet.
/// Regression: Files was the one area `page_left` told nothing, so a menu, a Rename or the boot import's typed passphrase stayed up when the person went Home and came back.
/// Owner: app
#[test]
fn the_page_left_message_takes_down_the_file_sheet() {
    let view = TestView::device().with_outbox_named("a.txt");
    let mut state = start(&view);
    let id = outbox(&view)[0];
    open_rename(&mut state, &view, id);
    assert!(rename_open(&state, &view));
    let _ = seen(Files::update(&mut state, Msg::Left, &view.ctx()));
    assert!(!rename_open(&state, &view));
}

/// Invariant: A file leaving the session, or another page being shown, takes down its menu, popup or sheet, and a lock leaves none of them.
/// Regression: A popup for a file that was removed stayed up and its Rename asked the session for a file it no longer held.
/// Owner: app
#[test]
fn a_sheet_goes_with_its_file_with_the_page_and_with_a_lock() {
    let view = TestView::device().with_outbox_named("a.txt");
    let mut state = start(&view);
    let id = outbox(&view)[0];
    open_rename(&mut state, &view, id);
    let gone = session::Changed::FileGone(FileId::minted(77));
    let _ = Files::notice(
        &mut state,
        &Notice::Shared(&Changed::Session(gone)),
        &view.ctx(),
    );
    assert!(rename_open(&state, &view), "another file's leaving");
    let gone = session::Changed::FileGone(id);
    let _ = Files::notice(
        &mut state,
        &Notice::Shared(&Changed::Session(gone)),
        &view.ctx(),
    );
    assert!(!rename_open(&state, &view));
    let _ = press(&mut state, &view, FilesPress::Details(id));
    let _ = Files::notice(&mut state, &Notice::Left, &view.ctx());
    assert!(!sheet_text(&state, &view).up);
    open_rename(&mut state, &view, id);
    assert!(state.holds().session);
    state.at_lock();
    assert!(!rename_open(&state, &view) && !state.holds().session);
}

/// Invariant: Files' On the stick says a stick the kernel shows attached though the disk process listed nothing cannot be read, and says it waits for one when none is in.
/// Regression: Files drew the visit only for a listed stick, so a stick it could not read showed the plain list as though no stick were in.
/// Owner: app
#[test]
fn a_stick_attached_but_not_listed_says_it_cannot_be_read() {
    let none = TestView::device();
    let attached = TestView::device().with_stick_attached();
    let mut state = start(&none);
    // On the stick, under its tab on the small panel.
    let _ = press(&mut state, &none, FilesPress::Tab(true));
    // The line as drawn, whatever word the medium fills in.
    let says = |view: &TestView, line: &str| {
        view.showing(|v, s| {
            let page = body(&state, Page::Files, v, s);
            faraday_app_test::texts_of((480, 2000), |ui| {
                <Body<'_> as Drawn<Press>>::draw(&page, ui)
            })
            .iter()
            .any(|t| line.split("{}").all(|part| t.contains(part)))
        })
    };
    let unreadable = faraday_strings::EN.files_attached_unreadable;
    assert!(!says(&none, unreadable));
    assert!(says(&attached, unreadable));
    assert!(says(&none, faraday_strings::EN.files_waiting_medium));
}

/// What the page draws: each control's press, in order.
fn page_presses(state: &State, view: &TestView) -> Vec<Press> {
    view.showing(|v, s| {
        let page = body(state, Page::Files, v, s);
        hits_of((480, 2000), |ui| {
            <Body<'_> as Drawn<Press>>::draw(&page, ui)
        })
        .into_iter()
        .map(|h| h.press)
        .collect()
    })
}

/// The blocks of the file sheet that is drawn, as text: each headline, then each fact as its
/// label and value, then a field's text and its error line (what the person reads).
#[derive(Default)]
struct SheetText {
    headline: Option<String>,
    facts: Vec<(String, String)>,
    field_error: Option<String>,
    up: bool,
}

fn sheet_text(state: &State, view: &TestView) -> SheetText {
    use faraday_organisms::content::Block;
    view.showing(|v, s| {
        let mut out = SheetText::default();
        for (_, sheet) in over(state, v, s) {
            let Over::File(dialog) = sheet else { continue };
            out.up = true;
            for block in &dialog.sheet.body.0 {
                match block {
                    Block::Headline(h) => out.headline = Some(h.as_str().to_owned()),
                    Block::Fact { label, value, .. } => out
                        .facts
                        .push((label.as_str().to_owned(), value.as_str().to_owned())),
                    Block::Field(f) => {
                        out.field_error = f.error.as_ref().map(|e| e.as_str().to_owned());
                    }
                    _ => {}
                }
            }
        }
        out
    })
}

fn fact(text: &SheetText, label: &str) -> Option<String> {
    text.facts
        .iter()
        .find(|(l, _)| l == label)
        .map(|(_, v)| v.clone())
}

fn sheet_presses(state: &State, view: &TestView) -> Vec<Press> {
    view.showing(|v, s| {
        over(state, v, s)
            .into_iter()
            .flat_map(|(_, sheet)| {
                hits_of((480, 2000), |ui| {
                    <Over<'_> as Drawn<Press>>::draw(&sheet, ui)
                })
            })
            .map(|h| h.press)
            .collect()
    })
}

/// Invariant: The page draws a row for every file in the Outbox and the Inbox, and pressing a row opens that file's menu; the menu of a file waiting for the stick offers Rename, Details and Remove, and the menu of a file that came from it offers Details and Remove without Rename.
/// Regression: The page listed no file, or a file that came from a stick was offered Rename, which did nothing.
/// Owner: app
#[test]
fn the_page_lists_the_files_and_each_menu_offers_what_its_file_can_do() {
    let view = TestView::device()
        .with_outbox_named("a.txt")
        .with_inbox_file("in.psbt", FileKind::Psbt);
    let mut state = start(&view);
    let (out, inn) = (outbox(&view)[0], inbox(&view)[0]);
    let rows = page_presses(&state, &view);
    assert!(rows.contains(&Press::Files(FilesPress::Menu(out))));
    assert!(rows.contains(&Press::Files(FilesPress::Menu(inn))));
    assert!(sheet_presses(&state, &view).is_empty());

    let _ = press(&mut state, &view, FilesPress::Menu(out));
    let menu = sheet_presses(&state, &view);
    for p in [
        FilesPress::Rename(out),
        FilesPress::Details(out),
        FilesPress::Remove(out),
    ] {
        assert!(menu.contains(&Press::Files(p)));
    }
    let _ = press(&mut state, &view, FilesPress::Menu(inn));
    let menu = sheet_presses(&state, &view);
    assert!(menu.contains(&Press::Files(FilesPress::Details(inn))));
    assert!(menu.contains(&Press::Files(FilesPress::Remove(inn))));
    assert!(!menu.contains(&Press::Files(FilesPress::Rename(inn))));
}

/// The one read the session was asked for in these effects, and the message its answer makes
/// when the file gives `bytes`.
fn read_asked(mut fx: Fx, bytes: &[u8]) -> (FileId, Msg) {
    assert_eq!(fx.changes.len(), 1, "one ask");
    let (any, reply) = changed(fx.changes.remove(0));
    let AnyChange::Session(session::Change::ReadFile(read)) = any else {
        panic!("the session was not asked to read a file");
    };
    let bytes = faraday_port::bytes::Bytes::new(bytes.to_vec());
    let msg = reply(Done::Session(session::Done::ReadFile(Ok(bytes)))).0;
    (read.0, msg)
}

/// Invariant: Details of a file asks the session to read it, keeps the file's size and its SHA-256 (the published FIPS 180 value for "abc") when the answer comes, and says it is reading until then.
/// Regression: Details showed a file's name and kind only, since the composite had no way to read the file.
/// Owner: app
#[test]
fn details_reads_the_file_and_shows_its_size_and_sha_256() {
    let view = TestView::device().with_inbox_file("in.txt", FileKind::Text);
    let mut state = start(&view);
    let id = inbox(&view)[0];
    let _ = press(&mut state, &view, FilesPress::Menu(id));
    let fx = press(&mut state, &view, FilesPress::Details(id));
    let (asked, answer) = read_asked(fx, b"abc");
    assert_eq!(asked, id);
    let waiting = sheet_text(&state, &view);
    assert!(fact(&waiting, faraday_strings::EN.details_size).is_none());
    assert_eq!(
        fact(&waiting, faraday_strings::EN.details_sha).as_deref(),
        Some(faraday_strings::EN.details_reading)
    );
    let _ = send(&mut state, &view, answer);
    let read = sheet_text(&state, &view);
    assert_eq!(
        fact(&read, faraday_strings::EN.details_size).as_deref(),
        Some("3 bytes")
    );
    let sha = fact(&read, faraday_strings::EN.details_sha).unwrap_or_default();
    assert_eq!(
        sha.replace(' ', ""),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

/// Invariant: A read answered after Details was closed or opened for another file changes nothing: no size, no SHA-256 and no reason is shown for the wrong file.
/// Regression: A late answer filled the Details sheet of a different file with the first file's hash.
/// Owner: app
#[test]
fn a_late_read_is_dropped() {
    let view = TestView::device()
        .with_inbox_file("one.txt", FileKind::Text)
        .with_inbox_file("two.txt", FileKind::Text);
    let mut state = start(&view);
    let [one, two] = [inbox(&view)[0], inbox(&view)[1]];
    let (_, first) = read_asked(press(&mut state, &view, FilesPress::Details(one)), b"abc");
    let _ = press(&mut state, &view, FilesPress::Close);
    let (_, second) = read_asked(press(&mut state, &view, FilesPress::Details(two)), b"xy");
    let _ = send(&mut state, &view, first);
    let waiting = sheet_text(&state, &view);
    assert_eq!(
        fact(&waiting, faraday_strings::EN.details_name).as_deref(),
        Some("two.txt")
    );
    assert!(fact(&waiting, faraday_strings::EN.details_size).is_none());
    assert_eq!(
        fact(&waiting, faraday_strings::EN.details_sha).as_deref(),
        Some(faraday_strings::EN.details_reading)
    );
    let _ = send(&mut state, &view, second);
    assert_eq!(
        fact(&sheet_text(&state, &view), faraday_strings::EN.details_size).as_deref(),
        Some("2 bytes")
    );
}

/// Invariant: A file the session cannot read leaves the Details sheet saying why, with no size or hash.
/// Regression: A refused read left "Reading…" up for good.
/// Owner: app
#[test]
fn a_read_the_session_refuses_says_why() {
    let view = TestView::device().with_inbox_file("one.txt", FileKind::Text);
    let mut state = start(&view);
    let id = inbox(&view)[0];
    let mut fx = press(&mut state, &view, FilesPress::Details(id));
    let ask = fx.changes.remove(0);
    let refusal = Done::Session(session::Done::ReadFile(
        <session::ReadFile as Change>::fault(),
    ));
    let _ = send(&mut state, &view, done(ask, refusal));
    let shown = sheet_text(&state, &view);
    assert!(fact(&shown, faraday_strings::EN.details_size).is_none());
    let sha = fact(&shown, faraday_strings::EN.details_sha).unwrap_or_default();
    assert!(
        sha != faraday_strings::EN.details_reading && !sha.is_empty(),
        "the sheet says why, not Reading"
    );
}

/// What the menu of file `id` draws, as the presses it holds.
fn menu_of(state: &mut State, view: &TestView, id: FileId) -> Vec<Press> {
    let _ = press(state, view, FilesPress::Menu(id));
    sheet_presses(state, view)
}

fn offers_of(menu: &[Press]) -> Vec<Offer> {
    menu.iter()
        .filter_map(|p| match p {
            Press::Files(FilesPress::Offer(o)) => Some(*o),
            _ => None,
        })
        .collect()
}

fn out_of(fx: Fx) -> Vec<Offer> {
    fx.outs
        .into_iter()
        .filter_map(|o| match o {
            Out::Open(offer) => Some(offer),
            Out::Show
            | Out::KeyLoaded
            | Out::WalletMade(_)
            | Out::Home
            | Out::LockFirst
            | Out::Pulled
            | Out::Asked
            | Out::KeyCame(_)
            | Out::Resume
            | Out::PullGivenUp
            | Out::SettingsText
            | Out::SettingsWritten
            | Out::Unlock(..)
            | Out::UnlockStop(_)
            | Out::Lock
            | Out::Files
            | Out::PowerOff
            | Out::SignFrom(..)
            | Out::Deleted { .. }
            | Out::Landed(_)
            | Out::PublicKeyFiled(_)
            | Out::ScanRefused(..)
            | Out::Ticked { .. }
            | Out::Emptied { .. } => None,
        })
        .collect()
}

/// Invariant: A file's menu draws the offers its kind has whose feature is built, and pressing one closes the menu and sends the out that opens that feature for that file; an offer the menu does not draw is refused.
/// Regression: The menu offered Rename, Details and Remove for every file, so a PSBT could not be decoded and a words file not restored from Files.
/// Owner: app
#[test]
fn each_kind_offers_what_main_offered_and_a_press_sends_its_out() {
    let view = TestView::device()
        .with_outbox_named("a.txt")
        .with_inbox_file("tx.psbt", FileKind::Psbt)
        .with_inbox_file("seed.txt", FileKind::Words)
        .with_inbox_file("share-1.txt", FileKind::Share)
        .with_inbox_file("m.txt", FileKind::Message)
        .with_inbox_file("x.bin", FileKind::Other);
    let mut state = start(&view);
    let (a, [psbt, words, share, message, other]) = (outbox(&view)[0], {
        let i = inbox(&view);
        [i[0], i[1], i[2], i[3], i[4]]
    });
    let menu = menu_of(&mut state, &view, psbt);
    assert_eq!(
        offers_of(&menu),
        vec![Offer::CheckSigner(psbt), Offer::Decode(psbt)],
        "no loaded wallet can sign it"
    );
    // A share file's offer is for all of them. A signed message offers Check this message, which
    // the Messages page takes.
    assert!(offers_of(&menu_of(&mut state, &view, other)).is_empty());
    assert_eq!(
        offers_of(&menu_of(&mut state, &view, share)),
        vec![Offer::RestoreShares]
    );
    assert_eq!(
        offers_of(&menu_of(&mut state, &view, words)),
        vec![
            Offer::LoadKey(words),
            Offer::Restore(words),
            Offer::SpendFromWords(words),
            Offer::CheckBackup(words)
        ]
    );
    assert_eq!(
        offers_of(&menu_of(&mut state, &view, message)),
        vec![Offer::CheckMessage(message)]
    );
    assert_eq!(
        offers_of(&menu_of(&mut state, &view, a)),
        vec![Offer::ShowQr(a), Offer::CheckSigner(a), Offer::Decode(a)]
    );
    // A press sends its out and closes the menu.
    let _ = press(&mut state, &view, FilesPress::Menu(psbt));
    let fx = press(&mut state, &view, FilesPress::Offer(Offer::Decode(psbt)));
    assert_eq!(out_of(fx), vec![Offer::Decode(psbt)]);
    assert!(!menu_open(&state, &view, psbt));
    // A line the file's menu does not draw is refused, and no out is sent for it.
    let mut offer = |o| press(&mut state, &view, FilesPress::Offer(o));
    for o in [Offer::Restore(psbt), Offer::Decode(FileId::minted(999))] {
        let fx = offer(o);
        assert!(refused(&fx) && out_of(fx).is_empty());
    }
    assert!(!refused(&offer(Offer::Decode(psbt))));
}

/// The test view's session with its own Outbox: files of a chosen kind that the view's helpers
/// cannot make.
struct Outboxing<'a> {
    inner: &'a dyn session::Read,
    outbox: Vec<session::FileView>,
}

impl session::Read for Outboxing<'_> {
    fn keys(&self) -> &faraday_keys::Keys {
        self.inner.keys()
    }
    fn key(&self, id: faraday_kernel::KeyId) -> Option<session::KeyView<'_>> {
        self.inner.key(id)
    }
    fn wallets(&self) -> &[session::WalletView] {
        self.inner.wallets()
    }
    fn wallet(&self, id: faraday_kernel::WalletId) -> Option<&session::WalletView> {
        self.inner.wallet(id)
    }
    fn waiting(&self) -> &[session::WaitingItem] {
        self.inner.waiting()
    }
    fn inbox(&self) -> &[session::FileView] {
        self.inner.inbox()
    }
    fn outbox(&self) -> &[session::FileView] {
        &self.outbox
    }
    fn seeded(&self) -> bool {
        self.inner.seeded()
    }
    fn edits(&self) -> faraday_kernel::Edits {
        self.inner.edits()
    }
}

/// An Outbox file as the view draws it.
fn outbox_file(n: u32, name: &str, kind: FileKind, secret: bool) -> session::FileView {
    session::FileView {
        id: FileId::minted(n),
        name: faraday_text::Text::of(name),
        kind,
        secret,
    }
}

/// The session asked to remove these files.
fn removals(fx: Fx) -> Vec<FileId> {
    fx.changes
        .into_iter()
        .filter_map(|c| match changed(c).0 {
            AnyChange::Session(session::Change::RemoveFile(r)) => Some(r.0),
            _ => None,
        })
        .collect()
}

/// Invariant: Removing an Outbox file that no stick holds (a vault, or a file held as a secret) opens the Delete sheet and asks the session nothing, and only the hold the sheet draws asks it to remove that file, once; any other file leaves at once.
/// Regression: Remove destroyed a vault or a secret nothing else held with one press.
/// Owner: app
#[test]
fn removing_a_file_no_stick_holds_asks_first() {
    let view = TestView::device();
    let session = Outboxing {
        inner: view.ctx().view.session,
        outbox: vec![
            outbox_file(1, "v.kdbx", FileKind::Vault, false),
            outbox_file(2, "words.txt", FileKind::Words, true),
            outbox_file(3, "tx.psbt", FileKind::Psbt, false),
        ],
    };
    let mut cx = view.ctx();
    cx.view.session = &session;
    let mut state = Files::start(&mut Carried::empty(), &cx).0;
    let go = |state: &mut State, p: FilesPress| {
        seen(route::<Files>(state, Msg::Press(Press::Files(p)), &cx))
    };
    let drawn = |state: &State| -> Vec<Press> {
        view.showing(|_, show| {
            over(state, &cx.view, show)
                .into_iter()
                .flat_map(|(_, sheet)| {
                    hits_of((480, 2000), |ui| {
                        <Over<'_> as Drawn<Press>>::draw(&sheet, ui)
                    })
                })
                .map(|h| h.press)
                .collect()
        })
    };
    let hold = Press::Files(FilesPress::DeleteHold);
    for lost in [FileId::minted(1), FileId::minted(2)] {
        let fx = go(&mut state, FilesPress::Remove(lost));
        assert!(removals(fx).is_empty(), "{lost:?} asks first");
        assert!(drawn(&state).contains(&hold), "{lost:?} draws its hold");
        let fx = go(&mut state, FilesPress::DeleteHold);
        assert_eq!(removals(fx), vec![lost]);
        let fx = go(&mut state, FilesPress::DeleteHold);
        assert!(refused(&fx), "no sheet, no ask");
        assert!(removals(fx).is_empty());
    }
    let fx = go(&mut state, FilesPress::Remove(FileId::minted(3)));
    assert_eq!(
        removals(fx),
        vec![FileId::minted(3)],
        "a plain file leaves at once"
    );
    assert!(!drawn(&state).contains(&hold));
}

/// Invariant: Remove and the Delete hold of the `.keyx` of a made key still pending on a vault whose seal is under way are refused and ask the session for nothing, also for a hold whose sheet was opened before the seal began; any other file's Remove is not refused.
/// Regression: The key file of a made key could be deleted while its vault was sealing, and the seal then wrote a vault no file could open (`main`'s `outbox_may_remove`) (main 8025b46cc).
/// Owner: app
#[test]
fn the_key_file_of_a_sealing_vault_is_not_removed() {
    struct Sealing<'a>(
        faraday_keys::vault::OpenVaults,
        FileId,
        &'a std::cell::Cell<bool>,
    );
    impl faraday_kernel::vaults::Read for Sealing<'_> {
        fn open(&self) -> &faraday_keys::vault::OpenVaults {
            &self.0
        }
        fn current(&self) -> Option<faraday_keys::vault::VaultId> {
            None
        }
        fn edits(&self) -> faraday_kernel::Edits {
            faraday_kernel::Edits::NONE
        }
        fn key_file_pending(&self, file: FileId) -> bool {
            self.2.get() && file == self.1
        }
    }
    let view = TestView::device();
    let session = Outboxing {
        inner: view.ctx().view.session,
        outbox: vec![
            outbox_file(1, "v.keyx", FileKind::Other, true),
            outbox_file(2, "tx.psbt", FileKind::Psbt, false),
        ],
    };
    let sealing = std::cell::Cell::new(false);
    let (key, other) = (FileId::minted(1), FileId::minted(2));
    let vaults = Sealing(Default::default(), key, &sealing);
    let mut cx = view.ctx();
    cx.view.session = &session;
    cx.view.vaults = &vaults;
    let mut state = Files::start(&mut Carried::empty(), &cx).0;
    let go = |state: &mut State, p: FilesPress| {
        seen(route::<Files>(state, Msg::Press(Press::Files(p)), &cx))
    };
    // The seal is not under way: Remove opens the Delete sheet.
    let fx = go(&mut state, FilesPress::Remove(key));
    assert!(!refused(&fx));
    assert!(removals(fx).is_empty());
    // The seal begins under the open sheet: its hold is refused, and so is a new Remove.
    sealing.set(true);
    let fx = go(&mut state, FilesPress::DeleteHold);
    assert!(refused(&fx));
    assert!(removals(fx).is_empty());
    let fx = go(&mut state, FilesPress::Remove(key));
    assert!(refused(&fx));
    assert!(removals(fx).is_empty());
    let fx = go(&mut state, FilesPress::Remove(other));
    assert!(!refused(&fx));
    assert_eq!(removals(fx), vec![other]);
}

/// Invariant: A file a scan brings in is put in the Inbox by asking the session once under its name and bytes, and the session's refusal is said in its words.
/// Regression: Nothing sent `PutInbox`, so a file a scan or another feature made never reached Files.
/// Owner: app
#[test]
fn a_file_that_comes_in_is_put_in_the_inbox() {
    let view = TestView::device();
    let mut state = start(&view);
    let bytes = faraday_port::bytes::Bytes::new(b"hello".to_vec());
    let mut fx = send(
        &mut state,
        &view,
        Msg::TakeScanned(faraday_text::Text::of("note.txt"), bytes),
    );
    assert_eq!(fx.changes.len(), 1);
    let (any, _) = changed(fx.changes.remove(0));
    let AnyChange::Session(session::Change::PutInbox(put)) = any else {
        panic!("the Inbox was not asked");
    };
    assert_eq!(put.name.as_str(), "note.txt");
    assert_eq!(put.bytes.expose().as_slice(), b"hello");
    let fx = send(
        &mut state,
        &view,
        Msg::ScannedPut(
            faraday_text::Text::of("note.txt"),
            Err(faraday_text::Text::of("no")),
        ),
    );
    assert_eq!(fx.notes.len(), 1);
}

/// Invariant: A file that comes in under another name, because the Inbox had a different file under its own, is told to the person with both names, and a file kept as it came or read again says nothing.
/// Regression: The arrival's answer was dropped, so a file kept as `note-2.txt` was never said to have taken the name.
/// Owner: app
#[test]
fn a_file_kept_under_another_name_is_told() {
    use faraday_kernel::Line;
    use faraday_kernel::session::{Arrival, Arrived};
    let view = TestView::device().with_inbox_file("note.txt", FileKind::Text);
    let mut state = start(&view);
    let id = inbox(&view)[0];
    let mut answer = |name: &str, how: Arrival, kept: &str| {
        let bytes = faraday_port::bytes::Bytes::new(b"other".to_vec());
        let mut fx = send(
            &mut state,
            &view,
            Msg::TakeScanned(faraday_text::Text::of(name), bytes),
        );
        let ok = Done::Session(session::Done::PutInbox(Ok(Arrived {
            file: id,
            name: faraday_text::Text::of(kept),
            how,
        })));
        send(&mut state, &view, done(fx.changes.remove(0), ok))
    };
    let renamed = answer("note.txt", Arrival::Renamed, "note-2.txt");
    assert_eq!(renamed.notes.len(), 1);
    let said = view.showing(|_, s| renamed.notes[0].words(s));
    let Line::Filled(said) = said else {
        panic!("the note is not a filled line");
    };
    assert_eq!(
        said.as_str(),
        "note.txt is in Files already: this one kept as note-2.txt"
    );
    assert!(answer("a.txt", Arrival::Listed, "a.txt").notes.is_empty());
    assert!(
        answer("note.txt", Arrival::Already, "note.txt")
            .notes
            .is_empty()
    );
}

/// The offers of the one file in the Inbox of `view`.
fn inbox_offers(view: &TestView) -> Vec<Offer> {
    let ctx = view.ctx();
    let file = &ctx.view.session.inbox()[0];
    crate::offers::inbox(&ctx.view, file)
}

/// Invariant: Show as QR is offered for an Outbox file only where `main` offered it: never for a vault, always for what a wallet reads, and for any other file only when it is not empty and no longer than the file envelope carries (256 KiB); a file whose length is not known is offered no QR unless a wallet reads it.
/// Regression: Show as QR was offered for every Outbox file but a vault, so a 300 KiB file opened a QR transfer that could not be made.
/// Owner: app
#[test]
fn show_as_qr_is_offered_only_where_main_offered_it() {
    use crate::offers::outbox;
    let file = |kind| session::FileView {
        id: FileId::minted(1),
        name: faraday_text::Text::of("f"),
        kind,
        secret: false,
    };
    let qr = |kind, len| outbox(&file(kind), len, None).contains(&Offer::ShowQr(FileId::minted(1)));
    assert!(qr(FileKind::Other, Some(256 * 1024)));
    assert!(!qr(FileKind::Other, Some(256 * 1024 + 1)));
    assert!(!qr(FileKind::Other, Some(0)));
    assert!(!qr(FileKind::Other, None));
    assert!(!qr(FileKind::Vault, Some(100)));
    assert!(qr(FileKind::Psbt, Some(1_000_000)));
    assert!(qr(FileKind::Wallet, None));
}

/// Invariant: A PSBT's menu leads with Sign while the session says a key here is left to sign it, and offers only Check a signer and Decode otherwise.
/// Regression: Files offered Sign for a PSBT no loaded wallet can sign. (main 0ff5ce3f8)
/// Owner: app
#[test]
fn a_psbt_offers_sign_only_while_it_is_one_to_sign() {
    use faraday_kernel::session::Found;
    let view = TestView::device().with_inbox_file("tx.psbt", FileKind::Psbt);
    let ctx = view.ctx();
    let file = &ctx.view.session.inbox()[0];
    let id = file.id;
    let offers = |to_sign| {
        let found = Found {
            to_sign,
            ..Found::default()
        };
        crate::offers::inbox_with(&ctx.view, file, &found)
    };
    let checks = [Offer::CheckSigner(id), Offer::Decode(id)];
    assert_eq!(offers(Vec::new()), checks);
    assert_eq!(offers(vec![id]), [&[Offer::Sign(id)], &checks[..]].concat());
}

/// Invariant: A wallet file's menu offers Load the wallet and Add to vault only while its wallet is not loaded, and Check an address and Back up only for a loaded wallet's file.
/// Regression: Load the wallet was offered for a wallet already loaded, so a second press loaded nothing and said nothing.
/// Owner: app
#[test]
fn a_wallet_file_is_loaded_only_while_its_wallet_is_not() {
    use faraday_kernel::session::{Found, FoundWallet};
    let view = TestView::device().with_inbox_file("w.txt", FileKind::Wallet);
    let ctx = view.ctx();
    let file = &ctx.view.session.inbox()[0];
    let id = file.id;
    let found = |loaded| Found {
        wallets: vec![FoundWallet {
            name: faraday_text::Text::of("W"),
            descriptor: faraday_text::Text::of("d"),
            files: vec![id],
            keys: Vec::new(),
            shape: faraday_text::Text::of("Single key"),
            needed: 1,
            seeds_here: 0,
            loaded,
        }],
        ..Found::default()
    };
    let not_loaded = crate::offers::inbox_with(&ctx.view, file, &found(None));
    assert_eq!(
        not_loaded,
        vec![Offer::LoadWallet(id), Offer::SpendFromBackup(id)]
    );
    let loaded = crate::offers::inbox_with(
        &ctx.view,
        file,
        &found(Some(faraday_kernel::WalletId::minted(0))),
    );
    assert_eq!(
        loaded,
        vec![
            Offer::CheckAddress(id),
            Offer::BackUp(id),
            Offer::SpendFromBackup(id)
        ]
    );
}

/// Invariant: With a vault open, Add to vault is offered for a words file and a text file, and never for a wallet file (its confirmation hold for the vault is not built), a wallet file with private keys or one part of a split seed.
/// Regression: Files offered Add to vault for a secret wallet file and a seed part, which the vault takes neither of, so the press did nothing and said nothing (main's Files offers, the items parked as carried).
/// Owner: app
#[test]
fn add_to_vault_is_not_offered_for_a_secret_wallet_or_a_seed_part() {
    struct Open(
        faraday_keys::vault::OpenVaults,
        faraday_keys::vault::VaultId,
    );
    impl faraday_kernel::vaults::Read for Open {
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
    let (store, id) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
    let vaults = Open(store, id);
    let adds = |kind| {
        let view = TestView::device().with_inbox_file("f.txt", kind);
        let mut ctx = view.ctx();
        ctx.view.vaults = &vaults;
        let file = &ctx.view.session.inbox()[0];
        crate::offers::inbox(&ctx.view, file)
            .iter()
            .any(|o| matches!(o, Offer::AddToVault(_)))
    };
    assert!(adds(FileKind::Words), "the control: a vault is open");
    assert!(adds(FileKind::Text));
    assert!(!adds(FileKind::Wallet));
    assert!(!adds(FileKind::SecretWallet));
    assert!(!adds(FileKind::SeedPart));
}

/// Invariant: Sign this message is offered for a text file only while a single-key wallet's key is loaded and not held for its backup.
/// Regression: Sign this message was offered whenever any key was loaded, so a multisig wallet's key or a key still held opened a Sign flow with nothing to sign.
/// Owner: app
#[test]
fn sign_this_message_is_offered_only_for_a_single_key_wallet_whose_key_is_free() {
    use faraday_bip::keys::Network;
    let seeds = faraday_testkit::test_seeds();
    let kits = faraday_testkit::kits();
    let base = || TestView::device_on(Network::Testnet).with_inbox_file("n.txt", FileKind::Text);
    let signs = |view: &TestView| {
        let id = view.ctx().view.session.inbox()[0].id;
        inbox_offers(view).contains(&Offer::SignMessage(id))
    };
    assert!(!signs(&base()), "no key");
    assert!(!signs(&base().with_key(seeds[0])), "a key and no wallet");
    let multisig = base()
        .with_key(seeds[0])
        .with_loaded_wallet(kits[0].clone());
    assert!(!signs(&multisig), "a multisig wallet");
    let single = base()
        .with_key(seeds[0])
        .with_loaded_wallet(kits[1].clone());
    assert!(signs(&single), "a single-key wallet over a loaded key");
    assert!(!signs(&single.with_held_key()), "a key held for its backup");
}

/// A session that is the test view's own and says what the Inbox's files give together.
struct Giving<'a> {
    inner: &'a dyn session::Read,
    found: session::Found,
}

impl session::Read for Giving<'_> {
    fn keys(&self) -> &faraday_keys::Keys {
        self.inner.keys()
    }
    fn key(&self, id: faraday_kernel::KeyId) -> Option<session::KeyView<'_>> {
        self.inner.key(id)
    }
    fn wallets(&self) -> &[session::WalletView] {
        self.inner.wallets()
    }
    fn wallet(&self, id: faraday_kernel::WalletId) -> Option<&session::WalletView> {
        self.inner.wallet(id)
    }
    fn waiting(&self) -> &[session::WaitingItem] {
        self.inner.waiting()
    }
    fn inbox(&self) -> &[session::FileView] {
        self.inner.inbox()
    }
    fn outbox(&self) -> &[session::FileView] {
        self.inner.outbox()
    }
    fn found(&self) -> &session::Found {
        &self.found
    }
    fn seeded(&self) -> bool {
        self.inner.seeded()
    }
    fn edits(&self) -> faraday_kernel::Edits {
        self.inner.edits()
    }
}

/// Invariant: The Files page lists, above the files, the wallets the Inbox describes that are not loaded, the seeds no wallet names and the account keys no wallet uses, with a press only for an offer a feature built here takes; a press for a row the page does not draw is refused, and a loaded wallet's file is not offered Check an address, which refuses a descriptor.
/// Regression: Nothing the Inbox's files gave together was shown, so a wallet file, a words file or a key file in Files could only be opened one file at a time, and a loaded wallet was offered again.
/// Owner: app
#[test]
fn the_inbox_panel_lists_what_the_files_give_and_a_press_asks_for_it() {
    use faraday_bip::keys::Fingerprint;
    use faraday_kernel::session::{Found, FoundSeed, FoundWallet, FoundXpub};
    let view = TestView::device()
        .with_inbox_file("w.txt", FileKind::Wallet)
        .with_inbox_file("s.txt", FileKind::Words)
        .with_inbox_file("k.txt", FileKind::Key)
        .with_inbox_file("l.txt", FileKind::Wallet);
    let [w, s, k, l] = {
        let i = inbox(&view);
        [i[0], i[1], i[2], i[3]]
    };
    let text = |t: &str| faraday_text::Text::of(t);
    let wallet = |name, file, loaded| FoundWallet {
        name: text(name),
        descriptor: text(name),
        files: vec![file],
        keys: vec![Fingerprint([1, 2, 3, 4])],
        shape: text("Single key"),
        needed: 1,
        seeds_here: 0,
        loaded,
    };
    let found = Found {
        wallets: vec![
            wallet("Not loaded", w, None),
            wallet("Loaded", l, Some(faraday_kernel::WalletId::minted(0))),
        ],
        seeds: vec![FoundSeed {
            fingerprint: Fingerprint([9, 9, 9, 9]),
            label: text("seed"),
            sets: vec![vec![s]],
            beside: Vec::new(),
            loaded: false,
        }],
        xpubs: vec![FoundXpub {
            key: text("[0a0b0c0d/84h/0h/0h]xpub"),
            fingerprint: Fingerprint([10, 11, 12, 13]),
            path: text("m/84h/0h/0h"),
            files: vec![k],
        }],
        waiting: Vec::new(),
        to_sign: Vec::new(),
        psbts: Vec::new(),
    };
    let giving = Giving {
        inner: view.ctx().view.session,
        found,
    };
    let mut cx = view.ctx();
    cx.view.session = &giving;
    let rows = crate::panel::rows(&cx.view);
    let offers: Vec<Option<Offer>> = rows.iter().map(|r| r.offer).collect();
    // Load the wallet is Restore's; the seed and the account key are each made a wallet of on the
    // sheet.
    assert_eq!(
        offers,
        vec![
            Some(Offer::LoadWallet(w)),
            Some(Offer::MakeWallet(s, Fingerprint([9; 4]))),
            Some(Offer::MakeWatchOnly(k)),
        ]
    );
    assert!(rows[0].line.as_str().starts_with("Single key"));
    let mut state = Files::start(&mut Carried::empty(), &cx).0;
    assert!(!crate::update::offered(&cx.view, l).contains(&Offer::CheckAddress(l)));
    // A press for an offer no row draws is refused.
    for offer in [Offer::UseKey(k), Offer::MakeWallet(k, Fingerprint([9; 4]))] {
        let msg = Msg::Press(Press::Files(FilesPress::Found(offer)));
        assert!(refused(&seen(route::<Files>(&mut state, msg, &cx))));
    }
}

/// Invariant: A file's row has its menu's first offer as its button where that is the one obvious next step: Decode for a transaction, Check a signer for a PSBT no key here can sign, Load the wallet for a wallet file the panel above the files does not list; a text file, a loaded wallet's file and a wallet file that panel has a Load for have none.
/// Regression: Files gave the same wallet two Loads, the panel's and its file's row's. (main f35bac78e)
/// Owner: app
#[test]
fn a_files_row_has_a_button_only_for_its_one_obvious_step() {
    use faraday_kernel::session::{Found, FoundWallet};
    let view = TestView::device()
        .with_inbox_file("t.txn", FileKind::Transaction)
        .with_inbox_file("p.psbt", FileKind::Psbt)
        .with_inbox_file("n.txt", FileKind::Text)
        .with_inbox_file("listed.txt", FileKind::Wallet)
        .with_inbox_file("loaded.txt", FileKind::Wallet)
        .with_inbox_file("other.txt", FileKind::Wallet);
    let ids = inbox(&view);
    let wallet = |file, loaded| FoundWallet {
        name: faraday_text::Text::of("W"),
        descriptor: faraday_text::Text::of("d"),
        files: vec![file],
        keys: Vec::new(),
        shape: faraday_text::Text::of("Single key"),
        needed: 1,
        seeds_here: 0,
        loaded,
    };
    let giving = Giving {
        inner: view.ctx().view.session,
        found: Found {
            wallets: vec![
                wallet(ids[3], None),
                wallet(ids[4], Some(faraday_kernel::WalletId::minted(0))),
            ],
            ..Found::default()
        },
    };
    let mut cx = view.ctx();
    cx.view.session = &giving;
    let buttons: Vec<Option<Offer>> = cx
        .view
        .session
        .inbox()
        .iter()
        .map(|f| crate::offers::button(&cx.view, f, None))
        .collect();
    assert_eq!(
        buttons,
        [
            Some(Offer::Decode(ids[0])),
            Some(Offer::CheckSigner(ids[1])),
            None,
            None,
            None,
            Some(Offer::LoadWallet(ids[5])),
        ]
    );
}

/// Invariant: One share of a split seed has Restore as its row's button only while the shares held make the seed; its menu has Restore, Check a backup and Load either way.
/// Regression: A share short of its set had Restore as its one obvious step.
/// Owner: app
#[test]
fn a_shares_row_has_restore_once_the_shares_make_the_seed() {
    use faraday_bip::keys::Fingerprint;
    use faraday_kernel::session::{Found, FoundSeed};
    let view = TestView::device().with_inbox_file("one.txt", FileKind::SeedPart);
    let id = inbox(&view)[0];
    let seed = FoundSeed {
        fingerprint: Fingerprint([1, 2, 3, 4]),
        label: faraday_text::Text::of("split"),
        sets: vec![vec![id]],
        beside: Vec::new(),
        loaded: false,
    };
    for (seeds, button) in [(Vec::new(), None), (vec![seed], Some(Offer::Restore(id)))] {
        let giving = Giving {
            inner: view.ctx().view.session,
            found: Found {
                seeds,
                ..Found::default()
            },
        };
        let mut cx = view.ctx();
        cx.view.session = &giving;
        let file = &cx.view.session.inbox()[0];
        assert_eq!(crate::offers::button(&cx.view, file, None), button);
        assert_eq!(
            crate::update::offered(&cx.view, id),
            [
                Offer::Restore(id),
                Offer::CheckBackup(id),
                Offer::LoadKey(id)
            ]
        );
    }
}

/// Invariant: The Files page lists a backup short of its parts as a line under "Not complete or sealed", with no press, and a words file with its passphrase file as one seed, whose only press is the Load of the two together; a press for the first file alone of that seed, which does not make the seed, is refused.
/// Regression: Share sets short of their threshold, a seed kept with its passphrase and a split seed were not listed in the panel at all, or the first file of a pair was offered as the whole seed and loaded the key without its passphrase.
/// Owner: app
#[test]
fn the_inbox_panel_lists_short_sets_and_pairs_without_offering_a_part() {
    use faraday_bip::keys::Fingerprint;
    use faraday_kernel::session::{Found, FoundSeed};
    let view = TestView::device()
        .with_inbox_file("words.txt", FileKind::Words)
        .with_inbox_file("passphrase-0a0b0c0d.txt", FileKind::Text)
        .with_inbox_file("one.txt", FileKind::SeedPart);
    let [words, pass, part] = {
        let i = inbox(&view);
        [i[0], i[1], i[2]]
    };
    let text = |t: &str| faraday_text::Text::of(t);
    let found = Found {
        wallets: Vec::new(),
        seeds: vec![FoundSeed {
            fingerprint: Fingerprint([10, 11, 12, 13]),
            label: text("words"),
            sets: vec![vec![words, pass]],
            beside: Vec::new(),
            loaded: false,
        }],
        xpubs: Vec::new(),
        waiting: vec![text("codex32 shares · 1 of 2 in Files")],
        to_sign: Vec::new(),
        psbts: Vec::new(),
    };
    let _ = part;
    let giving = Giving {
        inner: view.ctx().view.session,
        found,
    };
    let mut cx = view.ctx();
    cx.view.session = &giving;
    let rows = crate::panel::rows(&cx.view);
    let lines: Vec<(&str, &str)> = rows
        .iter()
        .map(|r| (r.name.as_str(), r.line.as_str()))
        .collect();
    assert_eq!(
        lines,
        vec![
            ("words", "0a0b0c0d"),
            (
                faraday_strings::EN.inbox_panel_not_complete,
                "codex32 shares · 1 of 2 in Files"
            ),
        ]
    );
    let offers: Vec<Option<Offer>> = rows.iter().map(|r| r.offer).collect();
    assert_eq!(
        offers,
        vec![
            Some(Offer::MakeWallet(words, Fingerprint([10, 11, 12, 13]))),
            None
        ]
    );
    let mut state = Files::start(&mut Carried::empty(), &cx).0;
    let msg = Msg::Press(Press::Files(FilesPress::Found(Offer::MakeWallet(
        words,
        Fingerprint([0; 4]),
    ))));
    assert!(refused(&seen(route::<Files>(&mut state, msg, &cx))));
}

/// A stick of these files, boot or not.
fn a_stick(id: &str, boot: bool, files: &[(&str, u64)]) -> faraday_port::storage::StickInfo {
    use faraday_port::storage::{StickId, StickInfo, StickMake};
    StickInfo {
        id: StickId(faraday_text::Text::of(id)),
        label: faraday_text::Text::of(id),
        boot,
        serial: None,
        files: files
            .iter()
            .map(|(n, s)| (faraday_text::Text::of(n), *s))
            .collect(),
        vaults: Vec::new(),
        make: StickMake::default(),
    }
}

/// Invariant: A stick's Copy on the Files page reads the ticked files of the stick shown and puts each in the Inbox by asking the session once under its name and bytes, as the visit asks it.
/// Regression: The visit's messages were dropped by the composite, so a file read from a stick never reached the Inbox.
/// Owner: app
#[test]
fn a_ticked_stick_file_is_read_and_put_in_the_inbox() {
    use faraday_kernel::FactsChanged;
    use faraday_port::storage::StorageAnswer;
    let view = TestView::device().with_sticks(vec![a_stick("a", false, &[("n.txt", 3)])]);
    let mut state = start(&view);
    let _ = Files::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Sticks),
        &view.ctx(),
    );
    let mut fx = send(
        &mut state,
        &view,
        Msg::Press(Press::StickVisit(faraday_stick_visit::Press::Copy(
            stick_id("a"),
        ))),
    );
    assert!(!refused(&fx));
    assert_eq!(fx.asks.len(), 1);
    let (_, reply) = faraday_app_test::asked(fx.asks.remove(0));
    let read = reply(faraday_port::Answer::Storage(StorageAnswer::Read(Ok(
        faraday_port::bytes::Bytes::new(b"abc".to_vec()),
    ))))
    .0;
    let mut fx = send(&mut state, &view, read);
    assert_eq!(fx.changes.len(), 1);
    let (any, _) = changed(fx.changes.remove(0));
    let AnyChange::Session(session::Change::PutInbox(put)) = any else {
        panic!("the Inbox was not asked");
    };
    assert_eq!(put.name.as_str(), "n.txt");
    assert_eq!(put.bytes.expose().as_slice(), b"abc");
}

/// A files page whose boot stick came in with these files after it started with no stick: the
/// boot import lists them from the notice, as it does in the app.
fn boot_listed(files: &[(&str, u64)]) -> (State, TestView) {
    boot_listed_of(a_stick("boot", true, files))
}

fn boot_listed_of(boot: faraday_port::storage::StickInfo) -> (State, TestView) {
    let none = TestView::device();
    let mut state = start(&none);
    let view = TestView::device().with_sticks(vec![boot]);
    sticks_changed(&mut state, &view);
    (state, view)
}

fn sticks_changed(state: &mut State, view: &TestView) {
    use faraday_kernel::FactsChanged;
    let _ = seen(Files::notice(
        state,
        &Notice::Facts(FactsChanged::Sticks),
        &view.ctx(),
    ));
}

/// Copy on the stick's card, by both routes a press takes: whether each is refused with its reason
/// and nothing asked.
fn copy_refused(state: &mut State, view: &TestView) -> bool {
    use faraday_stick_visit::{Msg as Visit, Press as VPress};
    let routes = [
        Msg::Press(Press::StickVisit(VPress::Copy(stick_id("boot")))),
        Msg::StickVisit(Visit::Press(VPress::Copy(stick_id("boot")))),
    ];
    let said: Vec<bool> = routes
        .into_iter()
        .map(|msg| {
            let fx = send(state, view, msg);
            refused(&fx) && fx.asks.is_empty()
        })
        .collect();
    said.iter().all(|r| *r)
}

fn boot_press(press: faraday_boot_import::Press) -> Msg {
    Msg::Press(Press::BootImport(press))
}

/// Invariant: Import on the stick's card (copy in) is refused, with its reason and nothing asked, from the boot stick's list coming up until Later is pressed; after Later it reads the stick's files.
/// Regression: Copy in read a stick's files while the boot stick's list was up, or stayed refused after Later, which is what Later is for (`main`'s `import_tile_up`) (main 0bab55cbf).
/// Owner: app
#[test]
fn copy_in_is_refused_while_the_boot_imports_list_is_up_and_goes_on_after_later() {
    let (mut state, view) = boot_listed(&[("n.txt", 3)]);
    assert!(copy_refused(&mut state, &view));
    let _ = send(
        &mut state,
        &view,
        boot_press(faraday_boot_import::Press::Later),
    );
    let fx = send(
        &mut state,
        &view,
        Msg::StickVisit(faraday_stick_visit::Msg::Press(
            faraday_stick_visit::Press::Copy(stick_id("boot")),
        )),
    );
    assert!(!refused(&fx) && fx.asks.len() == 1);
}

/// Invariant: Import on the stick's card stays refused while the import's files are being read, a vault's memory check included, and goes on once the last one is read, though the import itself waits for its vault's passphrase.
/// Regression: Copy in was allowed after Import was pressed, or stayed refused after the reads while a vault waited, so another stick's files came into the Inbox while the import still read (`main` kept its tile up until the reads ended).
/// Owner: app
#[test]
fn copy_in_is_refused_while_the_boot_imports_files_are_read() {
    use faraday_port::Answer;
    use faraday_port::storage::StorageAnswer;
    let mut boot = a_stick("boot", true, &[("a.kdbx", 5000)]);
    boot.vaults = vec![faraday_text::Text::of("a.kdbx")];
    let (mut state, view) = boot_listed_of(boot);
    let mut fx = send(
        &mut state,
        &view,
        boot_press(faraday_boot_import::Press::Go),
    );
    assert!(!refused(&fx) && fx.asks.len() == 1);
    assert!(copy_refused(&mut state, &view));
    let (_, reply) = faraday_app_test::asked(fx.asks.remove(0));
    let memory = reply(Answer::Memory(Some(1000))).0;
    let mut fx = send(&mut state, &view, memory);
    assert!(fx.asks.len() == 1 && copy_refused(&mut state, &view));
    let (_, reply) = faraday_app_test::asked(fx.asks.remove(0));
    let read = reply(Answer::Storage(StorageAnswer::Read(Ok(
        faraday_port::bytes::Bytes::new(b"abc".to_vec()),
    ))))
    .0;
    let _ = send(&mut state, &view, read);
    let fx = send(
        &mut state,
        &view,
        Msg::StickVisit(faraday_stick_visit::Msg::Press(
            faraday_stick_visit::Press::Copy(stick_id("boot")),
        )),
    );
    assert!(!refused(&fx));
}

/// Invariant: A file the boot import lists leaves the list as Write puts another over it on the stick, and with none left the import ends; a file written beside the listed ones changes nothing.
/// Regression: The list kept the name, so Import brought in the file just written, of the same size, as the one the person had been shown (main c8bb85314).
/// Owner: app
#[test]
fn a_listed_file_written_over_leaves_the_boot_imports_list() {
    use faraday_kernel::shared::session as shared;
    use faraday_port::Answer;
    use faraday_port::storage::{StorageAnswer, Written};
    use faraday_stick_visit::{Msg as Visit, Press as VPress};
    let up_after = |wrote_as: &str| {
        let (mut state, _) = boot_listed(&[("n.txt", 3)]);
        let view = TestView::device()
            .with_sticks(vec![a_stick("boot", true, &[("n.txt", 3)])])
            .with_outbox_named("new.txt");
        let file = outbox(&view)[0];
        let visit = |p| Msg::StickVisit(Visit::Press(p));
        let _ = send(&mut state, &view, visit(VPress::Out(file)));
        let mut fx = send(&mut state, &view, visit(VPress::Write(stick_id("boot"))));
        let bytes = faraday_port::bytes::Bytes::new(b"new".to_vec());
        let took = Done::Session(shared::Done::TakeFile(Ok(bytes)));
        let mut fx = send(&mut state, &view, done(fx.changes.remove(0), took));
        let (_, reply) = faraday_app_test::asked(fx.asks.remove(0));
        let wrote_as = faraday_text::Text::of(wrote_as);
        let wrote = StorageAnswer::Written(Ok(Written::Wrote { wrote_as }));
        let mut queue = vec![reply(Answer::Storage(wrote)).0];
        while let Some(msg) = queue.pop() {
            queue.extend(send(&mut state, &view, msg).thens);
        }
        copy_refused(&mut state, &view)
    };
    assert!(up_after("new.txt"), "the list stands");
    assert!(!up_after("n.txt"), "nothing is left to import");
}

/// Invariant: A second stick arriving while the boot import's list is up takes the list down: Copy on that stick's card is not refused for the import.
/// Regression: The import's list held every stick's Copy until it was answered, though `main` took it down at any stick arriving and visited the other stick.
/// Owner: app
#[test]
fn a_second_stick_arriving_frees_copy_in_from_the_boot_imports_list() {
    let (mut state, view) = boot_listed(&[("seed.txt", 5)]);
    assert!(copy_refused(&mut state, &view));
    let both = TestView::device().with_sticks(vec![
        a_stick("boot", true, &[("seed.txt", 5)]),
        a_stick("a", false, &[("n.txt", 3)]),
    ]);
    sticks_changed(&mut state, &both);
    let fx = send(
        &mut state,
        &both,
        Msg::StickVisit(faraday_stick_visit::Msg::Press(
            faraday_stick_visit::Press::Copy(stick_id("boot")),
        )),
    );
    assert!(!refused(&fx));
}

/// Invariant: while a key or secret is kept the boot import's list does not refuse Copy on the stick's card: the refusal is the visit's own, as `main` hid the list's tile then.
/// Regression: the list refused Copy with a secret held, so the person was told to answer the import where `main` told them what the secret needs.
/// Owner: app
#[test]
fn a_held_secret_hides_the_boot_imports_list_from_copy_in() {
    let (state, view) = boot_listed(&[("n.txt", 3)]);
    let copy = Msg::StickVisit(faraday_stick_visit::Msg::Press(
        faraday_stick_visit::Press::Copy(stick_id("boot")),
    ));
    assert!(matches!(
        Files::refuses(&state, &copy, &view.ctx().view),
        Some(crate::Refusal::ImportListing)
    ));
    let held = TestView::device()
        .with_sticks(vec![a_stick("boot", true, &[("n.txt", 3)])])
        .with_holds(faraday_kernel::Holds {
            kept: true,
            ..faraday_kernel::Holds::NONE
        });
    assert!(!matches!(
        Files::refuses(&state, &copy, &held.ctx().view),
        Some(crate::Refusal::ImportListing)
    ));
}

/// Invariant: the boot import's own read files, held as typed, do not take the list down: Copy on the stick's card stays refused for the import while they are held.
/// Regression: once the import read its first file the held typed files hid the list, so Copy on another stick's card went ahead while the import still read (`main`'s `holds_secret()` reads only what is kept).
/// Owner: app
#[test]
fn the_imports_own_read_files_keep_copy_in_refused() {
    let (state, _) = boot_listed(&[("n.txt", 3)]);
    let copy = Msg::StickVisit(faraday_stick_visit::Msg::Press(
        faraday_stick_visit::Press::Copy(stick_id("boot")),
    ));
    let reading = TestView::device()
        .with_sticks(vec![a_stick("boot", true, &[("n.txt", 3)])])
        .with_holds(faraday_kernel::Holds {
            typed: true,
            ..faraday_kernel::Holds::NONE
        });
    assert!(matches!(
        Files::refuses(&state, &copy, &reading.ctx().view),
        Some(crate::Refusal::ImportListing)
    ));
}

fn stick_id(id: &str) -> faraday_port::storage::StickId {
    faraday_port::storage::StickId(faraday_text::Text::of(id))
}

/// Delete files pressed on the stick visit's card, and what the visit tells carried on.
fn open_delete(state: &mut State, view: &TestView, on: &str) -> Fx {
    let press = faraday_stick_visit::Press::DeleteFiles(stick_id(on));
    let mut fx = send(state, view, Msg::Press(Press::StickVisit(press)));
    let thens = std::mem::take(&mut fx.thens);
    for then in thens {
        let more = send(state, view, then);
        fx.asks.extend(more.asks);
        fx.notes.extend(more.notes);
    }
    fx
}

/// The presses the stick visit's cards draw on the Files page.
fn visit_presses(state: &State, view: &TestView) -> Vec<faraday_stick_visit::Press> {
    page_presses(state, view)
        .into_iter()
        .filter_map(|p| match p {
            Press::StickVisit(p) => Some(p),
            _ => None,
        })
        .collect()
}

fn sheet_press(p: faraday_zeroing::Press) -> Msg {
    Msg::Press(Press::Zeroing(p))
}

/// The ticks the boot import's list draws: one for each file still listed.
fn import_ticks(state: &State, view: &TestView) -> usize {
    use faraday_present::{Page as _, Present as _};
    view.showing(|v, s| {
        let model = faraday_boot_import::BootImport::present(&state.boot_import, v, s);
        hits_of((480, 2000), |ui| {
            faraday_boot_import::BootImport::draw(&model, ui)
        })
        .into_iter()
        .filter(|h| matches!(h.press, faraday_boot_import::Press::Tick(_)))
        .count()
    })
}

/// Invariant: Delete files is drawn on the stick visit's card for a usable stick; pressing it asks the stick the visit shows (the first of two) for its space and draws the Delete sheet; with a key held the card draws no Delete files and the press is refused and asks nothing.
/// Regression: The composite sent no `Msg::Open`, and the press was once offered on a stick the visit calls unusable, or opened the sheet on a stick that was not shown (main d5fd12b64).
/// Owner: app
#[test]
fn delete_files_is_drawn_on_the_visit_for_a_usable_stick_and_opens_the_shown_one() {
    use faraday_port::Ask;
    use faraday_port::storage::StorageAsk;
    let view = TestView::device().with_sticks(vec![
        a_stick("a", false, &[("n.txt", 3)]),
        a_stick("b", false, &[("m.txt", 3)]),
    ]);
    let mut state = start(&view);
    sticks_changed(&mut state, &view);
    let del = faraday_stick_visit::Press::DeleteFiles(stick_id("a"));
    assert!(visit_presses(&state, &view).contains(&del));
    assert!(sheet_presses(&state, &view).is_empty());

    let mut fx = open_delete(&mut state, &view, "a");
    assert!(!refused(&fx));
    assert_eq!(fx.asks.len(), 1);
    let (request, _) = faraday_app_test::asked(fx.asks.remove(0));
    assert!(matches!(
        request,
        Ask::Storage(StorageAsk::Space { stick, .. }) if stick == stick_id("a")
    ));
    let sheet = sheet_presses(&state, &view);
    assert!(sheet.contains(&Press::Zeroing(faraday_zeroing::Press::Pick(0))));
    assert!(sheet.contains(&Press::Zeroing(faraday_zeroing::Press::Whole)));

    // The stick shown changes: Delete files is for that one.
    let _ = send(
        &mut state,
        &view,
        Msg::Press(Press::StickVisit(faraday_stick_visit::Press::Stick(
            stick_id("b"),
        ))),
    );
    let mut fx = open_delete(&mut state, &view, "b");
    let (request, _) = faraday_app_test::asked(fx.asks.remove(0));
    assert!(matches!(
        request,
        Ask::Storage(StorageAsk::Space { stick, .. }) if stick == stick_id("b")
    ));

    // A key kept, something typed, or a process not clean: not drawn, refused, nothing asked.
    let one = || vec![a_stick("a", false, &[("n.txt", 3)])];
    let kept = faraday_kernel::Holds {
        kept: true,
        ..faraday_kernel::Holds::NONE
    };
    let typed = faraday_kernel::Holds {
        typed: true,
        ..faraday_kernel::Holds::NONE
    };
    for unusable in [
        TestView::device().with_sticks(one()).with_holds(kept),
        TestView::device().with_sticks(one()).with_holds(typed),
        TestView::device().with_sticks(one()).with_unclean(),
    ] {
        let mut state = start(&unusable);
        sticks_changed(&mut state, &unusable);
        assert!(!visit_presses(&state, &unusable).contains(&del));
        let fx = open_delete(&mut state, &unusable, "a");
        assert!(refused(&fx) && fx.asks.is_empty());
    }
}

/// Invariant: a failed delete (with its failure), a file removed by name with its bytes left, and a zeroing stopped partway because its stick was pulled each reach the stick visit's log as that line, with the failure the port gave and no other, and a file deleted reaches the visit as deleted from its stick.
/// Regression: The composite sent zeroing's log lines to the person as notes, so a failed delete or a stopped zeroing was not in the visit's log, and a deleted file stayed ticked in the visit.
/// Owner: app
#[test]
fn what_zeroing_says_reaches_the_visits_log() {
    use faraday_port::storage::{StorageAnswer, Wiped};
    use faraday_port::{Answer, Failure};
    use faraday_stick_visit::Logged;
    use faraday_stick_visit::Msg as Visit;
    /// What the visit is sent after `thens` run through the composite: its log lines and the
    /// files it is told are deleted, with no note on the way.
    fn to_visit(state: &mut State, view: &TestView, thens: Vec<Msg>) -> (Vec<Logged>, Vec<String>) {
        let (mut said, mut gone) = (Vec::new(), Vec::new());
        let mut queue = thens;
        while !queue.is_empty() {
            let mut next = Vec::new();
            for then in queue {
                match &then {
                    Msg::StickVisit(Visit::Said(line)) => said.push(line.clone()),
                    Msg::StickVisit(Visit::Deleted { name, .. }) => {
                        gone.push(name.as_str().to_owned());
                    }
                    _ => {}
                }
                // The pull's own "Stick removed" is the one note on the way.
                let removed = matches!(then, Msg::StickVisit(Visit::Removed { .. }));
                let fx = send(state, view, then);
                assert!(fx.notes.is_empty() || removed);
                next.extend(fx.thens);
            }
            queue = next;
        }
        (said, gone)
    }
    let view = TestView::device().with_sticks(vec![a_stick("a", false, &[("n.txt", 3)])]);
    let name = || faraday_text::Text::of("n.txt");
    for (answer, line, deleted) in [
        (
            StorageAnswer::Wiped(Err(Failure::Gone)),
            Logged::NotDeleted(name(), Failure::Gone),
            false,
        ),
        (
            StorageAnswer::Wiped(Ok(Wiped::NameOnly)),
            Logged::NameOnly(name()),
            true,
        ),
    ] {
        let mut state = start(&view);
        sticks_changed(&mut state, &view);
        let _ = open_delete(&mut state, &view, "a");
        let _ = send(
            &mut state,
            &view,
            sheet_press(faraday_zeroing::Press::Pick(0)),
        );
        let mut fx = send(&mut state, &view, sheet_press(faraday_zeroing::Press::Go));
        let (_, reply) = faraday_app_test::asked(fx.asks.remove(0));
        let said = reply(Answer::Storage(answer)).0;
        let fx = send(&mut state, &view, said);
        let (said, gone) = to_visit(&mut state, &view, fx.thens);
        assert_eq!(said, vec![line]);
        assert_eq!(
            gone,
            if deleted {
                vec!["n.txt".to_owned()]
            } else {
                vec![]
            }
        );
    }

    // Zeroing under way, its stick pulled: the stop is told.
    let gone = TestView::device().with_sticks(vec![]);
    let mut state = start(&view);
    sticks_changed(&mut state, &view);
    let _ = open_delete(&mut state, &view, "a");
    let _ = send(&mut state, &view, sheet_press(faraday_zeroing::Press::Free));
    let _ = send(&mut state, &view, sheet_press(faraday_zeroing::Press::Held));
    let fx = seen(Files::notice(
        &mut state,
        &Notice::Facts(faraday_kernel::FactsChanged::Sticks),
        &gone.ctx(),
    ));
    let (said, _) = to_visit(&mut state, &gone, fx.thens);
    assert_eq!(
        said,
        vec![Logged::StoppedPulled(
            0,
            faraday_port::values::Medium::Stick
        )]
    );
}

/// Invariant: a vault among the files chosen is a hold, not a tap: the sheet's tapped button is refused with its reason and asks the stick nothing.
/// Regression: The composite's refusal of a zeroing message was dropped, so a tap deleted a vault.
/// Owner: app
#[test]
fn a_tap_on_a_vault_chosen_to_delete_is_refused_by_the_composite() {
    let view = TestView::device().with_sticks(vec![a_stick("a", false, &[("w.kdbx", 3)])]);
    let mut state = start(&view);
    sticks_changed(&mut state, &view);
    let _ = open_delete(&mut state, &view, "a");
    let _ = send(
        &mut state,
        &view,
        sheet_press(faraday_zeroing::Press::Pick(0)),
    );
    let tap = sheet_press(faraday_zeroing::Press::Go);
    assert!(matches!(
        Files::refuses(&state, &tap, &view.ctx().view),
        Some(crate::Refusal::Zeroing(faraday_zeroing::Refusal::NeedsHold))
    ));
    let fx = send(&mut state, &view, tap);
    assert!(refused(&fx) && fx.asks.is_empty());
    let routed = Msg::Zeroing(faraday_zeroing::Msg::Press(faraday_zeroing::Press::Go));
    assert!(matches!(
        Files::refuses(&state, &routed, &view.ctx().view),
        Some(crate::Refusal::Zeroing(faraday_zeroing::Refusal::NeedsHold))
    ));
}

/// Invariant: while the boot import still reads a file, deleting it (in any case) and zeroing its stick are refused with their reason and nothing asked; a file whose read is answered can be deleted at once, and the one still read stays refused.
/// Regression: The import's reads were never handed to zeroing, so Delete files deleted a file the import was reading (`main`'s `import_reads`) (main 2b14e801e).
/// Owner: app
#[test]
fn what_the_boot_import_still_reads_is_not_deleted_or_zeroed() {
    use faraday_port::storage::{StorageAnswer, StorageAsk};
    use faraday_port::{Answer, Ask};
    let (mut state, view) = boot_listed(&[("a.txt", 3), ("b.txt", 3)]);
    let fx = send(
        &mut state,
        &view,
        boot_press(faraday_boot_import::Press::Go),
    );
    let mut read_a = None;
    for ask in fx.asks {
        let (request, reply) = faraday_app_test::asked(ask);
        if let Ask::Storage(StorageAsk::Read { name, .. }) = request
            && name.as_str() == "a.txt"
        {
            let bytes = faraday_port::bytes::Bytes::new(b"abc".to_vec());
            read_a = Some(reply(Answer::Storage(StorageAnswer::Read(Ok(bytes)))).0);
        }
    }
    let open = |names: &[&str]| {
        Msg::Zeroing(faraday_zeroing::Msg::Open {
            stick: stick_id("boot"),
            chosen: names.iter().map(|n| faraday_text::Text::of(n)).collect(),
        })
    };
    for chosen in [&["B.TXT"][..], &["a.txt"][..]] {
        let fx = send(&mut state, &view, open(chosen));
        assert!(refused(&fx) && fx.asks.is_empty(), "{chosen:?}");
    }

    // The sheet opened with nothing chosen: zeroing the stick is refused too.
    let _ = open_delete(&mut state, &view, "boot");
    let _ = send(
        &mut state,
        &view,
        sheet_press(faraday_zeroing::Press::Whole),
    );
    let fx = send(&mut state, &view, sheet_press(faraday_zeroing::Press::Held));
    assert!(refused(&fx) && fx.asks.is_empty());

    // a.txt is read: it may go, b.txt may not.
    let Some(read_a) = read_a else {
        panic!("a.txt was not asked for");
    };
    let _ = send(&mut state, &view, read_a);
    let fx = send(&mut state, &view, open(&["a.txt"]));
    assert!(!refused(&fx));
    let fx = send(&mut state, &view, open(&["b.txt"]));
    assert!(refused(&fx));
}

/// Invariant: a file Faraday deleted from the stick leaves the boot import's list at once.
/// Regression: The composite dropped zeroing's `Deleted`, so the import still listed a file that was gone and asked to read it.
/// Owner: app
#[test]
fn a_deleted_file_leaves_the_boot_imports_list() {
    use faraday_port::storage::{StorageAnswer, Wiped};
    use faraday_port::{Answer, Ask};
    let (mut state, view) = boot_listed(&[("a.txt", 3), ("b.txt", 3)]);
    assert_eq!(import_ticks(&state, &view), 2);
    let _ = open_delete(&mut state, &view, "boot");
    let _ = send(
        &mut state,
        &view,
        sheet_press(faraday_zeroing::Press::Pick(0)),
    );
    let mut fx = send(&mut state, &view, sheet_press(faraday_zeroing::Press::Go));
    assert!(!refused(&fx) && fx.asks.len() == 1);
    let (request, reply) = faraday_app_test::asked(fx.asks.remove(0));
    assert!(matches!(request, Ask::Storage(_)));
    let wiped = reply(Answer::Storage(StorageAnswer::Wiped(Ok(Wiped::Zeroed)))).0;
    let fx = send(&mut state, &view, wiped);
    assert!(fx.outs.is_empty());
    // The deleted file is told on, to the import and to the visit, in a message of its own.
    let mut queue = fx.thens;
    while let Some(then) = queue.pop() {
        queue.extend(send(&mut state, &view, then).thens);
    }
    assert_eq!(import_ticks(&state, &view), 1);
}

/// Invariant: the Delete sheet closes when the person leaves the page or the stick is pulled, and zeroing under way ends when its stick is pulled.
/// Regression: The composite gave zeroing no notice, so a sheet stayed over a stick that was gone and zeroing never ended.
/// Owner: app
#[test]
fn a_sheet_and_zeroing_end_when_the_page_is_left_or_the_stick_is_pulled() {
    use faraday_kernel::FactsChanged;
    let view = TestView::device().with_sticks(vec![a_stick("a", false, &[("n.txt", 3)])]);
    let gone = TestView::device().with_sticks(vec![]);
    let stop = Press::Zeroing(faraday_zeroing::Press::Stop);

    let mut state = start(&view);
    sticks_changed(&mut state, &view);
    let _ = open_delete(&mut state, &view, "a");
    assert!(!sheet_presses(&state, &view).is_empty());
    let _ = seen(Files::notice(&mut state, &Notice::Left, &view.ctx()));
    assert!(sheet_presses(&state, &view).is_empty());

    let _ = open_delete(&mut state, &view, "a");
    let _ = send(
        &mut state,
        &view,
        sheet_press(faraday_zeroing::Press::Whole),
    );
    let _ = send(&mut state, &view, sheet_press(faraday_zeroing::Press::Held));
    assert!(sheet_presses(&state, &view).contains(&stop));
    let _ = seen(Files::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Sticks),
        &gone.ctx(),
    ));
    assert!(sheet_presses(&state, &gone).is_empty());
}

/// The outs a stick coming or going sends up, as the composite lifts them.
fn visit_outs(state: &mut State, view: &TestView) -> Vec<Out> {
    use faraday_kernel::FactsChanged;
    let fx = seen(Files::notice(
        state,
        &Notice::Facts(FactsChanged::Sticks),
        &view.ctx(),
    ));
    let mut outs = fx.outs;
    for msg in fx.thens {
        outs.append(&mut pumped(state, view, msg).outs);
    }
    outs
}

/// Invariant: A stick that comes in over a clean process tells the parent to show the Files page, one that comes in over a process holding something a lock loses tells it to show the Lock sheet and shows nothing, and the last one going tells it so.
/// Regression: The composite dropped the visit's outs, so a stick plugged in showed nothing and an unclean process was never offered Lock.
/// Owner: app
#[test]
fn a_stick_coming_and_going_is_told_to_the_parent() {
    let none = TestView::device();
    let with = TestView::device().with_sticks(vec![a_stick("a", false, &[("x.txt", 1)])]);
    let mut state = start(&none);
    let outs = visit_outs(&mut state, &with);
    assert!(outs.iter().any(|o| matches!(o, Out::Show)));
    assert!(!outs.iter().any(|o| matches!(o, Out::LockFirst)));
    let outs = visit_outs(&mut state, &none);
    assert!(outs.iter().any(|o| matches!(o, Out::Pulled)));

    let unclean = with_stick_unclean();
    let mut state = start(&none);
    let outs = visit_outs(&mut state, &unclean);
    assert!(outs.iter().any(|o| matches!(o, Out::LockFirst)));
    assert!(!outs.iter().any(|o| matches!(o, Out::Show)));
}

fn with_stick_unclean() -> TestView {
    TestView::device()
        .with_sticks(vec![a_stick("a", false, &[("x.txt", 1)])])
        .with_unclean()
}

/// Invariant: The visit's Lock button asks the parent for the lock, once.
/// Regression: The composite dropped the visit's Lock, so the Lock card's and the Write out sheet's button did nothing.
/// Owner: app
#[test]
fn the_visits_lock_button_asks_the_parent_for_the_lock() {
    let view = TestView::device().with_sticks(vec![a_stick("a", false, &[("x.txt", 1)])]);
    let mut state = start(&view);
    let fx = send(
        &mut state,
        &view,
        Msg::Press(Press::StickVisit(faraday_stick_visit::Press::Lock)),
    );
    assert_eq!(fx.outs.iter().filter(|o| matches!(o, Out::Lock)).count(), 1);
}

const WORDS: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
/// A master seed in hex, one line: a key a file may be a hash of too (KEY-FORMS §6.3).
const HEX_LINE: &str = "000102030405060708090a0b0c0d0e0f";

/// A send, with the messages the composite sends itself delivered too (the runtime's own `then`):
/// what they ask of the session and say is added to the effects returned.
fn pumped(state: &mut State, view: &TestView, msg: Msg) -> Fx {
    let mut fx = send(state, view, msg);
    let mut next = std::mem::take(&mut fx.thens);
    while !next.is_empty() {
        let mut more = Vec::new();
        for msg in next {
            let mut then = send(state, view, msg);
            more.append(&mut then.thens);
            fx.changes.append(&mut then.changes);
            fx.notes.append(&mut then.notes);
            fx.asks.append(&mut then.asks);
            fx.outs.append(&mut then.outs);
        }
        next = more;
    }
    fx
}

/// Import pressed on a boot stick of these files, each read answered with the bytes `of` gives
/// by name. Returns the page, its view (the stick in, keys wait for the pull) and the effects
/// that came with the last read, which hold what the composite asked of the session.
fn imported(
    files: &[(&str, u64)],
    inbox: &[&str],
    of: impl Fn(&str) -> &'static str,
) -> (State, TestView, Fx) {
    imported_bytes(files, inbox, |n| of(n).as_bytes().to_vec())
}

/// As `imported`, the files' bytes being any bytes.
fn imported_bytes(
    files: &[(&str, u64)],
    inbox: &[&str],
    of: impl Fn(&str) -> Vec<u8>,
) -> (State, TestView, Fx) {
    use faraday_port::storage::{StorageAnswer, StorageAsk};
    use faraday_port::{Answer, Ask};
    let mut view = TestView::device().with_sticks(vec![a_stick("boot", true, files)]);
    for name in inbox {
        view = view.with_inbox_file(name, FileKind::Words);
    }
    let mut state = start(&TestView::device());
    sticks_changed(&mut state, &view);
    let mut go = send(
        &mut state,
        &view,
        boot_press(faraday_boot_import::Press::Go),
    );
    let mut last = None;
    for ask in std::mem::take(&mut go.asks) {
        let (ask, reply) = faraday_app_test::asked(ask);
        let Ask::Storage(StorageAsk::Read { name, .. }) = ask else {
            panic!("Import asks only for reads");
        };
        let bytes = faraday_port::bytes::Bytes::new(of(name.as_str()));
        let msg = reply(Answer::Storage(StorageAnswer::Read(Ok(bytes)))).0;
        last = Some(pumped(&mut state, &view, msg));
    }
    (state, view, last.expect("a file was read"))
}

/// Answers each put of these effects as the session would, by the name asked: where it went
/// (`name`, `how`, the handle it has). Returns every effect the answers brought, in order.
fn answer_puts(
    state: &mut State,
    view: &TestView,
    fx: Fx,
    answers: &[(&str, faraday_kernel::session::Arrival, &str, FileId)],
) -> Vec<Fx> {
    use faraday_kernel::session::Arrived;
    let mut after = Vec::new();
    for change in fx.changes {
        let (any, reply) = changed(change);
        let AnyChange::Session(session::Change::PutInbox(put)) = any else {
            panic!("only puts are asked here");
        };
        let (_, how, kept, file) = answers
            .iter()
            .find(|a| a.0 == put.name.as_str())
            .expect("a put nobody expected");
        let ok = Done::Session(session::Done::PutInbox(Ok(Arrived {
            file: *file,
            name: faraday_text::Text::of(kept),
            how: *how,
        })));
        after.push(pumped(state, view, reply(ok).0));
    }
    after
}

/// Invariant: What Import brought is put in the Inbox by the session, a file whose name Files holds under other bytes comes in beside it under the name the session gave, and the toast says how many files came in and which were kept as another name.
/// Regression: Out::Brought was dropped, so nothing Import read reached the Inbox, or a file kept as another name was not told.
/// Owner: app
#[test]
fn what_import_brought_is_put_in_the_inbox_and_the_toast_names_the_clash() {
    use faraday_kernel::Line;
    use faraday_kernel::session::Arrival;
    let (mut state, view, last) = imported(
        &[("words.txt", 20), ("note.txt", 12)],
        &["words.txt", "other.txt"],
        |n| {
            if n == "words.txt" {
                WORDS
            } else {
                "meet at nine"
            }
        },
    );
    let ids = inbox(&view);
    let after = answer_puts(
        &mut state,
        &view,
        last,
        &[
            ("words.txt", Arrival::Renamed, "words-2.txt", ids[1]),
            ("note.txt", Arrival::Listed, "note.txt", ids[0]),
        ],
    );
    assert_eq!(after.len(), 2, "each file was put");
    let said: Vec<_> = after.iter().flat_map(|f| &f.notes).collect();
    assert_eq!(said.len(), 1, "the toast comes once, with the last answer");
    let Line::Filled(said) = view.showing(|_, s| said[0].words(s)) else {
        panic!("the toast is not a filled line");
    };
    assert_eq!(
        said.as_str(),
        "Imported 0 wallets · 0 keys · 2 files · already in Files, kept as words-2.txt"
    );
}

/// Invariant: Unlock pressed on a vault the Inbox never took (its put was refused) sends nothing to the vault area and ends the try at once, so the import's Unlock comes back.
/// Regression: The press was dropped with no answer and the import stayed on "Unlocking" until Cancel, which dropped the vault from its offer.
/// Owner: app
#[test]
fn unlock_on_a_vault_the_inbox_refused_ends_the_try_at_once() {
    use faraday_kernel::FactsChanged;
    let (mut state, view, last) =
        imported_bytes(&[("a.kdbx", 400)], &["a.kdbx", "x.txt"], |_| vault_bytes());
    for change in last.changes {
        let (_, reply) = changed(change);
        let refused = Done::Session(session::Done::PutInbox(Err(
            faraday_keys::Refusal::NotAWallet(faraday_text::Text::of("refused")),
        )));
        let _ = pumped(&mut state, &view, reply(refused).0);
    }
    let pulled = TestView::device().with_selftest_passed();
    let mut fx = seen(Files::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Sticks),
        &pulled.ctx(),
    ));
    let mut thens = std::mem::take(&mut fx.thens);
    while let Some(msg) = thens.pop() {
        let _ = send(&mut state, &pulled, msg);
    }
    for c in "pass".chars() {
        let key = Msg::BootImport(faraday_boot_import::Msg::Key(hardware(Key::Char(c))));
        let _ = send(&mut state, &pulled, key);
    }
    let fx = pumped(
        &mut state,
        &pulled,
        boot_press(faraday_boot_import::Press::Submit),
    );
    assert!(
        !fx.outs.iter().any(|o| matches!(o, Out::Unlock(..))),
        "no vault of that name is held: nothing is asked of the vault area"
    );
    assert!(state.boot_import.open(), "the vault is still offered");
    assert!(
        !state.boot_import.trying(),
        "the try is over: Unlock comes back"
    );
}

/// The words a note of these effects says.
fn said(view: &TestView, fx: &Fx) -> Vec<String> {
    use faraday_kernel::Line;
    fx.notes
        .iter()
        .map(|n| match view.showing(|_, s| n.words(s)) {
            Line::Fixed(t) => t.to_string(),
            Line::Filled(t) => t.as_str().to_string(),
        })
        .collect()
}

/// Invariant: A pull that lets a seed Import brought load says "Stick removed · 1 key loaded" once the key is in, and nothing before; a pull with nothing waiting to load says "Stick removed" at once.
/// Regression: The keys the pull loaded were not said, and "Stick removed" came alone, where `main` said how many keys the pull loaded.
/// Owner: app
#[test]
fn the_pull_says_how_many_keys_it_loaded() {
    use faraday_kernel::FactsChanged;
    use faraday_kernel::session::Arrival;
    let (mut state, view, last) = imported(&[("words.txt", 20)], &["a.txt"], |_| WORDS);
    let id = inbox(&view)[0];
    let _ = answer_puts(
        &mut state,
        &view,
        last,
        &[("words.txt", Arrival::Listed, "words.txt", id)],
    );
    let pulled = TestView::device().with_selftest_passed();
    let mut fx = seen(Files::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Sticks),
        &pulled.ctx(),
    ));
    // In the order the runtime takes them: the boot import's load is begun before the visit's
    // pull is told.
    let mut queue: std::collections::VecDeque<Msg> = std::mem::take(&mut fx.thens).into();
    while let Some(msg) = queue.pop_front() {
        let mut then = send(&mut state, &pulled, msg);
        queue.extend(std::mem::take(&mut then.thens));
        fx.changes.append(&mut then.changes);
        fx.notes.append(&mut then.notes);
        fx.outs.append(&mut then.outs);
    }
    assert!(fx.outs.iter().any(|o| matches!(o, Out::Pulled)));
    assert!(
        said(&pulled, &fx).is_empty(),
        "nothing is said while the key loads"
    );
    let (_, reply) = changed(fx.changes.remove(0));
    let bytes = faraday_port::bytes::Bytes::new(WORDS.as_bytes().to_vec());
    let mut fx = pumped(
        &mut state,
        &pulled,
        reply(Done::Session(session::Done::ReadFile(Ok(bytes)))).0,
    );
    let (_, reply) = changed(fx.changes.remove(0));
    let fx = pumped(
        &mut state,
        &pulled,
        reply(Done::Session(session::Done::AddKey(Ok(
            faraday_kernel::KeyId::minted(1),
        ))))
        .0,
    );
    assert_eq!(said(&pulled, &fx), ["Stick removed · 1 key loaded"]);

    // Nothing waits: the removal is said at once.
    let none = TestView::device();
    let with = TestView::device().with_sticks(vec![a_stick("a", false, &[("x.txt", 1)])]);
    let mut state = start(&none);
    sticks_changed(&mut state, &with);
    let mut fx = seen(Files::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Sticks),
        &none.ctx(),
    ));
    for msg in std::mem::take(&mut fx.thens) {
        fx.notes.append(&mut pumped(&mut state, &none, msg).notes);
    }
    assert_eq!(said(&none, &fx), ["Stick removed"]);
}

/// Invariant: A seed brought in with the stick in loads as the stick is pulled, from the file the Inbox kept it as: Import's name for it is mapped through the name the session gave when another file of that name was in Files.
/// Regression: The pull's load named the file Import read, so with another words.txt in Files the old file was the one read for its key.
/// Owner: app
#[test]
fn the_pull_loads_the_seed_from_the_file_the_inbox_kept_it_as() {
    use faraday_kernel::FactsChanged;
    use faraday_kernel::session::Arrival;
    let (mut state, view, last) =
        imported(&[("words.txt", 20)], &["words.txt", "x.txt"], |_| WORDS);
    let ids = inbox(&view);
    let (old, new) = (ids[0], ids[1]);
    let after = answer_puts(
        &mut state,
        &view,
        last,
        &[("words.txt", Arrival::Renamed, "words-2.txt", new)],
    );
    assert!(
        after.iter().all(|f| f.changes.is_empty()),
        "no key loads with the stick in"
    );
    let pulled = TestView::device().with_selftest_passed();
    let mut fx = seen(Files::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Sticks),
        &pulled.ctx(),
    ));
    let mut thens = std::mem::take(&mut fx.thens);
    while let Some(msg) = thens.pop() {
        let mut then = send(&mut state, &pulled, msg);
        fx.changes.append(&mut then.changes);
    }
    assert_eq!(fx.changes.len(), 1);
    let (any, reply) = changed(fx.changes.remove(0));
    let AnyChange::Session(session::Change::ReadFile(read)) = any else {
        panic!("the file was not read back");
    };
    assert_ne!(read.0, old, "the old words.txt is not the one read");
    assert_eq!(read.0, new);
    let bytes = faraday_port::bytes::Bytes::new(WORDS.as_bytes().to_vec());
    let msg = reply(Done::Session(session::Done::ReadFile(Ok(bytes)))).0;
    let mut fx = pumped(&mut state, &pulled, msg);
    let (any, _) = changed(fx.changes.remove(0));
    let AnyChange::Session(session::Change::AddKey(add)) = any else {
        panic!("the seed was not added as a key");
    };
    assert!(matches!(add.key, session::KeyInput::Words(_)));
    assert!(add.passphrase.is_none());
}

/// Invariant: A file of one hex line is put in the Inbox and never loaded as a key, as Import hands it on and as the stick is pulled.
/// Regression: A hex file, which may be a hash, was read back and added as a key (main 02980ab51).
/// Owner: app
#[test]
fn a_key_line_file_is_put_in_the_inbox_and_never_loaded() {
    use faraday_kernel::FactsChanged;
    use faraday_kernel::session::Arrival;
    let (mut state, view, last) = imported(&[("hash.txt", 33)], &["a.txt"], |_| HEX_LINE);
    let id = inbox(&view)[0];
    let after = answer_puts(
        &mut state,
        &view,
        last,
        &[("hash.txt", Arrival::Listed, "hash.txt", id)],
    );
    assert_eq!(after.len(), 1, "the file was put");
    assert!(after.iter().all(|f| f.changes.is_empty()));
    let pulled = TestView::device().with_selftest_passed();
    let mut fx = seen(Files::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Sticks),
        &pulled.ctx(),
    ));
    let mut thens = std::mem::take(&mut fx.thens);
    while let Some(msg) = thens.pop() {
        let mut then = send(&mut state, &pulled, msg);
        fx.changes.append(&mut then.changes);
    }
    assert!(fx.changes.is_empty());
}

/// A single-key descriptor, one wallet file's whole text.
const WALLET: &str = "wpkh([9a6a2580/84h/1h/0h]tpubDFZk17LmJpm9L6gT3oK6r3TWNni6fVLrkZLCsH2psqckyuuZ5239eePW97oLgikCUJ5zQX4MVVKDp9Yj9DC9wtYyGXkPwLuGeGN78U3ykR2/<0;1>/*)";

/// Invariant: A wallet file Import brought is read back from the Inbox and added as a wallet, named from its file, even while keys wait for the pull.
/// Regression: The loader's wallet arm was missing, so a wallet on the stick was put in Files and never loaded.
/// Owner: app
#[test]
fn a_wallet_import_brought_is_added_as_a_wallet() {
    use faraday_kernel::session::Arrival;
    let (mut state, view, last) = imported(&[("main-wallet.txt", 160)], &["a.txt"], |_| WALLET);
    let id = inbox(&view)[0];
    let mut after = answer_puts(
        &mut state,
        &view,
        last,
        &[("main-wallet.txt", Arrival::Listed, "main-wallet.txt", id)],
    );
    let mut fx = after.remove(0);
    assert_eq!(fx.changes.len(), 1, "the wallet file is read back");
    let (any, reply) = changed(fx.changes.remove(0));
    let AnyChange::Session(session::Change::ReadFile(read)) = any else {
        panic!("the file was not read back");
    };
    assert_eq!(read.0, id);
    let bytes = faraday_port::bytes::Bytes::new(WALLET.as_bytes().to_vec());
    let msg = reply(Done::Session(session::Done::ReadFile(Ok(bytes)))).0;
    let mut fx = pumped(&mut state, &view, msg);
    assert_eq!(fx.changes.len(), 1);
    let (any, _) = changed(fx.changes.remove(0));
    let AnyChange::Session(session::Change::AddWallet(add)) = any else {
        panic!("the wallet was not added");
    };
    assert_eq!(add.name.as_ref().map(|n| n.as_str()), Some("Main"));
}

/// The bytes of a vault by its contents: KDBX's signatures, major version 4.
fn vault_bytes() -> Vec<u8> {
    let mut bytes = vec![0; 400];
    bytes[..8].copy_from_slice(&[0x03, 0xD9, 0xA2, 0x9A, 0x67, 0xFB, 0x4B, 0xB5]);
    bytes[10] = 4;
    bytes
}

/// The passphrase typed again on the import's page and Unlock pressed: the ticket of the ask that goes up.
fn unlock_asked(state: &mut State, view: &TestView) -> faraday_kernel::Ticket {
    for c in "pass".chars() {
        let key = Msg::BootImport(faraday_boot_import::Msg::Key(hardware(Key::Char(c))));
        let _ = send(state, view, key);
    }
    let fx = pumped(state, view, boot_press(faraday_boot_import::Press::Submit));
    fx.outs
        .iter()
        .find_map(|o| match o {
            Out::Unlock(ticket, ..) => Some(*ticket),
            _ => None,
        })
        .expect("the vault is asked to be unlocked")
}

/// Invariant: A vault Import brought and the Inbox kept under another name is unlocked as the file the Inbox holds, with the passphrase typed on the import's page, and the vault area's answer for that file ends the import's offer of the vault under the name Import read it as.
/// Regression: The import's Unlock was dropped, or named the stick's file, so a renamed vault unlocked the older file of its name, or the answer named the kept name and the import waited for the vault for ever.
/// Owner: app
#[test]
fn a_renamed_vault_the_import_brought_unlocks_as_the_file_the_inbox_kept() {
    use faraday_kernel::FactsChanged;
    use faraday_kernel::session::Arrival;
    let (mut state, view, last) =
        imported_bytes(&[("a.kdbx", 400)], &["a.kdbx", "x.txt"], |_| vault_bytes());
    let ids = inbox(&view);
    let (old, new) = (ids[0], ids[1]);
    let _ = answer_puts(
        &mut state,
        &view,
        last,
        &[("a.kdbx", Arrival::Renamed, "a-2.kdbx", new)],
    );
    assert!(state.boot_import.open(), "the vault waits for its Unlock");
    let pulled = TestView::device().with_selftest_passed();
    let mut fx = seen(Files::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Sticks),
        &pulled.ctx(),
    ));
    let mut thens = std::mem::take(&mut fx.thens);
    while let Some(msg) = thens.pop() {
        let _ = send(&mut state, &pulled, msg);
    }
    for c in "pass".chars() {
        let key = Msg::BootImport(faraday_boot_import::Msg::Key(hardware(Key::Char(c))));
        let _ = send(&mut state, &pulled, key);
    }
    let fx = pumped(
        &mut state,
        &pulled,
        boot_press(faraday_boot_import::Press::Submit),
    );
    let unlocks: Vec<_> = fx
        .outs
        .iter()
        .filter_map(|o| match o {
            Out::Unlock(ticket, file, unlock) => Some((*ticket, *file, unlock)),
            _ => None,
        })
        .collect();
    let [(ticket, file, unlock)] = unlocks.as_slice() else {
        panic!("the vault area is asked once to unlock");
    };
    assert_ne!(*file, old, "the older a.kdbx is not the file unlocked");
    assert_eq!(*file, new);
    assert_eq!(unlock.vault, "a-2.kdbx");
    assert_eq!(unlock.passphrase.as_str(), "pass");
    assert!(
        state.boot_import.open(),
        "no answer yet: the vault is still offered"
    );
    // The answer of another ticket is dropped; a wrong passphrase leaves the vault offered; a
    // second answer of the same ticket is dropped.
    let mut other = faraday_kernel::Waiting::default();
    let _ = other.begin();
    let _ = other.begin();
    let stale = other.begin();
    assert_ne!(stale, *ticket);
    let _ = pumped(
        &mut state,
        &pulled,
        Msg::UnlockAnswered(stale, faraday_kernel::feature::UnlockAnswer::Opened),
    );
    assert!(
        state.boot_import.open(),
        "an answer of another ticket is dropped"
    );
    let _ = pumped(
        &mut state,
        &pulled,
        Msg::UnlockAnswered(*ticket, faraday_kernel::feature::UnlockAnswer::Wrong),
    );
    assert!(
        state.boot_import.open(),
        "a wrong passphrase leaves the vault offered"
    );
    let _ = pumped(
        &mut state,
        &pulled,
        Msg::UnlockAnswered(*ticket, faraday_kernel::feature::UnlockAnswer::Opened),
    );
    assert!(state.boot_import.open(), "the ask was answered once");
    // Asked again, and answered: the vault is open.
    let again = unlock_asked(&mut state, &pulled);
    assert_ne!(again, *ticket, "a second ask has a ticket of its own");
    let _ = pumped(
        &mut state,
        &pulled,
        Msg::UnlockAnswered(*ticket, faraday_kernel::feature::UnlockAnswer::Opened),
    );
    assert!(
        state.boot_import.open(),
        "the first ask's answer is dropped after a second ask"
    );
    let _ = pumped(
        &mut state,
        &pulled,
        Msg::UnlockAnswered(again, faraday_kernel::feature::UnlockAnswer::Opened),
    );
    assert!(
        !state.boot_import.open(),
        "the import's offer of the vault ended"
    );
}

/// Invariant: A seed file the import leaves on the stick is named in the stick visit's notice of the secret files left on it, as the stick's card draws it.
/// Regression: The names in `Brought::secrets` reached nobody, so the person was not told that a seed file was still on the stick.
/// Owner: app
#[test]
fn a_seed_file_the_import_leaves_on_the_stick_is_named_in_the_visits_notice() {
    use faraday_present::Present as _;
    let (state, view, _) = imported(&[("words.txt", 20)], &[], |_| WORDS);
    let drawn: Vec<String> = view.showing(|v, s| {
        faraday_stick_visit::StickVisit::present(&state.stick_visit, v, s)
            .notices()
            .into_iter()
            .map(str::to_owned)
            .collect()
    });
    assert_eq!(
        drawn,
        ["boot holds 1 unprotected secret: words.txt. Do not plug it into an online computer."]
    );
}

/// Invariant: while the boot import still reads a stick file, that file's Rename, the popup's Rename (button and Enter) and its Details are refused with "Being imported" and nothing is asked or opened; a file already read has them.
/// Regression: With the import past its list the stick's own card came back and its Rename and Details acted on a file the import still waited to read (`main`'s `file_rename_go` refused it).
/// Owner: app
#[test]
fn a_file_the_boot_import_still_reads_has_no_rename_or_details() {
    use faraday_port::storage::{StorageAnswer, StorageAsk};
    use faraday_port::{Answer, Ask};
    use faraday_stick_visit::{Msg as V, Press as P};
    let (mut state, view) = boot_listed(&[("a.txt", 3), ("b.txt", 3)]);
    let menu = |name: &str| {
        let place = u16::from(name == "b.txt");
        V::Press(P::Menu(
            stick_id("boot"),
            place,
            faraday_text::Text::of(name),
        ))
    };
    // A popup opened on b.txt before the import started to read it.
    let _ = send(&mut state, &view, Msg::StickVisit(menu("b.txt")));
    let _ = send(&mut state, &view, Msg::StickVisit(V::Press(P::Rename)));
    assert!(state.stick_visit.file_in_play().is_some());
    let fx = send(
        &mut state,
        &view,
        boot_press(faraday_boot_import::Press::Go),
    );
    let mut read_a = None;
    for ask in fx.asks {
        let (request, reply) = faraday_app_test::asked(ask);
        if let Ask::Storage(StorageAsk::Read { name, .. }) = request
            && name.as_str() == "a.txt"
        {
            let bytes = faraday_port::bytes::Bytes::new(b"abc".to_vec());
            read_a = Some(reply(Answer::Storage(StorageAnswer::Read(Ok(bytes)))).0);
        }
    }
    for msg in [
        Msg::Press(Press::StickVisit(P::RenameGo)),
        Msg::StickVisit(V::Press(P::RenameGo)),
        Msg::Key(Key::Enter),
        Msg::StickVisit(V::Key(Key::Enter)),
    ]
    .into_iter()
    .enumerate()
    {
        let (n, msg) = msg;
        let fx = send(&mut state, &view, msg);
        assert!(refused(&fx) && fx.asks.is_empty(), "message {n}");
    }
    let _ = send(&mut state, &view, Msg::StickVisit(V::Press(P::Cancel)));
    for press in [P::Rename, P::Details] {
        let _ = send(&mut state, &view, Msg::StickVisit(menu("b.txt")));
        let msg = Msg::StickVisit(V::Press(press));
        assert!(matches!(
            Files::refuses(&state, &msg, &view.ctx().view),
            Some(crate::Refusal::BeingImported)
        ));
        let fx = send(&mut state, &view, msg);
        assert!(refused(&fx) && fx.asks.is_empty());
    }
    // a.txt's read is answered: its Details goes on.
    let Some(read_a) = read_a else {
        panic!("a.txt was not asked for");
    };
    let _ = send(&mut state, &view, read_a);
    let _ = send(&mut state, &view, Msg::StickVisit(menu("a.txt")));
    let fx = send(&mut state, &view, Msg::StickVisit(V::Press(P::Details)));
    assert!(!refused(&fx) && !fx.asks.is_empty());
}

/// The presses the sheets over the page draw, on the small panel.
fn over_presses(state: &State, view: &TestView) -> Vec<Press> {
    view.showing(|v, s| {
        let sheets = over(state, v, s);
        hits_of((480, 640), |ui| {
            for (_, sheet) in &sheets {
                <Over<'_> as Drawn<Press>>::draw(sheet, ui);
            }
        })
        .into_iter()
        .map(|h| h.press)
        .collect()
    })
}

/// The text the Files page draws on the small panel, its tabs among it.
fn page_texts(state: &State, view: &TestView) -> Vec<String> {
    view.showing(|v, s| {
        let page = body(state, Page::Files, v, s);
        faraday_app_test::texts_of((480, 640), |ui| <Body<'_> as Drawn<Press>>::draw(&page, ui))
    })
}

/// Invariant: at the boot import's picture step, with another of its files still read, Load and Leave are drawn on a sheet over Files, In Faraday's tab reads "In Faraday" over the stick's own card, the file still read has its Rename, the popup's Rename and Enter, and its Details refused with "Being imported" and nothing asked, and a bare Enter with only that file's menu up is not refused.
/// Regression: the picture step was drawn nowhere while the stick's card came back under a tab still headed "This session", and a bare Enter with only a stick file's menu up said "Being imported".
/// Owner: app
#[test]
fn at_the_boot_imports_picture_step_its_sheet_is_drawn_and_a_file_still_read_keeps_its_name() {
    use faraday_port::storage::{Codes, StorageAnswer, StorageAsk};
    use faraday_port::{Answer, Ask};
    use faraday_stick_visit::{Msg as V, Press as P};
    let (mut state, view) = boot_listed(&[("a.png", 2000), ("b.txt", 3)]);
    let menu = |name: &str| {
        let place = u16::from(name == "b.txt");
        V::Press(P::Menu(
            stick_id("boot"),
            place,
            faraday_text::Text::of(name),
        ))
    };
    // b.txt's Rename popup is up before the import reads it.
    let _ = send(&mut state, &view, Msg::StickVisit(menu("b.txt")));
    let _ = send(&mut state, &view, Msg::StickVisit(V::Press(P::Rename)));
    let fx = send(
        &mut state,
        &view,
        boot_press(faraday_boot_import::Press::Go),
    );
    // a.png's codes are a text that also reads as a seed; b.txt's read is never answered.
    let mut codes = None;
    for ask in fx.asks {
        let (request, reply) = faraday_app_test::asked(ask);
        if let Ask::Storage(StorageAsk::ReadCodes { .. }) = request {
            let found = Codes {
                picture: faraday_port::bytes::Bytes::new(vec![0; 8]),
                codes: vec![faraday_port::bytes::Bytes::new(
                    b"abcdefghijklmnop".to_vec(),
                )],
            };
            codes = Some(reply(Answer::Storage(StorageAnswer::Codes(Ok(found)))).0);
        }
    }
    let Some(codes) = codes else {
        panic!("a.png's codes were not asked for");
    };
    let _ = send(&mut state, &view, codes);
    let drawn = over_presses(&state, &view);
    for press in [
        faraday_boot_import::Press::Load,
        faraday_boot_import::Press::Leave,
    ] {
        assert!(drawn.contains(&Press::BootImport(press)));
    }
    let texts = page_texts(&state, &view);
    assert!(texts.iter().any(|t| t == "In Faraday"), "{texts:?}");
    assert!(!texts.iter().any(|t| t == "This session"), "{texts:?}");
    for msg in [
        Msg::Press(Press::StickVisit(P::RenameGo)),
        Msg::Key(Key::Enter),
    ] {
        let fx = send(&mut state, &view, msg);
        assert!(refused(&fx) && fx.asks.is_empty());
    }
    let _ = send(&mut state, &view, Msg::StickVisit(V::Press(P::Cancel)));
    // Only the file's menu up: Enter renames nothing and says nothing.
    let _ = send(&mut state, &view, Msg::StickVisit(menu("b.txt")));
    assert!(Files::refuses(&state, &Msg::Key(Key::Enter), &view.ctx().view).is_none());
    for press in [P::Rename, P::Details] {
        let _ = send(&mut state, &view, Msg::StickVisit(menu("b.txt")));
        let msg = Msg::Press(Press::StickVisit(press));
        assert!(matches!(
            Files::refuses(&state, &msg, &view.ctx().view),
            Some(crate::Refusal::BeingImported)
        ));
        let fx = send(&mut state, &view, msg);
        assert!(refused(&fx) && fx.asks.is_empty());
    }
}

/// Invariant: at the boot import's passphrase step the vault's sheet is drawn over Files with Unlock and Cancel, In Faraday's tab reads "In Faraday", and the keys typed on Files go into its field: the drawn Unlock asks the vault area with what was typed.
/// Regression: the passphrase step was drawn nowhere and a key typed on Files went to the stick visit, so a vault the import brought could not be unlocked by the person.
/// Owner: app
#[test]
fn at_the_boot_imports_passphrase_step_its_sheet_takes_the_keys_typed_on_files() {
    use faraday_kernel::FactsChanged;
    use faraday_kernel::session::Arrival;
    let (mut state, view, last) =
        imported_bytes(&[("a.kdbx", 400)], &["a.kdbx"], |_| vault_bytes());
    let id = inbox(&view)[0];
    let _ = answer_puts(
        &mut state,
        &view,
        last,
        &[("a.kdbx", Arrival::Listed, "a.kdbx", id)],
    );
    let pulled = TestView::device().with_selftest_passed();
    let mut fx = seen(Files::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Sticks),
        &pulled.ctx(),
    ));
    let mut thens = std::mem::take(&mut fx.thens);
    while let Some(msg) = thens.pop() {
        let _ = send(&mut state, &pulled, msg);
    }
    let drawn = over_presses(&state, &pulled);
    let submit = Press::BootImport(faraday_boot_import::Press::Submit);
    assert!(drawn.contains(&submit));
    assert!(drawn.contains(&Press::BootImport(faraday_boot_import::Press::Cancel)));
    let texts = page_texts(&state, &pulled);
    assert!(!texts.iter().any(|t| t == "This session"), "{texts:?}");
    for c in "pass".chars() {
        let _ = pumped(
            &mut state,
            &pulled,
            Msg::BootImport(faraday_boot_import::Msg::Key(hardware(Key::Char(c)))),
        );
    }
    let fx = pumped(&mut state, &pulled, Msg::Press(submit));
    let typed: Vec<&str> = fx
        .outs
        .iter()
        .filter_map(|o| match o {
            Out::Unlock(_, _, unlock) => Some(unlock.passphrase.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(typed, ["pass"]);
}

/// A press of the stick's card, which names its stick.
type OnStick = fn(faraday_port::storage::StickId) -> faraday_stick_visit::Press;

/// A stick "a" holding `seed.txt` came in; the person ticked that file alone and pressed `press`
/// on the stick's card, drawn; the read and the Inbox's put are answered, the file kept as `id`.
/// Then the stick is pulled with the self-test passed: the effects of the pull, in the order the
/// runtime takes them, and the view after it.
fn copied_then_pulled(press: OnStick) -> (State, TestView, Fx) {
    copied_then_pulled_in(start(&TestView::device()), press)
}

/// [`copied_then_pulled`] in an area that already stands as `state`.
fn copied_then_pulled_in(mut state: State, press: OnStick) -> (State, TestView, Fx) {
    use faraday_kernel::session::{Arrival, Arrived};
    use faraday_port::Answer;
    use faraday_port::storage::StorageAnswer;
    use faraday_stick_visit::Press as P;
    let view = TestView::device()
        .with_sticks(vec![a_stick("a", false, &[("seed.txt", 20)])])
        .with_inbox_file("seed.txt", FileKind::Words);
    let pulled = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("seed.txt", FileKind::Words);
    let id = inbox(&view)[0];
    assert_eq!(inbox(&pulled), [id]);
    sticks_changed(&mut state, &view);
    let _ = send(
        &mut state,
        &view,
        Msg::Press(Press::StickVisit(P::InAll(stick_id("a")))),
    );
    assert!(
        !visit_presses(&state, &view).contains(&P::CopyLoad(stick_id("a"))),
        "nothing ticked: Import and load takes no press"
    );
    let _ = send(
        &mut state,
        &view,
        Msg::Press(Press::StickVisit(P::In(
            stick_id("a"),
            faraday_text::Text::of("seed.txt"),
        ))),
    );
    let press = press(stick_id("a"));
    assert!(visit_presses(&state, &view).contains(&press));
    let mut fx = send(&mut state, &view, Msg::Press(Press::StickVisit(press)));
    assert_eq!(fx.asks.len(), 1);
    let (_, reply) = faraday_app_test::asked(fx.asks.remove(0));
    let bytes = faraday_port::bytes::Bytes::new(WORDS.as_bytes().to_vec());
    let read = reply(Answer::Storage(StorageAnswer::Read(Ok(bytes)))).0;
    let mut fx = pumped(&mut state, &view, read);
    let (_, reply) = changed(fx.changes.remove(0));
    let kept = Done::Session(session::Done::PutInbox(Ok(Arrived {
        file: id,
        name: faraday_text::Text::of("seed.txt"),
        how: Arrival::Listed,
    })));
    let _ = pumped(&mut state, &view, reply(kept).0);
    let fx = pull(&mut state, &pulled);
    (state, pulled, fx)
}

/// The stick is pulled, the session as `pulled` holds it: the effects of the pull, in the order
/// the runtime takes them.
fn pull(state: &mut State, pulled: &TestView) -> Fx {
    use faraday_kernel::FactsChanged;
    let mut fx = seen(Files::notice(
        state,
        &Notice::Facts(FactsChanged::Sticks),
        &pulled.ctx(),
    ));
    let mut queue: std::collections::VecDeque<Msg> = std::mem::take(&mut fx.thens).into();
    while let Some(msg) = queue.pop_front() {
        let mut then = send(state, pulled, msg);
        queue.extend(std::mem::take(&mut then.thens));
        fx.changes.append(&mut then.changes);
        fx.notes.append(&mut then.notes);
        fx.outs.append(&mut then.outs);
    }
    fx
}

/// The pull's effects `fx` ask the file read and its key added; both answered, "Stick removed · 1
/// key loaded" is said.
fn loads_one_key(state: &mut State, pulled: &TestView, mut fx: Fx) {
    let (asked, reply) = changed(fx.changes.remove(0));
    assert!(matches!(
        asked,
        AnyChange::Session(session::Change::ReadFile(_))
    ));
    let bytes = faraday_port::bytes::Bytes::new(WORDS.as_bytes().to_vec());
    let mut fx = pumped(
        state,
        pulled,
        reply(Done::Session(session::Done::ReadFile(Ok(bytes)))).0,
    );
    let (asked, reply) = changed(fx.changes.remove(0));
    assert!(matches!(
        asked,
        AnyChange::Session(session::Change::AddKey(_))
    ));
    let fx = pumped(
        state,
        pulled,
        reply(Done::Session(session::Done::AddKey(Ok(
            faraday_kernel::KeyId::minted(1),
        ))))
        .0,
    );
    assert_eq!(said(pulled, &fx), ["Stick removed · 1 key loaded"]);
}

/// Invariant: Import and load, drawn on the stick's card once a file is ticked, brings the ticked key file into the Inbox and loads its key as the stick is pulled, "Stick removed · 1 key loaded" said once it is in; the plain Import brings it in and loads nothing at the pull.
/// Regression: Import and load was drawn dimmed with no press, so a key file on a stick could not be loaded from the visit as `main`'s `VisitCopyAndLoad` loaded it.
/// Owner: app
#[test]
fn import_and_load_loads_the_key_it_brought_when_the_stick_is_pulled() {
    let (mut state, pulled, fx) = copied_then_pulled(faraday_stick_visit::Press::CopyLoad);
    assert!(fx.outs.iter().any(|o| matches!(o, Out::Pulled)));
    assert!(
        said(&pulled, &fx).is_empty(),
        "nothing is said while the key loads"
    );
    loads_one_key(&mut state, &pulled, fx);
    // The plain Import loads nothing at the pull.
    let (_, pulled, fx) = copied_then_pulled(faraday_stick_visit::Press::Copy);
    assert!(fx.changes.is_empty());
    assert_eq!(said(&pulled, &fx), ["Stick removed"]);
}

/// The stick "a" holding `seed.txt` has come in; with `already` the Inbox held `Seed.txt`
/// already, the same file under another case of the name. The visit as it stands, and the view.
fn seed_stick_arrived(already: bool) -> (State, TestView) {
    let mut arrival =
        TestView::device().with_sticks(vec![a_stick("a", false, &[("seed.txt", 20)])]);
    if already {
        arrival = arrival
            .with_inbox_file("Seed.txt", FileKind::Words)
            .with_secret_file("Seed.txt");
    }
    let mut state = start(&TestView::device());
    sticks_changed(&mut state, &arrival);
    (state, arrival)
}

/// A stick "a" holding `seed.txt`, a words file the session holds as a secret once it is in, came
/// in; with `already` the Inbox held `Seed.txt` already, the same bytes under another case of the
/// name, and the Inbox answers the put `Already` with that file. Import and load is pressed,
/// drawn, on the visit's default tick or, with `own`, on the person's own tick; the read and the
/// put are answered and the stick is pulled with the self-test passed (the session still holding
/// the file: a removal asked is not answered). The effects of the pull, and the view after it.
fn secret_loaded_or_not(already: bool, own: bool) -> (State, TestView, Fx) {
    use faraday_kernel::session::{Arrival, Arrived};
    use faraday_port::Answer;
    use faraday_port::storage::StorageAnswer;
    use faraday_stick_visit::Press as P;
    let stick = || vec![a_stick("a", false, &[("seed.txt", 20)])];
    let kept = if already { "Seed.txt" } else { "seed.txt" };
    let (mut state, arrival) = seed_stick_arrived(already);
    let held = TestView::device()
        .with_sticks(stick())
        .with_inbox_file(kept, FileKind::Words)
        .with_secret_file(kept);
    let pulled = TestView::device()
        .with_selftest_passed()
        .with_inbox_file(kept, FileKind::Words)
        .with_secret_file(kept);
    let id = inbox(&held)[0];
    assert_eq!(inbox(&pulled), [id]);
    if own {
        // The visit ticks a new file by itself (the person clears it first); a case twin of a
        // held file it leaves unticked.
        assert_eq!(
            visit_presses(&state, &arrival).contains(&P::InAll(stick_id("a"))),
            !already,
            "In all is drawn for a ticked file"
        );
        if !already {
            let _ = send(
                &mut state,
                &arrival,
                Msg::Press(Press::StickVisit(P::InAll(stick_id("a")))),
            );
        }
        assert!(
            visit_presses(&state, &arrival)
                .contains(&P::In(stick_id("a"), faraday_text::Text::of("seed.txt"))),
            "the file's tick is drawn"
        );
        let _ = send(
            &mut state,
            &arrival,
            Msg::Press(Press::StickVisit(P::In(
                stick_id("a"),
                faraday_text::Text::of("seed.txt"),
            ))),
        );
    }
    assert!(
        visit_presses(&state, &arrival).contains(&P::CopyLoad(stick_id("a"))),
        "the file is ticked and Import and load drawn"
    );
    let mut fx = send(
        &mut state,
        &arrival,
        Msg::Press(Press::StickVisit(P::CopyLoad(stick_id("a")))),
    );
    assert_eq!(fx.asks.len(), 1);
    let (_, reply) = faraday_app_test::asked(fx.asks.remove(0));
    let bytes = faraday_port::bytes::Bytes::new(WORDS.as_bytes().to_vec());
    let read = reply(Answer::Storage(StorageAnswer::Read(Ok(bytes)))).0;
    let mut fx = pumped(&mut state, &arrival, read);
    let (_, reply) = changed(fx.changes.remove(0));
    let answer = Done::Session(session::Done::PutInbox(Ok(Arrived {
        file: id,
        name: faraday_text::Text::of(kept),
        how: if already {
            Arrival::Already
        } else {
            Arrival::Listed
        },
    })));
    let _ = pumped(&mut state, &held, reply(answer).0);
    let fx = pull(&mut state, &pulled);
    (state, pulled, fx)
}

/// Invariant: Import and load on the visit's own default tick loads no secret at the pull, a new file, and says "Stick removed"; a file the Inbox holds already under another case of the name (FAT's one name) is not ticked by the visit at all; on the person's own tick the same file's key loads, either way.
/// Regression: A file the Inbox answered as held already went onto the list loaded at the pull whoever ticked it, so a seed file loaded its key on the visit's default tick; the visit compared the names by their letters' case, so the case twin of a held file was ticked to come in again.
/// Owner: app
#[test]
fn import_and_load_loads_a_secret_only_on_the_persons_own_tick() {
    use faraday_stick_visit::Press as P;
    let (twin, arrival) = seed_stick_arrived(true);
    let drawn = visit_presses(&twin, &arrival);
    assert!(
        drawn.contains(&P::In(stick_id("a"), faraday_text::Text::of("seed.txt")))
            && !drawn.contains(&P::CopyLoad(stick_id("a"))),
        "the case twin of a held file is listed and not ticked"
    );
    let (_, pulled, fx) = secret_loaded_or_not(false, false);
    assert!(fx.outs.iter().any(|o| matches!(o, Out::Pulled)));
    assert_eq!(said(&pulled, &fx), ["Stick removed"]);
    let asked: Vec<AnyChange> = fx.changes.into_iter().map(|c| changed(c).0).collect();
    assert!(
        !asked.iter().any(|c| matches!(
            c,
            AnyChange::Session(session::Change::ReadFile(_) | session::Change::AddKey(_))
        )),
        "nothing is read or loaded"
    );
    for already in [false, true] {
        let (mut state, pulled, fx) = secret_loaded_or_not(already, true);
        loads_one_key(&mut state, &pulled, fx);
    }
}

/// Invariant: A seed file the import left on the stick and that Delete files then deleted is no longer named in the stick visit's notice of secret files; another stick's file of that name leaves it.
/// Regression: zeroing's `Deleted` reached the import's list and the visit's ticks only, so the notice went on naming a file no longer on the stick.
/// Owner: app
#[test]
fn a_seed_file_deleted_from_the_stick_leaves_the_visits_notice() {
    use faraday_port::storage::StickId;
    use faraday_present::Present as _;
    let (mut state, view, _) = imported(&[("words.txt", 20)], &[], |_| WORDS);
    let notices = |state: &State| -> usize {
        view.showing(|v, s| {
            faraday_stick_visit::StickVisit::present(&state.stick_visit, v, s)
                .notices()
                .len()
        })
    };
    assert_eq!(notices(&state), 1);
    let name = faraday_text::Text::of("words.txt");
    let deleted = |stick: &str, name: faraday_text::Text| Msg::ZeroingDeleted {
        stick: StickId(faraday_text::Text::of(stick)),
        label: faraday_text::Text::of(stick),
        serial: None,
        name,
    };
    let other = deleted("a", name.clone());
    let _ = pumped(&mut state, &view, other);
    assert_eq!(notices(&state), 1, "a file of another stick");
    let boot = deleted("boot", name);
    let _ = pumped(&mut state, &view, boot);
    assert_eq!(notices(&state), 0);
}

/// A stick file's read answered with `bytes` and the Inbox's put answered as kept under `id`, the
/// put's answer taken with `held` (what the Inbox then holds): the changes the answer asked.
fn copy_answered(
    state: &mut State,
    ask_view: &TestView,
    held: &TestView,
    fx: Fx,
    id: FileId,
) -> Fx {
    use faraday_kernel::session::{Arrival, Arrived};
    use faraday_port::Answer;
    use faraday_port::storage::StorageAnswer;
    let mut asks = fx.asks;
    assert_eq!(asks.len(), 1);
    let (_, reply) = faraday_app_test::asked(asks.remove(0));
    let bytes = faraday_port::bytes::Bytes::new(b"SQLite format 3\0".to_vec());
    let read = reply(Answer::Storage(StorageAnswer::Read(Ok(bytes)))).0;
    let mut fx = pumped(state, ask_view, read);
    let (_, reply) = changed(fx.changes.remove(0));
    let kept = Done::Session(session::Done::PutInbox(Ok(Arrived {
        file: id,
        name: faraday_text::Text::of("wallet.dat"),
        how: Arrival::Listed,
    })));
    pumped(state, held, reply(kept).0)
}

/// Invariant: A Core wallet file on a stick, which reads as a secret, is not kept by an Import of the visit's own default tick, and is kept by an Import after the person ticks it themselves; the Inbox file's menu then offers Read a Core wallet, drawn.
/// Regression: A Core wallet file could not reach Files from a stick by drawn presses, so Read a Core wallet could not be driven end to end on the device.
/// Owner: app
#[test]
fn a_core_wallet_file_comes_in_from_a_stick_on_the_persons_own_tick() {
    use faraday_stick_visit::Press as P;
    let stick = || vec![a_stick("a", false, &[("wallet.dat", 4096)])];
    let bare = TestView::device().with_sticks(stick());
    let held = TestView::device()
        .with_sticks(stick())
        .with_inbox_file("wallet.dat", FileKind::CoreWallet)
        .with_secret_file("wallet.dat");
    let id = inbox(&held)[0];
    let mut state = start(&TestView::device());
    sticks_changed(&mut state, &bare);
    // Ticked by the visit alone: read, put, and taken out again.
    assert!(visit_presses(&state, &bare).contains(&P::Copy(stick_id("a"))));
    let fx = send(
        &mut state,
        &bare,
        Msg::Press(Press::StickVisit(P::Copy(stick_id("a")))),
    );
    let fx = copy_answered(&mut state, &bare, &held, fx, id);
    let removed = fx.changes.into_iter().any(|c| {
        matches!(
            changed(c).0,
            AnyChange::Session(session::Change::RemoveFile(_))
        )
    });
    assert!(removed, "a secret the person did not tick is not kept");
    // Ticked by the person: kept.
    let _ = send(
        &mut state,
        &held,
        Msg::Press(Press::StickVisit(P::In(
            stick_id("a"),
            faraday_text::Text::of("wallet.dat"),
        ))),
    );
    let fx = send(
        &mut state,
        &held,
        Msg::Press(Press::StickVisit(P::Copy(stick_id("a")))),
    );
    let fx = copy_answered(&mut state, &held, &held, fx, id);
    assert!(fx.changes.is_empty(), "nothing is taken out");
    let _ = send(
        &mut state,
        &held,
        Msg::Press(Press::Files(FilesPress::Menu(id))),
    );
    let offer = Press::Files(FilesPress::Offer(Offer::ReadWallet(id)));
    assert!(over_presses(&state, &held).contains(&offer));
}

/// Invariant: A file the boot import brought that the Inbox held already (the same file under its name) is not counted as one that came in: the toast counts only the new file.
/// Regression: Every file the session answered was counted, so a file already in Files was said to have come in again.
/// Owner: app
#[test]
fn a_file_already_in_files_is_not_counted_as_come_in() {
    use faraday_kernel::Line;
    use faraday_kernel::session::Arrival;
    let (mut state, view, last) = imported(
        &[("a.txt", 3), ("b.txt", 3)],
        &["a.txt", "b.txt"],
        |_| "abc",
    );
    let ids = inbox(&view);
    let after = answer_puts(
        &mut state,
        &view,
        last,
        &[
            ("a.txt", Arrival::Already, "a.txt", ids[0]),
            ("b.txt", Arrival::Listed, "b.txt", ids[1]),
        ],
    );
    let said: Vec<_> = after.iter().flat_map(|f| &f.notes).collect();
    assert_eq!(said.len(), 1);
    let Line::Filled(said) = view.showing(|_, s| said[0].words(s)) else {
        panic!("the toast is not a filled line");
    };
    assert_eq!(said.as_str(), "Imported 0 wallets · 0 keys · 1 file");
}

/// A key of the computer's keyboard, as the field's route brings it.
fn hardware(key: Key) -> faraday_port::event::Typed {
    faraday_port::event::Typed {
        key,
        by: faraday_port::event::KeyBy::Hardware,
    }
}
