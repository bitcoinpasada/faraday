//! Answers, scans and notes that cross from one child to another, or out of the area and back.

use faraday_app_test::{TestView, done, seen};
use faraday_bip::keys::Network;
use faraday_kernel::session::{self, Followed};
use faraday_kernel::shared::{AnyChange, Done, vaults};
use faraday_kernel::vaults::PlanChange;
use faraday_kernel::{Carried, Ctx, Feature, FlowMsg, Route, ScanFor, WalletId};
use faraday_key_making::{Msg as Making, Press as MakingPress, Way};
use faraday_text::Text;
use faraday_text::secret::SecretText;

use super::{check_field, create, settle, spending, vault_no};
use crate::update::{create_out, restore_out, wallets_out};
use crate::{Ask, Asker, Msg, Out, Page, State, Wallets};

/// The `n`th key of the test kit's Savings wallet: a testnet multisig account key with its origin.
fn testnet_key(n: usize) -> String {
    let wallet = faraday_testkit::savings();
    let key = wallet.split(',').nth(n + 1).unwrap_or_default();
    key.split("/<").next().unwrap_or_default().to_owned()
}

/// Make a new wallet at the Keys card of a multisig of its default quorum.
fn at_keys(cx: &Ctx<'_>) -> State {
    let mut state = Wallets::start(&mut Carried::empty(), cx).0;
    let kind = faraday_create::Press::Kind(faraday_create::NewKind::Multi.index());
    for m in [vault_no(), create(kind), Msg::Create(FlowMsg::Forward)] {
        let _ = settle(&mut state, m, cx);
    }
    state
}

/// Runs a message and what it queues, answering each session change with `answer`.
fn answering(state: &mut State, msg: Msg, cx: &Ctx<'_>, answer: fn() -> session::Done) {
    let mut waiting = vec![msg];
    while let Some(msg) = waiting.pop() {
        let fx = seen(Wallets::update(state, msg, cx));
        waiting.extend(fx.thens);
        for change in fx.changes {
            waiting.push(done(change, Done::Session(answer())));
        }
    }
}

/// Key `slot`'s Scan asked, and the camera reading `key`.
fn scanned_for_slot(
    state: &mut State,
    slot: u8,
    key: &str,
    cx: &Ctx<'_>,
    follow: fn() -> session::Done,
) {
    let ask = Msg::Asked(Ask::Scan(Asker::Create, ScanFor::SlotKey(slot)));
    let _ = settle(state, ask, cx);
    answering(state, Msg::Scanned(SecretText::of(key)), cx, follow);
}

fn same() -> session::Done {
    session::Done::Follow(Ok(Followed::Same))
}

/// Invariant: A cosigner's key that a key slot's Scan read as text stands in the wallet being made: with a key read for each slot the wallet waits for none.
/// Regression: The area dropped the text of a scan Make a new wallet asked for, so the slot stayed empty.
/// Owner: app
#[test]
fn a_key_scanned_for_a_slot_stands_in_it() {
    let view = TestView::device_on(Network::Testnet);
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let kind = faraday_create::Press::Kind(faraday_create::NewKind::Multi.index());
    let two_keys = create(faraday_create::Press::N(-1));
    for m in [
        vault_no(),
        create(kind),
        two_keys,
        Msg::Create(FlowMsg::Forward),
    ] {
        let _ = settle(&mut state, m, &cx);
    }
    scanned_for_slot(&mut state, 1, &testnet_key(0), &cx, same);
    assert!(state.awaits_cosigner(), "the second slot still waits");
    scanned_for_slot(&mut state, 2, &testnet_key(1), &cx, same);
    assert!(!state.awaits_cosigner());
}

/// Invariant: A cosigner's key of another network is carried across the move to it, and the next build opens Make a new wallet.
/// Regression: The area left Make a new wallet out of what it carries at a lock, or dropped what its start tells, so the key scanned before the move was gone.
/// Owner: app
#[test]
fn a_cosigner_carried_across_a_move_opens_make_a_new_wallet() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = at_keys(&cx);
    scanned_for_slot(&mut state, 1, &testnet_key(0), &cx, || {
        session::Done::Follow(Ok(Followed::Moves(Network::Testnet)))
    });
    let mut carried = Carried::empty();
    Wallets::carry(&mut state, &mut carried);
    let moved = TestView::device_on(Network::Testnet);
    let (_, fx) = Wallets::start(&mut carried, &moved.ctx());
    assert!(matches!(
        seen(fx).outs.as_slice(),
        [Out::Open(Page::Create)]
    ));
}

/// Make a new wallet on Check of the two-key wallet it has just added.
fn wallet_made(cx: &Ctx<'_>, held: &super::Held) -> State {
    let mut state = Wallets::start(&mut Carried::empty(), cx).0;
    make_wallet(&mut state, cx, held);
    state
}

/// The two-key wallet made on `state`, whose Make a new wallet asks its first question.
fn make_wallet(state: &mut State, cx: &Ctx<'_>, held: &super::Held) {
    let kind = faraday_create::Press::Kind(faraday_create::NewKind::Multi.index());
    for m in [
        vault_no(),
        create(kind),
        create(faraday_create::Press::N(-1)),
        Msg::Create(FlowMsg::Forward),
    ] {
        let _ = settle(state, m, cx);
    }
    for slot in [0, 1] {
        let key = held.keys.info(usize::from(slot)).map(|k| k.fingerprint);
        let here = faraday_create::Press::SlotHere(slot, key.expect("a key"));
        let _ = settle(state, create(here), cx);
    }
    answering(state, Msg::Create(FlowMsg::Forward), cx, || {
        session::Done::AddWallet(Ok(WalletId::minted(0)))
    });
}

/// Invariant: Move the money on a wallet's chart opens Make a new wallet, and the wallet made there offers to move the first one's money, which opens Spend from a backup on it.
/// Regression: Nothing told Make a new wallet whose money moves, so the wallet made to move it to never offered the move.
/// Owner: app
#[test]
fn the_charts_move_of_the_money_ends_at_the_new_wallets_own() {
    let held = spending();
    let view = TestView::device_on(Network::Testnet).with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.session = &held;
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let from = WalletId::minted(0);
    let Route::To(begin) = wallets_out(faraday_wallets::Out::MoveMoney(from)) else {
        panic!("the area begins it");
    };
    let outs = settle(&mut state, begin, &cx);
    assert!(matches!(outs.as_slice(), [Out::Open(Page::Create)]));
    make_wallet(&mut state, &cx, &held);
    let moves = create(faraday_create::Press::MoveMoney);
    assert!(Wallets::refuses(&state, &moves, &cx.view).is_none());
    assert!(!settle(&mut state, moves, &cx).is_empty());
}

/// Invariant: Once Back up is begun on the wallet just made, from the wallet's page, from Make a new wallet's Check or from Restore's end card, Make a new wallet offers to take it back no more.
/// Regression: Make a new wallet heard only of a Back up begun from its own Check, so Change stayed offered and took back a wallet whose keys were already written down.
/// Owner: app
#[test]
fn back_up_begun_on_the_wallet_made_takes_its_change_away() {
    let held = spending();
    let view = TestView::device_on(Network::Testnet).with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.session = &held;
    let wallet = WalletId::minted(0);
    for begin in [
        wallets_out(faraday_wallets::Out::BackUp(wallet)),
        create_out(faraday_create::Out::Checked { wallet }),
        restore_out(faraday_restore::Out::BackUp(wallet)),
    ] {
        let Route::To(begin) = begin else {
            panic!("Back up begins");
        };
        let mut state = wallet_made(&cx, &held);
        let change = create(faraday_create::Press::TakeBack);
        assert!(Wallets::refuses(&state, &change, &cx.view).is_none());
        let _ = settle(&mut state, begin, &cx);
        assert!(Wallets::refuses(&state, &change, &cx.view).is_some());
    }
}

/// Invariant: The device check's answer to Show on Make a new wallet's card goes back to Make a new wallet, which then shows the words.
/// Regression: The answer to Make a new wallet's ask was given to no child, so the words of a new key never showed.
/// Owner: app
#[test]
fn the_device_checks_answer_to_the_cards_show_goes_back_to_it() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let kind = faraday_create::Press::Kind(faraday_create::NewKind::NativeSegwit.index());
    let making = |p| create(faraday_create::Press::Making(p));
    let drawn = Making::Drawn(Ok(faraday_port::bytes::Bytes::new(vec![9; 32])));
    for m in [
        vault_no(),
        create(kind),
        create(faraday_create::Press::Backup(
            faraday_create::backup_forms()[0].code(),
        )),
        making(MakingPress::Words(12)),
        making(MakingPress::Typing(false)),
        create(faraday_create::Press::OtherWays),
        making(MakingPress::Way(Way::Device.index())),
        making(MakingPress::Draw),
        Msg::Create(FlowMsg::Own(faraday_create::Own::Making(drawn))),
        making(MakingPress::Finish),
    ] {
        let _ = settle(&mut state, m, &cx);
    }
    let outs = settle(&mut state, making(MakingPress::Show), &cx);
    let [Out::Reveal(gate)] = outs.as_slice() else {
        panic!("Show asks the device check: {}", outs.len());
    };
    let _ = settle(&mut state, Msg::Cleared(*gate), &cx);
    // Shown, the same press is Hide and asks nothing; not shown, it would ask again.
    assert!(settle(&mut state, making(MakingPress::Show), &cx).is_empty());
}

/// Invariant: A note the chart makes on a wallet whose plan the Backups list recorded carries that plan, for the current vault to keep where no open vault has it.
/// Regression: The area sent the note without the recorded plan, so a vault that holds no plan of the wallet kept none with the note.
/// Owner: app
#[test]
fn a_note_carries_the_plan_the_backups_list_recorded() {
    const PLAN: &str = "seeds 1000\nplaces 3\nsplit 1\nwallet 1000\nsoftware 01100\nform 10\nomit 1\nvault 0 100\nsticks 0 000\nspot place0 w0 share0\nspot place1 share1\nspot place2 share2\nspot files wallet\n";
    let held = super::ticks_wait::savings(true);
    let view = TestView::device();
    let mut cx = view.ctx();
    cx.view.session = &held;
    cx.view.mode.network = Network::Testnet;
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let record = faraday_backups_list::Record {
        id: Text::of(&held.wallets[0].policy.id().to_hex()),
        answers: Text::of(PLAN),
        ..Default::default()
    };
    state.backups_list.area_mut().set_records(vec![record]);
    let note = faraday_wallets::NoteChange::Holder([1, 2, 3, 4], Text::of("Alice"));
    let fx = seen(Wallets::update(
        &mut state,
        Msg::Notes(WalletId::minted(0), note),
        &cx,
    ));
    let carried = fx
        .changes
        .into_iter()
        .map(|c| match faraday_app_test::changed(c).0 {
            AnyChange::Vaults(vaults::Change::Plan(vaults::Plan(change))) => {
                matches!(*change, PlanChange::Notes(n) if n.plan.is_some())
            }
            _ => false,
        })
        .collect::<Vec<_>>();
    assert_eq!(carried, [true]);
}

/// Invariant: A scan asked before the page was left reaches no child.
/// Regression: The area kept its record of the ask across a page left, so a late code was read into the page.
/// Owner: app
#[test]
fn a_scan_asked_before_the_page_was_left_reaches_no_child() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let ask = Msg::Asked(Ask::Scan(Asker::Check, ScanFor::Address));
    for m in [ask, Msg::Left, Msg::Scanned(SecretText::of("scanned"))] {
        let _ = settle(&mut state, m, &cx);
    }
    assert_eq!(check_field(&view, &state).0, "");
}

/// Invariant: Seed words a file holds, taken by Spend from a backup, are not read while keys may not load.
/// Regression: The area sent the file to be read whatever the state of the key store, before the self-test passed.
/// Owner: app
#[test]
fn a_words_file_waits_until_keys_may_load() {
    let reads = |view: TestView| {
        let view = view.with_inbox_file("words.txt", session::FileKind::Text);
        let cx = view.ctx();
        let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
        let file = cx.view.session.inbox()[0].id;
        seen(Wallets::update(&mut state, Msg::SpendWords(file), &cx))
            .changes
            .len()
    };
    assert_eq!(reads(TestView::device()), 0);
    assert_eq!(reads(TestView::device().with_selftest_passed()), 1);
}

/// Invariant: Type the words instead goes to Spend from a backup only where its scan is the one waiting.
/// Regression: The area gave the press to Spend whatever had asked for the scan, so Add a key opened over another page's scan.
/// Owner: app
#[test]
fn type_the_words_instead_reaches_spend_only_for_its_own_scan() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    for (who, typed) in [(Asker::Restore, false), (Asker::SpendBackup, true)] {
        let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
        let ask = Msg::Asked(Ask::Scan(who, ScanFor::Any));
        let _ = settle(&mut state, ask, &cx);
        let outs = settle(&mut state, Msg::TypeWords, &cx);
        assert_eq!(matches!(outs.as_slice(), [Out::TypeSeed]), typed);
    }
}

/// The description made for a stick at a place.
fn stick_file() -> faraday_present::wallet_files::StickFile {
    faraday_present::wallet_files::StickFile {
        what: faraday_plan::What::WalletFile(1),
        name: Text::of("savings-descriptor.txt"),
        sha: Some([6; 32]),
        reads: None,
    }
}

/// Invariant: Back up's Lock and write hands its flow the whole checklist: the wallet, what it opens and every mark as Back up had them.
/// Regression: One mark or list is handed over as another, so after the unlock an item done shows as not done, or the other way round.
/// Owner: app
#[test]
fn lock_and_write_hands_the_flow_the_checklist_as_it_is() {
    let shape = faraday_plan::Shape {
        m: 2,
        paths: Vec::new(),
        keys: 3,
        seeds: Vec::new(),
        splits: true,
        vaults: 1,
        seed_alone_fails: true,
        text_files: false,
        silent: false,
        said: false,
    };
    let answers = faraday_plan::Answers::defaults(&shape);
    let wallet = super::ticks_wait::savings(true).wallets[0].policy.id();
    let given = faraday_backup::Handover {
        shape: shape.clone(),
        answers: answers.clone(),
        checksum: Text::of("qwer1234"),
        id: wallet,
        same: Text::of("same"),
        name: Text::of("Savings"),
        held: vec![faraday_bip::keys::Fingerprint([1, 2, 3, 4])],
        base: vec![Text::of("base")],
        shares: vec![None, Some(Text::of("share"))],
        opens: vec![faraday_backup::HandedVault {
            number: 1,
            id: [7; 32],
            file: Text::of("v.fvault"),
            before: vec![Text::of("before")],
            others: vec![Text::of("other")],
        }],
        public: vec![(Text::of("savings-backup.pdf"), [5; 32])],
        seed_files: vec![Text::of("seed-words.txt")],
        stick_files: vec![stick_file()],
        printed: true,
        shown: false,
        envelopes: true,
        typed: vec![1],
        scanned: vec![2],
        phrased: vec![3],
        kef: vec![4],
        parts: vec![(5, 6)],
        files: vec![faraday_plan::Item::Sheets],
    };
    let out = faraday_backup::Out::LockAndWrite(Box::new(given));
    let Route::To(Msg::BackupFlow(FlowMsg::Own(faraday_backup_flow::Own::Wallet(to)))) =
        crate::update::backup_out(out)
    else {
        panic!("the checklist goes to the wallet's backup flow");
    };
    assert!(to.shape == shape && to.answers == answers);
    assert_eq!(
        (to.checksum.as_str(), to.same.as_str(), to.name.as_str()),
        ("qwer1234", "same", "Savings")
    );
    assert!(to.id == wallet);
    assert!(to.held == [faraday_bip::keys::Fingerprint([1, 2, 3, 4])]);
    assert!(to.base == [Text::of("base")]);
    assert!(to.shares == [None, Some(Text::of("share"))]);
    let [vault] = to.opens.as_slice() else {
        panic!("one vault");
    };
    assert_eq!((vault.number, vault.id), (1, [7; 32]));
    assert_eq!(vault.file.as_str(), "v.fvault");
    assert!(vault.before == [Text::of("before")] && vault.others == [Text::of("other")]);
    assert!(to.public == [(Text::of("savings-backup.pdf"), [5; 32])]);
    assert!(to.stick_files == [stick_file()]);
    assert!(to.seed_files == [Text::of("seed-words.txt")]);
    let marks = faraday_backup_flow::Marked {
        printed: true,
        shown: false,
        envelopes: true,
        typed: vec![1],
        scanned: vec![2],
        phrased: vec![3],
        kef: vec![4],
        parts: vec![(5, 6)],
        files: vec![faraday_plan::Item::Sheets],
    };
    assert!(to.marks == marks);
}

/// Invariant: Make on a wallet's Public files goes on as the press it is before the wallet's Lock and write and for a wallet with no backup, and past it as the plan's: with as many keys left off as its answers say.
/// Regression: Public files knew nothing of the backup, so shares made again past the lock were not the plan's.
/// Owner: app
#[test]
fn make_past_the_lock_is_the_plans() {
    use faraday_plan::{At, Spot, Tag, What};
    use faraday_public_files::{Msg as Files, Press, PublicFile};
    let held = super::ticks_wait::savings(true);
    let view = TestView::device_on(Network::Testnet);
    let mut cx = view.ctx();
    cx.view.session = &held;
    let wallet = &held.wallets[0];
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let _ = Wallets::update(&mut state, Msg::PublicFiles(Files::Open(wallet.id)), &cx);
    let press = || Files::Press(Press::Make(PublicFile::SplitShares));
    let plans = |state: &State| match crate::update::as_planned(state, press(), &cx) {
        Files::AsPlanned(PublicFile::SplitShares, omit) => Some(omit),
        Files::Press(Press::Make(PublicFile::SplitShares)) => None,
        _ => panic!("the press, or the plan's"),
    };
    assert_eq!(plans(&state), None);
    let seed = |name| faraday_plan::Seed {
        name: Text::of(name),
        here: true,
        shares: false,
        passphrase: false,
        electrum: false,
    };
    let shape = faraday_plan::Shape {
        m: 2,
        paths: Vec::new(),
        keys: 3,
        seeds: ["9a6a2580", "b2e35a7d"].map(seed).into(),
        splits: true,
        vaults: 0,
        seed_alone_fails: true,
        text_files: false,
        silent: false,
        said: false,
    };
    let mut answers = faraday_plan::Answers::defaults(&shape);
    answers.omit = 0;
    let holds = |at, what: Vec<What>| Spot {
        at,
        holds: what.into_iter().map(|w| (w, Tag::Sealed)).collect(),
    };
    answers.map = Some(vec![
        holds(At::Place(0), Vec::new()),
        holds(At::Stick(0, 0), vec![What::VaultStick(0)]),
        holds(At::Place(1), vec![What::words(1)]),
        holds(At::Vault(0), vec![What::Seed(0), What::Wallet]),
    ]);
    let handed = faraday_backup_flow::Handed {
        shape,
        answers,
        checksum: Text::of(wallet.policy.checksum()),
        id: wallet.policy.id(),
        same: Text::of(&"ab".repeat(16)),
        name: wallet.name.clone(),
        held: Vec::new(),
        base: vec![Text::of("9a6a2580"), Text::of("b2e35a7d")],
        shares: Vec::new(),
        opens: vec![faraday_backup_flow::HandedVault {
            number: 0,
            id: [9; 32],
            file: Text::of("home.kdbx"),
            before: Vec::new(),
            others: Vec::new(),
        }],
        public: Vec::new(),
        seed_files: Vec::new(),
        stick_files: Vec::new(),
        marks: faraday_backup_flow::Marked::default(),
    };
    let own = faraday_backup_flow::Own::Wallet(Box::new(handed));
    let _ = Wallets::update(&mut state, Msg::BackupFlow(FlowMsg::Own(own)), &cx);
    assert_eq!(plans(&state), None);
    let mut carried = Carried::empty();
    Wallets::carry(&mut state, &mut carried);
    let mut state = Wallets::start(&mut carried, &cx).0;
    let _ = Wallets::update(&mut state, Msg::PublicFiles(Files::Open(wallet.id)), &cx);
    assert_eq!(plans(&state), Some(0));
}
