//! The boot import's rules: what is listed and what is not, when Import is refused, what it
//! reads, which answer it takes, what follows the stick, a vault waiting for its passphrase, a
//! code asking before it loads, and a lock leaving nothing.

use faraday_app_test::{TestView, seen};
use faraday_kernel::session::FileKind;
use faraday_kernel::{AtLock, Carried, Effects, FactsChanged, Feature, Notice};
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_port::storage::{Codes, StickId, StickInfo, StickMake, StorageAnswer, StorageAsk};
use faraday_port::{Answer, Ask, Failure, Text};

use crate::state::Staged;
use crate::{BootImport, Msg, Out, Press, Reading, Refusal, State};

/// A key of the computer's keyboard, as the field's route brings it.
fn hardware(key: Key) -> Typed {
    Typed {
        key,
        by: KeyBy::Hardware,
    }
}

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
    deliver(state, view, Msg::Press(p))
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

/// Delivers `msg` through the kernel's route, as the runtime does.
fn deliver(state: &mut State, view: &TestView, msg: Msg) -> faraday_app_test::Seen<Msg, Out> {
    seen(faraday_kernel::route::<BootImport>(state, msg, &view.ctx()))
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
    let all = all_press(&none, &view);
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

/// Invariant: The list follows the stick that stays in (a file gone, or there at another size, leaves it; a new one does not join), comes back with the stick that returns with its listing, by its own id or another, and ends with any other listing.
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
    // A file deleted or written over at another size leaves, a new one does not join.
    let now = [
        (SETTINGS, 120),
        ("spend.psbt", 901),
        ("seed.png", 2000),
        ("old.kdbx", 5000),
        ("new.txt", 3),
    ];
    let _ = notice(&mut state, &with(boot(&now)));
    assert_eq!(names(&state), ["seed.png", "old.kdbx"]);
    // The stick pulled keeps the list; back with the same listing it is up again.
    let _ = notice(&mut state, &TestView::device());
    assert!(state.open());
    let fx = notice(&mut state, &with(boot(&now)));
    assert!(state.open());
    assert!(fx.outs.iter().any(|o| matches!(o, Out::Listed)));
    // In another port the same stick has another id: the listing tells it.
    let _ = notice(&mut state, &TestView::device());
    let fx = notice(&mut state, &with(stick("sdc1", true, &now, &[])));
    assert_eq!(names(&state), ["seed.png", "old.kdbx"]);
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
    let mut outcomes = import_all(
        &mut state,
        &view,
        |_| Vec::new(),
        &[SEEDQR_DIGITS.as_bytes(), text],
    );
    assert!(brought(&mut outcomes).is_none());
    let mut outs = vec![press(&mut state, &view, Press::Load)];
    let handed = brought(&mut outs).expect("the answer ends the wait");
    assert_eq!(handed.files.len(), 2);
    assert!(handed.files.iter().all(|f| f.words));
    assert_ne!(handed.files[0].name, handed.files[1].name);
}

/// Invariant: A vault Import brought waits for its passphrase: Unlock, pressed or by Enter, is refused while a stick is in and until the self-test has passed, hands the typed passphrase on once it is pulled, Cancel leaves it locked, and the import ends after the last.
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
        let _ = deliver(&mut state, &ready, Msg::Key(hardware(Key::Char(c))));
    }
    // Before the self-test has passed Enter is refused as the button is.
    let early = TestView::device();
    assert!(matches!(
        BootImport::refuses(&state, &submit, &early.ctx().view),
        Some(Refusal::SelfTest)
    ));
    let s = deliver(&mut state, &early, Msg::Key(hardware(Key::Enter)));
    assert!(s.outs.is_empty());
    let s = deliver(&mut state, &ready, Msg::Key(hardware(Key::Enter)));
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
    use crate::Declined;
    let view = with(stick("sdb1", true, &[("a.kdbx", 5000)], &["a.kdbx"]));
    let mut state = started(&view).0;
    let _ = import_all(&mut state, &view, |_| vault_bytes(), &[]);
    let ready = TestView::device().with_selftest_passed();
    // A try: the text goes out whole, and no line of an earlier try is left.
    let tried = |state: &mut State| {
        for c in "pass".chars() {
            let _ = deliver(state, &ready, Msg::Key(hardware(Key::Char(c))));
        }
        let s = press(state, &ready, Press::Submit);
        assert!(matches!(s.outs.as_slice(), [Out::Unlock(_)]));
        assert_eq!(state.pass.bytes(), 0, "the typed text went out whole");
        assert!(cautions(state, &ready).is_empty());
    };
    let answered = |state: &mut State, vault: &str, why: Declined| {
        let _ = deliver(state, &ready, Msg::NotUnlocked(Text::of(vault), why));
        assert!(state.open(), "the vault is offered still");
        cautions(state, &ready)
    };
    let gone = || Declined::Refused(faraday_kernel::feature::UnlockWhy::VaultGone);
    tried(&mut state);
    // Unlock again before the answer: nothing is sent.
    let s = press(&mut state, &ready, Press::Submit);
    assert!(s.outs.is_empty());
    // An answer for another vault says nothing.
    assert!(answered(&mut state, "b.kdbx", Declined::Wrong).is_empty());
    let wrong = answered(&mut state, "a.kdbx", Declined::Wrong);
    assert_eq!(wrong.len(), 1);
    // A second answer to the same try changes nothing.
    assert_eq!(answered(&mut state, "a.kdbx", gone()), wrong);
    // Another refusal is said as another.
    tried(&mut state);
    let refused = answered(&mut state, "a.kdbx", gone());
    assert_eq!(refused.len(), 1);
    assert_ne!(refused, wrong);
    // A try that ended with nothing to say shows no line, and Unlock is offered again.
    tried(&mut state);
    assert!(answered(&mut state, "a.kdbx", Declined::Ended).is_empty());
    tried(&mut state);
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
        let _ = deliver(&mut state, &pulled, Msg::Key(hardware(Key::Char(c))));
    }
    assert_eq!(state.pass.bytes(), 4, "the passphrase is typed");
    assert!(!state.load_after.is_empty());
    state.at_lock();
    assert!(!state.holds().any());
    assert_eq!(state.pass.bytes(), 0);
    assert!(state.load_after.is_empty());
}

/// The label and the press of the drawn button that sends what `which` picks.
fn drawn_button(
    state: &State,
    view: &TestView,
    which: impl Fn(&Press) -> bool,
) -> Option<(String, Press)> {
    use faraday_organisms::Offered;
    use faraday_present::Present;
    view.showing(|v, show| {
        let model = BootImport::present(state, v, show);
        buttons(&model).find_map(|b| match &b.offered {
            Offered::Yes(p) | Offered::Refused(p, _) if which(p) => {
                Some((b.label.as_str().to_owned(), p.clone()))
            }
            _ => None,
        })
    })
}

/// The press of the button over the list that ticks or unticks every file.
fn all_press(state: &State, view: &TestView) -> Press {
    drawn_button(state, view, |p| matches!(p, Press::All))
        .expect("drawn over the list")
        .1
}

/// The names of the files the list draws ticked.
fn ticked(state: &State, view: &TestView) -> Vec<String> {
    use faraday_organisms::content::Block;
    use faraday_present::Present;
    view.showing(|v, show| {
        let model = BootImport::present(state, v, show);
        blocks(&model)
            .flat_map(|b| match b {
                Block::List { rows, .. } => rows.as_slice(),
                _ => &[],
            })
            .filter(|r| r.chosen)
            .map(|r| r.headline.as_str().to_owned())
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

/// Invariant: Import's button says that keys may load while a ticked file's name may hold one; a PSBT, and a file the listing found a vault under any name, do not count.
/// Regression: The button did not say a ticked text file may hold a key, or said it for a vault (main 578f5021a).
/// Owner: app
#[test]
fn import_says_when_a_ticked_file_may_hold_a_key() {
    let view = with(stick(
        "sdb1",
        true,
        &[("notes.txt", 40), ("spend.psbt", 900), ("saved.bin", 5000)],
        &["saved.bin"],
    ));
    let mut state = started(&view).0;
    let said = |state: &State| {
        drawn_button(state, &view, |p| matches!(p, Press::Go))
            .expect("Import is drawn")
            .0
    };
    let with_keys = said(&state);
    let notes = id_of(&state, "notes.txt");
    let _ = press(&mut state, &view, Press::Tick(notes));
    assert_ne!(said(&state), with_keys, "the PSBT and the vault alone");
    let _ = press(&mut state, &view, Press::Tick(notes));
    assert_eq!(said(&state), with_keys);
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
        let _ = deliver(&mut state, &ready, Msg::Key(hardware(Key::Char(c))));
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

/// Invariant: A vault file is read only where it and a copy of it fit the memory this computer has free, or up to 4 MiB where the computer does not say what it has free; every other file is read.
/// Regression: Import read a vault file the computer could not hold into memory.
/// Owner: app
#[test]
fn a_vault_too_large_for_the_free_memory_is_not_read() {
    let mib = 1024 * 1024;
    let view = with(stick(
        "sdb1",
        true,
        &[
            ("over.kdbx", 500 * mib + 1),
            ("fits.kdbx", 500 * mib),
            ("small.kdbx", 4 * mib),
            ("notes.txt", 4),
        ],
        &["over.kdbx", "fits.kdbx", "small.kdbx"],
    ));
    let read_with = |free: Option<u32>| {
        let mut state = started(&view).0;
        let mut asks = press(&mut state, &view, Press::Go).asks;
        assert_eq!(asks.len(), 1, "the free memory is asked before any read");
        let (_, reply) = faraday_app_test::asked(asks.remove(0));
        let (msg, _) = reply(Answer::Memory(free));
        let after = deliver(&mut state, &view, msg);
        requests(after.asks)
            .into_iter()
            .map(|r| r.0)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        read_with(Some(1000)),
        ["fits.kdbx", "small.kdbx", "notes.txt"]
    );
    assert_eq!(read_with(None), ["small.kdbx", "notes.txt"]);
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

/// Invariant: The one button over the list unticks every file while any is ticked, and ticks every file once none is; the rows draw the ticks Import goes by.
/// Regression: With some files unticked the button ticked or unticked only the others, or a row kept a tick Import no longer goes by.
/// Owner: app
#[test]
fn the_button_over_the_list_unticks_all_then_ticks_all() {
    let view = with(boot(FILES));
    let mut state = started(&view).0;
    let every = ["notes.txt", "spend.psbt", "seed.png", "old.kdbx"];
    assert_eq!(ticked(&state, &view), every);
    let notes = id_of(&state, "notes.txt");
    let _ = press(&mut state, &view, Press::Tick(notes));
    assert_eq!(ticked(&state, &view), every[1..]);
    let all = all_press(&state, &view);
    let _ = press(&mut state, &view, all);
    assert!(ticked(&state, &view).is_empty());
    let all = all_press(&state, &view);
    let _ = press(&mut state, &view, all);
    assert_eq!(ticked(&state, &view), every);
}

/// Invariant: What Import hands on says why a vault file was not read for memory: what it needs and what is free, or that the computer does not say.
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
    for (free, why) in [
        (
            Some(1000),
            crate::Short::Needs {
                need: 1200,
                free: 1000,
            },
        ),
        (None, crate::Short::Unknown),
    ] {
        let mut state = started(&view).0;
        let mut outcomes = import_all_with(&mut state, &view, free, |_| b"note".to_vec(), &[]);
        let b = brought(&mut outcomes).expect("handed on");
        assert_eq!(b.not_read, 1);
        assert!(b.why == Some(why));
    }
}

/// Invariant: A picture's code read whole comes in as the kind of file it holds; a part of a transfer, a private key and a code of no kind Files takes do not, and the picture's row says each of the four differently.
/// Regression: Every code but a seed's was said to be not read here, so a wallet's picture brought nothing in, or a private key's picture came in as a file (`main`'s `import_codes` read each as the camera does).
/// Owner: app
#[test]
fn a_pictures_code_comes_in_as_what_it_holds_or_its_row_says_why_not() {
    let wallet = faraday_testkit::savings();
    let part = faraday_codec::ur::Encoder::bytes(wallet.as_bytes(), wallet.len() / 2 + 16)
        .expect("the encoder")
        .next_part();
    // The kinds of the files the picture gave, and its row while the other file is still read.
    let read = |code: &[u8]| {
        let view = with(boot(&[("spend.png", 2000), ("slow.txt", 4)]));
        let mut state = started(&view).0;
        let s = press(&mut state, &view, Press::Go);
        let (mut pictures, mut texts): (Vec<_>, Vec<_>) =
            requests(s.asks).into_iter().partition(|r| r.1);
        let (msg, _) = pictures.remove(0).2(codes_ok(&[code]));
        let _ = deliver(&mut state, &view, msg);
        let row = row_lines(&state, &view)
            .into_iter()
            .find(|l| l.0 == "spend.png")
            .expect("listed")
            .1;
        let (msg, _) = texts.remove(0).2(read_ok(b"note"));
        let mut outcomes = vec![deliver(&mut state, &view, msg)];
        let kinds: Vec<FileKind> = brought(&mut outcomes)
            .expect("handed on")
            .files
            .iter()
            .filter(|f| f.from == "spend.png")
            .map(|f| f.kind)
            .collect();
        (kinds, row)
    };
    let (kinds, whole) = read(wallet.trim().as_bytes());
    assert_eq!(kinds, [FileKind::Wallet]);
    let mut rows = std::collections::HashSet::from([whole]);
    for code in [
        part.as_bytes(),
        b"L1aW4aubDFB7yfras2S1mN3bqg9nwySY8nkoLmJebSLD5BWv3ENZ",
        &[0xff, 0xfe, 0x00, 0x9c, 0x81],
    ] {
        let (kinds, row) = read(code);
        assert!(kinds.is_empty(), "{row}");
        rows.insert(row);
    }
    assert_eq!(rows.len(), 4, "{rows:?}");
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
    let mut pressed = started(&view).0;
    let _ = press(&mut pressed, &view, Press::Go);
    let _ = deliver(
        &mut pressed,
        &view,
        Msg::Dropped(id.clone(), Text::of("b.txt")),
    );
    assert_eq!(names(&pressed), ["notes.txt", "b.txt"]);
    let s = deliver(&mut state, &view, Msg::Dropped(id, Text::of("b.txt")));
    assert!(s.outs.iter().any(|o| matches!(o, Out::Ended)));
    assert!(!state.open());
}

/// Invariant: The list comes back up only when every stick in is a boot stick.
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
    assert!(!state.tile_up(), "the visit has the stick's place");
    let s = notice(&mut state, &with(boot(FILES)));
    assert!(s.outs.iter().any(|o| matches!(o, Out::Listed)));
    assert!(state.tile_up());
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
    let mut outcomes = import_all(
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

/// Invariant: What a file is, and so the secrets left on the stick, is told by what the files hold and never by their names: a file with a seed or a key line under any name, and a picture whose code held a seed (once however many), and no file that holds none.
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
    let mut outcomes = import_all(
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
    let of = |n: &str| {
        handed
            .files
            .iter()
            .find(|f| f.name == n)
            .map(|f| (f.kind, f.secret))
    };
    assert_eq!(of("a.psbt"), Some((FileKind::Words, true)));
    assert_eq!(of("b.txt"), Some((FileKind::Text, false)));
}

/// Invariant: Keys wait for the self-test as well as the pull: what Import hands on with no stick in says so, and the names kept go out with the next fact after it has passed (the clock's tick), with no change of sticks, and once only.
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
    let handed = brought(&mut outcomes).expect("handed on");
    assert!(handed.keys_wait, "no key may load yet");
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

/// Invariant: A tick lands on the file it was drawn for, whatever has left the list since; one for a file no longer listed changes nothing.
/// Regression: A tick named its file by its place, so after a file above it was deleted the press unticked the next file, and Import read the one the person had left out (main c8bb85314).
/// Owner: app
#[test]
fn a_tick_lands_on_its_file_after_another_left_the_list() {
    let view = with(boot(FILES));
    let mut state = started(&view).0;
    let (notes, spend) = (id_of(&state, "notes.txt"), id_of(&state, "spend.psbt"));
    let id = StickId(Text::of("sdb1"));
    let _ = deliver(&mut state, &view, Msg::Dropped(id, Text::of("notes.txt")));
    let _ = press(&mut state, &view, Press::Tick(notes));
    assert_eq!(
        ticked(&state, &view),
        ["spend.psbt", "seed.png", "old.kdbx"]
    );
    let _ = press(&mut state, &view, Press::Tick(spend));
    assert_eq!(ticked(&state, &view), ["seed.png", "old.kdbx"]);
}

/// Invariant: A file read is handed on before what a picture's codes held, whichever was read first, so a seed found in both is loaded and named from the file.
/// Regression: The files were handed on in the order the reads came back, so a picture read first gave its name to the key.
/// Owner: app
#[test]
fn a_file_is_handed_on_before_a_pictures_words() {
    let view = with(boot(&[("seed.png", 2000), ("words.txt", 75)]));
    let mut state = started(&view).0;
    let mut outcomes = import_all(
        &mut state,
        &view,
        |_| SEEDQR_WORDS.as_bytes().to_vec(),
        &[SEEDQR_DIGITS.as_bytes()],
    );
    let handed = brought(&mut outcomes).expect("handed on");
    let names: Vec<&str> = handed.files.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["words.txt", "seed-words.txt"]);
}
