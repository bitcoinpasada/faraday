//! Backing up a key: what a flow keeps across a lock and what a receipt keeps of a write. Both
//! are read back from a stick or from the carry, so every malformed input is refused.

use faraday_kernel::{AtLock, Carried, StepFlow};
use faraday_port::bytes::Bytes;
use faraday_port::storage::StickMake;
use faraday_text::Text;

use crate::BackupFlow;
use crate::flow_tests::{reading, writing};
use crate::kept::{self, KEPT, Kept};
use crate::kind::{Kind, Step};
use crate::receipt::{Receipt, ReceiptFile};
use crate::sticks::{Bound, Confirm, Pick, Sealed, Subject, Written};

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

fn text_of(flows: &[&BackupFlow]) -> String {
    kept::encode(flows).as_str().to_owned()
}

fn read(body: &str) -> (Vec<BackupFlow>, usize) {
    kept::decode(body.as_bytes())
}

/// Invariant: A flow read back from the kept state is the flow that was kept: its step, plan, made key, sealed copies and, for each stick, what was read and what was written.
/// Regression: A line of the flow is left out of the encoding or read into the wrong field, so a lock loses a stick's written files and the key is written twice or not at all.
/// Owner: app
#[test]
fn a_flow_reads_back_as_it_was_kept() {
    let f = made();
    let (flows, dropped) = read(&text_of(&[&f]));
    assert_eq!(dropped, 0);
    let [g] = &flows[..] else { panic!("one flow") };
    assert_eq!(g.step, Step::Write);
    assert_eq!(g.plan, f.plan);
    assert_eq!(g.slots, f.slots);
    assert_eq!(g.subject, f.subject);
    assert_eq!(g.sealing, f.sealing);
    assert_eq!(g.made_in, f.made_in);
    assert!(g.made && g.on_screen);
    assert_eq!(g.live.open, Some(Step::Write));
}

/// Invariant: A state of another version, or one with no version line, is dropped whole and counted as one drop; an empty state drops nothing.
/// Regression: A flow kept by another version is read with this version's lines, so a stick's written files are taken for another field's.
/// Owner: app
#[test]
fn another_version_drops_every_flow() {
    let body = text_of(&[&made()]);
    let other = body.replacen("version\t3", "version\t2", 1);
    assert_eq!(read(&other).1, 1);
    assert!(read(&other).0.is_empty());
    let none = body.replacen("version\t3\n", "", 1);
    assert_eq!(read(&none).1, 1);
    let (flows, dropped) = read("");
    assert_eq!((flows.len(), dropped), (0, 0));
    assert!(<Kept as faraday_kernel::CarryValue>::decode(other.as_bytes()).is_none());
    assert!(<Kept as faraday_kernel::CarryValue>::decode(&[0xff, 0xfe]).is_none());
}

/// Invariant: A line that does not read spoils only its own flow; the flows around it are kept.
/// Regression: One bad line drops every flow kept, or is skipped and leaves a flow half read.
/// Owner: app
#[test]
fn a_bad_line_spoils_only_its_flow() {
    let a = made();
    let b = key();
    let mut body = text_of(&[&a]);
    let second = text_of(&[&b]).replacen("version\t3\n", "", 1);
    body.push_str(&second);
    let spoiled = format!("{body}wfile\t0\tname\tnot-hex\n");
    // The bad line is the last, so the second flow is the one spoiled.
    let (flows, dropped) = read(&spoiled);
    assert_eq!((flows.len(), dropped), (1, 1));
    assert_eq!(flows[0].step, Step::Write);
    let unknown = body.replacen("plan\t", "nonsense\t", 1);
    let (flows, dropped) = read(&unknown);
    assert_eq!((flows.len(), dropped), (1, 1));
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

/// Invariant: Whatever bytes come off a stick, reading them never panics: every prefix of a kept state, every line cut short and bytes that are not text read as a flow or are dropped.
/// Regression: A truncated state indexes past a line's fields or a place's list and the device stops.
/// Owner: app
#[test]
fn no_malformed_state_panics() {
    let body = text_of(&[&made()]);
    for end in 0..body.len() {
        let _ = kept::decode(&body.as_bytes()[..end]);
    }
    for line in body.lines().skip(1) {
        let parts: Vec<&str> = line.split('\t').collect();
        for n in 0..parts.len() {
            let short = format!(
                "version\t3\nflow\tgpg\t0\t0\t0\t\t\t1\n{}\n",
                parts[..n].join("\t")
            );
            let _ = kept::decode(short.as_bytes());
        }
    }
    let mut bad = body.into_bytes();
    bad.splice(20..20, [0xff, 0xfe, 0x00]);
    let _ = kept::decode(&bad);
}

/// Invariant: A flow of the wallet kind and a wallet or restore line are refused here: the wallet part is another crate's.
/// Regression: A wallet flow is read without its wallet part and the gate opens with no keys.
/// Owner: app
#[test]
fn the_wallet_and_restore_lines_are_not_read() {
    let good = text_of(&[&made()]);
    for extra in ["wallet\tc\tn\t\n", "wid\t00\n", "restore\t00\n"] {
        let (flows, dropped) = read(&format!("{good}{extra}"));
        assert_eq!((flows.len(), dropped), (0, 1), "{extra}");
    }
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
    let (g, dropped) = kept.flow();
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

/// Invariant: A lock that changes the mode carries no flow, as `main` kept nothing there.
/// Regression: The flow's entry is marked for every mode and a made key's flow crosses Practice to real and back.
/// Owner: app
#[test]
fn a_lock_that_changes_the_mode_carries_no_flow() {
    let mut f = made();
    let mut carried = Carried::empty();
    StepFlow::carry(&mut f, &mut carried);
    carried.keep_any_mode();
    let none: Option<Kept> = carried.take(KEPT);
    assert!(none.is_none());
}

fn receipt() -> Receipt {
    Receipt {
        label: t("STICK A"),
        stick: t("AB12-CD34"),
        time: Some(1000),
        by_flow: true,
        files: vec![
            ReceiptFile {
                name: t("a.asc"),
                hash: [1; 32],
                verified: true,
                failure: None,
            },
            ReceiptFile {
                name: t("b.asc"),
                hash: [2; 32],
                verified: false,
                failure: Some(t("no room")),
            },
        ],
    }
}

/// Invariant: A receipt reads back as it was kept, a field with a tab or line break in it cannot spill into another line, and a file is held only when written and matched under that name and those bytes.
/// Regression: A file that failed its read-back counts as written, so the flow skips writing it again and the stick lacks it.
/// Owner: app
#[test]
fn a_receipt_reads_back_and_holds_only_what_matched() {
    let r = receipt();
    assert_eq!(Receipt::decode(&r.encode()), Some(r.clone()));
    assert!(r.holds("a.asc", &[1; 32]));
    assert!(!r.holds("a.asc", &[2; 32]));
    assert!(!r.holds("b.asc", &[2; 32]));
    assert!(r.wrote("a.asc") && !r.wrote("b.asc") && !r.wrote("c.asc"));
    let mut odd = receipt();
    odd.label = t("A\tB\nC");
    let back = Receipt::decode(&odd.encode()).expect("reads");
    assert_eq!(back.label.as_str(), "A B C");
    assert_eq!(back.files.len(), 2);
}

/// Invariant: Bytes that are no receipt read as none, and a file line that does not read is left out without losing the receipt.
/// Regression: A damaged receipt panics, or a file line before the receipt line makes one.
/// Owner: app
#[test]
fn a_damaged_receipt_reads_as_none_or_without_the_file() {
    assert_eq!(Receipt::decode(b""), None);
    assert_eq!(Receipt::decode(&[0xff, 0x00]), None);
    let file = format!("file\tx\t{}\t1\t\n", "00".repeat(32));
    assert_eq!(Receipt::decode(file.as_bytes()), None);
    let body = format!("receipt\tL\t\tid\t0\nfile\tx\tzz\t1\t\n{file}");
    let r = Receipt::decode(body.as_bytes()).expect("reads");
    assert_eq!((r.time, r.files.len()), (None, 1));
}
