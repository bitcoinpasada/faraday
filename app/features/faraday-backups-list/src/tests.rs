//! The Backups list, by what a person checking that every wallet is backed up would notice, and
//! by what a lock keeps of it.

use faraday_kernel::session::FileKind;
use faraday_kernel::vaults::{self, Currency, KnownKey, KnownWallet, Remembered, VaultHolds};
use faraday_kernel::{Carried, Feature, FileId};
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
        untold: false,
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

/// Invariant: A lock keeps each wallet's record whole (its places, what each holds, marks, checks, ids, Krux codes and plan) and nothing that was held only in memory (a dated check, an older-copy mark, a stick check waiting for the clock).
/// Regression: A field added to the record is written and not read back, or two fields of a line change places, so a lock loses what was seen of a backup.
/// Owner: app
#[test]
fn a_lock_keeps_the_records_and_not_what_was_held_in_memory() {
    let fp = [1, 2, 3, 4];
    let mut r = record("aa");
    for at in [
        At::Place(0),
        At::Vault(0),
        At::Vault(1),
        At::Files,
        At::Software,
        At::Away,
    ] {
        r.spots.push(spot(at, &[fp, [5; 4]]));
    }
    r.spots[0].holds = vec![t("Seed 1"), t("Descriptor")];
    r.spots[1].tag = Tag::Sealed;
    r.spots[1].untold = true;
    r.spots[3].tag = Tag::Public;
    r.spots[3].files = vec![t("w.txt"), t("w.png")];
    r.spots[3].secret = vec![t("spending-9a6a2580-")];
    r.shown = true;
    r.printed = true;
    r.passphrases.push([9; 4]);
    r.checks.push((fp, 2));
    r.ids.push((fp, [7; 32]));
    r.answers = t("a\nb");
    let kef = |png: Option<&str>, on: bool| KefMark {
        png: png.map(t),
        file: t("c.kef"),
        checked: on,
        sha: [8; 32],
        low: !on,
        label: on,
        scanned: !on,
        side: 33,
        paper: on,
    };
    r.kefs = vec![(fp, kef(Some("c.png"), true)), ([5; 4], kef(None, false))];
    // A second wallet: its lines are its own, and it was marked the other way about.
    let mut other = record("bb");
    other.envelopes = true;
    let mut state = State::new();
    let mut kept = vec![r, other];
    kept[0].dated.push(Dated {
        place: 0,
        what: What::Wallet,
        date: t("2026-01-01"),
        written: false,
        line: t("Alice's\nplace0 wallet"),
        copy: None,
    });
    state.area_mut().set_records(kept.clone());
    state.area_mut().older_mark("aa", 0, What::VaultStick(0));
    state
        .area_mut()
        .undated_hold("aa", 0, What::Wallet, "line", ([1; 32], [2; 32]));

    let mut carried = Carried::empty();
    BackupsList::carry(&mut state, &mut carried);
    let view = faraday_app_test::TestView::device();
    let (next, _) = BackupsList::start(&mut carried, &view.ctx());

    kept[0].dated.clear();
    assert_eq!(next.area().records(), kept);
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
    assert!(!String::from_utf8_lossy(&bytes).contains("Alice"));
    // A stick is its place's.
    assert!(decode(&bytes)[0].spots[0].at == At::Place(1));
}

/// Invariant: Kept lines that do not read are skipped without losing the rest: an unknown place or tag, a flag that is not 0 or 1 and a field count a Krux line was never written with drop their line; a Krux line from before the drawn copy or the paper mark was kept reads as not scanned, not on paper; a line before any wallet attaches to nothing.
/// Regression: One bad line made the whole kept state unreadable, or a line before the first wallet attached to the next wallet.
/// Owner: app
#[test]
fn kept_lines_that_do_not_read_are_skipped_and_the_rest_stays() {
    let sha = faraday_plan::hex32(&[9; 32]).to_string();
    let kef7 = format!("kef\t01020304\t\tc.kef\t1\t{sha}\t0\t0\n");
    let kef8 = format!("kef\t01020304\t\tc.kef\t1\t{sha}\t0\t0\t1\n");
    let kef9 = format!("kef\t05060708\t\tc.kef\t1\t{sha}\t0\t0\t1\t33\n");
    let kef_flag = format!("kef\t01020304\t\tc.kef\t2\t{sha}\t0\t0\t0\t0\t0\n");
    let text = format!(
        "check\t01020304\t1\nbackup\tsum\tname\t0\nwid\tid\nspot\tnowhere\tsecret\t\t\t\t\nspot\tplace0\tbogus\t\t\t\t\nspot\tplace0\tsecret\tSeed 1\t01020304\t\t\ncheck\tzz\t1\ncheck\t01020304\tx\ncheck\t01020304\t3\n{kef7}{kef8}{kef9}{kef_flag}"
    );
    let all = decode(text.as_bytes());
    assert_eq!(all.len(), 1);
    let r = &all[0];
    assert_eq!(r.id, "id");
    assert_eq!(r.spots.len(), 1);
    assert_eq!(r.spots[0].tag, Tag::Secret);
    assert!(r.spots[0].untold, "a line that does not say");
    assert_eq!(r.checks, vec![([1, 2, 3, 4], 3)]);
    assert_eq!(r.kefs.len(), 2);
    let (seven, nine) = (&r.kefs[0].1, &r.kefs[1].1);
    assert!(!seven.scanned && seven.side == 0 && !seven.paper);
    assert!(nine.scanned && nine.side == 33 && !nine.paper);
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

    // Two records kept without an id: which is this wallet's cannot be told.
    let mut area = Area::default();
    let mut two = record("");
    two.checks.push(([5; 4], 1));
    let mut one = record("");
    one.checks.push(([1, 2, 3, 4], 1));
    area.set_records(vec![one, two]);
    area.sync(synced("abcd1234", "w1", true));
    assert_eq!(area.record("w1").map(|r| r.checks.len()), Some(0));

    let mut area = Area::default();
    area.set_records(vec![old]);
    area.sync(synced("abcd1234", "w1", true));
    assert_eq!(area.records().len(), 1);
    assert_eq!(area.record("w1").map(|r| r.checks.len()), Some(1));
    // Made again: the checks stay.
    area.sync(synced("abcd1234", "w1", true));
    assert_eq!(area.record("w1").map(|r| r.checks.len()), Some(1));
}

/// Invariant: Checks of a seed's copy count one per copy on paper the plan keeps of it and no further: the first makes the first place that keeps it read checked, the second the second.
/// Regression: Checking the same paper copy again counted a further copy, or one check made every place with that seed read as checked.
/// Owner: app
#[test]
fn checks_of_a_seed_never_count_past_its_copies_on_paper() {
    let fp = [1, 2, 3, 4];
    let mut area = Area::default();
    let mut r = record("aa");
    // The vault holds the seed too, and is no copy on paper.
    r.spots = vec![
        spot(At::Place(0), &[fp]),
        spot(At::Place(1), &[fp]),
        spot(At::Vault(0), &[fp]),
    ];
    area.set_records(vec![r]);
    let tones = |area: &Area| {
        let r = area.record("aa").expect("the record");
        let l = World::new().lines(area, r, &[], None);
        (l[0].tone, l[1].tone)
    };
    assert_eq!(tones(&area), (Tone::Warn, Tone::Warn));
    area.copy_checked("aa", fp);
    assert_eq!(tones(&area), (Tone::Ok, Tone::Warn));
    for _ in 0..4 {
        area.copy_checked("aa", fp);
    }
    assert_eq!(tones(&area), (Tone::Ok, Tone::Ok));
    assert_eq!(area.record("aa").map(|r| r.checks[0].1), Some(2));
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
        text: Some("3 months ago".to_string()), // the plan's words, handed through
        due,
        clock: true,
        undated: false,
        older: false,
    };
    let l = world.lines(&area, &r, &notes, Some(age(false)));
    assert_eq!(
        l[0].state,
        Text::fill(EN.backups_checked_n, &["3 months ago"])
    );
    assert_eq!(l[0].tone, Tone::Ok);
    let l = world.lines(&area, &r, &notes, Some(age(true)));
    assert_eq!(
        l[0].state,
        Text::fill(EN.backups_checked_due, &["3 months ago"])
    );
    assert_eq!(l[0].tone, Tone::Warn);

    area.set_records(vec![r.clone()]);
    area.older_mark("aa", 0, What::VaultStick(0));
    let l = world.lines(&area, &r, &notes, Some(age(false)));
    assert_eq!(
        (l[0].state.as_str(), l[0].tone),
        (EN.glance_older_copy, Tone::Warn)
    );
}

/// Invariant: A seed file outside the vault is an error while it waits in the Outbox or a verified receipt names it.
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
}

/// Invariant: A wallet's public files read On the stick only when the last visit wrote every one of them, For the stick while each is written or waits in the Outbox, and Not made otherwise.
/// Regression: One of two files written made both read as on the stick.
/// Owner: app
#[test]
fn public_files_read_on_the_stick_only_when_all_were_written() {
    let area = Area::default();
    let mut r = record("aa");
    let mut s = spot(At::Files, &[]);
    s.files = vec![t("w.txt"), t("w.png")];
    s.tag = Tag::Public;
    r.spots = vec![s];
    let mut world = World::new();
    assert_eq!(
        world.lines(&area, &r, &[], None)[0].state,
        EN.backups_not_made
    );
    let waits = |name| Waiting {
        name: t(name),
        secret: false,
    };
    let wrote = |names: &[&str]| {
        Some(Receipt {
            label: t("STICK"),
            time: Some(14 * 3600 + 120),
            files: names.iter().map(|n| (t(n), true)).collect(),
        })
    };
    let state = |w: &World| {
        let l = w.lines(&area, &r, &[], None);
        (l[0].state.clone(), l[0].tone)
    };
    let for_the = (t(EN.medium_for_the_stick), Tone::Warn);
    world.outbox = vec![waits("w.txt")];
    assert!(state(&world) == (t(EN.backups_not_made), Tone::Warn));
    world.outbox = vec![waits("w.txt"), waits("w.png")];
    assert!(state(&world) == for_the);
    // One written, one waiting: not on the stick yet.
    world.outbox = vec![waits("w.png")];
    world.receipt = wrote(&["w.txt"]);
    assert!(state(&world) == for_the);
    world.outbox = Vec::new();
    world.receipt = wrote(&["w.png", "w.txt"]);
    let on = Text::fill(EN.backups_on_stick_timed, &["STICK", "14:02"]);
    assert!(state(&world) == (on, Tone::Ok));
}

fn seeds(of: &[([u8; 4], Option<[u8; 32]>)]) -> Option<Vec<KnownKey>> {
    let seed = |(fingerprint, id): &([u8; 4], Option<[u8; 32]>)| KnownKey {
        fingerprint: *fingerprint,
        id: *id,
    };
    Some(of.iter().map(seed).collect())
}

/// A vault remembered, by what its file of hash `file` holds.
fn summary(name: &str, keys: &[([u8; 4], Option<[u8; 32]>)], file: u8) -> Summary {
    Summary {
        name: t(name),
        seeds: seeds(keys),
        contents_file: Some([file; 32]),
        file: Some(FileId::minted(1)),
        ..Summary::default()
    }
}

/// An open vault read to hold `keys`, opened from the vault file `source`.
fn open_vault(keys: &[([u8; 4], Option<[u8; 32]>)], source: usize) -> OpenVault {
    OpenVault {
        read: true,
        seeds: seeds(keys),
        wallets: Vec::new(),
        source: Some(source),
    }
}

/// The vault file `name` of hash `sha`, not open.
fn vault_file(name: &str, sha: u8, currency: Currency) -> VaultFile {
    VaultFile {
        name: t(name),
        open: None,
        sha: Some([sha; 32]),
        summarised: true,
        currency: Some(currency),
    }
}

/// Invariant: A seed counts as in a vault only when its 32-byte master id matches: a vault with another id says not, one with none or a seed with none is not verified, and neither is ever read as saved.
/// Regression: A vault was said to hold a seed by its 4-byte fingerprint alone, so a different key with the same fingerprint read as backed up (main 2ba176adc).
/// Owner: app
#[test]
fn a_seed_is_in_a_vault_only_when_all_32_bytes_of_its_id_match() {
    let fp = [1, 2, 3, 4];
    let s = summary("v", &[(fp, Some([5; 32]))], 1);
    let held = s.seeds.as_deref();
    assert_eq!(has_seed(held, fp, Some([5; 32])), Some(true));
    assert_eq!(has_seed(held, fp, Some([6; 32])), Some(false));
    assert_eq!(has_seed(held, [9; 4], Some([5; 32])), Some(false));
    assert_eq!(has_seed(held, fp, None), None);
    // A vault whose seeds were not worked out says nothing of any.
    assert_eq!(has_seed(None, fp, Some([5; 32])), None);
    let old = seeds(&[(fp, None)]);
    assert_eq!(has_seed(old.as_deref(), fp, Some([5; 32])), None);
    assert!(summary_fits(&s, "w", false, &[Some(true)], &[Some(false)]));
    assert!(!summary_fits(&s, "w", false, &[None], &[]));
    assert!(!summary_fits(&s, "w", false, &[Some(true)], &[None]));
    assert!(
        !summary_fits(&s, "w", true, &[Some(true)], &[]),
        "the wallet id is not listed"
    );
}

/// The line of a vault whose plan seals the seeds `copies` there, as `w` stands.
fn vault_line(w: &World, copies: &[[u8; 4]], untold: bool) -> (String, Tone) {
    let mut r = record("aa");
    r.spots = vec![Spot {
        untold,
        ..spot(At::Vault(0), copies)
    }];
    let l = w.lines(&Area::default(), &r, &[], None);
    (l[0].state.to_string(), l[0].tone)
}

/// Invariant: The vault line says where the seed is kept: an open vault holding it and where the file it was opened from stands, a locked vault by its summary, "not verified" as locked, "not saved yet" when none, and a locked vault seen nowhere may hold it.
/// Regression: A locked vault's summary matched by fingerprint named the vault although its id was not the seed's.
/// Owner: app
#[test]
fn the_vault_line_names_the_vault_that_holds_the_seed() {
    let fp = [1, 2, 3, 4];
    let mut world = World::new();
    world.keys = vec![(fp, [5; 32])];
    let line = |w: &World| vault_line(w, &[fp], false);
    let not_saved = (EN.backups_not_saved_yet.to_string(), Tone::Warn);
    let a_locked_one = (EN.backups_vault_locked.to_string(), Tone::Dim);
    let not_known = (EN.backups_not_seen.to_string(), Tone::Dim);
    assert_eq!(line(&world), not_saved);

    // A locked vault file nothing is remembered of may hold it.
    world.vaults.files = vec![vault_file("a.kdbx", 1, Currency::Unchanged)];
    world.vaults.files[0].summarised = false;
    assert_eq!(line(&world), a_locked_one);

    // Remembered, with another id: not this seed's.
    world.vaults.files[0].summarised = true;
    world.vaults.summaries = vec![summary("a", &[(fp, Some([6; 32]))], 1)];
    assert_eq!(line(&world), not_saved);
    // Remembered with the id: the vault, its file's state.
    world.vaults.summaries = vec![summary("a", &[(fp, Some([5; 32]))], 1)];
    assert_eq!(
        line(&world),
        (format!("a.kdbx · {}", EN.backups_unchanged), Tone::Ok)
    );
    // Where its file stands is not known: nor is the line.
    world.vaults.files[0].currency = None;
    assert_eq!(line(&world).1, Tone::Dim);
    // By fingerprint alone, or its seeds not worked out: not verified.
    world.vaults.summaries = vec![summary("a", &[(fp, None)], 1)];
    assert_eq!(line(&world), a_locked_one);
    world.vaults.summaries[0].seeds = None;
    assert_eq!(line(&world), a_locked_one);

    // Open and holding it.
    world.vaults.summaries = Vec::new();
    world.vaults.open = vec![open_vault(&[(fp, Some([5; 32]))], 0)];
    world.vaults.files = vec![vault_file("a.kdbx", 1, Currency::Changed)];
    world.vaults.files[0].open = Some(0);
    assert_eq!(
        line(&world),
        (format!("a.kdbx · {}", EN.backups_changed_since), Tone::Warn)
    );
    world.vaults.files[0].currency = Some(Currency::NeverWritten);
    assert_eq!(line(&world).1, Tone::Warn);
    // Open and its seeds not worked out yet: neither there nor missing.
    world.vaults.open[0].seeds = None;
    assert_eq!(line(&world), not_known);
    // An open vault that holds another seed, or another key of that fingerprint, does not.
    world.vaults.open = vec![open_vault(&[([9; 4], Some([5; 32]))], 0)];
    assert_eq!(line(&world), not_saved);
    world.vaults.open = vec![open_vault(&[(fp, Some([6; 32]))], 0)];
    assert_eq!(line(&world), not_saved);
}

/// Invariant: A seed that cannot be told (its key not loaded, two loaded keys of its fingerprint, a thing in the vault no id tells) makes the vault's line not known, whatever vault holds the wallet; the wallet's own record answers only where the plan seals no seed there.
/// Regression: A seed not loaded was left out of the line, so a vault that held the wallet and not the seed read as its backup, unchanged and fine.
/// Owner: app
#[test]
fn a_seed_that_cannot_be_told_is_never_said_to_be_kept() {
    let (fp, other) = ([1, 2, 3, 4], [9; 4]);
    let mut world = World::new();
    // The vault holds the wallet and the first seed; the plan seals the other one elsewhere.
    world.vaults.open = vec![OpenVault {
        wallets: vec![(t("abcd1234"), t("aa"))],
        ..open_vault(&[(fp, Some([5; 32]))], 0)
    }];
    world.vaults.files = vec![vault_file("a.kdbx", 1, Currency::Unchanged)];
    world.vaults.files[0].open = Some(0);
    let fine = (format!("a.kdbx · {}", EN.backups_unchanged), Tone::Ok);
    let not_known = (EN.backups_not_seen.to_string(), Tone::Dim);
    assert_eq!(vault_line(&world, &[], false), fine, "the wallet alone");
    assert_eq!(vault_line(&world, &[other], false), not_known);
    assert_eq!(vault_line(&world, &[fp], false), not_known);
    assert_eq!(vault_line(&world, &[], true), not_known);
    world.keys = vec![(fp, [5; 32])];
    assert_eq!(vault_line(&world, &[fp], false), fine);
    assert_eq!(vault_line(&world, &[fp, other], false), not_known);
    assert_eq!(vault_line(&world, &[fp], true), not_known);
    world.keys.push((fp, [6; 32]));
    assert_eq!(vault_line(&world, &[fp], false), not_known);
}

/// Invariant: What a vault holds is said of the one file that was read to hold it: an open vault's line is of the file it was opened from, not of another copy, and with only another copy in Files, or none, the line is not known.
/// Regression: The first copy found stood for the vault, so a seed only a newer file held, or held in no file at all, read as kept in an older one.
/// Owner: app
#[test]
fn what_a_vault_holds_is_said_of_its_own_file_only() {
    let fp = [1, 2, 3, 4];
    let held = [(fp, Some([5; 32]))];
    let mut world = World::new();
    world.keys = vec![(fp, [5; 32])];
    let line = |w: &World| vault_line(w, &[fp], false);
    // Open, from the second of two copies, with changes.
    world.vaults.open = vec![open_vault(&held, 1)];
    world.vaults.files = vec![
        vault_file("a.kdbx", 1, Currency::Current(t("STICK"))),
        vault_file("a-2.kdbx", 2, Currency::Changed),
    ];
    for f in &mut world.vaults.files {
        f.open = Some(0);
    }
    assert_eq!(
        line(&world),
        (
            format!("a-2.kdbx · {}", EN.backups_changed_since),
            Tone::Warn
        )
    );
    // The file it was opened from gone from Files: the older copy does not stand for it.
    let newer = world.vaults.files.pop();
    world.vaults.open[0].source = None;
    assert_eq!(line(&world).1, Tone::Dim);

    // Locked: the file read to hold the seed, and never the older copy.
    world.vaults.open = Vec::new();
    world.vaults.summaries = vec![summary("a", &held, 2)];
    world.vaults.files[0].open = None;
    world.vaults.files[0].summarised = false;
    assert_eq!(
        line(&world),
        (EN.backups_vault_locked.to_string(), Tone::Dim)
    );
    world.vaults.files.extend(newer.map(|f| VaultFile {
        open: None,
        currency: Some(Currency::NeverWritten),
        ..f
    }));
    assert!(line(&world).0.starts_with("a-2.kdbx"));
    world.vaults.files.clear();
    world.vaults.summaries[0].file = None;
    assert_eq!(line(&world), (EN.backups_not_seen.to_string(), Tone::Dim));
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
    // Loaded, its plan in the locked vault: the vault is named.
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
    let loaded = entries(&facts, &area, vec![known("b", None)], Vec::new());
    assert_eq!(
        loaded[0].lines.as_ref().map(|l| l[0].state.as_str()),
        Some(Text::fill(EN.backups_in_locked, &["v"]).as_str())
    );
    // x is in no vault: no map.
    assert!(all[1].lines.is_none());
    // b is listed from the locked vault, which keeps its plan: In v, locked.
    assert_eq!(all[2].unlock.as_ref().map(|u| u.as_str()), Some("v"));
    assert_eq!(
        all[2].lines.as_ref().map(|l| l[0].state.as_str()),
        Some(Text::fill(EN.backups_in_locked, &["v"]).as_str())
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
    let said = |parts: &[&str]| Text::fill(EN.backups_backup, &[&parts.join(" · ")]);
    let both = [
        line_of(At::Place(0), "Checked", Tone::Ok, true),
        line_of(At::Place(1), "Checked", Tone::Ok, true),
        line_of(At::Vault(0), "vault line", Tone::Ok, false),
        line_of(At::Files, "For the stick", Tone::Warn, false),
    ];
    assert_eq!(
        backup_line_from(false, Some(&both)),
        said(&[
            &Text::fill(EN.backups_paper_checked, &["2"]),
            "vault line",
            &Text::fill(EN.backups_files, &["for the stick"]),
        ])
    );
    let one = [
        line_of(At::Place(0), "Checked", Tone::Ok, true),
        line_of(At::Place(1), "Not checked", Tone::Warn, true),
    ];
    assert_eq!(
        backup_line_from(false, Some(&one)),
        said(&[&Text::fill(EN.backups_paper_of_checked, &["1", "2"])])
    );
    assert_eq!(
        backup_line_from(
            false,
            Some(&[line_of(At::Software, "Shown", Tone::Ok, false)])
        ),
        said(&[EN.backups_planned])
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

/// Invariant: Pressing a wallet's row in the list shows that wallet, and a list that shrank under it shows the last wallet left.
/// Regression: A row's press named another place than its own, or a list that shrank left the page on a wallet that was not there.
/// Owner: app
#[test]
fn choosing_a_wallet_shows_it_held_to_the_list() {
    let view = faraday_app_test::TestView::device();
    let mut state = State::new();
    let all =
        |names: &[&str]| -> Vec<Entry> { names.iter().map(|n| entry(n, None, None)).collect() };
    let model = |state: &State, names: &[&str]| {
        Model::of(all(names), state.area().at(), Ways::default()).opened(state.area().open())
    };
    let names = ["Alpha", "Bravo", "Cedar"];
    let mut rows = faraday_app_test::hits_of((1600, 1000), |ui| {
        <BackupsList as faraday_present::Page>::draw(&model(&state, &names), ui)
    });
    assert_eq!(rows.len(), 3);
    let third = rows.pop().expect("the third row").press;
    let _ = faraday_kernel::route::<BackupsList>(&mut state, third.into(), &view.ctx());
    let shown = |m: &Model<'_>| {
        faraday_app_test::texts_of((1600, 1000), |ui| {
            <BackupsList as faraday_present::Page>::draw(m, ui)
        })
    };
    let said = |texts: &[String], name: &str| texts.iter().any(|x| x == name);
    let cedar = shown(&model(&state, &names));
    assert!(
        said(&cedar, "Cedar") && !said(&cedar, "Alpha") && !said(&cedar, "Bravo"),
        "{cedar:?}"
    );
    assert!(said(&shown(&model(&state, &names[..2])), "Bravo"));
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
        with.iter()
            .any(|x| x.contains(Tag::Sealed.name()) && x.contains(Tag::Public.name())),
        "{with:?}"
    );
    let without = rows(Vec::new());
    assert!(
        without.iter().any(|x| x.contains(Tag::Sealed.name())),
        "{without:?}"
    );
    assert!(
        !without.iter().any(|x| x.contains(Tag::Public.name())),
        "{without:?}"
    );
}

/// Invariant: Today is the person's local day, from the time-zone setting: a copy checked today reads so east of UTC where the UTC day is still yesterday, and Set the time's correction is not a zone.
/// Regression: Today was the UTC day, or the zone was read from the clock's correction, so a copy east of UTC fell due hours late.
/// Owner: app
/// Slow (over 0.1 s): loading the test wallet derives its keys.
#[test]
fn today_is_the_local_day_from_the_time_zone_setting() {
    // 2027-10-22 22:00 UTC is 2027-10-23 08:00 at UTC+10.
    let view = with_spending().with_checked_clock(1_824_242_400);
    let state_of = |zone_min, offset_secs, date: &str| {
        let settings = faraday_kernel::settings::Settings {
            zone_min,
            ..Default::default()
        };
        let mut cx = view.ctx();
        cx.view.settings = &settings;
        cx.view.clock.offset_secs = offset_secs;
        let mut r = of_spending(&cx.view, |id, sum| (id, sum));
        r.dated.push(Dated {
            place: 0,
            what: What::Seed(0),
            date: t(date),
            written: false,
            line: t("l"),
            copy: None,
        });
        shown_lines(&cx.view, r).expect("its map")[0].state.clone()
    };
    let today = Text::fill(EN.backups_checked_due, &[EN.glance_age_today]);
    assert_eq!(state_of(Some(600), 0, "2027-10-23"), today);
    // Put right by an hour the clock reads 23:00: counted as a zone too, it would be the 23rd.
    assert_eq!(state_of(None, 3600, "2027-10-22"), today);
    assert_eq!(state_of(Some(-23 * 60), 0, "2027-10-21"), today);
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

/// A device with the test wallet "spending" loaded.
fn with_spending() -> faraday_app_test::TestView {
    let kit = faraday_testkit::kits()
        .into_iter()
        .find(|k| k.id == "spending")
        .expect("the wallet");
    faraday_app_test::TestView::demo().with_loaded_wallet(kit)
}

/// A record with a seed on paper at one place, under the id and checksum `told` makes of the
/// loaded wallet's own.
fn of_spending(
    view: &faraday_kernel::View<'_>,
    told: impl FnOnce(Text, Text) -> (Text, Text),
) -> Record {
    let w = &view.session.wallets()[0];
    let (id, sum) = told(w.policy.id().to_hex(), t(w.policy.checksum()));
    Record {
        id,
        sum,
        spots: vec![spot(At::Place(0), &[[1, 2, 3, 4]])],
        ..Record::default()
    }
}

/// The map the page shows of the loaded wallet with `r` the one record kept.
fn shown_lines(view: &faraday_kernel::View<'_>, r: Record) -> Option<Vec<Line>> {
    let mut state = State::new();
    state.area_mut().set_records(vec![r]);
    faraday_app_test::with_show(|show| {
        let mut model = page(&state, Ways::default(), &Visit::default(), view, show);
        assert_eq!(model.entries.len(), 1);
        model.entries.remove(0).lines
    })
}

/// Invariant: A loaded wallet shows the map of its own record, told by its whole id: a record of the same checksum under another id is another wallet's, and one kept with no id is its own. A wallet with neither reads as its plan not kept.
/// Regression: The record was looked up by checksum, so a wallet read as backed up by another wallet's record.
/// Owner: app
/// Slow (over 0.1 s): loading the test wallet derives its keys.
#[test]
fn a_wallet_shows_no_map_of_another_wallet_with_its_checksum() {
    let view = with_spending();
    let cx = view.ctx();
    let shows = |r| shown_lines(&cx.view, r) != Some(no_plan_kept_lines());
    assert!(shows(of_spending(&cx.view, |id, _| (id, t("other")))));
    assert!(!shows(of_spending(&cx.view, |_, sum| (t("aa"), sum))));
    assert!(shows(of_spending(&cx.view, |_, sum| (t(""), sum))));
    assert!(!shows(of_spending(&cx.view, |_, _| (t(""), t("other")))));
}

/// Invariant: A place that keeps two things reads by the one checked longest ago, and not checked while either was never checked.
/// Regression: A check of one thing at a place dated the whole place, so a copy never looked at read as checked.
/// Owner: app
#[test]
fn a_place_reads_by_its_least_checked_thing() {
    let mut r = record("aa");
    r.spots = vec![spot(At::Place(0), &[[1, 2, 3, 4]])];
    r.spots[0].holds.push(t("Descriptor"));
    let world = World::new();
    let age = ages(
        t("2026-10-23"),
        Some(faraday_plan::age::Interval::default()),
    );
    let seed = Note::Checked(At::Place(0), What::Seed(0), t("2026-10-22"));
    let read = |r: &Record, notes: &[Note]| {
        let l = world.lines_by(&Area::default(), r, notes, &age);
        (l[0].state.clone(), l[0].tone)
    };
    assert!(read(&r, std::slice::from_ref(&seed)) == (t(EN.backups_not_checked), Tone::Warn));
    // The other, checked on a stick there and held until a vault takes it: long ago.
    r.dated.push(Dated {
        place: 0,
        what: What::Wallet,
        date: t("2025-01-01"),
        written: false,
        line: t("l"),
        copy: None,
    });
    assert_eq!(read(&r, std::slice::from_ref(&seed)).1, Tone::Warn);
    r.dated[0].date = t("2026-10-22");
    assert!(
        read(&r, std::slice::from_ref(&seed))
            == (
                Text::fill(EN.backups_checked_n, &[EN.glance_age_yesterday]),
                Tone::Ok
            )
    );
    // A second stick there holds the same thing, checked long ago: the earlier date stands.
    let stick = Note::Checked(At::Stick(0, 1), What::Wallet, t("2025-01-01"));
    assert_eq!(read(&r, &[seed, stick]).1, Tone::Warn);
}

/// Invariant: A vault's file reads as on a stick, with the time of the last visit only where that visit wrote this file to that stick.
/// Regression: The last visit's time was shown for a vault file another visit wrote.
/// Owner: app
#[test]
fn a_vault_file_takes_the_time_of_the_visit_that_wrote_it() {
    let fp = [1, 2, 3, 4];
    let mut r = record("aa");
    r.spots = vec![spot(At::Vault(0), &[fp])];
    let mut world = World::new();
    world.keys = vec![(fp, [5; 32])];
    world.vaults.open = vec![open_vault(&[(fp, Some([5; 32]))], 0)];
    world.vaults.files = vec![VaultFile {
        name: t("a.kdbx"),
        open: Some(0),
        sha: None,
        summarised: true,
        currency: Some(Currency::Current(t("STICK"))),
    }];
    let mut timed = |label: &str, file: &str| {
        world.receipt = Some(Receipt {
            label: t(label),
            time: Some(14 * 3600 + 120),
            files: vec![(t(file), true)],
        });
        let l = world.lines(&Area::default(), &r, &[], None);
        assert_eq!(l[0].tone, Tone::Ok);
        l[0].state.contains("14:02")
    };
    assert!(timed("STICK", "a.kdbx"));
    assert!(!timed("OTHER", "a.kdbx"));
    assert!(!timed("STICK", "b.kdbx"));
}

/// Invariant: A wallet's dated copy reads due by that wallet's own interval: one whose wait gives it 30 days is due after 60, and one with no wait is not.
/// Regression: The page read every wallet's dates by one interval, so a copy of a wallet with a short wait read as checked long after it was due.
/// Owner: app
/// Slow (over 0.1 s): loading the test wallet derives its keys.
#[test]
fn a_dated_copy_is_due_by_its_own_wallets_interval() {
    // 2026-10-23, the check 60 days before it.
    let view = with_spending().with_checked_clock(1_792_713_600);
    let cx = view.ctx();
    let tone = |days: Option<u32>| {
        let plan = of_spending(&cx.view, |id, sum| (id, sum));
        let mut state = State::new();
        state.set_reads(vec![Read {
            id: plan.id.clone(),
            sum: plan.sum.clone(),
            name: t("Spending"),
            shape: Text::default(),
            interval: faraday_plan::age::Interval::of(days),
            plan: Some(plan),
            names: vec![t("Bank box")],
            notes: vec![Note::Checked(At::Place(0), What::Seed(0), t("2026-08-24"))],
        }]);
        faraday_app_test::with_show(|show| {
            let model = page(&state, Ways::default(), &Visit::default(), &cx.view, show);
            assert_eq!(model.entries.len(), 1, "the loaded wallet is listed once");
            let lines = model.entries[0].lines.as_ref().expect("its plan's places");
            assert_eq!(lines[0].place, "Bank box");
            lines[0].tone
        })
    };
    assert_eq!(tone(Some(30)), Tone::Warn);
    assert_eq!(tone(None), Tone::Ok);
}

/// One vault as its owner tells it, read by the page as the product reads it: open from the first
/// file of the Inbox and holding `holds`, or remembered to have held it in the file `file`.
struct OneVault {
    store: (
        faraday_keys::vault::OpenVaults,
        faraday_keys::vault::VaultId,
    ),
    open: bool,
    sources: Vec<FileId>,
    name: Text,
    holds: VaultHolds,
    file: [u8; 32],
    copies: Vec<[u8; 32]>,
}

impl vaults::Read for OneVault {
    fn open(&self) -> &faraday_keys::vault::OpenVaults {
        &self.store.0
    }
    fn current(&self) -> Option<faraday_keys::vault::VaultId> {
        None
    }
    fn edits(&self) -> faraday_kernel::Edits {
        faraday_kernel::Edits::NONE
    }
    fn open_sources(&self) -> &[FileId] {
        &self.sources
    }
    /// Both files are copies of the one vault.
    fn open_at(&self, _file: FileId) -> Option<usize> {
        self.open.then_some(0)
    }
    fn opened_from(&self, file: FileId) -> Option<faraday_keys::vault::VaultId> {
        (self.open && file == FileId::minted(100)).then_some(self.store.1)
    }
    fn contents_of(&self, _vault: faraday_keys::vault::VaultId) -> Option<&VaultHolds> {
        Some(&self.holds)
    }
    fn file_sha(&self, file: FileId) -> Option<[u8; 32]> {
        Some(if file == FileId::minted(100) {
            [1; 32]
        } else {
            [2; 32]
        })
    }
    fn remembered(&self) -> Vec<Remembered<'_>> {
        let all = (!self.open).then_some(Remembered {
            name: &self.name,
            copies: &self.copies,
            contents: &self.holds,
            contents_file: Some(self.file),
        });
        all.into_iter().collect()
    }
}

/// Invariant: Read from the vault owner, a loaded seed is in an open vault only by all 32 bytes of its id, is not known while the vault's seeds are not worked out, and its line is of the file the vault was opened from; of a locked vault, only the file that was read to hold the seed is credited with it, and Unlock opens that one.
/// Regression: The page compared what it gathered by a rule no test ran over it, so another key of the same fingerprint, or another copy of the vault, could read as the seed's backup.
/// Owner: app
/// Slow (over 0.1 s): it loads the test wallet and opens a vault each time.
#[test]
fn a_loaded_seed_is_told_from_what_the_vault_owner_read() {
    let of = |id_differs: bool, worked_out: bool, open: bool, file: u8| {
        let view = with_spending()
            .with_key(faraday_app_test::test_seeds()[0])
            .with_inbox_file("a.kdbx", FileKind::Vault)
            .with_inbox_file("a-2.kdbx", FileKind::Vault);
        let (fingerprint, id, wallet) = {
            let cx = view.ctx();
            let policy = &cx.view.session.wallets()[0].policy;
            let fp = policy.keys()[0].fingerprint().expect("its key's");
            let mut keys = cx.view.session.keys().all();
            let key = keys
                .find(|k| k.fingerprint == fp)
                .expect("its key is loaded");
            let wallet = KnownWallet {
                id: policy.id().to_hex(),
                name: t("Spending"),
                shape: Text::default(),
                sum: t(policy.checksum()),
            };
            (fp.0, key.id.0, wallet)
        };
        let mut held = id;
        held[31] ^= u8::from(id_differs);
        let key = KnownKey {
            fingerprint,
            id: Some(held),
        };
        let view = view.with_vaults(Box::new(OneVault {
            store: faraday_testkit::open_vault_of(Vec::new()).expect("a vault"),
            open,
            sources: open.then(|| FileId::minted(100)).into_iter().collect(),
            name: t("Home"),
            holds: VaultHolds {
                wallets: vec![wallet],
                plans: Vec::new(),
                keys: worked_out.then(|| vec![key]),
            },
            file: [file; 32],
            copies: vec![[1; 32], [2; 32]],
        }));
        let cx = view.ctx();
        let mut plan = of_spending(&cx.view, |id, sum| (id, sum));
        plan.spots = vec![spot(At::Vault(0), &[fingerprint])];
        let mut state = State::new();
        state.set_reads(vec![Read {
            id: plan.id.clone(),
            sum: plan.sum.clone(),
            name: t("Spending"),
            shape: Text::default(),
            interval: faraday_plan::age::Interval::default(),
            plan: Some(plan),
            names: Vec::new(),
            notes: Vec::new(),
        }]);
        let visit = Visit {
            receipt: None,
            files: vec![
                (FileId::minted(100), Currency::Unchanged),
                (FileId::minted(101), Currency::Unchanged),
            ],
        };
        let unlock = crate::gather::vaults(&cx.view, &visit)
            .summaries
            .first()
            .and_then(|s| s.file);
        let line = faraday_app_test::with_show(|show| {
            let model = page(&state, Ways::default(), &visit, &cx.view, show);
            let lines = model.entries[0].lines.as_ref().expect("its plan's places");
            (lines[0].state.to_string(), lines[0].tone)
        });
        (line, unlock)
    };
    let fine = |file: &str| (format!("{file} · {}", EN.backups_unchanged), Tone::Ok);
    let not_saved = (EN.backups_not_saved_yet.to_string(), Tone::Warn);
    assert_eq!(of(false, true, true, 1).0, fine("a.kdbx"));
    assert_eq!(of(true, true, true, 1).0, not_saved, "another key's");
    assert_eq!(
        of(false, false, true, 1).0,
        (EN.backups_not_seen.to_string(), Tone::Dim)
    );
    // Locked, the second copy the one that was read.
    assert_eq!(
        of(false, true, false, 2),
        (fine("a-2.kdbx"), Some(FileId::minted(101)))
    );
    // Neither file is the one that was read: it is not known, and Unlock opens a copy.
    assert_eq!(
        of(false, true, false, 3),
        (
            (EN.backups_vault_locked.to_string(), Tone::Dim),
            Some(FileId::minted(100))
        )
    );
}
