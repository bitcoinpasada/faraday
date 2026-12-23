//! Write: a picture on a place's stick is read back for what its codes hold (`docs/BACKUP-FLOW.md`
//! §17.12 item 10).

use faraday_app_test::TestView;
use faraday_plan::{KeyForm, Medium, Piece, What, Writing, form};
use faraday_present::wallet_files::{ReadBack, StickFile};
use faraday_testkit::{TestSeed, test_seeds};
use faraday_text::Text;

use super::files_on_sticks::{
    CODE, PICTURE, description_on_sticks, file, home, locked_again, on_stick, plan,
};
use super::plan_after_lock::{answers, past_the_lock};
use super::stick_fixture::{Desk, Fixture};
use crate::BackupFlow;
use crate::plan::Target;
use crate::sticks::Problem;

/// The flow of a description on two sticks, with the picture's stick `stick` put in and confirmed.
fn picture_written(mut stick: Fixture) -> (BackupFlow, usize, Desk) {
    let made = [
        (What::WalletFile(form::TEXT), "savings-descriptor.txt"),
        (What::WalletFile(form::QR), PICTURE),
    ];
    let (f, k, _) = description_on_sticks(&made);
    // What a picture must read back as crosses the lock with it.
    let mut f = locked_again(f);
    let view = TestView::device()
        .with_outbox_named(PICTURE)
        .with_sticks(vec![stick.info()]);
    let cx = view.ctx();
    let outbox = vec![(PICTURE, PICTURE.as_bytes().to_vec())];
    let mut d = Desk { stick, outbox };
    d.notice(&mut f, &cx);
    let fx = f.confirm_stick(&cx);
    d.run(&mut f, fx, &cx);
    (f, k, d)
}

/// Invariant: A picture whose codes do not read back as what they were made to hold is written once more over itself, under the name it was written as, and counts once it does; another file that had its name on the stick stays as it was.
/// Regression: The second write went over the name the picture was meant under, and the person's own file of that name was gone.
/// Owner: app
#[test]
fn a_picture_that_does_not_read_back_is_written_over_itself() {
    let mut stick = Fixture::fat("s1", "USB", &[(PICTURE, b"another picture")]);
    stick.codes = vec![vec![b"other text".to_vec()], vec![CODE.to_vec()]];
    let (f, k, mut d) = picture_written(stick);
    let wrote = f.slots[k].written.as_ref().expect("written");
    let [(name, _)] = wrote.files.as_slice() else {
        panic!("one file: {:?}", wrote.files);
    };
    assert!(name.as_str() != PICTURE);
    assert_eq!(d.stick.file(name).as_deref(), Some(PICTURE.as_bytes()));
    assert_eq!(
        d.stick.file(PICTURE).as_deref(),
        Some(&b"another picture"[..])
    );
    assert_eq!(d.stick.writes.len(), 2, "written once more");
    assert_eq!(d.stick.info().files.len(), 2, "no third file");
}

/// Invariant: A picture on which no code reads, or a code of something else, both times it is written stops the write with its name, and the stick does not count, though its bytes are those sent.
/// Regression: Only the bytes were compared, so a picture nobody can scan was put away as the copy of the wallet.
/// Owner: app
#[test]
fn a_picture_no_code_reads_on_is_no_copy() {
    for codes in [Vec::new(), vec![vec![b"other text".to_vec()]; 2]] {
        let mut stick = Fixture::fat("s1", "USB", &[]);
        stick.codes = codes;
        let (f, k, d) = picture_written(stick);
        assert_eq!(d.stick.writes.len(), 2, "written once more");
        let problem = Some(Problem::NoReadBack(Text::of(PICTURE)));
        assert_eq!(f.live.problem, problem);
        assert!(f.slots[k].written.is_none() && !f.all_written());
    }
}

/// The digits a SeedQR of `seed` holds.
fn digits(seed: TestSeed) -> Vec<u8> {
    let number = |w| {
        let n = faraday_bip::bip39::Language::English.index_of(w);
        format!("{:04}", n.expect("a word"))
    };
    let digits: String = seed.words.split(' ').map(number).collect();
    digits.into_bytes()
}

/// Invariant: A SeedQR counts once written only where its picture is the one made and a code reads on it: while its key is loaded, one code, and of that key's words; nothing kept of it is worked out from the seed.
/// Regression: A SeedQR that reads as another seed, or as none, was put away as the copy of the key.
/// Owner: app
#[test]
fn a_seedqr_reads_back_as_its_keys_words() {
    let [seed, other, _] = test_seeds();
    let loaded = TestView::device().with_key(seed);
    let cx = loaded.ctx();
    let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let fp = faraday_keys::fp_text(fp);
    let name = "seedqr.png";
    let what = file(KeyForm::Words, 0, Piece::Whole, Writing::SeedQr);
    assert!(matches!(what, What::Written(w) if w.medium == Medium::File));
    let (own, others) = (digits(seed), digits(other));
    // Whether its key is loaded, the codes read, whether the picture's bytes come back changed, and
    // whether the stick counts.
    let cases: [(bool, Vec<Vec<u8>>, bool, bool); 7] = [
        (true, vec![own.clone()], false, true),
        (true, vec![own.clone()], true, false),
        (true, vec![others.clone()], false, false),
        (true, vec![own.clone(), others.clone()], false, false),
        (true, Vec::new(), false, false),
        (false, vec![own], false, true),
        (false, Vec::new(), false, false),
    ];
    for (n, (here, codes, flips, counts)) in cases.into_iter().enumerate() {
        let mut f = past_the_lock(|h| {
            h.answers = answers(plan(&[], &[what]));
            h.stick_files = vec![StickFile {
                what,
                name: Text::of(name),
                sha: None,
                reads: Some(ReadBack::Seed(fp.clone())),
            }];
        });
        f.sealing.push(home());
        f.slots[0].written = Some(on_stick(&["home.kdbx"]));
        let mut slots = f.slots.iter();
        let k = slots.position(|s| s.target == Target::PlaceFiles(1));
        let k = k.expect("the place's stick of files");
        let mut stick = Fixture::fat("s1", "USB", &[]);
        stick.codes = vec![codes; 2];
        stick.flips = flips;
        let view = TestView::device();
        let view = if here { view.with_key(seed) } else { view };
        let view = view
            .with_outbox_named(name)
            .with_secret_file(name)
            .with_sticks(vec![stick.info()]);
        let cx = view.ctx();
        let outbox = vec![(name, b"the picture".to_vec())];
        let mut d = Desk { stick, outbox };
        d.notice(&mut f, &cx);
        let fx = f.confirm_stick(&cx);
        d.run(&mut f, fx, &cx);
        let wrote = f.slots[k].written.as_ref().map(|w| w.files.clone());
        let kept = counts.then(|| vec![(Text::of(name), [0; 32])]);
        assert_eq!(wrote, kept, "case {n}");
    }
}
