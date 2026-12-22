//! What the disk process writes: a file whole, a file sent in pieces, a vault over its own, and
//! which kind of failure says why it was not.

use faraday_disk::Disks;
use faraday_files::OnTaken;
use faraday_files::proto::{Kind, Request, Response};
use faraday_text::Text;

use crate::machine::{Machine, compute, exfat, fat16, last, piece, read, read_all, sticks};

/// Invariant: A vault goes back over a copy on the stick only where the app says its session wrote that copy, and then holds the new bytes.
/// Regression: The write's `replace` and `renamed` answers change places on the way to the file, so a vault is written over without the person's say.
/// Owner: adapter
#[test]
fn a_vault_goes_back_over_its_own_copy_only_when_told_to() {
    let c = compute();
    let m = Machine::new("write");
    m.disk("sdb", 7, &[("", fat16("TESTSTICK"), true)]);
    let mut d = Disks::new(&m.sys(), &m.dev());
    let id = "sdb1@sdb#7";
    // A whole KDBX 4 file of a vault's shape: a header that ends at once,
    // the 64 bytes of its hash and HMAC, one block and the empty block.
    let mut vault = vec![0x03, 0xD9, 0xA2, 0x9A, 0x67, 0xFB, 0x4B, 0xB5, 0, 0, 4, 0];
    vault.extend_from_slice(&[0, 0, 0, 0, 0]);
    vault.extend_from_slice(&[1; 64]);
    vault.extend_from_slice(&[9; 32]);
    vault.extend_from_slice(&65_536u32.to_le_bytes());
    vault.resize(vault.len() + 65_536, 7);
    vault.extend_from_slice(&[9; 32]);
    vault.extend_from_slice(&0u32.to_le_bytes());
    let body = 12 + 5 + 64 + 36;
    let first = vault.clone();
    d.handle(&c, last(id, "vault.kdbx", first.len() as u64, &first));
    vault[body + 100] = 9;
    let back = |replace: bool| Request::Write {
        stick: Text::of(id),
        name: Text::of("vault.kdbx"),
        copies: vec![faraday_crypto::sha256(&first)],
        replace,
        renamed: false,
        on_taken: OnTaken::Beside,
        total: vault.len() as u64,
        bytes: vault.clone(),
    };
    assert!(matches!(d.handle(&c, back(false)), Response::Failed { .. }));
    assert!(read_all(&mut d, &c, id, "vault.kdbx") == first);
    assert_eq!(
        d.handle(&c, back(true)),
        Response::Written(Text::of("vault.kdbx"))
    );
    assert!(read_all(&mut d, &c, id, "vault.kdbx") == vault);
}

/// Invariant: a file sent in pieces is written whole and read back in pieces.
/// Regression: The file is written from its last piece alone, or a piece read starts at the wrong byte.
/// Owner: adapter
///
/// A file sent in pieces is written as the whole of them, and read back in
/// pieces it is the same bytes.
#[test]
fn a_file_sent_in_pieces_is_written_whole_and_read_back_in_pieces() {
    let c = compute();
    let m = Machine::new("pieces");
    m.disk("sdb", 1, &[("", fat16("BACKUP"), true)]);
    let mut d = Disks::new(&m.sys(), &m.dev());
    let list = sticks(d.handle(&c, Request::List));
    let stick = list[0].id.clone();
    let file: Vec<u8> = (0..3000).map(|i| (i % 253) as u8).collect();
    let mut at = 0u64;
    for piece in file[..2000].chunks(700) {
        let held = d.handle(
            &c,
            Request::Piece {
                stick: stick.clone(),
                name: Text::of("big.bin"),
                at,
                total: file.len() as u64,
                bytes: piece.to_vec(),
            },
        );
        at += piece.len() as u64;
        assert_eq!(held, Response::Held(at));
    }
    let wrote = d.handle(
        &c,
        Request::Write {
            stick: stick.clone(),
            name: Text::of("big.bin"),
            copies: Vec::new(),
            replace: false,
            renamed: false,
            on_taken: faraday_files::OnTaken::Beside,
            total: file.len() as u64,
            bytes: file[2000..].to_vec(),
        },
    );
    assert!(matches!(wrote, Response::Written(_)), "{wrote:?}");
    let mut got = Vec::new();
    while got.len() < file.len() {
        match d.handle(
            &c,
            Request::ReadPart {
                stick: stick.clone(),
                name: Text::of("big.bin"),
                from: got.len() as u64,
                len: 1000,
            },
        ) {
            Response::Part { total, bytes } => {
                assert_eq!(total, file.len() as u64);
                assert!(!bytes.is_empty());
                got.extend_from_slice(&bytes);
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(got, file);
}

/// Invariant: A write cut off part way never joins the next one: a whole file sent under its name, or a new app's, holds its own bytes alone.
/// Regression: Pieces of two files are written as one.
/// Owner: adapter
#[test]
fn a_write_cut_off_part_way_never_joins_the_next_one() {
    let c = compute();
    let m = Machine::new("cutoff");
    m.disk("sdb", 1, &[("", fat16("BACKUP"), true)]);
    let mut d = Disks::new(&m.sys(), &m.dev());
    let stick = sticks(d.handle(&c, Request::List))[0].id.clone();
    assert_eq!(
        d.handle(&c, piece(&stick, "v.bin", 0, 3000, &[1; 2000])),
        Response::Held(2000)
    );
    // The next write says it is the whole file.
    let wrote = d.handle(&c, last(&stick, "v.bin", 500, &[2; 500]));
    assert!(matches!(wrote, Response::Written(_)), "{wrote:?}");
    assert_eq!(read_all(&mut d, &c, &stick, "v.bin"), vec![2; 500]);
    // A new app, opening its conversation while the old one's pieces are
    // held, is told so and finds none of them.
    d.handle(&c, piece(&stick, "x.bin", 0, 3000, &[1; 2000]));
    assert_eq!(
        d.handle(&c, Request::Open { token: 9 }),
        Response::Opened(9)
    );
    let late = d.handle(&c, last(&stick, "x.bin", 3000, &[3; 1000]));
    assert!(matches!(late, Response::Failed { .. }), "{late:?}");
}

/// Invariant: A piece that does not go on from what is held, states another length for the file, or states one over the longest vault, is refused, and so is a last piece that does not make the length stated.
/// Regression: A piece lost on the way leaves a hole, and the file is written with it.
/// Owner: adapter
#[test]
fn a_piece_that_does_not_fit_what_is_held_is_refused() {
    let c = compute();
    let m = Machine::new("misfit");
    m.disk("sdb", 1, &[("", fat16("BACKUP"), true)]);
    let mut d = Disks::new(&m.sys(), &m.dev());
    let id = "sdb1@sdb#1";
    let over = faraday_files::MAX_VAULT_READ + 1;
    let first = |name| Some(piece(id, name, 0, 3000, &[1; 1000]));
    for (name, held, next) in [
        ("none.bin", None, piece(id, "none.bin", 5, 9, &[1])),
        (
            "gap.bin",
            first("gap.bin"),
            piece(id, "gap.bin", 1500, 3000, &[1; 500]),
        ),
        (
            "again.bin",
            first("again.bin"),
            piece(id, "again.bin", 500, 3000, &[1; 500]),
        ),
        (
            "total.bin",
            first("total.bin"),
            piece(id, "total.bin", 1000, 4000, &[1; 500]),
        ),
        ("huge.bin", None, piece(id, "huge.bin", 0, over, &[1])),
        (
            "short.bin",
            first("short.bin"),
            last(id, "short.bin", 3000, &[1; 1999]),
        ),
        (
            "long.bin",
            first("long.bin"),
            last(id, "long.bin", 3000, &[1; 2001]),
        ),
    ] {
        if let Some(held) = held {
            assert_eq!(d.handle(&c, held), Response::Held(1000), "{name}");
        }
        let said = d.handle(&c, next);
        assert!(matches!(said, Response::Failed { .. }), "{name}: {said:?}");
    }
    assert!(sticks(d.handle(&c, Request::List))[0].files.is_empty());
}

/// Invariant: another file written between pieces leaves the held pieces alone.
/// Regression: an interleaved write would corrupt the file in progress.
/// Owner: adapter
///
/// Another file written while pieces are held lands, and the pieced file
/// lands whole.
#[test]
fn another_file_written_between_pieces_leaves_them_alone() {
    let c = compute();
    let m = Machine::new("between");
    m.disk("sdb", 1, &[("", fat16("BACKUP"), true)]);
    let mut d = Disks::new(&m.sys(), &m.dev());
    let stick = sticks(d.handle(&c, Request::List))[0].id.clone();
    d.handle(&c, piece(&stick, "v.bin", 0, 3000, &[1; 2000]));
    let other = d.handle(&c, last(&stick, "settings.json", 2, b"{}"));
    assert!(matches!(other, Response::Written(_)), "{other:?}");
    let wrote = d.handle(&c, last(&stick, "v.bin", 3000, &[4; 1000]));
    assert!(matches!(wrote, Response::Written(_)), "{wrote:?}");
    let mut want = vec![1; 2000];
    want.extend_from_slice(&[4; 1000]);
    assert_eq!(read_all(&mut d, &c, &stick, "v.bin"), want);
    assert_eq!(read_all(&mut d, &c, &stick, "settings.json"), b"{}");
}

/// Invariant: a pieced write sent again after a cut off one lands whole.
/// Regression: a retry after a cut is refused or mixed with the old pieces.
/// Owner: adapter
///
/// A pieced seal cut off after some pieces, then the same name sent again
/// from its first piece, lands whole, with nothing of the first try in it.
#[test]
fn a_pieced_write_sent_again_after_a_cut_off_one_lands() {
    let c = compute();
    let m = Machine::new("retry");
    m.disk("sdb", 1, &[("", fat16("BACKUP"), true)]);
    let mut d = Disks::new(&m.sys(), &m.dev());
    let stick = sticks(d.handle(&c, Request::List))[0].id.clone();
    assert_eq!(
        d.handle(&c, piece(&stick, "v.bin", 0, 3000, &[1; 1000])),
        Response::Held(1000)
    );
    assert_eq!(
        d.handle(&c, piece(&stick, "v.bin", 1000, 3000, &[1; 1000])),
        Response::Held(2000)
    );
    // The app gave up; its next seal of the name starts at 0.
    assert_eq!(
        d.handle(&c, piece(&stick, "v.bin", 0, 3000, &[5; 1000])),
        Response::Held(1000)
    );
    assert_eq!(
        d.handle(&c, piece(&stick, "v.bin", 1000, 3000, &[5; 1000])),
        Response::Held(2000)
    );
    let wrote = d.handle(&c, last(&stick, "v.bin", 3000, &[6; 1000]));
    assert!(matches!(wrote, Response::Written(_)), "{wrote:?}");
    let mut want = vec![5; 2000];
    want.extend_from_slice(&[6; 1000]);
    assert_eq!(read_all(&mut d, &c, &stick, "v.bin"), want);
}

/// Invariant: an abandoned pieced write leaves nothing for a later write to join.
/// Regression: held bytes of an abandoned write would reach a later file (main f0c7f6145)
/// Owner: adapter
///
/// A pieced seal abandoned leaves nothing for a later write to join: after
/// the app's side has gone (`forget_held`) or its stick has been pulled, a
/// last piece for that name is refused and writes no file made of the old
/// pieces.
#[test]
fn an_abandoned_pieced_write_leaves_nothing_to_join() {
    let c = compute();
    let m = Machine::new("abandoned");
    m.disk("sdb", 1, &[("", fat16("BACKUP"), true)]);
    let mut d = Disks::new(&m.sys(), &m.dev());
    let stick = sticks(d.handle(&c, Request::List))[0].id.clone();
    // The app's side gone: the shell closes.
    assert_eq!(
        d.handle(&c, piece(&stick, "v.bin", 0, 3000, &[1; 2000])),
        Response::Held(2000)
    );
    d.forget_held();
    let late = d.handle(&c, last(&stick, "v.bin", 3000, &[2; 1000]));
    assert!(matches!(late, Response::Failed { .. }), "{late:?}");
    let read = d.handle(
        &c,
        Request::Read {
            stick: stick.clone(),
            name: Text::of("v.bin"),
        },
    );
    assert!(
        matches!(read, Response::Failed { .. }),
        "a file of old pieces: {read:?}"
    );
    // The stick pulled with pieces held: the next listing lets them go.
    d.handle(&c, piece(&stick, "x.bin", 0, 3000, &[1; 2000]));
    for node in ["sdb", "sdb1"] {
        let _ = std::fs::remove_file(m.sys().join("class/block").join(node));
    }
    let _ = d.handle(&c, Request::List);
    // Back under the same id, which the kernel's number never gives a stick:
    // only so can the write reach what was held.
    m.disk("sdb", 1, &[("", fat16("BACKUP"), true)]);
    let late = d.handle(&c, last(&stick, "x.bin", 3000, &[2; 1000]));
    assert!(matches!(late, Response::Failed { .. }), "{late:?}");
}

/// Invariant: Why a request failed reaches the app as its kind: no room for a write, too large for a read, and not FAT for a stick of another format.
/// Regression: An error becomes its words before its kind is taken, so a full stick reads as one that was taken out.
/// Owner: adapter
#[test]
fn a_failure_keeps_its_kind() {
    let c = compute();
    let m = Machine::new("kinds");
    let mut img = {
        let mut v = faraday_fat::Volume::open(fat16("TESTSTICK")).unwrap();
        v.create("NOTE.TXT", b"small").unwrap();
        v.into_disk()
    };
    // The directory entry says the file is 19 MiB; the read refuses it by that size.
    let at = img
        .windows(11)
        .position(|w| w == b"NOTE    TXT")
        .expect("the file's directory entry");
    img[at + 28..at + 32].copy_from_slice(&(19u32 << 20).to_le_bytes());
    m.disk("sdb", 7, &[("", img, true), ("", exfat(), true)]);
    let mut d = Disks::new(&m.sys(), &m.dev());
    let more = vec![7u8; 5 << 20];
    for (request, want) in [
        (
            last("sdb1@sdb#7", "big.bin", more.len() as u64, &more),
            Kind::NoRoom,
        ),
        (read("sdb1@sdb#7", "NOTE.TXT"), Kind::TooLarge),
        (read("sdb2@sdb#7", "NOTE.TXT"), Kind::NotFat),
    ] {
        match d.handle(&c, request) {
            Response::Failed { kind, .. } => assert_eq!(kind, want),
            other => panic!("not a failure: {other:?}"),
        }
    }
}
