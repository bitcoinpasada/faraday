//! The boot import's rules: what is listed and what is not, when Import is refused, what it
//! reads, which answer it takes, what follows the stick, a vault waiting for its passphrase, a
//! code asking before it loads, and a lock leaving nothing.

use faraday_app_test::{TestView, seen};
use faraday_kernel::session::FileKind;
use faraday_kernel::{AtLock, Carried, Effects, FactsChanged, Feature, Notice};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_port::storage::{Codes, StickId, StickInfo, StickMake, StorageAnswer, StorageAsk};
use faraday_port::{Answer, Ask, Failure, Text};

use crate::state::Staged;
use crate::{BootImport, Msg, Out, Press, Reading, Refusal, State};

const SETTINGS: &str = "faraday-settings.txt";
/// SeedSigner's worked example of a 12-word SeedQR: its digits (docs/seed_qr/README.md).
const SEEDQR_DIGITS: &str = "073318950739065415961602009907670428187212261116";
/// Twelve words of a seed (BIP-39's first test vector), as a text file holds them.
const WORDS: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
/// A master seed in hex, one line: a key a file may be a hash of too (KEY-FORMS §6.3).
const HEX_LINE: &str = "000102030405060708090a0b0c0d0e0f";
const SEEDQR_WORDS: &str = "forum undo fragile fade shy sign arrest garment culture tube off merit";

/// The bytes of a vault by its contents: KDBX's signatures, major version 4, the length of an
/// empty vault, whatever the name.
fn vault_bytes() -> Vec<u8> {
    let mut bytes = vec![0; 400];
    bytes[..8].copy_from_slice(&[0x03, 0xD9, 0xA2, 0x9A, 0x67, 0xFB, 0x4B, 0xB5]);
    bytes[10] = 4;
    bytes
}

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

/// Presses Import and answers every read from `bytes_of` (a picture's codes from `codes`). A vault
/// file's read waits for the free memory, which this computer has plenty of.
fn import_all(
    state: &mut State,
    view: &TestView,
    bytes_of: impl Fn(&str) -> Vec<u8>,
    codes: &[&[u8]],
) -> Vec<faraday_app_test::Seen<Msg, Out>> {
    import_all_with(state, view, Some(8192), bytes_of, codes)
}

/// As `import_all`, the free memory (MiB) being `free`.
fn import_all_with(
    state: &mut State,
    view: &TestView,
    free: Option<u32>,
    bytes_of: impl Fn(&str) -> Vec<u8>,
    codes: &[&[u8]],
) -> Vec<faraday_app_test::Seen<Msg, Out>> {
    let s = press(state, view, Press::Go);
    let mut outcomes = Vec::new();
    let mut asks = s.asks;
    if state.import.as_ref().is_some_and(|i| i.memory) {
        let (ask, reply) = faraday_app_test::asked(asks.remove(0));
        assert!(matches!(ask, Ask::Memory), "only the memory is asked first");
        let (msg, _) = reply(Answer::Memory(free));
        let mut after = deliver(state, view, msg);
        asks = core::mem::take(&mut after.asks);
        outcomes.push(after);
    }
    for (name, picture, reply) in requests(asks) {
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
    assert!(s.refused.len() == 1, "a tick on it is refused");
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
/// Regression: Import ran with the stick out, after a secret was held, twice, over a stick that had changed, or with nothing ticked (main c8bb85314).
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
    // Nothing is ticked: the person presses what the list draws.
    let mut none = started(&view).0;
    let all = drawn_press(&none, &view, "Unselect all").expect("the list draws Unselect all");
    let _ = press(&mut none, &view, all);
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
/// Regression: A text that was only text was loaded as a key without asking, or Leave still brought its words in (main c3dd3d15d).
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
    let mut outcomes = import_all(&mut state, &view, |_| vault_bytes(), &[]);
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
    assert_eq!(unlock.passphrase.as_str(), "pass");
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

/// What a step shows: its blocks, the sheet's body for a step drawn as a sheet.
fn blocks<'m, 's>(
    model: &'m crate::Model<'s>,
) -> impl Iterator<Item = &'m faraday_organisms::content::Block<'s, Press>> {
    let sheet = model.sheet.iter().flat_map(|d| d.sheet.body.0.iter());
    model.content.0.iter().chain(sheet)
}

/// A step's buttons: those of its blocks, then those at its sheet's foot.
fn buttons<'m, 's>(
    model: &'m crate::Model<'s>,
) -> impl Iterator<Item = &'m faraday_organisms::ButtonModel<'s, Press>> {
    use faraday_organisms::content::Block;
    let rows = blocks(model).flat_map(|b| match b {
        Block::Buttons(items) => items.as_slice(),
        Block::ButtonsBy(row) => row.items.as_slice(),
        _ => &[],
    });
    rows.chain(model.sheet.iter().flat_map(|d| d.sheet.foot.items.iter()))
}

/// What the vault's page says under its passphrase field: the lines of its caution blocks.
fn cautions(state: &State, view: &TestView) -> Vec<String> {
    use faraday_organisms::content::Block;
    use faraday_present::Present;
    view.showing(|v, show| {
        let model = BootImport::present(state, v, show);
        blocks(&model)
            .filter_map(|b| match b {
                Block::Lost(c) => Some(c.text.as_str().to_owned()),
                _ => None,
            })
            .collect()
    })
}

/// Invariant: A wrong passphrase the vault owner answered is said under the import's own field, the field is empty and the vault stays offered for another try; the answer of a vault no longer offered says nothing; a second Unlock while the first is unanswered is not sent.
/// Regression: The import never heard of a wrong passphrase and showed nothing, kept the typed text after handing it on, or sent a second try with the first still out.
/// Owner: app
#[test]
fn a_wrong_passphrase_is_said_under_the_import_field_and_the_vault_stays_offered() {
    let view = with(stick("sdb1", true, &[("a.kdbx", 5000)], &["a.kdbx"]));
    let mut state = started(&view).0;
    let _ = import_all(&mut state, &view, |_| vault_bytes(), &[]);
    let ready = TestView::device().with_selftest_passed();
    for c in "pass".chars() {
        let _ = deliver(&mut state, &ready, Msg::Key(Key::Char(c)));
    }
    let s = press(&mut state, &ready, Press::Submit);
    assert!(matches!(s.outs.as_slice(), [Out::Unlock(_)]));
    assert_eq!(state.pass.bytes(), 0, "the typed text went out whole");
    // Unlock again before the answer: nothing is sent.
    let s = press(&mut state, &ready, Press::Submit);
    assert!(s.outs.is_empty());
    assert!(cautions(&state, &ready).is_empty());
    // An answer for another vault says nothing.
    let _ = deliver(
        &mut state,
        &ready,
        Msg::NotUnlocked(Text::of("b.kdbx"), crate::Declined::Wrong),
    );
    assert!(cautions(&state, &ready).is_empty());
    let _ = deliver(
        &mut state,
        &ready,
        Msg::NotUnlocked(Text::of("a.kdbx"), crate::Declined::Wrong),
    );
    assert_eq!(
        cautions(&state, &ready),
        [faraday_strings::EN.vault_error_wrong]
    );
    assert!(state.open(), "the vault is offered again");
    // Another refusal is said in its own words, and the next try clears the line.
    let _ = deliver(
        &mut state,
        &ready,
        Msg::NotUnlocked(
            Text::of("a.kdbx"),
            crate::Declined::Refused(faraday_kernel::feature::UnlockWhy::VaultGone),
        ),
    );
    assert_eq!(
        cautions(&state, &ready),
        [faraday_strings::EN.vault_error_wrong]
    );
    for c in "pass".chars() {
        let _ = deliver(&mut state, &ready, Msg::Key(Key::Char(c)));
    }
    let s = press(&mut state, &ready, Press::Submit);
    assert!(matches!(s.outs.as_slice(), [Out::Unlock(_)]));
    assert!(cautions(&state, &ready).is_empty());
    let _ = deliver(
        &mut state,
        &ready,
        Msg::NotUnlocked(
            Text::of("a.kdbx"),
            crate::Declined::Refused(faraday_kernel::feature::UnlockWhy::VaultGone),
        ),
    );
    assert_eq!(cautions(&state, &ready), [faraday_strings::EN.vault_gone]);
    // A try that ended with nothing to say shows no line, and Unlock is offered again.
    for c in "pass".chars() {
        let _ = deliver(&mut state, &ready, Msg::Key(Key::Char(c)));
    }
    let s = press(&mut state, &ready, Press::Submit);
    assert!(matches!(s.outs.as_slice(), [Out::Unlock(_)]));
    let _ = deliver(
        &mut state,
        &ready,
        Msg::NotUnlocked(Text::of("a.kdbx"), crate::Declined::Ended),
    );
    assert!(cautions(&state, &ready).is_empty());
    assert!(state.open(), "the vault is offered again");
}

/// Invariant: The files brought in with the stick still in wait for the pull and load once it is pulled, never before, by what they hold: a file of one key line (an xprv or a hex seed, which may be a hash) is left to be opened, and a seed under any name waits.
/// Regression: Keys loaded with the stick in, the names that waited for the pull were lost, a misnamed seed was held for no pull, or a hex file was loaded as a key without being opened.
/// Owner: app
#[test]
fn the_seeds_brought_in_with_the_stick_in_load_as_it_is_pulled() {
    let view = with(boot(&[
        ("words.txt", 20),
        ("seed.psbt", 9),
        ("hash.txt", 33),
    ]));
    let mut state = started(&view).0;
    let mut outcomes = import_all(
        &mut state,
        &view,
        |n| match n {
            "words.txt" | "seed.psbt" => WORDS.as_bytes().to_vec(),
            _ => HEX_LINE.as_bytes().to_vec(),
        },
        &[],
    );
    assert!(brought(&mut outcomes).is_some());
    let still_in = seen(BootImport::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Sticks),
        &view.ctx(),
    ));
    assert!(still_in.outs.is_empty());
    let pulled = TestView::device().with_selftest_passed();
    let s = seen(BootImport::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Sticks),
        &pulled.ctx(),
    ));
    assert_eq!(
        loaded(s.outs),
        [vec![Text::of("words.txt"), Text::of("seed.psbt")]],
        "a seed under a PSBT's name waits, a hex line is left to be opened"
    );
    assert!(state.load_after.is_empty());
}

/// Invariant: A lock leaves nothing of the import: the list, the files read, the codes asked about, the names waiting for the pull and the passphrase typed are gone.
/// Regression: A lock left a file's bytes, a waiting code, a name waiting for the pull or a typed vault passphrase for the next person.
/// Owner: app
#[test]
fn a_lock_leaves_nothing_of_the_import() {
    // A picture's code waits for its answer, and a file read is held.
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
    state.at_lock();
    assert!(!state.holds().any());
    assert!(!state.open());
    assert!(state.asks.is_empty());
    // A vault waits for its passphrase, which is typed; a seed waits for the pull.
    let view = with(stick(
        "sdb1",
        true,
        &[("words.txt", 20), ("a.kdbx", 5000)],
        &["a.kdbx"],
    ));
    let mut state = started(&view).0;
    let _ = import_all(
        &mut state,
        &view,
        |n| {
            if n.ends_with(".kdbx") {
                vault_bytes()
            } else {
                b"x".to_vec()
            }
        },
        &[],
    );
    assert!(!state.load_after.is_empty(), "the seed waits for the pull");
    // Pulled before the self-test has passed: the seed still waits, and the passphrase is typed.
    let pulled = TestView::device();
    let _ = seen(BootImport::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Sticks),
        &pulled.ctx(),
    ));
    for c in "pass".chars() {
        let _ = deliver(&mut state, &pulled, Msg::Key(Key::Char(c)));
    }
    assert_eq!(state.pass.bytes(), 4, "the passphrase is typed");
    assert!(!state.load_after.is_empty());
    state.at_lock();
    assert!(!state.holds().any());
    assert_eq!(state.pass.bytes(), 0);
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
        for block in blocks(&model) {
            match block {
                Block::Rows(list) | Block::List { rows: list, .. } => {
                    rows.extend(list.iter().map(|r| {
                        (
                            r.headline.as_str().to_owned(),
                            r.chosen,
                            !matches!(r.offered, Offered::No),
                        )
                    }))
                }
                Block::Buttons(items) => {
                    buttons.extend(items.iter().map(|b| b.label.as_str().to_owned()));
                }
                Block::ButtonsBy(row) => {
                    buttons.extend(row.items.iter().map(|b| b.label.as_str().to_owned()));
                }
                _ => {}
            }
        }
        let foot = model.sheet.iter().flat_map(|d| d.sheet.foot.items.iter());
        buttons.extend(foot.map(|b| b.label.as_str().to_owned()));
        (rows, buttons)
    })
}

/// The press of the button the list draws under `label`.
fn drawn_press(state: &State, view: &TestView, label: &str) -> Option<Press> {
    use faraday_organisms::Offered;
    use faraday_present::Present;
    view.showing(|v, show| {
        let model = BootImport::present(state, v, show);
        buttons(&model).find_map(|b| match &b.offered {
            Offered::Yes(p) | Offered::Refused(p, _) if b.label.as_str() == label => {
                Some(p.clone())
            }
            _ => None,
        })
    })
}

/// What the list's lines say under its files.
fn headings(state: &State, view: &TestView) -> Vec<String> {
    use faraday_organisms::content::Block;
    use faraday_present::Present;
    view.showing(|v, show| {
        let model = BootImport::present(state, v, show);
        blocks(&model)
            .filter_map(|b| match b {
                Block::Heading(h) => Some(h.as_str().to_owned()),
                _ => None,
            })
            .collect()
    })
}

/// What each row of the list says of its file.
fn row_lines(state: &State, view: &TestView) -> Vec<(String, String)> {
    use faraday_organisms::content::Block;
    use faraday_present::Present;
    view.showing(|v, show| {
        let model = BootImport::present(state, v, show);
        let mut lines = Vec::new();
        for block in blocks(&model) {
            if let Block::Rows(list) | Block::List { rows: list, .. } = block {
                lines.extend(list.iter().map(|r| {
                    (
                        r.headline.as_str().to_owned(),
                        r.supporting.as_str().to_owned(),
                    )
                }));
            }
        }
        lines
    })
}

/// Invariant: The list draws every file with its tick, a file not read without a press, and Import says it loads keys while a ticked file may hold one.
/// Regression: A not-read file was drawn with a tick that answered, or the button did not say a ticked text file may hold a key (main 578f5021a).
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
    assert_eq!(
        buttons,
        ["Unselect all", "Later", "Import and load any keys"]
    );
    // Only the PSBT ticked: it holds no key.
    for name in ["notes.txt", "seed.png"] {
        let id = id_of(&state, name);
        let _ = press(&mut state, &view, Press::Tick(id));
    }
    let (rows, buttons) = drawn(&state, &view);
    assert_eq!(rows.iter().filter(|r| r.1).count(), 1);
    assert_eq!(buttons, ["Unselect all", "Later", "Import"]);
}

/// A stick holding a picture whose one code reads as a seed or as text, and a text file.
fn waiting_on_a_code() -> (State, TestView) {
    let view = with(boot(&[("seed.png", 2000), ("words.txt", 4)]));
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
    assert_eq!(state.asks.len(), 1, "the code waits for Load or Leave");
    (state, view)
}

/// Invariant: A code waiting for Load or Leave is given up when its sheet is left (Home, Back, another sheet over it): no words come of it, the files read are handed on and nothing of them stays.
/// Regression: The code and every file read stayed in the state after the sheet was gone, and were never handed on.
/// Owner: app
#[test]
fn leaving_the_sheet_gives_up_the_code_and_hands_on_the_files() {
    let (mut state, view) = waiting_on_a_code();
    let s = seen(BootImport::notice(&mut state, &Notice::Left, &view.ctx()));
    assert!(state.asks.is_empty());
    let mut outs = vec![s];
    let handed = brought(&mut outs).expect("the files read are handed on");
    assert_eq!(
        handed.files.len(),
        1,
        "words.txt only: the code gave no words"
    );
    assert_eq!(handed.files[0].name, "words.txt");
    assert!(!state.holds().typed, "nothing is held after");
}

/// Invariant: A stick's arrival empties the vault passphrase typed, whichever stick it is.
/// Regression: The passphrase typed for a vault stayed in its field while a stick was in.
/// Owner: app
#[test]
fn a_stick_arriving_empties_the_passphrase() {
    let view = with(stick("sdb1", true, &[("a.kdbx", 5000)], &["a.kdbx"]));
    let mut state = started(&view).0;
    let _ = import_all(&mut state, &view, |_| vault_bytes(), &[]);
    let ready = TestView::device().with_selftest_passed();
    let _ = seen(BootImport::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Sticks),
        &ready.ctx(),
    ));
    for c in "hunter2".chars() {
        let _ = deliver(&mut state, &ready, Msg::Key(Key::Char(c)));
    }
    assert_eq!(state.pass.bytes(), 7);
    let other = with(stick("sdc1", false, &[("x.txt", 1)], &[]));
    faraday_kernel::AtLock::stick_arrived(&mut state);
    let _ = seen(BootImport::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Sticks),
        &other.ctx(),
    ));
    assert_eq!(state.pass.bytes(), 0);
}

/// The names `LoadAfterPull` carried in `outs`.
fn loaded(outs: Vec<Out>) -> Vec<Vec<Text>> {
    outs.into_iter()
        .filter_map(|o| match o {
            Out::LoadAfterPull(n) => Some(n),
            _ => None,
        })
        .collect()
}

/// Invariant: Keys load at the pull only once they may (the self-test passed, no stick in): with the stick out and the self-test not passed the names wait, and what Import hands on says keys wait.
/// Regression: The names went out as the stick was pulled before the self-test passed, so keys loaded before it or the names were lost.
/// Owner: app
#[test]
fn keys_wait_for_the_self_test_as_well_as_the_pull() {
    let view = with(boot(&[("words.txt", 20)]));
    let mut state = started(&view).0;
    let s = press(&mut state, &view, Press::Go);
    // The stick is out when the answer comes, and the self-test has not passed.
    let early = TestView::device();
    let mut outcomes = Vec::new();
    for (_, _, reply) in requests(s.asks) {
        let (msg, _) = reply(read_ok(b"x"));
        outcomes.push(deliver(&mut state, &early, msg));
    }
    let handed = brought(&mut outcomes).expect("handed on");
    assert!(handed.keys_wait, "no key may load yet");
    let notice = |state: &mut State, v: &TestView| {
        seen(BootImport::notice(
            state,
            &Notice::Facts(FactsChanged::Sticks),
            &v.ctx(),
        ))
    };
    let s = notice(&mut state, &early);
    assert!(loaded(s.outs).is_empty(), "the self-test has not passed");
    assert_eq!(state.load_after.len(), 1, "the name is kept");
    let ready = TestView::device().with_selftest_passed();
    let s = notice(&mut state, &ready);
    assert_eq!(loaded(s.outs), [vec![Text::of("words.txt")]]);
}

/// Invariant: A seed that waits for the pull loads at the pull although a vault came with it and the import goes on with the vault.
/// Regression: The pull of a stick, with a vault still to unlock, left the seed's names waiting for some later stick.
/// Owner: app
#[test]
fn a_seed_loads_at_the_pull_when_a_vault_came_too() {
    let view = with(stick(
        "sdb1",
        true,
        &[("words.txt", 20), ("a.kdbx", 5000)],
        &["a.kdbx"],
    ));
    let mut state = started(&view).0;
    let mut outcomes = import_all(
        &mut state,
        &view,
        |n| {
            if n.ends_with(".kdbx") {
                vault_bytes()
            } else {
                b"x".to_vec()
            }
        },
        &[],
    );
    assert!(brought(&mut outcomes).is_some());
    assert!(state.open(), "the vault waits for its passphrase");
    let pulled = TestView::device().with_selftest_passed();
    let s = seen(BootImport::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Sticks),
        &pulled.ctx(),
    ));
    assert_eq!(loaded(s.outs), [vec![Text::of("words.txt")]]);
    assert!(state.load_after.is_empty());
}

/// Invariant: A vault file too large for the memory this computer has free is not read, and the row says what it needs; one that fits, and every other file, is read.
/// Regression: Import read a vault file the computer could not hold into memory.
/// Owner: app
#[test]
fn a_vault_too_large_for_the_free_memory_is_not_read() {
    let mib = 1024 * 1024;
    let view = with(stick(
        "sdb1",
        true,
        &[
            ("big.kdbx", 600 * mib),
            ("small.kdbx", 5000),
            ("notes.txt", 4),
        ],
        &["big.kdbx", "small.kdbx"],
    ));
    let mut state = started(&view).0;
    let s = press(&mut state, &view, Press::Go);
    assert_eq!(s.asks.len(), 1, "the free memory is asked before any read");
    let mut asks = s.asks;
    let (_, reply) = faraday_app_test::asked(asks.remove(0));
    let (msg, _) = reply(Answer::Memory(Some(1000)));
    let after = deliver(&mut state, &view, msg);
    let mut asked: Vec<String> = requests(after.asks).into_iter().map(|r| r.0).collect();
    asked.sort();
    assert_eq!(asked, ["notes.txt", "small.kdbx"]);
    let lines = row_lines(&state, &view);
    let big = lines.iter().find(|l| l.0 == "big.kdbx").expect("listed");
    assert_eq!(
        big.1,
        "Not read: Needs 1.2\u{a0}GiB. This computer has 1000 MiB free."
    );
    // A computer that does not say what it has free reads no vault over 4 MiB.
    let mut state = started(&view).0;
    let mut asks = press(&mut state, &view, Press::Go).asks;
    let (_, reply) = faraday_app_test::asked(asks.remove(0));
    let (msg, _) = reply(Answer::Memory(None));
    let _ = deliver(&mut state, &view, msg);
    let lines = row_lines(&state, &view);
    assert_eq!(
        lines
            .iter()
            .find(|l| l.0 == "big.kdbx")
            .map(|l| l.1.as_str()),
        Some("Not read: this computer does not say how much memory it has free")
    );
}

/// Invariant: The memory an answer names is taken for the pressing that asked, once: another pressing's, or a second, changes nothing.
/// Regression: A late free-memory figure released reads of files the import no longer waited for.
/// Owner: app
#[test]
fn a_memory_answer_for_another_ask_is_dropped() {
    let view = with(stick("sdb1", true, &[("a.kdbx", 5000)], &["a.kdbx"]));
    let mut state = started(&view).0;
    let _ = press(&mut state, &view, Press::Go);
    let other = Reading {
        round: 99,
        name: Text::default(),
    };
    let s = deliver(&mut state, &view, Msg::Memory(other, Some(4096)));
    assert!(s.asks.is_empty(), "another pressing's figure is dropped");
    let round = state.import.as_ref().expect("an import").round;
    let this = || Reading {
        round,
        name: Text::default(),
    };
    let s = deliver(&mut state, &view, Msg::Memory(this(), Some(4096)));
    assert_eq!(s.asks.len(), 1);
    let s = deliver(&mut state, &view, Msg::Memory(this(), Some(4096)));
    assert!(s.asks.is_empty(), "a second answer is dropped");
}

/// Invariant: Select all and Unselect all are drawn over the list, and pressing what is drawn ticks every file or none.
/// Regression: The list drew no way to tick or untick every file at once.
/// Owner: app
#[test]
fn the_list_draws_select_all_and_unselect_all() {
    let view = with(boot(FILES));
    let mut state = started(&view).0;
    assert!(drawn_press(&state, &view, "Select all").is_none());
    let none = drawn_press(&state, &view, "Unselect all").expect("drawn while any is ticked");
    let _ = press(&mut state, &view, none);
    assert!(state.import.as_ref().is_some_and(|i| !i.some_ticked()));
    let all = drawn_press(&state, &view, "Select all").expect("drawn once none is ticked");
    let _ = press(&mut state, &view, all);
    assert!(state.import.as_ref().is_some_and(|i| i.skip.is_empty()));
}

/// Invariant: What Import hands on says why a vault file was not read for memory, in the words of the list, and nothing where every file was read.
/// Regression: Brought carried no reason, so the toast said a file was not read and not that the computer lacked the memory.
/// Owner: app
#[test]
fn what_import_hands_on_says_why_a_vault_was_not_read_for_memory() {
    let mib = 1024 * 1024;
    let view = with(stick(
        "sdb1",
        true,
        &[("big.kdbx", 600 * mib), ("notes.txt", 4)],
        &["big.kdbx"],
    ));
    let mut state = started(&view).0;
    let mut outcomes = import_all_with(&mut state, &view, Some(1000), |_| b"note".to_vec(), &[]);
    let b = brought(&mut outcomes).expect("handed on");
    assert_eq!(b.not_read, 1);
    assert_eq!(
        b.why.map(|w| crate::short_words(&w, &faraday_strings::EN)),
        Some(Text::of(
            "Needs 1.2\u{a0}GiB. This computer has 1000 MiB free."
        ))
    );
    let mut state = started(&view).0;
    let mut outcomes = import_all(&mut state, &view, |_| b"note".to_vec(), &[]);
    let b = brought(&mut outcomes).expect("handed on");
    assert!(b.why.is_none());
}

/// Invariant: A picture's row says what became of its codes: the kind of each that came in, that a transfer is short of its parts, that a secret the scan names is refused, or that a code is of no kind Files takes.
/// Regression: Every code but a seed's was said to be not read here, so a wallet's picture brought nothing in (`main`'s `import_codes` read each as the camera does).
/// Owner: app
#[test]
fn a_pictures_row_says_what_its_codes_gave() {
    let wallet = faraday_testkit::savings();
    let part = faraday_codec::ur::Encoder::bytes(wallet.as_bytes(), wallet.len() / 2 + 16)
        .expect("the encoder")
        .next_part();
    let said = |code: &[u8]| {
        let view = with(boot(&[("spend.png", 2000), ("slow.txt", 4)]));
        let mut state = started(&view).0;
        let s = press(&mut state, &view, Press::Go);
        for (_, picture, reply) in requests(s.asks) {
            // The text file's read is never answered, so the list stays up.
            if picture {
                let (msg, _) = reply(codes_ok(&[code]));
                let _ = deliver(&mut state, &view, msg);
            }
        }
        let lines = row_lines(&state, &view);
        let png = lines.iter().find(|l| l.0 == "spend.png").expect("listed");
        png.1.clone()
    };
    assert_eq!(
        said(wallet.trim().as_bytes()),
        "1 QR code · Wallet descriptor"
    );
    assert!(said(part.as_bytes()).starts_with("UR: 1 of 2"));
    assert_eq!(
        said(b"L1aW4aubDFB7yfras2S1mN3bqg9nwySY8nkoLmJebSLD5BWv3ENZ"),
        faraday_strings::EN.secret_text_private_key
    );
    assert_eq!(
        said(&[0xff, 0xfe, 0x00, 0x9c, 0x81]),
        faraday_strings::EN.boot_import_not_a_psbt
    );
}

/// Invariant: A file Faraday deletes on the import's stick, or writes over, leaves the list at once and with none left the import ends; once Import is pressed the files are the import's.
/// Regression: A file Faraday wrote over at the same size stayed listed and ticked, and Import read bytes that were not the ones listed.
/// Owner: app
#[test]
fn a_file_faraday_writes_over_leaves_the_list() {
    let view = with(boot(&[("notes.txt", 40), ("b.txt", 4)]));
    let mut state = started(&view).0;
    let id = StickId(Text::of("sdb1"));
    let s = deliver(
        &mut state,
        &view,
        Msg::Dropped(id.clone(), Text::of("NOTES.TXT")),
    );
    assert!(s.outs.is_empty());
    assert_eq!(names(&state), ["b.txt"]);
    let other = StickId(Text::of("sdc1"));
    let _ = deliver(&mut state, &view, Msg::Dropped(other, Text::of("b.txt")));
    assert_eq!(
        names(&state),
        ["b.txt"],
        "another stick's file is not the list's"
    );
    let s = deliver(&mut state, &view, Msg::Dropped(id, Text::of("b.txt")));
    assert!(s.outs.iter().any(|o| matches!(o, Out::Ended)));
    assert!(!state.open());
}

/// Invariant: With the stick in the list says to remove it, that a key loads as it is pulled and, after a secret was held, that Import is off; with it out, to put it back.
/// Regression: The list lost the lines about the pull.
/// Owner: app
#[test]
fn the_list_words_the_pull_and_the_medium() {
    let view = with(boot(FILES));
    let state = started(&view).0;
    assert_eq!(
        headings(&state, &view),
        [
            "Read from BOOT",
            "1 PSBT · 3 other files, by their names",
            "Remove the stick when the files are in",
            "A key from it loads as the stick is pulled",
        ]
    );
    let unclean = with(boot(FILES)).with_unclean();
    let h = headings(&state, &unclean);
    assert_eq!(
        h.last().map(String::as_str),
        Some("Import is off: a secret was held or typed since the start")
    );
    let out = TestView::device();
    let h = headings(&state, &out);
    assert_eq!(
        h.last().map(String::as_str),
        Some("Put the stick back in to import")
    );
}

/// Invariant: The list comes back (`Out::Listed`) only when every stick in is a boot stick.
/// Regression: The import's tile replaced the visit of a second stick that went in with the boot stick.
/// Owner: app
#[test]
fn the_list_comes_back_only_with_boot_sticks() {
    let view = with(boot(FILES));
    let mut state = started(&view).0;
    let notice = |state: &mut State, v: &TestView| {
        seen(BootImport::notice(
            state,
            &Notice::Facts(FactsChanged::Sticks),
            &v.ctx(),
        ))
    };
    let _ = notice(&mut state, &TestView::device());
    let both = TestView::device().with_sticks(vec![
        boot(FILES),
        stick("sdc1", false, &[("x.txt", 1)], &[]),
    ]);
    let s = notice(&mut state, &both);
    assert!(!s.outs.iter().any(|o| matches!(o, Out::Listed)));
    assert!(state.open(), "the import waits");
    let s = notice(&mut state, &with(boot(FILES)));
    assert!(s.outs.iter().any(|o| matches!(o, Out::Listed)));
}

/// Delivers `msg` through the kernel's route, as the runtime does.
fn routed(state: &mut State, view: &TestView, msg: Msg) -> faraday_app_test::Seen<Msg, Out> {
    seen(faraday_kernel::route::<BootImport>(state, msg, &view.ctx()))
}

/// Presses Import and answers each file read from `bytes_of`, through the route.
fn import_routed(
    state: &mut State,
    view: &TestView,
    bytes_of: impl Fn(&str) -> Vec<u8>,
    codes: &[&[u8]],
) -> Vec<faraday_app_test::Seen<Msg, Out>> {
    let s = press(state, view, Press::Go);
    let mut asks = s.asks;
    let mut outcomes = Vec::new();
    if state.import.as_ref().is_some_and(|i| i.memory) {
        let (_, reply) = faraday_app_test::asked(asks.remove(0));
        let (msg, _) = reply(Answer::Memory(Some(8192)));
        let mut after = routed(state, view, msg);
        asks = core::mem::take(&mut after.asks);
        outcomes.push(after);
    }
    for (name, picture, reply) in requests(asks) {
        let answer = if picture {
            codes_ok(codes)
        } else {
            read_ok(&bytes_of(&name))
        };
        let (msg, _) = reply(answer);
        outcomes.push(routed(state, view, msg));
    }
    outcomes
}

/// Invariant: Once Import has read a file its kind comes from what the file holds, never from its name: the row says it, and what Import hands on carries it with whether it is a secret.
/// Regression: A seed in a file named `.psbt` was listed and handed on as a PSBT, so it was not told a secret and the loader was not asked for its key.
/// Owner: app
#[test]
fn a_file_read_is_what_it_holds_whatever_it_is_called() {
    let view = with(boot(&[
        ("seed.psbt", 90),
        ("notes.txt", 20),
        ("key.txt", 32),
    ]));
    let mut state = started(&view).0;
    let s = press(&mut state, &view, Press::Go);
    let mut reads = requests(s.asks);
    // Only the first answer is in: the list's row for it says what it holds.
    let (name, _, reply) = reads.remove(0);
    assert_eq!(name, "seed.psbt");
    let (msg, _) = reply(read_ok(WORDS.as_bytes()));
    let mut outcomes = vec![routed(&mut state, &view, msg)];
    let lines = row_lines(&state, &view);
    let row = lines.iter().find(|l| l.0 == "seed.psbt").expect("listed");
    assert!(row.1.starts_with("Seed words"), "the row says {:?}", row.1);
    for (name, _, reply) in reads {
        let held = if name == "notes.txt" {
            b"meet at nine".to_vec()
        } else {
            HEX_LINE.as_bytes().to_vec()
        };
        let (msg, _) = reply(read_ok(&held));
        outcomes.push(routed(&mut state, &view, msg));
    }
    let handed = brought(&mut outcomes).expect("handed on");
    let of = |n: &str| {
        handed
            .files
            .iter()
            .find(|f| f.name == n)
            .map(|f| (f.kind, f.secret))
    };
    assert_eq!(of("seed.psbt"), Some((FileKind::Words, true)));
    assert_eq!(of("notes.txt"), Some((FileKind::Text, false)));
    assert_eq!(of("key.txt"), Some((FileKind::KeyLine, true)));
}

/// Invariant: A file is a vault by what it holds: one the listing did not mark that reads as a vault is offered its Unlock, and a marked file that reads as no vault is handed on as a file.
/// Regression: A vault the listing missed was handed on as a plain file and never offered its Unlock, and a marked file that is no vault was offered an Unlock that cannot succeed.
/// Owner: app
#[test]
fn a_vault_is_known_by_its_contents_not_by_the_listing() {
    let view = with(stick(
        "sdb1",
        true,
        &[("locked.bin", 400), ("fake.kdbx", 5000)],
        &["fake.kdbx"],
    ));
    let mut state = started(&view).0;
    let mut outcomes = import_routed(
        &mut state,
        &view,
        |n| {
            if n == "locked.bin" {
                vault_bytes()
            } else {
                b"not a vault".to_vec()
            }
        },
        &[],
    );
    let handed = brought(&mut outcomes).expect("handed on");
    assert_eq!(
        handed
            .vaults
            .iter()
            .map(|v| v.name.to_string())
            .collect::<Vec<_>>(),
        ["locked.bin"]
    );
    assert_eq!(
        handed
            .files
            .iter()
            .map(|f| f.name.to_string())
            .collect::<Vec<_>>(),
        ["fake.kdbx"]
    );
    assert_eq!(
        state.offered().map(|n| n.to_string()),
        Some("locked.bin".to_owned())
    );
    assert!(
        !handed.vaults[0].secret,
        "a vault is sealed, not a secret left open"
    );
}

/// Invariant: The row of a file Import read says a vault by what the file holds: an unmarked vault reads as a vault and a marked file that holds none reads as its kind.
/// Regression: The row went by the listing's mark, so a vault the listing missed read as its kind line and a marked non-vault read as a vault.
/// Owner: app
#[test]
fn a_vaults_row_is_told_by_its_contents_not_by_the_listing() {
    let view = with(stick(
        "sdb1",
        true,
        &[("locked.bin", 400), ("fake.kdbx", 5000), ("last.txt", 9)],
        &["fake.kdbx"],
    ));
    let mut state = started(&view).0;
    let mut asks = press(&mut state, &view, Press::Go).asks;
    // The marked file waits for the free memory, asked first.
    let (_, reply) = faraday_app_test::asked(asks.remove(0));
    let (msg, _) = reply(Answer::Memory(Some(8192)));
    asks.extend(routed(&mut state, &view, msg).asks);
    let mut reads = requests(asks);
    let mut line_of = |state: &mut State, name: &str, bytes: Vec<u8>| {
        let at = reads.iter().position(|r| r.0 == name).expect("asked");
        let (_, _, reply) = reads.remove(at);
        let (msg, _) = reply(read_ok(&bytes));
        let _ = routed(state, &view, msg);
        row_lines(state, &view)
            .into_iter()
            .find(|l| l.0 == name)
            .expect("listed")
            .1
    };
    let locked = line_of(&mut state, "locked.bin", vault_bytes());
    assert!(locked.starts_with("Vault · "), "the row says {locked:?}");
    let fake = line_of(&mut state, "fake.kdbx", b"not a vault".to_vec());
    assert!(!fake.starts_with("Vault"), "the row says {fake:?}");
    // The last file is left unanswered so the rows stay drawn.
}

/// Invariant: The secrets left on the stick are counted by what the files hold: a file with a seed or a key line under any name, and a picture whose code held a seed (once however many), and no file that holds none.
/// Regression: A seed in a misnamed file was left on the stick unmentioned, or a file that holds no secret was told as one.
/// Owner: app
#[test]
fn the_secrets_left_on_the_stick_are_told_by_contents() {
    let view = with(boot(&[
        ("a.psbt", 90),
        ("b.txt", 12),
        ("c.json", 32),
        ("seed.png", 2000),
    ]));
    let mut state = started(&view).0;
    let mut outcomes = import_routed(
        &mut state,
        &view,
        |n| match n {
            "a.psbt" => WORDS.as_bytes().to_vec(),
            "c.json" => HEX_LINE.as_bytes().to_vec(),
            _ => b"meet at nine".to_vec(),
        },
        &[SEEDQR_DIGITS.as_bytes(), SEEDQR_DIGITS.as_bytes()],
    );
    let handed = brought(&mut outcomes).expect("handed on");
    let mut left: Vec<String> = handed.secrets.iter().map(|n| n.to_string()).collect();
    left.sort();
    assert_eq!(left, ["a.psbt", "c.json", "seed.png"]);
    assert!(
        handed
            .files
            .iter()
            .filter(|f| f.words)
            .all(|f| f.kind == FileKind::Words && f.secret)
    );
}

/// Invariant: A file Import read that holds a key line is held for no pull, and every other file but a vault is held while keys wait, whatever its name.
/// Regression: A hex file, which may be a hash, was loaded as a key at the pull, or a seed under a name that says another kind was not loaded at it.
/// Owner: app
#[test]
fn a_key_line_is_not_held_for_the_pull_and_a_misnamed_seed_is() {
    let view = with(boot(&[("h.txt", 32), ("w.psbt", 90)]));
    let mut state = started(&view).0;
    let _ = import_routed(
        &mut state,
        &view,
        |n| {
            if n == "h.txt" {
                HEX_LINE.as_bytes().to_vec()
            } else {
                WORDS.as_bytes().to_vec()
            }
        },
        &[],
    );
    assert_eq!(state.load_after, [Text::of("w.psbt")]);
}

/// Invariant: Names kept for the pull while the self-test had not passed go out with the next fact after it has (the clock's tick), with no change of sticks, and once only.
/// Regression: They waited for the next change of sticks, so a seed brought before the self-test passed stayed unloaded until some stick came or went.
/// Owner: app
#[test]
fn names_kept_for_the_self_test_go_out_once_it_has_passed() {
    let view = with(boot(&[("words.txt", 20)]));
    let mut state = started(&view).0;
    let s = press(&mut state, &view, Press::Go);
    let early = TestView::device();
    let mut outcomes = Vec::new();
    for (_, _, reply) in requests(s.asks) {
        let (msg, _) = reply(read_ok(b"x"));
        outcomes.push(deliver(&mut state, &early, msg));
    }
    assert!(brought(&mut outcomes).is_some());
    let notice = |state: &mut State, v: &TestView, changed: FactsChanged| {
        seen(BootImport::notice(state, &Notice::Facts(changed), &v.ctx()))
    };
    let s = notice(&mut state, &early, FactsChanged::Sticks);
    assert!(loaded(s.outs).is_empty(), "the self-test has not passed");
    let s = notice(&mut state, &early, FactsChanged::Time);
    assert!(loaded(s.outs).is_empty(), "still not passed");
    let ready = TestView::device().with_selftest_passed();
    let s = notice(&mut state, &ready, FactsChanged::Time);
    assert_eq!(loaded(s.outs), [vec![Text::of("words.txt")]]);
    let s = notice(&mut state, &ready, FactsChanged::Time);
    assert!(loaded(s.outs).is_empty(), "once only");
}
