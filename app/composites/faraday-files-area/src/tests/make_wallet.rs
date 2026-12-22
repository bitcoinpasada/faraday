//! The sheet that makes a wallet of a seed no wallet names, or of an account key no wallet uses,
//! from its row of the Found panel.

use faraday_app_test::{TestView, changed, seen, work};
use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{
    self, Changed as Told, FileKind, Found, FoundSeed, FoundWallet, FoundXpub,
};
use faraday_kernel::shared::{AnyChange, Changed, Done};
use faraday_kernel::{AtLock, Carried, Ctx, FactsChanged, Feature, FileId, Notice, route};
use faraday_organisms::content::Block;
use faraday_pass_field::{Press as Pass, Which};
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_strings::EN;
use faraday_text::Text;

use super::{Fx, Giving, WORDS, inbox, refused, said};
use crate::{Files, FilesPress, Kind, Msg, Over, Press, State};

/// The account key at m/84h/0h/0h of BIP 84's test vector.
const ACCOUNT: &str = "[73c5da0a/84h/0h/0h]xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V";

fn plain() -> Fingerprint {
    with("")
}

/// The fingerprint `WORDS` make with this passphrase.
fn with(pass: &str) -> Fingerprint {
    let c = faraday_app_test::test_compute();
    faraday_keys::identity::fingerprint_of_words(c, WORDS, pass).expect("words")
}

fn seed(files: Vec<FileId>, fingerprint: Fingerprint) -> FoundSeed {
    FoundSeed {
        fingerprint,
        label: Text::of("seed"),
        sets: vec![files],
        beside: Vec::new(),
        loaded: false,
    }
}

fn giving<'a>(view: &'a TestView, found: Found) -> Giving<'a> {
    Giving {
        inner: view.ctx().view.session,
        found,
    }
}

fn sent(state: &mut State, cx: &Ctx<'_>, msg: Msg) -> Fx {
    seen(route::<Files>(state, msg, cx))
}

fn pressed(state: &mut State, cx: &Ctx<'_>, press: FilesPress) -> Fx {
    sent(state, cx, Msg::Press(Press::Files(press)))
}

fn typed(state: &mut State, cx: &Ctx<'_>, text: &str) -> Fx {
    let mut last = None;
    for c in text.chars() {
        let key = Typed {
            key: Key::Char(c),
            by: KeyBy::Screen,
        };
        last = Some(pressed(state, cx, FilesPress::PassKey(key)));
    }
    last.expect("something typed")
}

/// The file the effects read, answered with `text`.
fn read(state: &mut State, cx: &Ctx<'_>, mut fx: Fx, text: &str) {
    let (any, reply) = changed(fx.changes.remove(0));
    assert!(matches!(
        any,
        AnyChange::Session(session::Change::ReadFile(_))
    ));
    let bytes = Bytes::new(text.as_bytes().to_vec());
    let msg = reply(Done::Session(session::Done::ReadFile(Ok(bytes)))).0;
    let _ = sent(state, cx, msg);
}

/// The sheet's lines, and the presses its buttons take now.
fn sheet(state: &State, view: &TestView, cx: &Ctx<'_>) -> Option<(Vec<String>, Vec<FilesPress>)> {
    view.showing(|_, show| {
        crate::over(state, &cx.view, show)
            .into_iter()
            .find_map(|(_, over)| {
                let Over::Potential(dialog, _) = over else {
                    return None;
                };
                let mut lines = Vec::new();
                let mut presses = Vec::new();
                let mut offered = |b: &faraday_organisms::ButtonModel<'_, Press>| {
                    if let faraday_organisms::Offered::Yes(Press::Files(p)) = &b.offered {
                        presses.push(p.clone());
                    }
                };
                for block in &dialog.sheet.body.0 {
                    match block {
                        Block::Headline(t) | Block::Heading(t) => lines.push(t.as_str().to_owned()),
                        Block::Lost(m) => lines.push(m.text.as_str().to_owned()),
                        Block::Fact { value, .. } => lines.push(value.as_str().to_owned()),
                        Block::Pass(_) => lines.push("field".to_owned()),
                        Block::Buttons(all) => all.iter().for_each(&mut offered),
                        _ => {}
                    }
                }
                dialog.sheet.foot.items.iter().for_each(&mut offered);
                Some((lines, presses))
            })
    })
}

fn lines(state: &State, view: &TestView, cx: &Ctx<'_>) -> Vec<String> {
    sheet(state, view, cx).expect("the sheet is up").0
}

fn makes(state: &State, view: &TestView, cx: &Ctx<'_>) -> bool {
    let (_, presses) = sheet(state, view, cx).expect("the sheet is up");
    presses.contains(&FilesPress::Make)
}

/// A seed's sheet up with its file read.
fn on_seed(state: &mut State, cx: &Ctx<'_>, file: FileId, text: &str) {
    let found = cx.view.session.found().seeds.iter();
    let of = found
        .filter(|s| s.files().eq([file]))
        .map(|s| s.fingerprint)
        .next();
    let fx = sent(state, cx, Msg::MakeWallet(file, of.expect("its seed")));
    assert!(!refused(&fx));
    read(state, cx, fx, text);
}

/// Invariant: The sheet says the key the passphrase in the first field makes, and Make is refused while the one again differs; once both are typed the session is asked for one key of the words with that passphrase, and what was typed stays if it refuses.
/// Regression: Make took the words without a passphrase typed once or mistyped, so the wallet made was another than the one on the sheet, or a refusal lost what was typed.
/// Owner: app
#[test]
fn the_key_made_is_the_words_with_the_passphrase_typed_twice() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("seed.txt", FileKind::Words);
    let file = inbox(&view)[0];
    let giving = giving(
        &view,
        Found {
            seeds: vec![seed(vec![file], plain())],
            ..Found::default()
        },
    );
    let mut cx = view.ctx();
    cx.view.session = &giving;
    let mut state = Files::start(&mut Carried::empty(), &cx).0;
    on_seed(&mut state, &cx, file, WORDS);
    let of = |fp| faraday_keys::fp_text(fp).to_string();
    assert!(lines(&state, &view, &cx).contains(&of(plain())));
    assert!(makes(&state, &view, &cx), "none is a passphrase too");

    let _ = pressed(&mut state, &cx, FilesPress::Pass(Pass::Box(Which::First)));
    // One job runs at a time, on what was typed first; it runs again on what stands now.
    let mut first = pressed(
        &mut state,
        &cx,
        FilesPress::PassKey(Typed {
            key: Key::Char('a'),
            by: KeyBy::Screen,
        }),
    );
    assert!(typed(&mut state, &cx, "bc").jobs.is_empty());
    assert!(!lines(&state, &view, &cx).contains(&of(plain())));
    let (_, msg) = work(first.jobs.remove(0));
    let mut again = sent(&mut state, &cx, msg);
    let (_, msg) = work(again.jobs.remove(0));
    let _ = sent(&mut state, &cx, msg);
    assert!(lines(&state, &view, &cx).contains(&of(with("abc"))));
    assert!(!makes(&state, &view, &cx));
    assert!(refused(&pressed(&mut state, &cx, FilesPress::Make)));

    let enter = Typed {
        key: Key::Enter,
        by: KeyBy::Screen,
    };
    let _ = pressed(&mut state, &cx, FilesPress::PassKey(enter));
    let _ = typed(&mut state, &cx, "abd");
    assert!(lines(&state, &view, &cx).contains(&EN.pass_pair_differ.to_owned()));
    let fx = pressed(&mut state, &cx, FilesPress::PassKey(enter));
    assert!(fx.changes.is_empty(), "Enter makes nothing either");
    let back = Typed {
        key: Key::Backspace,
        by: KeyBy::Screen,
    };
    let _ = pressed(&mut state, &cx, FilesPress::PassKey(back));
    let _ = typed(&mut state, &cx, "c");

    let mut fx = pressed(&mut state, &cx, FilesPress::Make);
    let (any, reply) = changed(fx.changes.remove(0));
    let AnyChange::Session(session::Change::AddKey(add)) = any else {
        panic!("the key is asked for");
    };
    assert!(matches!(&add.key, session::KeyInput::Words(w) if w.as_str() == WORDS));
    assert_eq!(add.passphrase.as_ref().map(|p| p.as_str()), Some("abc"));
    let why = Err(faraday_keys::Refusal::SelfTest);
    let msg = reply(Done::Session(session::Done::AddKey(why))).0;
    let before = lines(&state, &view, &cx).len();
    let _ = sent(&mut state, &cx, msg);
    assert_eq!(lines(&state, &view, &cx).len(), before + 1, "and why");
    assert!(makes(&state, &view, &cx), "what was typed stays");
}

/// Invariant: Cancel, Files left (as a lock leaves it), the seed's file removed and a stick put in each end the sheet with its seed and its passphrase, and an answer that comes after does nothing.
/// Regression: A passphrase typed for one seed stood in the sheet opened next, or the wallet was made of a sheet the person had cancelled.
/// Owner: app
#[test]
fn every_way_the_sheet_ends_forgets_the_same() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("seed.txt", FileKind::Words);
    let stick = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    let file = inbox(&view)[0];
    let giving = giving(
        &view,
        Found {
            seeds: vec![seed(vec![file], plain())],
            ..Found::default()
        },
    );
    let mut cx = view.ctx();
    cx.view.session = &giving;
    let gone = Changed::Session(Told::FileGone(file));
    for way in 0..4 {
        let mut state = Files::start(&mut Carried::empty(), &cx).0;
        on_seed(&mut state, &cx, file, WORDS);
        // The key is asked for and not answered.
        let mut fx = pressed(&mut state, &cx, FilesPress::Make);
        let (_, reply) = changed(fx.changes.remove(0));
        let late = reply(Done::Session(session::Done::AddKey(Err(
            faraday_keys::Refusal::Duplicate(plain()),
        ))))
        .0;
        let _ = pressed(&mut state, &cx, FilesPress::Pass(Pass::Box(Which::First)));
        let _ = typed(&mut state, &cx, "abc");
        assert!(state.holds().typed);
        match way {
            0 => drop(pressed(&mut state, &cx, FilesPress::Close)),
            1 => drop(sent(&mut state, &cx, Msg::Left)),
            2 => drop(Files::notice(&mut state, &Notice::Shared(&gone), &cx)),
            _ => {
                let mut cx = stick.ctx();
                cx.view.session = &giving;
                let sticks = Notice::Facts(FactsChanged::Sticks);
                drop(Files::notice(&mut state, &sticks, &cx));
            }
        }
        assert!(sheet(&state, &view, &cx).is_none(), "way {way}");
        assert!(!state.holds().typed, "way {way}");
        let fx = sent(&mut state, &cx, late);
        assert!(fx.changes.is_empty() && fx.outs.is_empty(), "way {way}");
        on_seed(&mut state, &cx, file, WORDS);
        assert!(makes(&state, &view, &cx), "nothing is typed: way {way}");
    }
}

/// Invariant: Where the passphrase makes a key a wallet here names, the sheet says so and Make loads that wallet, not another of the key, a key held already included.
/// Regression: The wallet was looked for by the seed's own fingerprint, so a passphrase whose key was loaded made a second wallet. (main c01bac0e2)
/// Owner: app
#[test]
fn a_key_a_wallet_here_names_loads_that_wallet() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("seed.txt", FileKind::Words)
        .with_inbox_file("savings.txt", FileKind::Wallet);
    let files = inbox(&view);
    let giving = giving(
        &view,
        Found {
            seeds: vec![seed(vec![files[0]], plain())],
            wallets: vec![FoundWallet {
                name: Text::of("Savings"),
                descriptor: Text::of("d"),
                files: vec![files[1]],
                keys: vec![with("a")],
                shape: Text::of("Single key"),
                needed: 1,
                seeds_here: 0,
                loaded: None,
            }],
            ..Found::default()
        },
    );
    let mut cx = view.ctx();
    cx.view.session = &giving;
    let mut state = Files::start(&mut Carried::empty(), &cx).0;
    on_seed(&mut state, &cx, files[0], WORDS);
    let named = |state: &State| {
        lines(state, &view, &cx)
            .iter()
            .any(|l| l.contains("Savings"))
    };
    assert!(!named(&state));
    let _ = pressed(&mut state, &cx, FilesPress::Pass(Pass::Box(Which::First)));
    let mut fx = typed(&mut state, &cx, "a");
    let (_, msg) = work(fx.jobs.remove(0));
    let _ = sent(&mut state, &cx, msg);
    assert!(named(&state));
    let _ = pressed(&mut state, &cx, FilesPress::Pass(Pass::Box(Which::Again)));
    let _ = typed(&mut state, &cx, "a");
    let mut fx = pressed(&mut state, &cx, FilesPress::Make);
    let (_, reply) = changed(fx.changes.remove(0));
    let held = Err(faraday_keys::Refusal::Duplicate(with("a")));
    let mut fx = sent(
        &mut state,
        &cx,
        reply(Done::Session(session::Done::AddKey(held))).0,
    );
    assert!(sheet(&state, &view, &cx).is_none());
    assert_eq!(fx.changes.len(), 1);
    let (any, _) = changed(fx.changes.remove(0));
    assert!(matches!(
        any,
        AnyChange::Session(session::Change::ReadFile(f)) if f.0 == files[1]
    ));
}

/// Invariant: A codex32 secret's sheet asks for no passphrase, and a SLIP-39 share's takes SLIP-39's own and makes the key of the share with it.
/// Regression: A passphrase was typed for a seed that takes none and dropped, or a share was read as BIP-39 words and refused.
/// Owner: app
#[test]
fn a_share_that_is_a_whole_seed_takes_its_own_passphrase_or_none() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("codex32.txt", FileKind::SeedPart)
        .with_inbox_file("slip39.txt", FileKind::SeedPart);
    let files = inbox(&view);
    let giving = giving(
        &view,
        Found {
            seeds: vec![
                seed(vec![files[0]], Fingerprint([1; 4])),
                seed(vec![files[1]], Fingerprint([2; 4])),
            ],
            ..Found::default()
        },
    );
    let mut cx = view.ctx();
    cx.view.session = &giving;
    let mut state = Files::start(&mut Carried::empty(), &cx).0;
    let fields = |state: &State| {
        let all = lines(state, &view, &cx);
        all.iter().filter(|l| *l == "field").count()
    };
    // BIP 93's test vector 1.
    let codex = "ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw";
    on_seed(&mut state, &cx, files[0], codex);
    assert_eq!(fields(&state), 0);
    assert!(makes(&state, &view, &cx));

    // SLIP-39's test vector 1, whose passphrase is TREZOR.
    let share = "duckling enlarge academic academic agency result length solution fridge kidney coal piece deal husband erode duke ajar critical decision keyboard";
    on_seed(&mut state, &cx, files[1], share);
    assert_eq!(fields(&state), 2);
    let _ = pressed(&mut state, &cx, FilesPress::Pass(Pass::Box(Which::First)));
    let mut first = typed(&mut state, &cx, "T");
    let _ = typed(&mut state, &cx, "REZOR");
    let (_, msg) = work(first.jobs.remove(0));
    let mut again = sent(&mut state, &cx, msg);
    let (_, msg) = work(again.jobs.remove(0));
    let _ = sent(&mut state, &cx, msg);
    // The vector's master secret, as the key it makes.
    let c = faraday_app_test::test_compute();
    let secret = [
        0xbb, 0x54, 0xaa, 0xc4, 0xb8, 0x9d, 0xc8, 0x68, 0xba, 0x37, 0xd9, 0xcc, 0x21, 0xb2, 0xce,
        0xce,
    ];
    let made = faraday_keys::identity::fingerprint_of_seed(c, &secret).expect("a seed");
    assert!(lines(&state, &view, &cx).contains(&faraday_keys::fp_text(made).to_string()));
}

/// Invariant: An account key's sheet makes a watch-only wallet of the kind its path says, or of the kind chosen where it says none, with a stick in too; the session's refusal is on the sheet and the wallet made is said.
/// Regression: The row had no press, so an account key brought on a stick could not be watched from Files; or the wallet made was of another kind than its path's, with other addresses.
/// Owner: app
#[test]
fn an_account_key_is_made_a_watch_only_wallet() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_stick_attached()
        .with_inbox_file("bip84.txt", FileKind::Key)
        .with_inbox_file("other.txt", FileKind::Key);
    let files = inbox(&view);
    let of = |file, key: &str, path: &str| FoundXpub {
        key: Text::of(key),
        fingerprint: Fingerprint([0x73, 0xc5, 0xda, 0x0a]),
        path: Text::of(path),
        files: vec![file],
    };
    let other = ACCOUNT.replace("84h/0h/0h", "9h/0h/0h");
    let giving = giving(
        &view,
        Found {
            xpubs: vec![
                of(files[0], ACCOUNT, "m/84h/0h/0h"),
                of(files[1], &other, "m/9h/0h/0h"),
            ],
            ..Found::default()
        },
    );
    let mut cx = view.ctx();
    cx.view.session = &giving;
    let mut state = Files::start(&mut Carried::empty(), &cx).0;
    let asked = |state: &mut State| {
        let mut fx = pressed(state, &cx, FilesPress::Make);
        let (any, reply) = changed(fx.changes.remove(0));
        let AnyChange::Session(session::Change::AddWallet(add)) = any else {
            panic!("a wallet is asked for");
        };
        (add, reply)
    };

    let _ = sent(&mut state, &cx, Msg::MakeWatchOnly(files[0]));
    let (_, presses) = sheet(&state, &view, &cx).expect("the sheet");
    assert!(!presses.iter().any(|p| matches!(p, FilesPress::Kind(_))));
    let (add, reply) = asked(&mut state);
    let c = faraday_app_test::test_compute();
    let first = add
        .policy
        .address_at(c, faraday_bip::keys::Network::Mainnet, false, 0)
        .expect("an address");
    // BIP 84's first receive address of the account.
    assert_eq!(
        first.to_string(),
        "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu"
    );
    let no = session::AddRefusal::Refused(faraday_keys::Refusal::Moving);
    let before = lines(&state, &view, &cx).len();
    let msg = reply(Done::Session(session::Done::AddWallet(Err(no)))).0;
    let _ = sent(&mut state, &cx, msg);
    assert_eq!(lines(&state, &view, &cx).len(), before + 1);

    let _ = sent(&mut state, &cx, Msg::MakeWatchOnly(files[1]));
    let _ = pressed(&mut state, &cx, FilesPress::Kind(Kind::Taproot));
    let (add, reply) = asked(&mut state);
    assert_eq!(
        add.policy
            .address_at(c, faraday_bip::keys::Network::Mainnet, false, 0)
            .expect("an address")
            .to_string()
            .get(..4),
        Some("bc1p")
    );
    let id = faraday_kernel::WalletId::minted(3);
    let msg = reply(Done::Session(session::Done::AddWallet(Ok(id)))).0;
    let fx = sent(&mut state, &cx, msg);
    assert_eq!(said(&view, &fx).len(), 1);
    assert!(matches!(fx.outs.as_slice(), [crate::Out::WalletMade(w)] if *w == id));
    assert!(sheet(&state, &view, &cx).is_none());
}

/// Invariant: A seed of several files opens the sheet on all of them: with no passphrase typed the key is of the one kept beside the words, with one typed it is of that one, a set of SLIP-39 shares takes its own, and its key may load with no wallet only while nothing is typed.
/// Regression: The row only loaded the key, so a split seed with a SLIP-39 passphrase could not be reached from Files, or a passphrase typed was dropped by Load.
/// Owner: app
#[test]
fn a_seed_of_several_files_is_made_a_wallet_as_one_file_is() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("words.txt", FileKind::Words)
        .with_inbox_file("passphrase-0a0b0c0d.txt", FileKind::Text)
        .with_inbox_file("share-1.txt", FileKind::SeedPart)
        .with_inbox_file("share-2.txt", FileKind::SeedPart);
    let files = inbox(&view);
    let split = Fingerprint([2; 4]);
    let giving = giving(
        &view,
        Found {
            seeds: vec![
                seed(vec![files[0], files[1]], with("kept")),
                seed(vec![files[2], files[3]], split),
            ],
            ..Found::default()
        },
    );
    let mut cx = view.ctx();
    cx.view.session = &giving;
    let mut state = Files::start(&mut Carried::empty(), &cx).0;
    let open = |state: &mut State, file, of, texts: [&str; 2]| {
        let mut fx = sent(state, &cx, Msg::MakeWallet(file, of));
        for text in texts {
            let (any, reply) = changed(fx.changes.remove(0));
            assert!(matches!(
                any,
                AnyChange::Session(session::Change::ReadFile(_))
            ));
            let bytes = Bytes::new(text.as_bytes().to_vec());
            let msg = reply(Done::Session(session::Done::ReadFile(Ok(bytes)))).0;
            fx = sent(state, &cx, msg);
        }
        assert!(fx.changes.is_empty());
    };
    let asked = |state: &mut State| {
        let mut fx = pressed(state, &cx, FilesPress::Make);
        let (any, _) = changed(fx.changes.remove(0));
        let AnyChange::Session(session::Change::AddKey(add)) = any else {
            panic!("the key is asked for");
        };
        add
    };
    let load = |state: &State| {
        let (_, presses) = sheet(state, &view, &cx).expect("the sheet is up");
        presses.contains(&FilesPress::LoadAlone)
    };
    // One passphrase in both fields, the key it makes worked out.
    let fill = |state: &mut State, pass: &str| {
        for which in [Which::First, Which::Again] {
            let _ = pressed(state, &cx, FilesPress::Pass(Pass::Box(which)));
            let mut chars = pass.chars();
            let first: String = chars.by_ref().take(1).collect();
            let mut fx = typed(state, &cx, &first);
            let _ = typed(state, &cx, chars.as_str());
            while let Some(job) = fx.jobs.pop() {
                fx = sent(state, &cx, work(job).1);
            }
        }
    };

    open(&mut state, files[0], with("kept"), [WORDS, "kept\n"]);
    assert!(load(&state));
    let add = asked(&mut state);
    assert_eq!(add.passphrase.as_ref().map(|p| p.as_str()), Some("kept"));
    open(&mut state, files[0], with("kept"), [WORDS, "kept\n"]);
    fill(&mut state, "other");
    assert!(!load(&state));
    assert!(refused(&pressed(&mut state, &cx, FilesPress::LoadAlone)));
    let add = asked(&mut state);
    assert_eq!(add.passphrase.as_ref().map(|p| p.as_str()), Some("other"));

    // SLIP-39's test vector of a 2 of 3 set, whose passphrase is TREZOR.
    let shares = [
        "shadow pistol academic always adequate wildlife fancy gross oasis cylinder mustang wrist rescue view short owner flip making coding armed",
        "shadow pistol academic acid actress prayer class unknown daughter sweater depict flip twice unkind craft early superior advocate guest smoking",
    ];
    open(&mut state, files[2], split, shares);
    fill(&mut state, "TREZOR");
    let secret = [
        0xb4, 0x3c, 0xeb, 0x7e, 0x57, 0xa0, 0xea, 0x87, 0x66, 0x22, 0x16, 0x24, 0xd0, 0x1b, 0x08,
        0x64,
    ];
    let c = faraday_app_test::test_compute();
    let made = faraday_keys::identity::fingerprint_of_seed(c, &secret).expect("a seed");
    assert!(lines(&state, &view, &cx).contains(&faraday_keys::fp_text(made).to_string()));
    let add = asked(&mut state);
    assert!(matches!(&add.key, session::KeyInput::Shares(s) if s.len() == 2));
    assert_eq!(add.passphrase.as_ref().map(|p| p.as_str()), Some("TREZOR"));

    // Load with nothing typed is the loader's, by the seed.
    open(&mut state, files[2], split, shares);
    let fx = pressed(&mut state, &cx, FilesPress::LoadAlone);
    assert!(matches!(fx.thens.as_slice(), [Msg::LoadTogether(f)] if *f == split));
    assert!(sheet(&state, &view, &cx).is_none());
}

/// Invariant: The answer a cancelled sheet still had coming is not taken by the sheet opened after it, whose own job stands for its own key.
/// Regression: Each sheet counted its waits from one again, so the next seed's sheet showed the key of the seed before it and Make added another.
/// Owner: app
#[test]
fn a_late_answer_of_a_closed_sheet_is_not_the_next_ones() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("one.txt", FileKind::Words)
        .with_inbox_file("two.txt", FileKind::Words);
    let files = inbox(&view);
    let giving = giving(
        &view,
        Found {
            seeds: vec![
                seed(vec![files[0]], plain()),
                seed(vec![files[1]], Fingerprint([2; 4])),
            ],
            ..Found::default()
        },
    );
    let mut cx = view.ctx();
    cx.view.session = &giving;
    let mut state = Files::start(&mut Carried::empty(), &cx).0;
    let begun = |state: &mut State, file, pass: &str| {
        on_seed(state, &cx, file, WORDS);
        let _ = pressed(state, &cx, FilesPress::Pass(Pass::Box(Which::First)));
        typed(state, &cx, pass).jobs.remove(0)
    };
    let shown = |state: &State, pass| {
        lines(state, &view, &cx).contains(&faraday_keys::fp_text(with(pass)).to_string())
    };
    let first = begun(&mut state, files[0], "a");
    let _ = pressed(&mut state, &cx, FilesPress::Close);
    let second = begun(&mut state, files[1], "b");
    let _ = sent(&mut state, &cx, work(first).1);
    assert!(!shown(&state, "a"));
    let _ = sent(&mut state, &cx, work(second).1);
    assert!(shown(&state, "b"));
}

/// Invariant: Load on the sheet of a seed held only as key lines reads one of them and asks for its key.
/// Regression: Load was offered for such a seed and then refused as a file that is not there, though Make beside it worked.
/// Owner: app
#[test]
fn load_reads_a_seed_held_as_key_lines() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("xprv.txt", FileKind::KeyLine)
        .with_inbox_file("hex.txt", FileKind::KeyLine);
    let files = inbox(&view);
    let of = Fingerprint([3; 4]);
    let giving = giving(
        &view,
        Found {
            seeds: vec![seed(files.clone(), of)],
            ..Found::default()
        },
    );
    let mut cx = view.ctx();
    cx.view.session = &giving;
    let mut state = Files::start(&mut Carried::empty(), &cx).0;
    let line = "000102030405060708090a0b0c0d0e0f";
    let fx = sent(&mut state, &cx, Msg::MakeWallet(files[0], of));
    read(&mut state, &cx, fx, line);
    let mut fx = pressed(&mut state, &cx, FilesPress::LoadAlone);
    let mut fx = sent(&mut state, &cx, fx.thens.remove(0));
    assert!(!refused(&fx));
    let (any, reply) = changed(fx.changes.remove(0));
    assert!(matches!(
        any,
        AnyChange::Session(session::Change::ReadFile(f)) if f.0 == files[0]
    ));
    let bytes = Bytes::new(line.as_bytes().to_vec());
    let msg = reply(Done::Session(session::Done::ReadFile(Ok(bytes)))).0;
    let mut fx = sent(&mut state, &cx, msg);
    let (any, _) = changed(fx.changes.remove(0));
    assert!(matches!(
        any,
        AnyChange::Session(session::Change::AddKey(add)) if matches!(add.key, session::KeyInput::Seed(_))
    ));
}

/// Invariant: The wallet made of a seed is the standard one of the kind on the sheet: its first address is BIP 84's published one for the kind it opens with, and BIP 86's once Taproot is pressed.
/// Regression: A kind took another kind's account path, so the wallet had the right name and addresses no other wallet finds for the seed.
/// Owner: app
#[test]
fn a_seeds_wallet_has_the_published_addresses_of_its_kind() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("seed.txt", FileKind::Words)
        .with_key(faraday_testkit::TestSeed {
            name: "BIP 84",
            words: WORDS,
        });
    let file = inbox(&view)[0];
    let giving = giving(
        &view,
        Found {
            seeds: vec![seed(vec![file], plain())],
            ..Found::default()
        },
    );
    let mut cx = view.ctx();
    cx.view.session = &giving;
    let first = |press: Option<Kind>| {
        let mut state = Files::start(&mut Carried::empty(), &cx).0;
        on_seed(&mut state, &cx, file, WORDS);
        if let Some(kind) = press {
            let kind = FilesPress::Kind(kind);
            let (_, offered) = sheet(&state, &view, &cx).expect("the sheet is up");
            assert!(offered.contains(&kind));
            let _ = pressed(&mut state, &cx, kind);
        }
        let mut fx = pressed(&mut state, &cx, FilesPress::Make);
        let (_, reply) = changed(fx.changes.remove(0));
        // The key is held already: it is the one the wallet is made of.
        let held = Err(faraday_keys::Refusal::Duplicate(plain()));
        let msg = reply(Done::Session(session::Done::AddKey(held))).0;
        let mut fx = sent(&mut state, &cx, msg);
        let (any, _) = changed(fx.changes.remove(0));
        let AnyChange::Session(session::Change::AddWallet(add)) = any else {
            panic!("a wallet is asked for");
        };
        let c = faraday_app_test::test_compute();
        let network = faraday_bip::keys::Network::Mainnet;
        let address = add.policy.address_at(c, network, false, 0);
        address.expect("an address").to_string()
    };
    assert_eq!(first(None), "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu");
    assert_eq!(
        first(Some(Kind::Taproot)),
        "bc1p5cyxnuxmeuwuvkwfem96lqzszd02n6xdcjrs20cac6yqjjwudpxqkedrcr"
    );
}
