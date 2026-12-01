//! The boot import's rules: what is listed and what is not, when Import is refused, what it
//! reads, which answer it takes, what follows the stick, a vault waiting for its passphrase, a
//! code asking before it loads, and a lock leaving nothing.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{AtLock, Carried, Effects, FactsChanged, Feature, Notice};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_port::storage::{Codes, StickId, StickInfo, StickMake, StorageAnswer, StorageAsk};
use faraday_port::{Answer, Ask, Failure, Text};

use crate::state::Staged;
use crate::{BootImport, Msg, Out, Press, Refusal, State};

const SETTINGS: &str = "faraday-settings.txt";
/// SeedSigner's worked example of a 12-word SeedQR: its digits (docs/seed_qr/README.md).
const SEEDQR_DIGITS: &str = "073318950739065415961602009907670428187212261116";
const SEEDQR_WORDS: &str = "forum undo fragile fade shy sign arrest garment culture tube off merit";

fn stick(id: &str, boot: bool, files: &[(&str, u64)], vaults: &[&str]) -> StickInfo {
    StickInfo {
        id: StickId(Text::of(id)),
        label: Text::of("BOOT"),
        boot,
        serial: None,
        files: files.iter().map(|(n, s)| (Text::of(n), *s)).collect(),
        vaults: vaults.iter().map(|v| Text::of(v)).collect(),
        make: StickMake::default(),
    }
}

fn boot(files: &[(&str, u64)]) -> StickInfo {
    stick("sdb1", true, files, &[])
}

const FILES: &[(&str, u64)] = &[
    (SETTINGS, 120),
    ("notes.txt", 40),
    ("spend.psbt", 900),
    ("seed.png", 2000),
    ("old.kdbx", 5000),
];

fn with(stick: StickInfo) -> TestView {
    TestView::device().with_sticks(vec![stick])
}

fn started(view: &TestView) -> (State, Effects<Msg, Out>) {
    BootImport::start(&mut Carried::empty(), &view.ctx())
}

fn press(state: &mut State, view: &TestView, p: Press) -> faraday_app_test::Seen<Msg, Out> {
    seen(faraday_kernel::route::<BootImport>(
        state,
        Msg::Press(p),
        &view.ctx(),
    ))
}

fn names(state: &State) -> Vec<String> {
    state
        .import
        .as_ref()
        .map(|i| i.files.iter().map(|f| f.name.to_string()).collect())
        .unwrap_or_default()
}

fn id_of(state: &State, name: &str) -> u32 {
    let import = state.import.as_ref().expect("an import");
    import
        .files
        .iter()
        .find(|f| f.name == name)
        .expect("the file is listed")
        .id
}

/// What the reads Import asked for are, each with its reply.
fn requests(
    asks: Vec<faraday_kernel::AskFor<Msg>>,
) -> Vec<(String, bool, faraday_kernel::Reply<Msg>)> {
    asks.into_iter()
        .map(|a| {
            let (ask, reply) = faraday_app_test::asked(a);
            match ask {
                Ask::Storage(StorageAsk::Read { name, .. }) => (name.to_string(), false, reply),
                Ask::Storage(StorageAsk::ReadCodes { name, .. }) => (name.to_string(), true, reply),
                _ => panic!("Import asks only for reads"),
            }
        })
        .collect()
}

fn read_ok(bytes: &[u8]) -> Answer {
    Answer::Storage(StorageAnswer::Read(Ok(Bytes::new(bytes.to_vec()))))
}

fn codes_ok(codes: &[&[u8]]) -> Answer {
    Answer::Storage(StorageAnswer::Codes(Ok(Codes {
        picture: Bytes::new(vec![1, 2, 3]),
        codes: codes.iter().map(|c| Bytes::new(c.to_vec())).collect(),
    })))
}

fn deliver(state: &mut State, view: &TestView, msg: Msg) -> faraday_app_test::Seen<Msg, Out> {
    seen(BootImport::update(state, msg, &view.ctx()))
}

/// Presses Import and answers every read from `bytes_of` (a picture's codes from `codes`).
fn import_all(
    state: &mut State,
    view: &TestView,
    bytes_of: impl Fn(&str) -> Vec<u8>,
    codes: &[&[u8]],
) -> Vec<faraday_app_test::Seen<Msg, Out>> {
    let s = press(state, view, Press::Go);
    let mut outcomes = Vec::new();
    for (name, picture, reply) in requests(s.asks) {
        let answer = if picture {
            codes_ok(codes)
        } else {
            read_ok(&bytes_of(&name))
        };
        let (msg, _) = reply(answer);
        outcomes.push(deliver(state, view, msg));
    }
    outcomes
}

fn brought(outcomes: &mut [faraday_app_test::Seen<Msg, Out>]) -> Option<crate::Brought> {
    outcomes.iter_mut().find_map(|o| {
        let at = o
            .outs
            .iter()
            .position(|out| matches!(out, Out::Brought(_)))?;
        match o.outs.remove(at) {
            Out::Brought(b) => Some(b),
            _ => None,
        }
    })
}

/// Invariant: At the first look at the boot stick the import lists every file but the settings file by name and size, ticked, and asks the stick for none of them.
/// Regression: The settings file was listed with the stick's files, or a read was asked before Import was pressed, so a file was read on a look.
/// Owner: app
#[test]
fn the_first_look_lists_the_files_but_not_the_settings_file_and_reads_nothing() {
    let view = with(boot(FILES));
    let (state, fx) = started(&view);
    let fx = seen(fx);
    assert!(matches!(fx.outs.as_slice(), [Out::Listed]));
    assert!(fx.asks.is_empty());
    assert_eq!(
        names(&state),
        ["notes.txt", "spend.psbt", "seed.png", "old.kdbx"]
    );
    let import = state.import.as_ref().expect("an import");
    assert!(
        import
            .files
            .iter()
            .all(|f| f.state == Staged::Listed && import.ticked(f))
    );
    assert!(import.skip.is_empty());
}

/// Invariant: A stick that is not the boot stick, a boot stick with nothing but the settings file, and a process that is not clean are not listed.
/// Regression: A visit to another stick, an empty boot stick or an unclean start put up the import's list.
/// Owner: app
#[test]
fn only_a_clean_first_look_at_a_boot_stick_with_files_lists() {
    let other = with(stick("sdc1", false, FILES, &[]));
    assert!(!started(&other).0.open());
    let empty = with(boot(&[(SETTINGS, 120)]));
    assert!(!started(&empty).0.open());
    let unclean = with(boot(FILES)).with_unclean();
    assert!(!started(&unclean).0.open());
}

/// Invariant: A file of a kind Faraday does not read is listed and cannot be ticked, and Import takes only an enabled ticked file.
/// Regression: A tick landed on a not-read file, so Import asked for a file it cannot read.
/// Owner: app
#[test]
fn a_file_of_a_kind_faraday_does_not_read_is_not_ticked() {
    let view = with(boot(FILES));
    let mut state = started(&view).0;
    let id = id_of(&state, "notes.txt");
    if let Some(import) = state.import.as_mut() {
        let at = import.place(id).expect("listed");
        import.files[at].state = Staged::NotRead;
    }
    let s = press(&mut state, &view, Press::Tick(id));
    assert!(s.notes.len() == 1, "a tick on it is refused with a note");
    let import = state.import.as_ref().expect("an import");
    assert!(import.skip.is_empty());
    // Import with only that file ticked has nothing to read.
    let others: Vec<u32> = ["spend.psbt", "seed.png", "old.kdbx"]
        .iter()
        .map(|n| id_of(&state, n))
        .collect();
    for id in others {
        let _ = press(&mut state, &view, Press::Tick(id));
    }
    let s = press(&mut state, &view, Press::Go);
    assert!(s.asks.is_empty(), "no read is asked");
    assert!(!state.import.as_ref().is_some_and(|i| i.asked));
}

/// Invariant: Import is refused unless the stick is in, the process is clean, Import was not pressed, the listing is still the stick's and some enabled file is ticked.
/// Regression: Import ran with the stick out, after a secret was held, twice, over a stick that had changed, or with nothing ticked.
/// Owner: app
#[test]
fn import_is_refused_unless_every_condition_holds() {
    use faraday_kernel::Feature as _;
    let view = with(boot(FILES));
    let state = started(&view).0;
    let go = Msg::Press(Press::Go);
    let refuses = |s: &State, v: &TestView| BootImport::refuses(s, &go, &v.ctx().view);
    assert!(refuses(&state, &view).is_none());
    // The stick is out.
    let out = TestView::device();
    assert!(matches!(refuses(&state, &out), Some(Refusal::StickOut(_))));
    // A secret was held or typed since the start.
    let unclean = with(boot(FILES)).with_unclean();
    assert!(matches!(refuses(&state, &unclean), Some(Refusal::NotClean)));
    // The stick holds other files than the ones listed.
    let changed = with(boot(&[("other.txt", 1)]));
    assert!(matches!(refuses(&state, &changed), Some(Refusal::Listing)));
    // Nothing is ticked.
    let mut none = started(&view).0;
    let _ = press(&mut none, &view, Press::All);
    assert!(matches!(
        refuses(&none, &view),
        Some(Refusal::NothingTicked)
    ));
    // Already pressed.
    let mut again = started(&view).0;
    let _ = press(&mut again, &view, Press::Go);
    assert!(matches!(refuses(&again, &view), Some(Refusal::Asked)));
}

/// Invariant: Import reads the ticked files and those alone, a picture through its codes and every other file whole.
/// Regression: Import read a file the person had unticked, or asked for a picture's bytes in place of its codes.
/// Owner: app
#[test]
fn import_reads_only_the_ticked_files() {
    let view = with(boot(FILES));
    let mut state = started(&view).0;
    let notes = id_of(&state, "notes.txt");
    let _ = press(&mut state, &view, Press::Tick(notes));
    let s = press(&mut state, &view, Press::Go);
    let mut asked: Vec<(String, bool)> = requests(s.asks)
        .into_iter()
        .map(|(n, picture, _)| (n, picture))
        .collect();
    asked.sort();
    assert_eq!(
        asked,
        [
            ("old.kdbx".to_owned(), false),
            ("seed.png".to_owned(), true),
            ("spend.psbt".to_owned(), false)
        ]
    );
}

/// Invariant: An answer is taken only for the file and the pressing of Import that asked: one of an earlier pressing, one for a file not waited for, and a second for the same file change nothing.
/// Regression: A late or repeated answer was taken as the answer of the read now waiting, so a file was held twice or under the wrong state.
/// Owner: app
#[test]
fn an_answer_for_another_ask_is_dropped() {
    let view = with(boot(&[("notes.txt", 4), ("b.txt", 4)]));
    let mut state = started(&view).0;
    let s = press(&mut state, &view, Press::Go);
    let mut reads = requests(s.asks);
    let (_, _, reply) = reads.remove(0);
    let (msg, _) = reply(read_ok(b"abcd"));
    let Msg::Read(reading, answer) = msg else {
        panic!("a read's answer");
    };
    // Another pressing's answer.
    let mut other = reading.clone();
    other.round += 1;
    let _ = deliver(&mut state, &view, Msg::Read(other, answer));
    assert_eq!(state.import.as_ref().expect("an import").items.len(), 0);
    // The answer of this pressing is taken once.
    let again = || Msg::Read(reading.clone(), Ok(Bytes::new(b"abcd".to_vec())));
    let _ = deliver(&mut state, &view, again());
    assert_eq!(state.import.as_ref().expect("an import").items.len(), 1);
    let _ = deliver(&mut state, &view, again());
    assert_eq!(state.import.as_ref().expect("an import").items.len(), 1);
}

/// Invariant: Once every file Import asked for is answered its files are handed on whole, with a file that failed counted not read, and nothing is held after.
/// Regression: The files stayed in the import's state after they were handed on, or a failed read stopped the rest from coming in.
/// Owner: app
#[test]
fn what_is_read_is_handed_on_and_not_kept() {
    let view = with(boot(&[("notes.txt", 4), ("b.txt", 4)]));
    let mut state = started(&view).0;
    let s = press(&mut state, &view, Press::Go);
    let mut outcomes = Vec::new();
    for (i, (_, _, reply)) in requests(s.asks).into_iter().enumerate() {
        let answer = if i == 0 {
            read_ok(b"seed words")
        } else {
            Answer::Storage(StorageAnswer::Read(Err(Failure::Gone)))
        };
        let (msg, _) = reply(answer);
        outcomes.push(deliver(&mut state, &view, msg));
    }
    let brought = brought(&mut outcomes).expect("the files are handed on");
    assert_eq!(brought.files.len(), 1);
    assert_eq!(brought.files[0].bytes.expose(), b"seed words");
    assert_eq!(brought.not_read, 1);
    assert!(
        brought.keys_wait,
        "the stick is still in: keys wait for the pull"
    );
    assert!(!state.open(), "no vault waits, so nothing is left");
    assert!(!state.holds().typed);
}

/// Invariant: A stick pulled while Import reads fails the files not answered, goes on with what was read, and the file menu no longer holds a file for the import.
/// Regression: A read that would never be answered kept the import waiting, and its file stayed undeletable.
/// Owner: app
#[test]
fn a_stick_pulled_during_the_reads_fails_them() {
    let view = with(boot(&[("notes.txt", 4), ("b.txt", 4)]));
    let mut state = started(&view).0;
    let s = press(&mut state, &view, Press::Go);
    let mut reads = requests(s.asks);
    let (_, _, first) = reads.remove(0);
    let (msg, _) = first(read_ok(b"abcd"));
    let _ = deliver(&mut state, &view, msg);
    let id = StickId(Text::of("sdb1"));
    assert!(
        state.reads(&id, Some("B.TXT")),
        "FAT names match whatever their case"
    );
    assert!(!state.reads(&StickId(Text::of("sdc1")), Some("b.txt")));
    let gone = TestView::device();
    let s = seen(BootImport::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Sticks),
        &gone.ctx(),
    ));
    assert!(!state.reads(&id, None));
    assert!(
        s.outs.iter().any(|o| matches!(o, Out::Brought(_))),
        "what was read is handed on"
    );
}

/// Invariant: The list follows the stick that stays in (a file gone leaves it, a new one does not join), comes back with the stick that returns with its listing, and ends with any other.
/// Regression: A new file on the stick joined the list unseen, or a stick back with other files kept a list that no longer matched it.
/// Owner: app
#[test]
fn the_list_follows_only_the_listing_it_knows() {
    let view = with(boot(FILES));
    let mut state = started(&view).0;
    let notice = |state: &mut State, v: &TestView| {
        seen(BootImport::notice(
            state,
            &Notice::Facts(FactsChanged::Sticks),
            &v.ctx(),
        ))
    };
    // A file deleted leaves, one written does not join.
    let now: Vec<(&str, u64)> = FILES
        .iter()
        .copied()
        .filter(|(n, _)| *n != "notes.txt")
        .chain([("new.txt", 3)])
        .collect();
    let _ = notice(&mut state, &with(boot(&now)));
    assert_eq!(names(&state), ["spend.psbt", "seed.png", "old.kdbx"]);
    // The stick pulled keeps the list; back with the same listing it is up again.
    let _ = notice(&mut state, &TestView::device());
    assert!(state.open());
    let fx = notice(&mut state, &with(boot(&now)));
    assert!(state.open());
    assert!(fx.outs.iter().any(|o| matches!(o, Out::Listed)));
    // Pulled again and back with other files, the import ends.
    let _ = notice(&mut state, &TestView::device());
    let fx = notice(&mut state, &with(boot(&[("else.txt", 9)])));
    assert!(!state.open());
    assert!(fx.outs.iter().any(|o| matches!(o, Out::Ended)));
}

/// Invariant: A picture's seed as digits comes in as its words under the picture's name, and a code of 16 or 32 bytes of text that reads as a seed too waits for the person to say Load or Leave and loads nothing on Leave.
/// Regression: A text that was only text was loaded as a key without asking, or Leave still brought its words in.
/// Owner: app
#[test]
fn a_code_that_reads_as_a_seed_or_as_text_asks_before_it_loads() {
    let view = with(boot(&[("seed.png", 2000)]));
    let text: &[u8] = b"abcdefghijklmnop";
    assert!(
        faraday_intake::seedqr_words(text).is_some(),
        "the sixteen letters read as a CompactSeedQR"
    );
    // The digits come in at once, as the words, and the text waits.
    let mut state = started(&view).0;
    let mut outcomes = import_all(
        &mut state,
        &view,
        |_| Vec::new(),
        &[SEEDQR_DIGITS.as_bytes(), text],
    );
    assert!(
        brought(&mut outcomes).is_none(),
        "the text waits for its answer"
    );
    assert_eq!(state.asks.len(), 1);
    let s = press(&mut state, &view, Press::Leave);
    let mut outs = vec![s];
    let handed = brought(&mut outs).expect("the answer ends the wait");
    assert_eq!(handed.files.len(), 1);
    assert_eq!(handed.files[0].name, "seed-words.txt");
    assert_eq!(handed.files[0].bytes.expose(), SEEDQR_WORDS.as_bytes());
    assert!(handed.files[0].words);
    // Load brings the text's words in as well, under a name no item has.
    let mut state = started(&view).0;
    let mut outcomes = import_all(&mut state, &view, |_| Vec::new(), &[text]);
    assert!(brought(&mut outcomes).is_none());
    let mut outs = vec![press(&mut state, &view, Press::Load)];
    let handed = brought(&mut outs).expect("the answer ends the wait");
    assert_eq!(handed.files.len(), 1);
    assert!(handed.files[0].words);
}

/// Invariant: A vault Import brought waits for its passphrase: Unlock is refused while a stick is in, hands the typed passphrase on once it is pulled, Cancel leaves it locked, and the import ends after the last.
/// Regression: Unlock ran with the stick in, or a vault stayed offered after it was unlocked or cancelled.
/// Owner: app
#[test]
fn a_vault_waits_for_its_passphrase_until_the_stick_is_pulled() {
    use faraday_kernel::Feature as _;
    let view = with(stick(
        "sdb1",
        true,
        &[("a.kdbx", 5000), ("b.kdbx", 6000)],
        &["a.kdbx", "b.kdbx"],
    ));
    let mut state = started(&view).0;
    let mut outcomes = import_all(&mut state, &view, |_| b"vault bytes".to_vec(), &[]);
    let handed = brought(&mut outcomes).expect("handed on");
    assert_eq!(handed.vaults.len(), 2);
    assert!(handed.files.is_empty());
    assert!(state.open(), "the vaults wait for their Unlock");
    let submit = Msg::Press(Press::Submit);
    let ready = TestView::device().with_selftest_passed();
    // A stick in the way: refused.
    let in_the_way = with(boot(FILES)).with_selftest_passed();
    assert!(matches!(
        BootImport::refuses(&state, &submit, &in_the_way.ctx().view),
        Some(Refusal::PullStick(_))
    ));
    assert!(BootImport::refuses(&state, &submit, &ready.ctx().view).is_none());
    // Typed with the stick out, handed on whole.
    for c in "pass".chars() {
        let _ = deliver(&mut state, &ready, Msg::Key(Key::Char(c)));
    }
    let s = press(&mut state, &ready, Press::Submit);
    let Some(Out::Unlock(unlock)) = s.outs.into_iter().next() else {
        panic!("the vault is handed to be unlocked");
    };
    assert_eq!(unlock.vault, "a.kdbx");
    assert_eq!(unlock.passphrase.bytes(), 4);
    assert_eq!(state.pass.bytes(), 0, "the field moved out whole");
    // Unlocked: the next is offered; Cancel on the last ends the import.
    let _ = deliver(&mut state, &ready, Msg::Unlocked(Text::of("a.kdbx")));
    assert!(state.open());
    let s = press(&mut state, &ready, Press::Cancel);
    assert!(s.outs.iter().any(|o| matches!(o, Out::Ended)));
    assert!(!state.open());
    // With no vault offered, Unlock is refused.
    assert!(matches!(
        BootImport::refuses(&state, &submit, &ready.ctx().view),
        Some(Refusal::NoVault)
    ));
}

/// Invariant: The seeds of the files brought in with the stick still in wait for the pull and load once it is pulled, never before; a lock forgets them.
/// Regression: Keys loaded with the stick in, or the names that waited for the pull were lost.
/// Owner: app
#[test]
fn the_seeds_brought_in_with_the_stick_in_load_as_it_is_pulled() {
    let view = with(boot(&[("words.txt", 20), ("spend.psbt", 9)]));
    let mut state = started(&view).0;
    let mut outcomes = import_all(&mut state, &view, |_| b"x".to_vec(), &[]);
    assert!(brought(&mut outcomes).is_some());
    let still_in = seen(BootImport::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Sticks),
        &view.ctx(),
    ));
    assert!(still_in.outs.is_empty());
    let pulled = TestView::device();
    let s = seen(BootImport::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Sticks),
        &pulled.ctx(),
    ));
    let names: Vec<Vec<Text>> = s
        .outs
        .into_iter()
        .filter_map(|o| match o {
            Out::LoadAfterPull(n) => Some(n),
            _ => None,
        })
        .collect();
    assert_eq!(
        names,
        [vec![Text::of("words.txt")]],
        "a PSBT never holds a key"
    );
    assert!(state.load_after.is_empty());
}

/// Invariant: A lock leaves nothing of the import: the list, the files read, the codes asked about and the passphrase typed are gone.
/// Regression: A lock left a file's bytes, a waiting code or a typed vault passphrase for the next person.
/// Owner: app
#[test]
fn a_lock_leaves_nothing_of_the_import() {
    let view = with(boot(&[("seed.png", 2000), ("notes.txt", 4)]));
    let mut state = started(&view).0;
    let s = press(&mut state, &view, Press::Go);
    for (_, picture, reply) in requests(s.asks) {
        let answer = if picture {
            codes_ok(&[b"abcdefghijklmnop"])
        } else {
            read_ok(b"private words")
        };
        let (msg, _) = reply(answer);
        let _ = deliver(&mut state, &view, msg);
    }
    assert!(
        state.holds().typed,
        "a read file and a waiting code are held"
    );
    let pulled = TestView::device().with_selftest_passed();
    let _ = deliver(&mut state, &pulled, Msg::Key(Key::Char('x')));
    state.at_lock();
    assert!(!state.holds().any());
    assert!(!state.open());
    assert!(state.asks.is_empty());
    assert!(state.load_after.is_empty());
}

/// What the list draws: each row's name, whether it is ticked and whether it takes a press, and the labels of the buttons.
fn drawn(state: &State, view: &TestView) -> (Vec<(String, bool, bool)>, Vec<String>) {
    use faraday_organisms::Offered;
    use faraday_organisms::content::Block;
    use faraday_present::Present;
    view.showing(|v, show| {
        let model = BootImport::present(state, v, show);
        let mut rows = Vec::new();
        let mut buttons = Vec::new();
        for block in &model.content.0 {
            match block {
                Block::Rows(list) => rows.extend(list.iter().map(|r| {
                    (
                        r.headline.as_str().to_owned(),
                        r.chosen,
                        !matches!(r.offered, Offered::No),
                    )
                })),
                Block::Buttons(items) => {
                    buttons.extend(items.iter().map(|b| b.label.as_str().to_owned()));
                }
                _ => {}
            }
        }
        (rows, buttons)
    })
}

/// Invariant: The list draws every file with its tick, a file not read without a press, and Import says it loads keys while a ticked file may hold one.
/// Regression: A not-read file was drawn with a tick that answered, or the button did not say a ticked text file may hold a key.
/// Owner: app
#[test]
fn the_list_ticks_what_is_read_and_says_when_a_key_may_load() {
    let view = with(boot(FILES));
    let mut state = started(&view).0;
    let kdbx = id_of(&state, "old.kdbx");
    if let Some(import) = state.import.as_mut() {
        let at = import.place(kdbx).expect("listed");
        import.files[at].state = Staged::NotRead;
    }
    let (rows, buttons) = drawn(&state, &view);
    assert_eq!(
        rows,
        [
            ("notes.txt".to_owned(), true, true),
            ("spend.psbt".to_owned(), true, true),
            ("seed.png".to_owned(), true, true),
            ("old.kdbx".to_owned(), false, false),
        ]
    );
    assert_eq!(buttons, ["Later", "Import and load any keys"]);
    // Only the PSBT ticked: it holds no key.
    for name in ["notes.txt", "seed.png"] {
        let id = id_of(&state, name);
        let _ = press(&mut state, &view, Press::Tick(id));
    }
    let (rows, buttons) = drawn(&state, &view);
    assert_eq!(rows.iter().filter(|r| r.1).count(), 1);
    assert_eq!(buttons, ["Later", "Import"]);
}
