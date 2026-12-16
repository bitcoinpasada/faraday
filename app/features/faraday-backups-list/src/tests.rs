//! The Backups list, by what a person checking that every wallet is backed up would notice, and
//! by what a lock keeps of it.

use faraday_kernel::vaults::Currency;
use faraday_kernel::{Carried, Feature};
use faraday_plan::{At, Note, Tag, What};
use faraday_port::values::Medium;
use faraday_strings::EN;
use faraday_text::Text;

use crate::*;

fn t(s: &str) -> Text {
    Text::of(s)
}

fn spot(at: At, copies: &[[u8; 4]]) -> Spot {
    Spot {
        at,
        holds: vec![t("Seed 1")],
        tag: Tag::Secret,
        copies: copies.to_vec(),
        files: Vec::new(),
        secret: Vec::new(),
    }
}

fn record(id: &str) -> Record {
    Record {
        sum: t("abcd1234"),
        id: t(id),
        name: t("Spending"),
        ..Record::default()
    }
}

/// Everything the lines read, with nothing in it.
struct World {
    outbox: Vec<Waiting>,
    receipt: Option<Receipt>,
    vaults: Vaults,
    keys: Vec<([u8; 4], [u8; 32])>,
}

impl World {
    fn new() -> World {
        World {
            outbox: Vec::new(),
            receipt: None,
            vaults: Vaults::default(),
            keys: Vec::new(),
        }
    }

    fn lines(&self, area: &Area, r: &Record, notes: &[Note], age: Option<Age>) -> Vec<Line> {
        let age = move |_: &[Option<Text>]| age.clone();
        self.lines_by(area, r, notes, &age)
    }

    fn lines_by(
        &self,
        area: &Area,
        r: &Record,
        notes: &[Note],
        age: &dyn Fn(&[Option<Text>]) -> Option<Age>,
    ) -> Vec<Line> {
        let facts = Facts {
            medium: Medium::Stick,
            tz_min: 0,
            outbox: &self.outbox,
            receipt: self.receipt.as_ref(),
            age,
            vaults: &self.vaults,
            keys: &self.keys,
        };
        record_lines(&facts, area, r, &[], notes)
    }
}

/// Invariant: A lock keeps each wallet's record (its places, marks, checks, ids, Krux codes and plan) and nothing that was held only in memory (a dated check, an older-copy mark, a stick check waiting for the clock).
/// Regression: The dated checks and the older marks were written into the kept state, so a lock carried a place's name and a check for a copy that was no longer the newest.
/// Owner: app
#[test]
fn a_lock_keeps_the_records_and_not_what_was_held_in_memory() {
    let mut state = State::new();
    let mut r = record("aa");
    r.spots.push(spot(At::Place(0), &[[1, 2, 3, 4]]));
    r.shown = true;
    r.printed = true;
    r.checks.push(([1, 2, 3, 4], 2));
    r.ids.push(([1, 2, 3, 4], [7; 32]));
    r.answers = t("a\nb");
    r.dated.push(Dated {
        place: 0,
        what: What::Wallet,
        date: t("2026-01-01"),
        written: false,
        line: t("Alice's\nplace0 wallet"),
        copy: None,
    });
    state.area_mut().set_records(vec![r.clone()]);
    state.area_mut().older_mark("aa", 0, What::VaultStick(0));
    state
        .area_mut()
        .undated_hold("aa", 0, What::Wallet, "line", ([1; 32], [2; 32]));

    let mut carried = Carried::empty();
    BackupsList::carry(&mut state, &mut carried);
    let view = faraday_app_test::TestView::device();
    let (next, _) = BackupsList::start(&mut carried, &view.ctx());

    let back = next.area().record("aa").expect("the record is kept");
    r.dated.clear();
    assert_eq!(*back, r);
    assert!(!next.area().is_older_at("aa", 0));
    assert_eq!(next.area().undated_len(), 0);
}

/// Invariant: A place's name is never in the kept bytes: the record keeps places by number, and the line a dated check carries (which holds the name) is not written.
/// Regression: A dated check's place line was kept with the record, so a place's name ("Alice's safe") reached the carried state.
/// Owner: app
#[test]
fn a_places_name_is_not_in_the_kept_bytes() {
    let mut r = record("aa");
    r.spots.push(spot(At::Stick(1, 0), &[]));
    r.dated.push(Dated {
        place: 1,
        what: What::Wallet,
        date: t("2026-01-01"),
        written: false,
        line: t("Alice's safe\nplace1 wallet"),
        copy: Some(([1; 32], [2; 32])),
    });
    let bytes = encode(&[r]);
    let text = String::from_utf8_lossy(&bytes);
    assert!(!text.contains("Alice"));
    // A stick is its place's.
    assert!(text.contains("spot\tplace1\t"));
}

/// Invariant: Kept lines that do not read are skipped without losing the rest: an unknown place or tag, a flag that is not 0 or 1 and a field count a Krux line was never written with drop their line; a Krux line from before the drawn copy was kept reads as not scanned; a line before any wallet attaches to nothing.
/// Regression: One bad line made the whole kept state unreadable, or a line before the first wallet attached to the next wallet.
/// Owner: app
#[test]
fn kept_lines_that_do_not_read_are_skipped_and_the_rest_stays() {
    let sha = faraday_plan::hex32(&[9; 32]).to_string();
    let kef7 = format!("kef\t01020304\t\tc.kef\t1\t{sha}\t0\t0\n");
    let kef8 = format!("kef\t01020304\t\tc.kef\t1\t{sha}\t0\t0\t1\n");
    let kef_flag = format!("kef\t01020304\t\tc.kef\t2\t{sha}\t0\t0\t0\t0\t0\n");
    let text = format!(
        "check\t01020304\t1\nbackup\tsum\tname\t0\nwid\tid\nspot\tnowhere\tsecret\t\t\t\t\nspot\tplace0\tbogus\t\t\t\t\nspot\tplace0\tsecret\tSeed 1\t01020304\t\t\ncheck\tzz\t1\ncheck\t01020304\tx\ncheck\t01020304\t3\n{kef7}{kef8}{kef_flag}"
    );
    let all = decode(text.as_bytes());
    assert_eq!(all.len(), 1);
    let r = &all[0];
    assert_eq!(r.id, "id");
    assert_eq!(r.spots.len(), 1);
    assert_eq!(r.spots[0].tag, Tag::Secret);
    assert_eq!(r.checks, vec![([1, 2, 3, 4], 3)]);
    assert_eq!(r.kefs.len(), 1);
    assert!(!r.kefs[0].1.scanned);
    assert_eq!(r.kefs[0].1.side, 0);
}

/// Invariant: A field the person typed (a wallet's name) cannot break the kept lines: tab, line break, carriage return and the separator are kept as spaces.
/// Regression: A wallet name with a line break wrote a second line into the kept state, which read back as another wallet's line.
/// Owner: app
#[test]
fn a_name_with_a_break_in_it_stays_one_field() {
    let mut r = record("aa");
    r.name = t("a\tb\nc\rd\u{1f}e");
    let back = decode(&encode(&[r]));
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].name, "a b c d e");
}

/// Invariant: A map place is as exposed as its most exposed thing: secret over sealed over public.
/// Regression: A place that held a public file and a seed was tagged public, so the list called a secret place harmless.
/// Owner: app
#[test]
fn a_place_is_as_exposed_as_its_most_exposed_thing() {
    assert_eq!(worse(Tag::Public, Tag::Sealed), Tag::Sealed);
    assert_eq!(worse(Tag::Secret, Tag::Sealed), Tag::Secret);
    assert_eq!(worse(Tag::Sealed, Tag::PublicText), Tag::Sealed);
    assert_eq!(worse(Tag::Secret, Tag::Public), Tag::Secret);
}

fn synced(sum: &str, id: &str, adopt: bool) -> Synced {
    Synced {
        sum: t(sum),
        id: t(id),
        adopt,
        name: t("W"),
        spots: Vec::new(),
        ids: Vec::new(),
        shown: false,
        answers: Text::default(),
    }
}

/// Invariant: A record kept before ids were written is taken over by a wallet only when that wallet is the only loaded one with its checksum and the record is the only one with it; what was checked stays when the plan is made again.
/// Regression: A record with no id was given to the first wallet of the checksum, so two copies of a wallet shared one wallet's checks.
/// Owner: app
#[test]
fn an_idless_record_goes_to_the_one_wallet_that_has_its_checksum() {
    let mut area = Area::default();
    let mut old = record("");
    old.checks.push(([1, 2, 3, 4], 1));
    area.set_records(vec![old.clone()]);
    area.sync(synced("abcd1234", "w1", false));
    assert_eq!(area.records().len(), 2, "not adopted: a second record");

    let mut area = Area::default();
    area.set_records(vec![old]);
    area.sync(synced("abcd1234", "w1", true));
    assert_eq!(area.records().len(), 1);
    assert_eq!(area.record("w1").map(|r| r.checks.len()), Some(1));
    // Made again: the checks stay.
    area.sync(synced("abcd1234", "w1", true));
    assert_eq!(area.record("w1").map(|r| r.checks.len()), Some(1));
}

/// Invariant: Checks of a seed's copy count one per copy on paper the plan keeps of it and no further; one more check than copies counts nothing more.
/// Regression: Checking the same paper copy again counted a second copy, so a seed with one paper copy read as checked twice.
/// Owner: app
#[test]
fn checks_of_a_seed_never_count_past_its_copies_on_paper() {
    let mut area = Area::default();
    let fp = [1, 2, 3, 4];
    let mut r = record("aa");
    r.spots = vec![spot(At::Place(0), &[fp]), spot(At::Place(1), &[fp])];
    area.set_records(vec![r]);
    for _ in 0..5 {
        area.copy_checked("aa", fp);
    }
    assert_eq!(area.record("aa").map(|r| r.checked(fp)), Some(2));
    // The first check counts for the first place, the second for the second.
    let mut area = Area::default();
    let mut r = record("aa");
    r.spots = vec![spot(At::Place(0), &[fp]), spot(At::Place(1), &[fp])];
    area.set_records(vec![r]);
    area.copy_checked("aa", fp);
    let r = area.record("aa").expect("record");
    assert!(r.place_checked(0));
    assert!(!r.place_checked(1));
}

/// Invariant: A dated check is held once per place and thing (the latest), and the checks with no date take today's date and are to be written again.
/// Regression: A second check of the same copy left two dated entries, and Set the time dated a check already written without writing it again.
/// Owner: app
#[test]
fn a_dated_check_is_one_per_place_and_an_undated_one_takes_today() {
    let mut area = Area::default();
    area.set_records(vec![record("aa")]);
    let d = |date: &str| Dated {
        place: 0,
        what: What::Wallet,
        date: t(date),
        written: true,
        line: t("l"),
        copy: None,
    };
    area.dated_add("aa", d(""));
    area.dated_add("aa", d(""));
    assert_eq!(area.record("aa").map(|r| r.dated.len()), Some(1));
    assert!(area.dated_pending("aa").is_empty());
    assert_eq!(area.date_undated("2026-05-05"), vec![t("aa")]);
    let pending = area.dated_pending("aa");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].date, "2026-05-05");
    assert!(area.date_undated("2026-05-06").is_empty());
}

/// Invariant: An older copy of a vault at a place reads as a warning ("Older copy"), dated or not; a place whose copies were never dated reads Checked only when checked this power-on, else Not checked; a due date is a warning.
/// Regression: A stick read from an older copy of its vault showed Checked with its date, hiding that the newest copy was elsewhere.
/// Owner: app
#[test]
fn a_place_reads_what_this_device_saw_of_its_copies() {
    let fp = [1, 2, 3, 4];
    let mut r = record("aa");
    r.spots = vec![spot(At::Place(0), &[fp])];
    let mut area = Area::default();
    let world = World::new();

    let l = world.lines(&area, &r, &[], None);
    assert_eq!(
        (l[0].state.as_str(), l[0].tone),
        (EN.backups_not_checked, Tone::Warn)
    );
    assert!(l[0].paper);

    r.checks.push((fp, 1));
    let l = world.lines(&area, &r, &[], None);
    assert_eq!(
        (l[0].state.as_str(), l[0].tone),
        (EN.backups_checked, Tone::Ok)
    );

    // A date in the notes: what its age says.
    let notes = [Note::Checked(At::Place(0), What::Seed(0), t("2026-01-01"))];
    let age = |due| Age {
        never: false,
        oldest: Some("2026-01-01".to_string()),
        text: Some("3 months ago".to_string()),
        due,
        clock: true,
        undated: false,
        older: false,
    };
    let l = world.lines(&area, &r, &notes, Some(age(false)));
    assert_eq!(l[0].state, "Checked 3 months ago");
    assert_eq!(l[0].tone, Tone::Ok);
    let l = world.lines(&area, &r, &notes, Some(age(true)));
    assert_eq!(l[0].state, "Checked 3 months ago · To check");
    assert_eq!(l[0].tone, Tone::Warn);

    area.set_records(vec![r.clone()]);
    area.older_mark("aa", 0, What::VaultStick(0));
    let l = world.lines(&area, &r, &notes, Some(age(false)));
    assert_eq!(
        (l[0].state.as_str(), l[0].tone),
        (EN.glance_older_copy, Tone::Warn)
    );
}

/// Invariant: A seed file outside the vault is an error while it waits in the Outbox or a verified receipt names it, and public files read On the stick, For the stick or Not made by where they are.
/// Regression: A seed's file let out for a stick read as a quiet "For the stick", so an unprotected secret was not flagged.
/// Owner: app
#[test]
fn an_unprotected_secret_file_outside_the_vault_is_an_error() {
    let mut r = record("aa");
    let mut s = spot(At::Files, &[]);
    s.secret = vec![t("spending-9a6a2580-")];
    r.spots = vec![s];
    let area = Area::default();
    let mut world = World::new();

    let l = world.lines(&area, &r, &[], None);
    assert_eq!(l[0].state, EN.backups_not_seen, "nothing out yet");

    world.outbox = vec![Waiting {
        name: t("spending-9a6a2580-words.txt"),
        secret: true,
    }];
    let l = world.lines(&area, &r, &[], None);
    assert_eq!(l[0].tone, Tone::Err);
    assert_eq!(l[0].state, "For the stick, unprotected");

    // A file that is not a secret, or another name, is not this one.
    world.outbox = vec![Waiting {
        name: t("spending-9a6a2580-words.txt"),
        secret: false,
    }];
    assert_ne!(world.lines(&area, &r, &[], None)[0].tone, Tone::Err);

    world.outbox = Vec::new();
    world.receipt = Some(Receipt {
        label: t("STICK"),
        time: None,
        files: vec![(t("spending-9a6a2580-words.txt"), false)],
    });
    assert_ne!(
        world.lines(&area, &r, &[], None)[0].tone,
        Tone::Err,
        "not read back"
    );
    world.receipt = Some(Receipt {
        label: t("STICK"),
        time: None,
        files: vec![(t("spending-9a6a2580-words.txt"), true)],
    });
    assert_eq!(world.lines(&area, &r, &[], None)[0].tone, Tone::Err);

    // Public files.
    let mut r = record("aa");
    let mut s = spot(At::Files, &[]);
    s.files = vec![t("w.txt")];
    s.tag = Tag::Public;
    r.spots = vec![s];
    let mut world = World::new();
    assert_eq!(
        world.lines(&area, &r, &[], None)[0].state,
        EN.backups_not_made
    );
    world.outbox = vec![Waiting {
        name: t("w.txt"),
        secret: false,
    }];
    let l = world.lines(&area, &r, &[], None);
    assert_eq!(
        (l[0].state.as_str(), l[0].tone),
        (EN.medium_for_the_stick, Tone::Warn)
    );
    world.receipt = Some(Receipt {
        label: t("STICK"),
        time: Some(14 * 3600 + 120),
        files: vec![(t("w.txt"), true)],
    });
    let l = world.lines(&area, &r, &[], None);
    assert_eq!(
        (l[0].state.as_str(), l[0].tone),
        ("On STICK, 14:02", Tone::Ok)
    );
}

fn summary(name: &str, keys: &[([u8; 4], Option<[u8; 32]>)], copy: u8) -> Summary {
    Summary {
        name: t(name),
        keys: keys.iter().map(|k| k.0).collect(),
        ids: keys.iter().map(|k| k.1).collect(),
        copies: vec![[copy; 32]],
        ..Summary::default()
    }
}

/// Invariant: A seed counts as in a vault only when its 32-byte master id matches: a summary with another id says not, one with none or a seed with none is not verified, and neither is ever read as saved.
/// Regression: A vault was said to hold a seed by its 4-byte fingerprint alone, so a different key with the same fingerprint read as backed up (main 2ba176adc).
/// Owner: app
#[test]
fn a_seed_is_in_a_vault_only_when_all_32_bytes_of_its_id_match() {
    let fp = [1, 2, 3, 4];
    let s = summary("v", &[(fp, Some([5; 32]))], 1);
    assert_eq!(summary_has_seed(&s, fp, Some([5; 32])), Some(true));
    assert_eq!(summary_has_seed(&s, fp, Some([6; 32])), Some(false));
    assert_eq!(summary_has_seed(&s, [9; 4], Some([5; 32])), Some(false));
    assert_eq!(summary_has_seed(&s, fp, None), None);
    let old = summary("v", &[(fp, None)], 1);
    assert_eq!(summary_has_seed(&old, fp, Some([5; 32])), None);
    assert!(summary_fits(&s, "w", false, &[Some(true)], &[Some(false)]));
    assert!(!summary_fits(&s, "w", false, &[None], &[]));
    assert!(!summary_fits(&s, "w", false, &[Some(true)], &[None]));
    assert!(
        !summary_fits(&s, "w", true, &[Some(true)], &[]),
        "the wallet id is not listed"
    );
}

/// Invariant: The vault line says where the seed is kept: an open vault holding it and where its file stands, a locked vault by its summary, "not verified" as locked, "not saved yet" when none, and a locked vault seen nowhere may hold it.
/// Regression: A locked vault's summary matched by fingerprint named the vault although its id was not the seed's.
/// Owner: app
#[test]
fn the_vault_line_names_the_vault_that_holds_the_seed() {
    let fp = [1, 2, 3, 4];
    let mut r = record("aa");
    r.spots = vec![spot(At::Vault(0), &[fp])];
    let area = Area::default();
    let mut world = World::new();
    world.keys = vec![(fp, [5; 32])];
    let line = |w: &World| {
        let l = w.lines(&area, &r, &[], None);
        (l[0].state.to_string(), l[0].tone)
    };
    assert_eq!(
        line(&world),
        (EN.backups_not_saved_yet.to_string(), Tone::Warn)
    );

    // A locked vault file nothing is remembered of may hold it.
    world.vaults.files = vec![VaultFile {
        name: t("a.kdbx"),
        open: None,
        sha: Some([1; 32]),
        summarised: false,
        currency: None,
    }];
    assert_eq!(
        line(&world),
        (EN.backups_vault_locked.to_string(), Tone::Dim)
    );

    // Remembered, with another id: not this seed's.
    world.vaults.files[0].summarised = true;
    world.vaults.summaries = vec![summary("a", &[(fp, Some([6; 32]))], 1)];
    assert_eq!(
        line(&world),
        (EN.backups_not_saved_yet.to_string(), Tone::Warn)
    );
    // Remembered with the id: the vault, its file's state.
    world.vaults.summaries = vec![summary("a", &[(fp, Some([5; 32]))], 1)];
    assert_eq!(line(&world), ("a.kdbx · unchanged".to_string(), Tone::Ok));
    // By fingerprint alone: not verified.
    world.vaults.summaries = vec![summary("a", &[(fp, None)], 1)];
    assert_eq!(
        line(&world),
        (EN.backups_vault_locked.to_string(), Tone::Dim)
    );

    // Open and holding it.
    world.vaults.summaries = Vec::new();
    world.vaults.open = vec![OpenVault {
        keys: vec![fp],
        wallets: Vec::new(),
    }];
    world.vaults.files = vec![VaultFile {
        name: t("a.kdbx"),
        open: Some(0),
        sha: None,
        summarised: true,
        currency: Some(Currency::Changed),
    }];
    assert_eq!(
        line(&world),
        ("a.kdbx · changed since written".to_string(), Tone::Warn)
    );
    world.vaults.files[0].currency = Some(Currency::NeverWritten);
    assert_eq!(line(&world).1, Tone::Warn);
    // An open vault that holds another seed does not.
    world.vaults.open = vec![OpenVault {
        keys: vec![[9; 4]],
        wallets: Vec::new(),
    }];
    assert_eq!(line(&world).0, EN.backups_not_saved_yet);
}

fn known(id: &str, lines: Option<Vec<Line>>) -> Known {
    Known {
        sum: t("s"),
        id: t(id),
        name: t(id),
        shape: t(""),
        wallet: None,
        lines,
    }
}

/// Invariant: Every wallet is listed once by id (loaded first, then an open vault's, then a locked vault's summary); a summary names a wallet only with a checksum and an id and ids as many as sums; a wallet a vault holds with no plan reads "no plan kept"; a locked vault's wallet offers its vault to unlock.
/// Regression: A wallet loaded and also in a vault was listed twice, and a summary kept without ids listed wallets that could not be told apart.
/// Owner: app
#[test]
fn every_wallet_is_listed_once_by_id() {
    let area = Area::default();
    let mut world = World::new();
    world.vaults.summaries = vec![
        Summary {
            name: t("v"),
            wallets: vec![
                (t("A"), t("2 of 3")),
                (t("B"), t("1 of 1")),
                (t("C"), t("1 of 1")),
            ],
            sums: vec![t("sa"), t("sb"), t("")],
            wallet_ids: vec![t("a"), t("b"), t("c")],
            plan_ids: vec![t("b")],
            ..Summary::default()
        },
        Summary {
            name: t("old"),
            wallets: vec![(t("D"), t("1 of 1")), (t("E"), t("1 of 1"))],
            sums: vec![t("sd"), t("se")],
            wallet_ids: vec![t("d")],
            ..Summary::default()
        },
    ];
    let facts_of = |w: &World| {
        let age = |_: &[Option<Text>]| None;
        let facts = Facts {
            medium: Medium::Stick,
            tz_min: 0,
            outbox: &[],
            receipt: None,
            age: &age,
            vaults: &w.vaults,
            keys: &[],
        };
        entries(
            &facts,
            &area,
            vec![known("a", None)],
            vec![known("a", None), known("x", None)],
        )
    };
    let all = facts_of(&world);
    let ids: Vec<&str> = all.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(
        ids,
        ["a", "x", "b"],
        "c has no checksum, d's summary has fewer ids than sums, a is once"
    );
    // a is in a vault (the first summary) with no plan: no plan kept.
    let a = &all[0];
    assert_eq!(
        a.lines.as_ref().map(|l| l[0].state.as_str()),
        Some(EN.backups_plan_not_kept)
    );
    assert!(a.unlock.is_none());
    // x is in no vault: no map.
    assert!(all[1].lines.is_none());
    // b is listed from the locked vault, which keeps its plan: In v, locked.
    assert_eq!(all[2].unlock.as_ref().map(|u| u.as_str()), Some("v"));
    assert_eq!(
        all[2].lines.as_ref().map(|l| l[0].state.as_str()),
        Some("In v · locked")
    );
}

/// Invariant: Home's two counts are the wallets known and those with no map: a wallet a locked vault holds counts as backed up, and a summary whose ids do not line up with its sums counts none.
/// Regression: A wallet in two places was counted twice, and a summary kept without ids counted wallets as not backed up.
/// Owner: app
#[test]
fn the_counts_are_the_wallets_known_and_those_with_no_map() {
    let mut world = World::new();
    world.vaults.summaries = vec![
        Summary {
            wallets: vec![(t("A"), t("")), (t("B"), t(""))],
            sums: vec![t("sa"), t("sb")],
            wallet_ids: vec![t("a"), t("b")],
            ..Summary::default()
        },
        Summary {
            wallets: vec![(t("Z"), t("")), (t("Y"), t(""))],
            sums: vec![t("sz"), t("sy")],
            wallet_ids: vec![t("z")],
            ..Summary::default()
        },
    ];
    let age = |_: &[Option<Text>]| None;
    let facts = Facts {
        medium: Medium::Stick,
        tz_min: 0,
        outbox: &[],
        receipt: None,
        age: &age,
        vaults: &world.vaults,
        keys: &[],
    };
    let ids = [t("x"), t("a"), t("y")];
    let got = counts(&facts, &ids, &|id| id == "y");
    // x: no map, a: counted once (no map where loaded), y: mapped, b: held by a vault.
    assert_eq!(got, (4, 2));
}

fn line_of(at: At, state: &str, tone: Tone, paper: bool) -> Line {
    Line {
        place: t("p"),
        holds: t("h"),
        tag: None,
        public_too: false,
        state: t(state),
        tone,
        at: Some(at),
        paper,
    }
}

/// Invariant: The wallet card's backup line counts paper copies as checked only when all are, names the vault and the files, and reads Not backed up with no map, or "no plan kept" for a wallet a vault holds.
/// Regression: The card said every paper copy was checked when one of two was not.
/// Owner: app
#[test]
fn the_wallet_cards_backup_line_says_what_is_backed_up() {
    assert_eq!(backup_line_from(false, None), EN.backups_not_backed);
    assert_eq!(backup_line_from(true, None), EN.backups_no_plan_kept);
    let both = [
        line_of(At::Place(0), "Checked", Tone::Ok, true),
        line_of(At::Place(1), "Checked", Tone::Ok, true),
        line_of(At::Vault(0), "a.kdbx · unchanged", Tone::Ok, false),
        line_of(At::Files, "For the stick", Tone::Warn, false),
    ];
    assert_eq!(
        backup_line_from(false, Some(&both)),
        "Backup: paper ×2 checked · a.kdbx · unchanged · files for the stick"
    );
    let one = [
        line_of(At::Place(0), "Checked", Tone::Ok, true),
        line_of(At::Place(1), "Not checked", Tone::Warn, true),
    ];
    assert_eq!(
        backup_line_from(false, Some(&one)),
        "Backup: paper 1 of 2 checked"
    );
    assert_eq!(
        backup_line_from(
            false,
            Some(&[line_of(At::Software, "Shown", Tone::Ok, false)])
        ),
        "Backup: planned"
    );
}

fn keep(places: &[(usize, What)]) -> KeptPlan {
    KeptPlan {
        places: places
            .iter()
            .map(|(p, w)| faraday_plan::Spot {
                at: At::Place(*p),
                holds: vec![(*w, Tag::Public)],
            })
            .collect(),
        names: vec![t("A"), t("B")],
    }
}

fn check(p: usize, what: What, line: Option<Text>) -> Check {
    let line = line.unwrap_or_else(|| {
        place_line(&keep(&[(p, what)]).places, &[t("A"), t("B")], p, what).unwrap_or_default()
    });
    Check {
        at: At::Place(p),
        what,
        date: t("2026-02-02"),
        line,
    }
}

/// Invariant: A dated check is written only into the newest copy of a vault that keeps this wallet's plan, and only for a place whose line in that plan is the line the check was made under; any other writes nothing.
/// Regression: A check made under another plan, or a vault that was not the newest copy, took the date.
/// Owner: app
#[test]
fn a_dated_check_is_written_only_where_the_plan_and_the_copy_agree() {
    let plans = [keep(&[(0, What::Wallet)])];
    let ok = [check(0, What::Wallet, None)];
    let old = vec![
        Note::Checked(At::Place(0), What::Wallet, t("2025-01-01")),
        Note::Holder([1; 4], t("x")),
    ];
    let (notes, wrote) = notes_after(true, &plans, old.clone(), &ok).expect("written");
    assert_eq!(wrote, vec![true]);
    assert_eq!(notes.len(), 2);
    assert!(notes.contains(&Note::Checked(At::Place(0), What::Wallet, t("2026-02-02"))));
    assert!(notes.contains(&Note::Holder([1; 4], t("x"))));
    // Not the newest copy; no plan kept; another plan's line; a place that does not keep it.
    assert!(notes_after(false, &plans, old.clone(), &ok).is_none());
    assert!(notes_after(true, &[], old.clone(), &ok).is_none());
    assert!(
        notes_after(
            true,
            &plans,
            old.clone(),
            &[check(0, What::Wallet, Some(t("B\nplace0 wallet")))]
        )
        .is_none()
    );
    assert!(notes_after(true, &plans, old.clone(), &[check(1, What::Wallet, None)]).is_none());
    // A mix: only the one that fits is written.
    let mix = [check(0, What::Wallet, None), check(1, What::Wallet, None)];
    assert_eq!(fits(&plans, &mix), vec![true, false]);
}

/// Invariant: Of a copy of the vault the stick held, only that copy or one sealed from it takes a check; another vault takes it, and with no vault none does.
/// Regression: A check made from a stick's old copy dated the newest copy of the same vault.
/// Owner: app
#[test]
fn a_stick_check_is_taken_only_by_its_own_copy_or_another_vault() {
    let copy = ([1u8; 32], [2u8; 32]);
    assert!(copy_takes(None, Some([9; 32]), |_| false));
    assert!(copy_takes(Some(copy), Some([1; 32]), |c| *c == copy));
    assert!(!copy_takes(Some(copy), Some([1; 32]), |_| false));
    assert!(copy_takes(Some(copy), Some([7; 32]), |_| false));
    assert!(!copy_takes(Some(copy), None, |_| true));
}

/// Invariant: Choosing a wallet in the list shows that wallet, and the wallet shown is held to the list's length when the list shrinks.
/// Regression: A list that shrank after a choice left the page on a wallet that was not there.
/// Owner: app
#[test]
fn choosing_a_wallet_shows_it_held_to_the_list() {
    let three = || {
        vec![
            entry("a", None, None),
            entry("b", None, None),
            entry("c", None, None),
        ]
    };
    let ways = Ways::default();
    let drawn_rows = drawn(three(), 0, (1600, 1000));
    assert!(drawn_rows.contains(&Press::Choose(2)));
    let view = faraday_app_test::TestView::device();
    let mut state = State::new();
    let _ = BackupsList::update(&mut state, Press::Choose(2).into(), &view.ctx());
    assert_eq!(Model::of(three(), state.area().at(), ways).at, 2);
    let shrunk = vec![entry("a", None, None), entry("b", None, None)];
    assert_eq!(Model::of(shrunk, state.area().at(), ways).at, 1);
}

/// Invariant: A check dated after today (a clock once set wrong forward) reads as due, a warning, through the plan's own ages; with the clock not checked no check is due.
/// Regression: The list was given ages that did not count a date after today as due, so a copy "checked" in the future read Ok for ever.
/// Owner: app
#[test]
fn a_check_dated_after_today_reads_due_through_the_plans_ages() {
    let fp = [1, 2, 3, 4];
    let mut r = record("aa");
    r.spots = vec![spot(At::Place(0), &[fp])];
    let area = Area::default();
    let world = World::new();
    let notes = [Note::Checked(At::Place(0), What::Seed(0), t("2026-11-01"))];
    let iv = Some(faraday_plan::age::Interval::default());

    let age = ages(t("2026-10-23"), iv);
    let l = world.lines_by(&area, &r, &notes, &age);
    assert_eq!(l[0].state, "Checked 2026-11-01 · To check");
    assert_eq!(l[0].tone, Tone::Warn);

    // A date this year, not yet an interval old, is not due.
    let notes = [Note::Checked(At::Place(0), What::Seed(0), t("2026-10-01"))];
    let l = world.lines_by(&area, &r, &notes, &age);
    assert_eq!(l[0].state, "Checked 22 days ago");
    assert_eq!(l[0].tone, Tone::Ok);

    // No clock checked: no age told and nothing due.
    let age = ages(t(""), iv);
    let notes = [Note::Checked(At::Place(0), What::Seed(0), t("2026-11-01"))];
    let l = world.lines_by(&area, &r, &notes, &age);
    assert_eq!(l[0].tone, Tone::Ok);
}

fn entry(name: &str, lines: Option<Vec<Line>>, wallet: Option<usize>) -> Entry {
    Entry {
        sum: t(name),
        id: t(name),
        name: t(name),
        shape: t("2 of 3 · native SegWit"),
        wallet,
        lines,
        unlock: None,
    }
}

fn line(place: &str) -> Line {
    Line {
        place: t(place),
        holds: t("Seed 1"),
        tag: Some(Tag::Secret),
        public_too: false,
        state: t("Checked"),
        tone: Tone::Ok,
        at: Some(At::Place(0)),
        paper: true,
    }
}

/// Invariant: A place that holds something sealed and also a public file names public beside sealed on its row, and a place holding no public file reads its tag alone.
/// Regression: The row read "Descriptor · Text file · sealed" for a place holding a vault and a public descriptor file, so a public file was called sealed (the place's worse tag, shown alone).
/// Owner: app
#[test]
fn a_place_with_a_public_file_beside_a_vault_is_not_called_sealed_alone() {
    let rows = |files: Vec<Text>| {
        let mut r = record("aa");
        let mut s = spot(At::Place(0), &[]);
        s.holds = vec![t("Vault 1"), t("Descriptor")];
        s.tag = Tag::Sealed;
        s.files = files;
        r.spots = vec![s];
        let world = World::new();
        let lines = world.lines(&Area::default(), &r, &[], None);
        let model = Model::of(vec![entry("A", Some(lines), None)], 0, Ways::default());
        faraday_app_test::texts_of((480, 4000), |ui| {
            <BackupsList as faraday_present::Page>::draw(&model, ui);
        })
    };
    let with = rows(vec![t("w.txt")]);
    assert!(
        with.iter().any(|x| x.ends_with("sealed, public")),
        "{with:?}"
    );
    let without = rows(Vec::new());
    assert!(
        without.iter().any(|x| x.ends_with("· sealed")),
        "{without:?}"
    );
    assert!(!without.iter().any(|x| x.contains("public")), "{without:?}");
}

/// What a page of `entries` with `at` shown draws on a canvas of this size: each control's press, in the order drawn.
fn drawn(entries: Vec<Entry>, at: usize, size: (u16, u16)) -> Vec<Press> {
    drawn_with(
        entries,
        at,
        size,
        Ways {
            make: true,
            restore: true,
        },
    )
}

fn drawn_with(entries: Vec<Entry>, at: usize, size: (u16, u16), ways: Ways) -> Vec<Press> {
    let model = Model::of(entries, at, ways);
    faraday_app_test::hits_of(size, |ui| {
        <BackupsList as faraday_present::Page>::draw(&model, ui)
    })
    .into_iter()
    .map(|h| h.press)
    .collect()
}

/// What pressing `press` sends up.
fn pressed(press: Press) -> Vec<Out> {
    let view = faraday_app_test::TestView::device();
    let mut state = State::new();
    faraday_app_test::seen(BackupsList::update(&mut state, press.into(), &view.ctx())).outs
}

/// Invariant: With no wallet known the page offers Make a new wallet and Restore, each of which begins its flow.
/// Regression: The list with no wallet drew a heading and no way on, or drew Make a new wallet and sent Restore.
/// Owner: app
#[test]
fn with_no_wallet_the_page_offers_make_and_restore_and_each_begins_its_flow() {
    let presses = drawn(Vec::new(), 0, (480, 4000));
    assert_eq!(presses, vec![Press::Make, Press::Restore]);
    assert!(matches!(
        pressed(Press::Make).as_slice(),
        [Out::CreateWallet]
    ));
    assert!(matches!(
        pressed(Press::Restore).as_slice(),
        [Out::RestoreWallet]
    ));
}

/// Invariant: On the small panel the wallet shown is turned with Previous and Next, each drawn dimmed, with no press, at its end of the list, and no turning is drawn for one wallet.
/// Regression: Previous at the first wallet and Next at the last were pressable and turned past the list's end.
/// Owner: app
#[test]
fn on_a_small_panel_previous_and_next_are_dimmed_at_the_ends_of_the_list() {
    let three = || {
        vec![
            entry("a", None, None),
            entry("b", None, None),
            entry("c", None, None),
        ]
    };
    assert_eq!(drawn(three(), 0, (480, 4000)), vec![Press::Choose(1)]);
    assert_eq!(
        drawn(three(), 1, (480, 4000)),
        vec![Press::Choose(0), Press::Choose(2)]
    );
    assert_eq!(drawn(three(), 2, (480, 4000)), vec![Press::Choose(1)]);
    assert!(drawn(vec![entry("a", None, None)], 0, (480, 4000)).is_empty());
}

/// Invariant: A control whose press does nothing here is drawn without one: Open the wallet, Back up, Unlock and a place's row take no press.
/// Regression: The port drew Open the wallet, Back up and a place's row pressable while nothing took the press, so a tap showed no effect.
/// Owner: app
#[test]
fn controls_that_do_nothing_here_take_no_press() {
    let mut e = entry("a", Some(vec![line("Place 1"), line("Vault")]), Some(0));
    e.unlock = Some(t("Main"));
    assert!(drawn(vec![e], 0, (480, 4000)).is_empty());
}

/// Invariant: Beside the list pane every wallet is a row that shows it; the one shown is not turned by Previous and Next.
/// Regression: A wide page drew the list pane with no way to choose a wallet in it.
/// Owner: app
#[test]
fn on_a_wide_panel_each_wallet_is_a_row_that_shows_it() {
    let two = vec![entry("a", None, None), entry("b", None, None)];
    assert_eq!(
        drawn(two, 0, (1600, 1000)),
        vec![Press::Choose(0), Press::Choose(1)]
    );
}

/// Invariant: Make a new wallet and Restore are offered only where the page they open is built, and drawn dimmed, with no press, where it is not.
/// Regression: Make a new wallet was drawn pressable while Create was not built, and a press opened a page that panicked.
/// Owner: app
#[test]
fn a_way_in_is_offered_only_where_its_page_is_built() {
    let none = |make, restore| drawn_with(Vec::new(), 0, (480, 4000), Ways { make, restore });
    assert_eq!(none(true, true), vec![Press::Make, Press::Restore]);
    assert_eq!(none(false, true), vec![Press::Restore]);
    assert_eq!(none(true, false), vec![Press::Make]);
    assert!(none(false, false).is_empty());
}

/// Invariant: Today is the person's local day, from the time-zone setting; Set the time's correction is not a zone.
/// Regression: Today was the UTC day, and the zone was read from the clock's correction, so a copy east of UTC fell due hours late.
/// Owner: app
#[test]
fn today_is_the_local_day_from_the_time_zone_setting() {
    // 2027-10-22 22:00 UTC is 2027-10-23 08:00 at UTC+10.
    let unix = 1_824_242_400;
    assert_eq!(crate::present::today_of(unix, 0).as_str(), "2027-10-22");
    assert_eq!(crate::present::today_of(unix, 600).as_str(), "2027-10-23");
    // West of UTC the day is the earlier one.
    assert_eq!(
        crate::present::today_of(unix, -23 * 60).as_str(),
        "2027-10-21"
    );
    let clock = faraday_kernel::Clock {
        now_ms: 0,
        unix_secs: unix,
        offset_secs: 7200,
        set: true,
        last_input_ms: 0,
        prev_key_ms: 0,
    };
    // The clock reads 2 hours on from `unix` by its correction; the zone is the setting's alone.
    let (today, zone) = crate::present::when(&clock, Some(600));
    assert_eq!(zone, 600);
    assert_eq!(today.as_str(), "2027-10-23");
    assert_eq!(crate::present::when(&clock, None).1, 0);
}

/// Invariant: A copy last checked a year ago to the day reads due on the person's local day, east of UTC, where the UTC day would call it fine.
/// Regression: The UTC day was used as today, so at UTC+10 a copy fell due ten hours late.
/// Owner: app
#[test]
fn east_of_utc_a_copy_is_due_on_its_local_anniversary() {
    let unix = 1_824_242_400;
    let mut r = record("aa");
    r.spots = vec![spot(At::Place(0), &[[1, 2, 3, 4]])];
    let notes = [Note::Checked(At::Place(0), What::Seed(0), t("2026-10-23"))];
    let (area, world) = (Area::default(), World::new());
    let iv = Some(faraday_plan::age::Interval::default());
    let state = |zone| {
        let age = ages(crate::present::today_of(unix, zone), iv);
        world.lines_by(&area, &r, &notes, &age)[0].tone
    };
    assert_eq!(state(600), Tone::Warn);
    assert_eq!(state(0), Tone::Ok);
}

/// Invariant: A wallet whose check interval is not known reads a dated copy as due, never fine; with the clock not checked nothing is due.
/// Regression: The 12 months stood in for an unknown interval, so a copy checked 40 days ago under a 27-day margin read fine.
/// Owner: app
#[test]
fn an_unknown_check_interval_reads_a_dated_copy_as_due() {
    let mut r = record("aa");
    r.spots = vec![spot(At::Place(0), &[[1, 2, 3, 4]])];
    let notes = [Note::Checked(At::Place(0), What::Seed(0), t("2026-09-13"))];
    let (area, world) = (Area::default(), World::new());
    let tone = |today: &str, iv| {
        let age = ages(t(today), iv);
        world.lines_by(&area, &r, &notes, &age)[0].tone
    };
    assert_eq!(tone("2026-10-23", None), Tone::Warn);
    assert_eq!(
        tone(
            "2026-10-23",
            Some(faraday_plan::age::Interval::of(Some(27)))
        ),
        Tone::Warn
    );
    assert_eq!(tone("", None), Tone::Ok);
    // Even a check made today is not told fine while the interval is unknown.
    let notes = [Note::Checked(At::Place(0), What::Seed(0), t("2026-10-23"))];
    let today = |iv| {
        let age = ages(t("2026-10-23"), iv);
        world.lines_by(&area, &r, &notes, &age)[0].tone
    };
    assert_eq!(today(None), Tone::Warn);
    assert_eq!(
        today(Some(faraday_plan::age::Interval::default())),
        Tone::Ok
    );
}
