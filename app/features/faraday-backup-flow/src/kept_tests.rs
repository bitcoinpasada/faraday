//! Backing up a key: what a flow keeps across a lock. It is read back from the carry, so every
//! malformed input is refused.

use faraday_app_test::{TestView, seen};
use faraday_bip::policy::WalletId;
use faraday_kernel::{AtLock, Carried, StepFlow};
use faraday_plan::Answers;
use faraday_port::bytes::Bytes;
use faraday_port::storage::Carry;
use faraday_port::storage::StickMake;
use faraday_present::wallet_files::ReadBack;
use faraday_text::Text;

use crate::BackupFlow;
use crate::flow_tests::{reading, writing};
use crate::holds::{HOLDS, Holds};
use crate::kept::{self, KEPT, Kept};
use crate::kind::{Kind, Step};
use crate::plan::{PublicOn, Target, VaultPlan};
use crate::sticks::{Bound, Confirm, Pick, Sealed, Slot, Subject, VaultRead, Written};
use crate::wallet::{Again, OnStick, SeedKept, WalletPart};

fn t(s: &str) -> Text {
    Text::of(s)
}

fn key() -> BackupFlow {
    BackupFlow::new(Kind::Gpg)
}

/// A key made, sealed and half written: the first stick is bound and written, the second bound.
fn made() -> BackupFlow {
    let mut f = key();
    f.made = true;
    f.subject = Some(Subject {
        id: t("ab12"),
        name: t("Alice"),
    });
    f.made_in = vec![0];
    f.plan.vaults[0].salt = Some([9; 32]);
    f.plan.vaults[0].file = Some(t("vault.fvault"));
    f.sealing = vec![Sealed {
        vault: 0,
        name: t("vault.fvault"),
        len: 12,
        sha: [3; 32],
    }];
    f.step = Step::Write;
    f.slots[0].files = vec![t("a.asc")];
    f.slots[0].bound = Some(Bound {
        label: t("STICK A"),
        make: StickMake::default(),
        serial: Some(7),
        listing: vec![(t("old.txt"), 40)],
        vaults: Vec::new(),
        free: Some(1000),
        at: Some(5),
        confirm: Confirm::Hold,
        picks: vec![(0, Pick::Over(t("vault.fvault")))],
        declined: vec![0],
        boot: true,
    });
    f.slots[0].written = Some(Written {
        stick: t(""),
        label: t("STICK A"),
        serial: Some(7),
        time: Some(99),
        files: vec![(t("a.asc"), [4; 32])],
    });
    f.slots[1].bound = Some(Bound {
        label: t("STICK B"),
        make: StickMake::default(),
        serial: None,
        listing: Vec::new(),
        vaults: Vec::new(),
        free: None,
        at: None,
        confirm: Confirm::Tap,
        picks: Vec::new(),
        declined: Vec::new(),
        boot: false,
    });
    f
}

/// [`made`] with every field a kept flow has set to something other than its default.
fn every_field() -> BackupFlow {
    let mut f = made();
    f.public = vec![t("pub.asc")];
    f.plan.places = vec![vec![0, 1], vec![0]];
    f.plan.vaults.push(VaultPlan {
        existing: true,
        file: None,
        salt: None,
        len: 9000,
        from: Some((1, t("found.kdbx"))),
        trying: Some(t("tried.kdbx")),
    });
    f.plan.vaults[0].len = 33_153;
    f.plan.together = vec![0];
    f.plan.joined = vec![(1, 0, 1)];
    f.plan.place_files = vec![1, 1];
    f.plan.files = true;
    f.plan.public = true;
    f.plan.public_at = 1;
    f.plan.public_on = PublicOn::Own;
    f.plan.public_stick = Some(Target::PlaceFiles(1));
    // The second place's stick was put off for the boot stick, and is not read yet.
    f.slots[1].bound = None;
    f.slots[1].boot = true;
    f.slots[1].later = true;
    if let Some(b) = f.slots[0].bound.as_mut() {
        b.vaults = vec![VaultRead {
            name: t("vault.fvault"),
            len: 12,
            sha: [3; 32],
        }];
        b.picks.push((1, Pick::New));
    }
    for target in [
        Target::PlaceFiles(1),
        Target::Another(1, None, 1),
        Target::Files,
        Target::Public,
    ] {
        f.slots.push(Slot::new(target));
    }
    f.sealing.push(Sealed {
        vault: 1,
        name: t("found.kdbx"),
        len: 9000,
        sha: [8; 32],
    });
    f
}

fn text_of(flows: &[&BackupFlow]) -> String {
    kept::encode(flows).as_str().to_owned()
}

fn decode(bytes: &[u8]) -> (Vec<BackupFlow>, usize) {
    kept::decode(bytes, &[], TestView::device().ctx().compute)
}

/// The flow `kept` resumes, after a lock that sealed no vault.
fn flow_of(kept: &Kept) -> (Option<BackupFlow>, usize) {
    kept.flow(&[], TestView::device().ctx().compute)
}

fn read(body: &str) -> (Vec<BackupFlow>, usize) {
    decode(body.as_bytes())
}

/// Invariant: A flow read back from the kept state is the flow that was kept: its step, every field of its plan, the made key, its public files, the sealed copies and, for each stick, what was read, what was written and whether the boot stick is to take it.
/// Regression: A line of the flow is left out of the encoding or read into the wrong field, so a lock loses a stick's written files and the key is written twice or not at all.
/// Owner: app
#[test]
fn a_flow_reads_back_as_it_was_kept() {
    let f = every_field();
    let (flows, dropped) = read(&text_of(&[&f]));
    assert_eq!(dropped, 0);
    let [g] = &flows[..] else { panic!("one flow") };
    assert_eq!(g.step, Step::Write);
    assert_eq!(g.plan, f.plan);
    assert_eq!(g.slots, f.slots);
    assert_eq!(g.subject, f.subject);
    assert_eq!(g.sealing, f.sealing);
    assert_eq!(g.made_in, f.made_in);
    assert_eq!(g.public, f.public);
    assert!(g.made && g.on_screen);
    assert_eq!(g.live.open, Some(Step::Write));
}

/// Invariant: The limits hold: a place past 10000, a stick past 20000, a vault past the most a plan may hold, and a joined place past 10000 are refused; the last one inside the limit reads.
/// Regression: A corrupt state names a million places or sticks and the device builds them all.
/// Owner: app
#[test]
fn a_kept_flow_names_no_more_than_the_limits() {
    // The numbers of the kept state's format, not the constants under test.
    const MAX_PLACES: usize = 10_000;
    const MAX_SLOTS: usize = 20_000;
    let mut f = key();
    f.plan = Default::default();
    f.slots = Vec::new();
    f.plan.places = vec![Vec::new(); MAX_PLACES - 1];
    assert!(kept::read_line(
        &mut f,
        &["place", &(MAX_PLACES - 1).to_string(), ""]
    ));
    assert!(!kept::read_line(
        &mut f,
        &["place", &MAX_PLACES.to_string(), ""]
    ));
    assert!(kept::read_line(
        &mut f,
        &["joined", &(MAX_PLACES - 1).to_string(), "0", "0"]
    ));
    assert!(!kept::read_line(
        &mut f,
        &["joined", &MAX_PLACES.to_string(), "0", "0"]
    ));
    f.slots = vec![crate::sticks::Slot::new(crate::plan::Target::Files); MAX_SLOTS - 1];
    assert!(kept::read_line(
        &mut f,
        &["slot", &(MAX_SLOTS - 1).to_string(), "f"]
    ));
    assert!(!kept::read_line(
        &mut f,
        &["slot", &MAX_SLOTS.to_string(), "f"]
    ));
    f.plan.vaults = vec![Default::default(); faraday_plan::MAX_VAULTS - 1];
    let last = (faraday_plan::MAX_VAULTS - 1).to_string();
    let line = |v: &str| ["vault", v, "0", "", "", "0", "", "", "0", ""].map(str::to_owned);
    let ok = line(&last);
    assert!(kept::read_line(
        &mut f,
        &ok.iter().map(String::as_str).collect::<Vec<_>>()
    ));
    let over = line(&faraday_plan::MAX_VAULTS.to_string());
    assert!(!kept::read_line(
        &mut f,
        &over.iter().map(String::as_str).collect::<Vec<_>>()
    ));
}

/// Invariant: The vaults, places and sticks are numbered in order from 0, and a line that skips or repeats a number is refused.
/// Regression: A repeated or skipped index is accepted and a later line names the wrong vault or stick.
/// Owner: app
#[test]
fn an_index_out_of_order_is_refused() {
    let mut f = key();
    f.plan = Default::default();
    f.slots = Vec::new();
    assert!(!kept::read_line(&mut f, &["place", "1", ""]));
    assert!(kept::read_line(&mut f, &["place", "0", ""]));
    assert!(!kept::read_line(&mut f, &["place", "0", ""]));
    assert!(!kept::read_line(&mut f, &["slot", "1", "f"]));
    assert!(kept::read_line(&mut f, &["slot", "0", "f"]));
    assert!(!kept::read_line(&mut f, &["slot", "0", "f"]));
    assert!(!kept::read_line(&mut f, &["slot", "1", "a1.-.0"]));
    let v = |n: &'static str| ["vault", n, "0", "", "", "0", "", "", "0", ""];
    assert!(!kept::read_line(&mut f, &v("1")));
    assert!(kept::read_line(&mut f, &v("0")));
    assert!(!kept::read_line(&mut f, &v("0")));
    // A line for a stick or a file the flow does not have.
    assert!(!kept::read_line(&mut f, &["sfile", "5", "x"]));
    assert!(!kept::read_line(
        &mut f,
        &["wfile", "0", "x", &"00".repeat(32)]
    ));
}

/// Invariant: A flow whose parts disagree is dropped, not repaired into another flow: an index past what the plan has, a stick the plan does not name, a step past the key with no key made, or a made key with no subject.
/// Regression: A flow with a place naming a vault that is not there is kept, and the Where card or a write indexes past the plan.
/// Owner: app
#[test]
fn a_flow_whose_parts_disagree_is_dropped() {
    let good = text_of(&[&made()]);
    let breaks: [(&str, &str); 7] = [
        ("place\t0\t0", "place\t0\t5"),
        ("seal\t0", "seal\t3"),
        ("pick\t0\t0", "pick\t0\t4"),
        ("slot\t0\tp0", "slot\t0\tp9"),
        (
            "flow\tgpg\t5\t1\t0\tab12\tAlice",
            "flow\tgpg\t5\t0\t0\tab12\tAlice",
        ),
        ("flow\tgpg\t5\t1\t0\tab12\tAlice", "flow\tgpg\t5\t1\t0\t\t"),
        ("flow\tgpg", "flow\tw"),
    ];
    for (from, to) in breaks {
        assert!(good.contains(from), "{from}");
        let (flows, dropped) = read(&good.replacen(from, to, 1));
        assert_eq!((flows.len(), dropped), (0, 1), "{from}");
    }
    assert_eq!(read(&good).1, 0);
    // What the plan's own lists name must be in the plan.
    let edits: [fn(&mut BackupFlow); 5] = [
        |f| f.plan.together = vec![9],
        |f| f.plan.joined = vec![(5, 0, 0)],
        |f| f.plan.joined = vec![(0, 7, 0)],
        |f| f.plan.joined = vec![(0, 0, 9)],
        |f| {
            f.step = Step::Lock;
            f.made = false;
            f.subject = None;
            f.sealing.clear();
            f.made_in.clear();
        },
    ];
    for (n, edit) in edits.iter().enumerate() {
        let mut f = made();
        edit(&mut f);
        let (flows, dropped) = read(&text_of(&[&f]));
        assert_eq!((flows.len(), dropped), (0, 1), "edit {n}");
    }
}

/// Invariant: A made key is never dropped for a missing seal or an unfinished write: a flow at Write without every vault sealed goes back to Vaults to add the copy, and one at Done with a stick unwritten goes back to Write.
/// Regression: The repair drops the flow, so the key made and not yet written is lost at the lock.
/// Owner: app
#[test]
fn a_made_key_is_repaired_not_dropped() {
    let mut f = made();
    f.sealing.clear();
    let (flows, _) = read(&text_of(&[&f]));
    assert_eq!((flows[0].step, flows[0].adding), (Step::Vaults, true));
    let mut g = made();
    g.step = Step::Done;
    let (flows, _) = read(&text_of(&[&g]));
    assert_eq!(flows[0].step, Step::Write);
}

/// Invariant: Whatever bytes come off a stick, reading them never panics: every prefix of a kept state with a key's flow and a wallet's, every line cut short and bytes that are not text read as a flow or are dropped.
/// Regression: A truncated state indexes past a line's fields or a place's list and the device stops.
/// Owner: app
#[test]
fn no_malformed_state_panics() {
    let view = TestView::device();
    let c = view.ctx().compute;
    let decode = |bytes: &[u8]| kept::decode(bytes, &[], c);
    let body = text_of(&[&every_field(), &wallet_made()]);
    for end in 0..body.len() {
        let _ = decode(&body.as_bytes()[..end]);
    }
    for line in body.lines().skip(1) {
        let parts: Vec<&str> = line.split('\t').collect();
        for n in 0..parts.len() {
            let short = format!(
                "version\t3\nflow\tgpg\t0\t0\t0\t\t\t1\n{}\n",
                parts[..n].join("\t")
            );
            let _ = decode(short.as_bytes());
        }
    }
    let mut bad = body.into_bytes();
    bad.splice(20..20, [0xff, 0xfe, 0x00]);
    let _ = decode(&bad);
}

/// A wallet's backup made and half written: its part holds every kind of line.
pub(crate) fn wallet_made() -> BackupFlow {
    let mut f = made();
    f.kind = Kind::Wallet;
    f.setup = true;
    // The first stick holds its vault and the public file.
    if let Some(on) = f.slots[0].written.as_mut() {
        on.files.push((t("vault.fvault"), [3; 32]));
    }
    f.public = vec![t("a.asc")];
    let mut w = WalletPart::blank();
    w.public = vec![(t("a.asc"), [4; 32])];
    w.stick = vec![
        OnStick {
            what: t("wallettxt"),
            name: t("savings-descriptor.txt"),
            sha: Some([6; 32]),
        },
        // A secret's: no hash of it is kept.
        OnStick {
            what: t("passfile0"),
            name: t("savings-passphrase.txt"),
            sha: None,
        },
    ];
    w.checksum = Some(t("qwer1234"));
    w.id = Some(WalletId::from_hex(&"ab".repeat(32)).expect("hex").to_hex());
    w.same = Some(t(&"cd".repeat(16)));
    w.name = t("Savings");
    w.held = vec![t("0a1b2c3d"), t("4e5f6a7b")];
    w.base = vec![t("0a1b2c3d")];
    w.sealed = vec![(0, vec![0, 1])];
    w.before = vec![([5; 32], vec![t("k0a1b2c3d"), t("p4e5f6a7b")])];
    w.others = vec![([6; 32], vec![t("0a1b2c3d")])];
    w.pieces = true;
    w.shape.m = 2;
    w.shape.keys = 3;
    w.shape.splits = true;
    w.shape.vaults = 2;
    w.shape.seed_alone_fails = true;
    w.shape.text_files = true;
    w.shape.silent = true;
    w.shares = vec![Some(t("0011223344556677")), None];
    w.shape.seeds = vec![
        SeedKept {
            name: t("0a1b2c3d"),
            here: true,
            passphrase: false,
            shares: false,
            electrum: false,
        },
        SeedKept {
            name: t("4e5f6a7b"),
            here: false,
            passphrase: true,
            shares: true,
            electrum: true,
        },
    ];
    w.readback = vec![
        (t("wallet.png"), ReadBack::Codes([7; 32])),
        (t("seed.png"), ReadBack::Seed(t("0a1b2c3d"))),
        (t("codex.png"), ReadBack::Codex32(t("0a1b2c3d"), b'c')),
    ];
    // Answers that are not the defaults, so a lost line shows.
    let mut answers = Answers::defaults(&w.shape.shape());
    answers.omit = 1;
    answers.split = !answers.split;
    w.answers = answers.to_text();
    w.again = Some(Again {
        restore: true,
        kind: 9,
        m: 2,
        n: 3,
        backup: 2,
    });
    // The checklist's marks Back up handed over at its Lock and write.
    w.marks = crate::Marked {
        printed: true,
        shown: true,
        envelopes: true,
        typed: vec![0],
        scanned: vec![0],
        phrased: vec![1],
        kef: vec![0],
        parts: vec![(0, 1), (0, 2)],
        files: vec![
            faraday_plan::Item::PublicFiles,
            faraday_plan::Item::SeedFiles,
        ],
    };
    f.wallet = Some(w);
    f
}

/// Invariant: A wallet's backup that is made and not yet written is carried across a lock with everything its steps rest on, in the lines `main` kept, and the person finishes it after unlocking; what is carried names no word, key or file.
/// Regression: The wallet part is left out of the carry (a lock drops the wallet's flow, or reads it back as a GPG key's with no seeds and no held keys), so a made wallet is left with no way to write its sticks.
/// Owner: app
#[test]
fn a_wallet_backup_made_and_unwritten_is_carried_and_finished_after_the_lock() {
    let mut f = wallet_made();
    f.live.wish = Some(Bytes::new(b"ms10secretwish".to_vec()));
    let before = text_of(&[&f]);
    let mut carried = Carried::empty();
    StepFlow::carry(&mut f, &mut carried);
    let kept: Kept = carried.take(KEPT).expect("the flow is carried");
    let (g, dropped) = flow_of(&kept);
    let mut g = g.expect("it reads back");
    assert_eq!(dropped, 0);
    assert!(g.kind.is_wallet() && g.made && g.waiting() && g.setup);
    let w = g.wallet.as_ref().expect("the wallet part is read");
    let was = wallet_made();
    let want = was.wallet.as_ref().expect("part");
    assert_eq!(w.checksum, want.checksum);
    assert_eq!(
        (&w.id, &w.name, &w.held),
        (&want.id, &want.name, &want.held)
    );
    assert_eq!((&w.base, &w.sealed), (&want.base, &want.sealed));
    assert_eq!((&w.same, &w.shares), (&want.same, &want.shares));
    assert_eq!((&w.before, &w.others), (&want.before, &want.others));
    assert!(w.shape == want.shape);
    assert!(w.pieces && w.readback == want.readback && w.again == want.again);
    assert!(w.marks == want.marks, "the checklist's marks are carried");
    assert_eq!(w.answers(), want.answers());
    assert!(w.answers() != Some(Answers::defaults(&w.shape.shape())));
    assert_eq!(w.answers, want.answers);
    // Nothing is lost or added by a second lock.
    assert_eq!(text_of(&[&g]), before);
    // The rest is written after the unlock.
    g.slots[1].written = Some(Written {
        stick: t(""),
        label: t("STICK B"),
        serial: None,
        time: Some(100),
        files: vec![(t("b.asc"), [5; 32])],
    });
    assert!(!g.waiting());
    let body = before;
    assert!(!body.contains("ms10secretwish"));
}

/// Invariant: A backup of an Electrum key handed over at Lock and write and carried across the lock still plans that seed's copy as Electrum's words on paper, with no SeedQR, BIP-39 words or file of them, even where the answers tick those.
/// Regression: The kept plan's seed line dropped that the seed is Electrum's, so the flow read back after the lock planned it as BIP-39 words, a SeedQR and a words file, none of which restores the key.
/// Owner: app
#[test]
fn an_electrum_seeds_plan_is_its_own_words_after_the_lock() {
    use faraday_plan::{At, Seed, Shape, What, seeds, stored_map};
    let shape = Shape {
        m: 1,
        paths: Vec::new(),
        keys: 1,
        splits: false,
        seeds: vec![Seed {
            name: t("b2e35a7d"),
            here: true,
            shares: false,
            passphrase: true,
            electrum: true,
        }],
        vaults: 0,
        seed_alone_fails: false,
        text_files: false,
        silent: false,
        said: false,
    };
    let mut answers = Answers::defaults(&shape);
    answers.seeds[seeds::SEEDQR] = true;
    answers.seeds[seeds::FILE] = true;
    let mut f = BackupFlow::new(Kind::Wallet);
    assert!(f.take_wallet(
        crate::handed::Handed {
            shape,
            answers,
            checksum: t("qwer1234"),
            id: WalletId::from_hex(&"ab".repeat(32)).expect("hex"),
            same: t(&"ab".repeat(16)),
            name: t("Electrum"),
            held: Vec::new(),
            base: Vec::new(),
            shares: Vec::new(),
            opens: Vec::new(),
            public: Vec::new(),
            seed_files: Vec::new(),
            stick_files: Vec::new(),
            marks: crate::Marked::default(),
        },
        faraday_app_test::test_compute(),
    ));
    let mut carried = Carried::empty();
    StepFlow::carry(&mut f, &mut carried);
    let kept: Kept = carried.take(KEPT).expect("the flow is carried");
    let (g, dropped) = flow_of(&kept);
    assert_eq!(dropped, 0);
    let g = g.expect("it reads back");
    let w = g.wallet.as_ref().expect("the wallet part is read");
    let shape = w.shape.shape();
    let answers = w.answers().expect("the answers read for the kept shape");
    let paper: Vec<What> = stored_map(&shape, &answers)
        .into_iter()
        .filter(|s| matches!(s.at, At::Place(_)))
        .flat_map(|s| s.holds.into_iter().map(|(w, _)| w))
        .collect();
    assert!(paper.contains(&What::electrum_words(0)), "{paper:?}");
    assert!(
        !paper.contains(&What::words(0)) && !paper.contains(&What::seed_qr(0)),
        "no BIP-39 words or SeedQR: {paper:?}"
    );
    let files: Vec<What> = stored_map(&shape, &answers)
        .into_iter()
        .filter(|s| !matches!(s.at, At::Place(_)))
        .flat_map(|s| s.holds.into_iter().map(|(w, _)| w))
        .collect();
    assert!(
        !files.contains(&What::seed_file(0)),
        "no words file: {files:?}"
    );
}

/// Invariant: Every flow in progress is carried, not only the one on screen: after the lock the one that was shown is shown and each other comes back beside it, in the step it was at.
/// Regression: Only the shown flow is carried or read, so a second backup started before the lock is gone after it and its made key waits for nothing.
/// Owner: app
#[test]
fn every_backup_in_progress_is_carried_across_a_lock() {
    let mut shown = made();
    shown.beside = vec![wallet_made()];
    let mut carried = Carried::empty();
    StepFlow::carry(&mut shown, &mut carried);
    let kept: Kept = carried.take(KEPT).expect("carried");
    let (g, dropped) = flow_of(&kept);
    let mut g = g.expect("reads");
    assert_eq!(
        (g.kind, g.step, g.beside.len(), dropped),
        (Kind::Gpg, Step::Write, 1, 0)
    );
    assert!(g.on_screen && !g.beside[0].on_screen);
    assert!(g.beside[0].kind.is_wallet() && g.beside[0].waiting());
    // A second lock carries both again.
    let mut carried = Carried::empty();
    StepFlow::carry(&mut g, &mut carried);
    let kept: Kept = carried.take(KEPT).expect("carried again");
    let (h, _) = flow_of(&kept);
    assert_eq!(h.expect("reads").beside.len(), 1);
}

fn carry_of(body: impl AsRef<[u8]>) -> Carried {
    Carried::from_carry(
        Carry {
            inbox: Vec::new(),
            outbox: Vec::new(),
            kept: vec![(t(KEPT_NAME), Bytes::new(body.as_ref().to_vec()))],
        },
        false,
    )
    .0
}

const KEPT_NAME: &str = "backup_flow.kept";

/// Invariant: A kept backup with a line that cannot be read, or one no version wrote, is dropped alone, the others before and after it are kept, and the person is told once ("a kept backup did not read and was dropped"), however many were dropped.
/// Regression: One bad flow takes the good ones with it, or each dropped flow raises its own notice, or none does and a backup is gone unsaid.
/// Owner: app
#[test]
fn a_backup_that_cannot_be_carried_is_named_in_one_notice() {
    let bad = "flow\tgpg\t0\t0\t0\t\t\t0\nplan\tnot a number\t\t0\t0\tp\n";
    let unknown = "flow\tsb\t0\t0\t0\t\t\t0\nnonsense\t1\n";
    let good = text_of(&[&made(), &wallet_made()]);
    let second = good.rfind("flow\t").expect("the wallet's flow");
    let (first, rest) = good.split_at(second);
    let v = TestView::device();
    let cx = v.ctx();
    let (f, fx) =
        <BackupFlow as StepFlow>::start(&mut carry_of(format!("{first}{bad}{rest}{unknown}")), &cx);
    assert_eq!((f.beside.len(), f.step), (1, Step::Write));
    assert!(f.beside[0].kind.is_wallet(), "the flow after the bad one");
    assert_eq!(seen(fx).notes.len(), 1);
    let (_, fx) = <BackupFlow as StepFlow>::start(&mut carry_of(&good), &cx);
    assert!(seen(fx).notes.is_empty());
}

/// Invariant: An entry that cannot be read (another version, no version, or not text) starts the flow as if there were none, says once that a kept backup was dropped (as `main` did), and leaves no entry to a later start (R22); nothing carried, or an empty entry, says nothing.
/// Regression: A state of another version is half read into a flow that is not the person's, or is dropped unsaid, or a start with nothing carried is told a backup was dropped.
/// Owner: app
#[test]
fn an_entry_that_cannot_be_read_starts_a_fresh_flow() {
    let v = TestView::device();
    let cx = v.ctx();
    let kept = text_of(&[&made()]);
    for body in [
        kept.replacen("version\t3", "version\t2", 1).into_bytes(),
        kept.replacen("version\t3\n", "", 1).into_bytes(),
        vec![0xff, 0xfe],
    ] {
        let mut carried = carry_of(body);
        let (f, fx) = <BackupFlow as StepFlow>::start(&mut carried, &cx);
        assert!(!f.begun() && f.kind == Kind::Gpg && f.beside.is_empty());
        assert_eq!(seen(fx).notes.len(), 1);
        let none: Option<Kept> = carried.take(KEPT);
        assert!(none.is_none());
    }
    for mut carried in [Carried::empty(), carry_of("")] {
        let (f, fx) = <BackupFlow as StepFlow>::start(&mut carried, &cx);
        assert!(!f.begun() && f.kind == Kind::Gpg);
        assert!(seen(fx).notes.is_empty());
        let none: Option<Kept> = carried.take(KEPT);
        assert!(none.is_none());
    }
}

/// Invariant: A wallet flow is read only with a wallet part that reads: a wallet kind with none, a made one that does not name its wallet, and a wallet line that does not read or names what `main` refused (a kind number nothing writes, a wallet id that is not 64 hex digits, answers that do not read against the shape) drop the flow whole.
/// Regression: A wallet flow is read without its part, or a damaged wallet line is read as a default, so the keys that wait for their backup are held by nothing or the plan is drawn from other answers.
/// Owner: app
#[test]
fn a_wallet_flow_is_read_only_with_a_wallet_part_that_reads() {
    let good = text_of(&[&wallet_made()]);
    assert_eq!(read(&good).1, 0);
    let without: String = good
        .lines()
        .filter(|l| !l.starts_with('w') || l.starts_with("wrote") || l.starts_with("wfile"))
        .map(|l| format!("{l}\n"))
        .collect();
    let (flows, dropped) = read(&without);
    assert_eq!((flows.len(), dropped), (0, 1), "no part");
    let unnamed = good.replace("wallet\tqwer1234", "wallet\t");
    assert_eq!(read(&unnamed).1, 1, "made and unnamed");
    for (from, to) in [
        ("wagain\t1\t9", "wagain\t1\t8"),
        ("wagain\t1\t9\t2\t3\t2", "wagain\t1\t9\t2\t3\t3"),
        ("wid\t", "wid\tzz"),
        ("wsame\t", "wsame\tzz"),
        ("wans\t", "wans\tnot an answer\t"),
    ] {
        assert!(good.contains(from), "{from}");
        assert_eq!(read(&good.replacen(from, to, 1)).1, 1, "{to}");
    }
    // Answers with every field but not for this shape (a vault row for another count of
    // seeds) are refused.
    let mut wide = wallet_made();
    let part = wide.wallet.as_mut().expect("part");
    part.shape.seeds.push(SeedKept {
        name: t("9a8b7c6d"),
        here: true,
        passphrase: false,
        shares: false,
        electrum: false,
    });
    let other = Answers::defaults(&part.shape.shape()).to_text();
    let other = other.as_str().replace('\n', "|");
    let line = good
        .lines()
        .find(|l| l.starts_with("wans\t"))
        .expect("the answers line");
    let misfit = good.replacen(line, &format!("wans\t{other}"), 1);
    assert_ne!(misfit, good);
    assert_eq!(read(&misfit).1, 1, "answers for another shape");
    let (flows, _) = read(&good.replace("wagain\t1\t9", "wagain\t1\t10"));
    assert_eq!(flows.len(), 1, "the kind folded into Single key is read");
    assert_eq!(
        read(&format!("{good}restore\t00\n")).1,
        1,
        "a public key to restore that is no certificate"
    );
}

/// Invariant: The keys that wait for their backup (a GPG key, Secure Boot keys, a wallet's held keys) are carried in an entry of their own, so a lock whose flow entry does not read still carries each key's kind, id, name, held fingerprints and wallet id, and the next lock carries them again.
/// Regression: The holds live only in the flow's entry, so a flow that does not read (another version, a line past reading) loses what each key was waiting for and a wallet's held keys are released.
/// Owner: app
#[test]
fn the_holds_outlive_a_flow_entry_that_does_not_read() {
    let mut shown = made();
    shown.beside = vec![wallet_made()];
    let mut carried = Carried::empty();
    StepFlow::carry(&mut shown, &mut carried);
    let lost: Option<Kept> = carried.take(KEPT);
    assert!(lost.is_some());
    let v = TestView::device();
    let cx = v.ctx();
    let (mut f, _) = <BackupFlow as StepFlow>::start(&mut carried, &cx);
    assert!(!f.begun());
    assert_eq!(f.holds.len(), 1);
    // The GPG key's own flow stands again at Where, made and unwritten, so its page still says
    // that it waits and still leads to a backup.
    let key = f.key_backup(Kind::Gpg, &[0xab, 0x12]);
    let key = key.expect("the key waits");
    assert!(key.written == 0 && !key.all);
    assert!(f.resume(Kind::Gpg, &[0xab, 0x12]));
    assert!(f.made && f.step == Step::Where);
    let w = f
        .holds
        .iter()
        .find(|h| h.kind == Kind::Wallet)
        .expect("the wallet's hold");
    assert_eq!(w.id.as_str(), "ab12");
    assert_eq!(w.held, vec![t("0a1b2c3d"), t("4e5f6a7b")]);
    assert_eq!(w.wallet.as_str(), "ab".repeat(32));
    let mut again = Carried::empty();
    StepFlow::carry(&mut f, &mut again);
    let holds: Holds = again.take(HOLDS).expect("carried again");
    assert_eq!(holds.0.len(), 2);
}

/// Invariant: A hold line that does not read (a field short, no key named) costs only that hold, and a byte that is not text none: every other hold of the entry is kept.
/// Regression: One bad byte drops the whole holds entry, so every key that waited for its backup is released.
/// Owner: app
#[test]
fn a_hold_line_that_is_not_text_costs_only_itself() {
    let mut body = b"gpg\taa\tone\t\t\n".to_vec();
    body.extend_from_slice(b"gpg\tbb\tbad\xff\t\t\n");
    body.extend_from_slice(b"gpg\tdd\tshort\n");
    body.extend_from_slice(b"gpg\t\tno id\t\t\n");
    body.extend_from_slice(b"gpg\tcc\ttwo\t\t\n");
    let mut carried = Carried::from_carry(
        Carry {
            inbox: Vec::new(),
            outbox: Vec::new(),
            kept: vec![(t("backup_flow.holds"), Bytes::new(body))],
        },
        false,
    )
    .0;
    let holds: Holds = carried.take(HOLDS).expect("the entry reads");
    let ids: Vec<&str> = holds.0.iter().map(|h| h.id.as_str()).collect();
    assert_eq!(ids, vec!["aa", "bb", "cc"]);
}

/// Invariant: A hold a flow that reads is the key of is not carried beside it, and a key whose copies are all written is carried no more.
/// Regression: Every lock doubles the holds, or a key written to every place stays held for ever.
/// Owner: app
#[test]
fn a_hold_is_carried_only_while_its_key_waits() {
    let mut shown = made();
    shown.beside = vec![wallet_made()];
    let mut carried = Carried::empty();
    StepFlow::carry(&mut shown, &mut carried);
    let v = TestView::device();
    let cx = v.ctx();
    let (mut f, _) = <BackupFlow as StepFlow>::start(&mut carried, &cx);
    assert_eq!((f.holds.len(), f.beside.len()), (0, 1));
    f.slots[1].written = Some(Written {
        stick: t(""),
        label: t("STICK B"),
        serial: None,
        time: Some(100),
        files: vec![(t("b.asc"), [5; 32])],
    });
    assert!(!f.waiting());
    let mut again = Carried::empty();
    StepFlow::carry(&mut f, &mut again);
    let holds: Holds = again.take(HOLDS).expect("the wallet still waits");
    assert_eq!(holds.0.len(), 1);
    assert!(holds.0[0].kind == Kind::Wallet);
}

/// Invariant: A lock carries the flow on the card it resumes at, and a vault file read, a plain file waiting to be written and the codex32 wish are not in what is carried; the wipe after the carry leaves none of them.
/// Regression: The carry holds the step before the reset, so a lock at Make resumes at Make with no key, or the carry encodes what the flow held for a read or a write, or the wipe after it leaves one standing.
/// Owner: app
#[test]
fn a_lock_carries_the_flow_at_its_resume_card() {
    let mut f = made();
    f.step = Step::Lock;
    f.live.reading = Some(reading(1, "B", &[], Some(5)));
    f.live.writing = Some(writing(vec![(
        t("x.txt"),
        Bytes::new(b"plainsecretfile".to_vec()),
    )]));
    f.live.wish = Some(Bytes::new(b"ms10secretwish".to_vec()));
    assert!(f.holds().typed);
    let mut carried = Carried::empty();
    StepFlow::carry(&mut f, &mut carried);
    let kept: Kept = carried.take(KEPT).expect("the flow is carried");
    let (g, dropped) = flow_of(&kept);
    let g = g.expect("it reads back");
    assert_eq!((g.step, dropped), (Step::Write, 0));
    assert!(g.live.open == Some(Step::Write) && !g.holds().typed && !g.holds().session);
    let none: Option<Kept> = carried.take(KEPT);
    assert!(none.is_none());
    let body = text_of(&[&f]);
    assert!(!body.contains("plainsecretfile") && !body.contains("ms10secretwish"));
    assert!(!body.contains("a.kdbx"));
    f.at_lock();
    assert!(!f.holds().typed && !f.holds().session);
}

/// Invariant: A made flow that is not done names the files it keeps for its writes (its vaults as sealed, its public files, each stick's other files), the flow shown and the ones beside it, and a flow not made or done names none; a lock still wipes the flow.
/// Regression: The visit lists a copy the backup keeps as free to write out, because the names stopped at the flow wrapper or at the flows beside, or a finished backup keeps naming its files.
/// Owner: app
#[test]
fn a_made_flow_names_the_files_it_keeps_for_its_writes_until_it_is_done() {
    use faraday_kernel::shared::HeldFiles;
    let mut shown = made();
    shown.public = vec![t("pub.asc")];
    shown.beside = vec![wallet_made()];
    shown.beside[0].sealing[0].name = t("wallet.fvault");
    let mut carried = Carried::empty();
    StepFlow::carry(&mut shown, &mut carried);
    let v = TestView::device();
    let cx = v.ctx();
    let (mut state, _) = <BackupFlow as faraday_kernel::Feature>::start(&mut carried, &cx);
    let mut held = HeldFiles::none();
    AtLock::held_files(&state, &mut held);
    for name in ["vault.fvault", "a.asc", "pub.asc", "wallet.fvault"] {
        assert!(held.holds(name), "{name}");
    }
    assert!(!held.holds("old.txt"));
    // A lock clears what it cleared before: the flows beside are emptied, the flow's own public
    // fields stay for the carry, and the names read are not kept anywhere.
    state.at_lock();
    assert!(state.inner().beside.is_empty());
    let mut after = HeldFiles::none();
    AtLock::held_files(&state, &mut after);
    assert!(after.holds("vault.fvault") && !after.holds("wallet.fvault"));
    let mut open = made();
    open.step = Step::Done;
    let mut unmade = made();
    unmade.made = false;
    for f in [open, unmade] {
        let mut none = HeldFiles::none();
        StepFlow::held_in(&f, &mut none);
        assert!(!none.holds("vault.fvault") && !none.holds("a.asc"));
    }
}

/// Invariant: A backup whose key is made and not all written (the flow shown or one beside it), or a hold carried for one, is named as what a lock that changes the mode would lose, and not as what a plain lock loses; a flow with nothing made names nothing.
/// Regression: A move to another network (a lock that changes the mode, which carries no backup) drops a GPG, Secure Boot or wallet backup under way with no sheet, or a plain Lock that carries the backup asks first as if it lost it.
/// Owner: app
#[test]
fn a_backup_under_way_is_what_a_move_would_lose() {
    use faraday_kernel::Feature;
    let v = TestView::device();
    let cx = v.ctx();
    let named = |mut carried: Carried| {
        let (state, _) = <BackupFlow as Feature>::start(&mut carried, &cx);
        assert!(AtLock::holds(&state).asks_first.is_empty());
        AtLock::lost_by_move(&state)
            .iter()
            .any(|l| l.name() == "backup.key")
    };
    let kept = |mut f: BackupFlow| {
        let mut carried = Carried::empty();
        StepFlow::carry(&mut f, &mut carried);
        carried
    };
    let mut beside = key();
    beside.beside = vec![wallet_made()];
    let mut unmade = made();
    unmade.made = false;
    let hold_only = Carried::from_carry(
        Carry {
            inbox: Vec::new(),
            outbox: Vec::new(),
            kept: vec![(
                t("backup_flow.holds"),
                Bytes::new(b"w\taa\tone\t0a1b2c3d\t\n".to_vec()),
            )],
        },
        false,
    )
    .0;
    assert!(named(kept(made())));
    assert!(named(kept(beside)));
    assert!(named(hold_only));
    assert!(!named(kept(key())));
    assert!(!named(kept(unmade)));
}
