//! What a stick the Starter writes holds, judged by programs Faraday did
//! not write, where they are installed: `xz` and 7-Zip decode the same
//! `.xz` streams as Faraday's decoder (same bytes, or all refuse); gdisk's
//! `sgdisk -v` and util-linux's `sfdisk --verify` find no problem in a Pi
//! card's MBR (a stick's GPT is judged by them in `ids.rs`); CPython's
//! `uuid` finds the GUIDs written on a stick to be version 4 and RFC 9562
//! variant. Without a tool a test is skipped, and fails when
//! `FARADAY_JUDGES_REQUIRED` is 1.

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::gpt;
use crate::writer::Job;
use faraday_payload::ImageKind;
use faraday_port::system::Mode;

use super::ids::{runs, tool};
use super::sticks::{SECTOR, STICK, Sparse, card_image, read, sha, stick_image};
use super::writer::{FileDisk, image_job, release_image, run, tmp};

/// 7-Zip's own program, `7zz` or the name some systems give it, `7z`; not
/// p7zip, the old fork, whose banner says so.
fn sevenzip() -> Option<PathBuf> {
    ["7zz", "7z"].iter().map(|n| tool(n)).find(|p| {
        let Ok(out) = Command::new(p).output() else {
            return false;
        };
        let text = String::from_utf8_lossy(&out.stdout).to_string()
            + &String::from_utf8_lossy(&out.stderr);
        let text = text.trim_start();
        text.starts_with("7-Zip ")
            && !text.starts_with("7-Zip [")
            && text.contains("Igor Pavlov")
            && !text.contains("p7zip")
    })
}

/// Whether every tool in `need` is installed; if not, the test is skipped,
/// or fails where the judges are required.
fn have(need: &[&str]) -> bool {
    let gone: Vec<&str> = need
        .iter()
        .copied()
        .filter(|n| match *n {
            "7-Zip" => sevenzip().is_none(),
            "python3" => !runs("python3", &["--version"]),
            "xz" => !runs("xz", &["--version"]),
            other => !runs(other, &["--version"]),
        })
        .collect();
    if gone.is_empty() {
        return true;
    }
    let list = gone.join(", ");
    faraday_test_support::skip("JUDGES", &format!("{list} is not installed"));
    false
}

fn text_of(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr)
}

// ---- the .xz decoders ------------------------------------------------------

/// Bytes from a fixed seed, so every run judges the same streams.
fn noise(seed: u64, len: usize) -> Vec<u8> {
    let mut x = seed | 1;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect()
}

/// What each of the three decoders made of a stream: the SHA-256 and
/// size of the bytes it gave, or `None` where it refused.
type Verdict = Option<String>;

fn faraday_decodes(stream: &[u8]) -> Verdict {
    faraday_payload::hash_image(Cursor::new(stream), ImageKind::Xz)
        .ok()
        .map(|s| format!("{} {}", s.sha256, s.size))
}

fn decoded_by(program: &Path, args: &[&str], file: &Path) -> Verdict {
    let out = Command::new(program)
        .args(args)
        .arg(file)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .expect("a decoder");
    out.status
        .success()
        .then(|| format!("{} {}", sha(&out.stdout), out.stdout.len()))
}

/// Invariant: The decoder reads the same xz streams as xz and 7-Zip and refuses the ones they refuse.
/// Regression: A damaged stream, or one with trailing bytes, was written to a stick as if whole.
/// Owner: adapter
#[test]
fn xz_streams_good_and_damaged_are_decoded_or_refused_as_xz_and_7_zip_do() {
    if !have(&["xz", "7-Zip"]) {
        return;
    }
    let seven = sevenzip().expect("7-Zip");
    let dir = tmp("outside-xz");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a folder");
    // Nothing, bytes that do not compress (stored chunks) and bytes that do.
    let payloads = [Vec::new(), noise(2, 70_000), b"stick image ".repeat(20_000)];
    let mut bases: Vec<(String, Vec<u8>)> = Vec::new();
    for (i, data) in payloads.iter().enumerate() {
        let raw = dir.join(format!("raw-{i}"));
        fs::write(&raw, data).expect("written");
        for (preset, check) in [
            ("-0", "crc32"),
            ("-6", "crc64"),
            ("-1", "sha256"),
            ("-3", "none"),
        ] {
            let made = Command::new("xz")
                .args(["-c", preset, &format!("--check={check}")])
                .arg(&raw)
                .output()
                .expect("xz");
            assert!(made.status.success());
            bases.push((format!("{i}{preset}{check}"), made.stdout));
        }
    }
    // Each stream whole, cut short, with one byte changed, and with a
    // second stream or other bytes after it.
    let mut cases: Vec<(String, Vec<u8>)> = Vec::new();
    for (name, s) in &bases {
        cases.push((format!("{name} whole"), s.clone()));
        let n = s.len();
        let mut cuts = vec![0, 1, 6, 11, 12, 13, n / 2, n.saturating_sub(13)];
        cuts.extend([n.saturating_sub(12), n.saturating_sub(1)]);
        for cut in cuts {
            if cut < n {
                cases.push((format!("{name} cut at {cut}"), s[..cut].to_vec()));
            }
        }
        let seed = n as u64 * 31 + 5;
        let spots = noise(seed, 6);
        for (k, b) in spots.iter().enumerate() {
            let at = (usize::from(*b) * 251 + k * 4099) % n;
            let mut c = s.clone();
            c[at] ^= 1 << (k % 8);
            cases.push((format!("{name} bit {} of byte {at}", k % 8), c));
        }
        let mut two = s.clone();
        two.extend_from_slice(s);
        cases.push((format!("{name} twice"), two));
        let mut more = s.clone();
        more.extend_from_slice(b"junk");
        cases.push((format!("{name} then junk"), more));
        let mut zeros = s.clone();
        zeros.extend_from_slice(&[0; 4]);
        cases.push((format!("{name} then four zero bytes"), zeros));
    }
    let mut differ = Vec::new();
    let (mut good, mut refused) = (0, 0);
    for (n, (name, stream)) in cases.iter().enumerate() {
        let file = dir.join(format!("case-{n}.xz"));
        fs::write(&file, stream).expect("written");
        let ours = faraday_decodes(stream);
        let xz = decoded_by(Path::new("xz"), &["-dc"], &file);
        let seven_z = decoded_by(&seven, &["x", "-so", "-bd", "-y"], &file);
        if ours.is_some() {
            good += 1;
        } else {
            refused += 1;
        }
        if ours != xz || ours != seven_z {
            differ.push(format!(
                "{name}: Faraday {ours:?}, xz {xz:?}, 7-Zip {seven_z:?}"
            ));
        }
        fs::remove_file(&file).expect("removed");
    }
    assert!(good > 20 && refused > 80, "{good} read, {refused} refused");
    assert!(
        differ.is_empty(),
        "{} differ:\n{}",
        differ.len(),
        differ.join("\n")
    );
}

// ---- the partition tables --------------------------------------------------

fn write_stick(name: &str, size: u64) -> PathBuf {
    let image = stick_image();
    let (job, source) = release_image(&image);
    let path = tmp(name);
    Sparse::new(size).write(&path);
    let mut disk = FileDisk::new(&path);
    let order = disk.order(source, Mode::Whole);
    assert_eq!(run(&order, &job, &mut disk).0, Ok(()));
    path
}

fn write_card(name: &str) -> PathBuf {
    let image = card_image(0x5A5A_0001);
    let (img, source) = image_job(&format!("{name}.img"), &image);
    let path = tmp(name);
    Sparse::new(STICK).write(&path);
    let mut disk = FileDisk::new(&path);
    let order = disk.order(source, Mode::Whole);
    assert_eq!(run(&order, &Job::Image(img), &mut disk).0, Ok(()));
    path
}

/// Invariant: The table written on a Pi card passes sgdisk and sfdisk.
/// Regression: A table the writer made was read by sgdisk with a warning, so a computer could refuse the card.
/// Owner: adapter
#[test]
fn the_table_written_on_a_pi_card_passes_sgdisk_and_sfdisk() {
    if !have(&["sgdisk", "sfdisk"]) {
        return;
    }
    let path = write_card("outside-mbr");
    let sf = Command::new(tool("sfdisk"))
        .arg("--verify")
        .arg(&path)
        .output()
        .expect("sfdisk");
    let sg = Command::new(tool("sgdisk"))
        .arg("-v")
        .arg(&path)
        .output()
        .expect("sgdisk");
    let (sf_said, sg_said) = (text_of(&sf), text_of(&sg));
    assert!(
        sf.status.success() && sf_said.contains("No errors"),
        "sfdisk: {sf_said}"
    );
    assert!(
        sg.status.success() && sg_said.contains("No problems found"),
        "sgdisk: {sg_said}"
    );
}

// ---- the GUIDs -------------------------------------------------------------

const UUIDS: &str = r#"
import sys, uuid
bad = 0
for arg in sys.argv[1:]:
    raw, shown = arg.split('=')
    u = uuid.UUID(bytes_le=bytes.fromhex(raw))
    ok = u.version == 4 and u.variant == uuid.RFC_4122 and str(u).upper() == shown
    print(shown, 'ok' if ok else 'BAD %s version %s variant %s' % (u, u.version, u.variant))
"#;

/// Invariant: The ids drawn for a stick are version 4 UUIDs as another implementation reads them.
/// Regression: An id was drawn with the version and variant bits unset.
/// Owner: adapter
#[test]
fn the_ids_drawn_for_a_stick_are_version_4_uuids_as_python_reads_them() {
    if !have(&["python3"]) {
        return;
    }
    let mut args: Vec<String> = Vec::new();
    for n in 0..2 {
        let path = write_stick(&format!("outside-uuid-{n}"), STICK);
        let file = fs::File::open(&path).expect("open");
        let table = gpt::read(
            &mut |at, buf| {
                use std::os::unix::fs::FileExt;
                file.read_exact_at(buf, at)
            },
            STICK,
        )
        .expect("a GPT whose CRCs hold");
        let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
        // As the disk holds them: the header's disk GUID, each entry's
        // unique GUID, in the mixed-endian form of the GPT.
        args.push(format!(
            "{}={}",
            hex(&read(&path, SECTOR + 56, 16)),
            table.disk_guid
        ));
        for (i, part) in table.parts.iter().enumerate() {
            let at = 2 * SECTOR + 128 * i as u64 + 16;
            args.push(format!("{}={}", hex(&read(&path, at, 16)), part.guid));
        }
    }
    let out = Command::new("python3")
        .args(["-I", "-c", UUIDS])
        .args(&args)
        .output()
        .expect("python3");
    let said = text_of(&out);
    assert!(out.status.success(), "{said}");
    assert!(
        said.lines().count() == args.len() && said.lines().all(|l| l.ends_with(" ok")),
        "{said}"
    );
    let mut shown: Vec<&str> = said.lines().collect();
    shown.sort_unstable();
    shown.dedup();
    assert_eq!(shown.len(), args.len(), "every ID differs");
}
