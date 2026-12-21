//! faraday-sb's integration tests, one binary (`docs/spec/07-tests.md` §2.6). `judged` and
//! `firmware` run openssl and sbverify (sbsigntool; also as `FARADAY_SBVERIFY`), which fail the
//! test when they are not on PATH. Most tests read a file sbsign signed (`vectors/make.sh`) and
//! change its bytes: an RSA key is made only where something new is signed.

mod certificates;
mod enrolment;
mod firmware;
mod golden;
mod hostile;
mod image;
mod judged;
mod release;
mod signed_attributes;

use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::process::Command;

use faraday_sb::rng::{Stream, stream};
use faraday_sb::{Pair, x509};

/// The time the tests' certificates are made at.
const NOW: u64 = 1_791_000_000;

/// A minimal PE32+ EFI application: 0x200 bytes of headers and one section of code after them.
const TINY: &[u8] = include_bytes!("../vectors/tiny.efi");
/// [`TINY`] signed by sbsign with the key of [`CERT`]: its certificate table starts at 0x400.
const SBSIGN: &[u8] = include_bytes!("../vectors/tiny.sbsign.efi");
/// [`TINY`] signed by osslsigncode with the same key.
const OSSLSIGNCODE: &[u8] = include_bytes!("../vectors/tiny.osslsigncode.efi");
/// The certificate both name.
const CERT: &[u8] = include_bytes!("../vectors/cert.der");

/// Where [`TINY`]'s COFF header and its optional header start.
const COFF: usize = 0x44;
const OPT: usize = COFF + 20;
/// Where [`TINY`]'s one section's entry is.
const SECTION: usize = OPT + 240;
/// Where a PE32+ image's certificate table is named: its file offset, then its size.
const CERT_DIR: usize = OPT + 112 + 4 * 8;

fn put32(image: &mut [u8], at: usize, v: u32) {
    image[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

/// The certificate table's offset and size, as the image's directory names them.
fn dir(image: &[u8]) -> (usize, usize) {
    let n = |at: usize| u32::from_le_bytes(image[at..at + 4].try_into().unwrap()) as usize;
    (n(CERT_DIR), n(CERT_DIR + 4))
}

fn set_dir(image: &mut [u8], at: usize, size: usize) {
    put32(image, CERT_DIR, at as u32);
    put32(image, CERT_DIR + 4, size as u32);
}

/// Where `needle` last occurs in `hay`.
fn last(hay: &[u8], needle: &[u8]) -> usize {
    hay.windows(needle.len())
        .rposition(|w| w == needle)
        .expect("the bytes are there")
}

/// One key and its certificate, a third of the work of an owner's three.
fn pair(seed: u8) -> Pair {
    x509::generate(
        &mut stream(&[seed; 32], 1),
        &mut stream(&[seed; 32], 2),
        2048,
        "Test db",
        &[seed; 16],
        NOW,
        x509::Profile::Ca { years: 30 },
    )
    .unwrap()
}

/// The stream that blinds a test's signing.
fn blind() -> Stream {
    stream(&[0x43; 32], 0)
}

/// A test's own scratch tree; removed when it drops.
struct Scratch(PathBuf);

impl Deref for Scratch {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scratch(name: &str) -> Scratch {
    let dir = std::env::temp_dir().join(format!("faraday-sb-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Scratch(dir)
}

/// Whether `cmd` succeeded, and what it printed. A tool that is not installed fails the test.
fn run(cmd: &str, args: &[&str]) -> (bool, String) {
    let out = Command::new(cmd).args(args).output().unwrap_or_else(|e| {
        panic!("{cmd} is not installed ({e}); these tests need openssl and sbverify, see docs/DEVELOPING.md")
    });
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr),
    )
}

/// The path of certificate `der` written as PEM by openssl.
fn pem(dir: &Path, name: &str, der: &[u8]) -> String {
    let d = dir.join(format!("{name}.der"));
    let p = dir.join(format!("{name}.pem"));
    std::fs::write(&d, der).unwrap();
    let (d, p) = (d.to_str().unwrap(), p.to_str().unwrap());
    let (ok, said) = run("openssl", &["x509", "-inform", "DER", "-in", d, "-out", p]);
    assert!(ok, "openssl reads {name}:\n{said}");
    p.to_string()
}

/// Whether `sbverify` takes `image` as signed by the DER certificate `cert`.
fn sbverify_takes(name: &str, image: &[u8], cert: &[u8]) -> bool {
    let dir = scratch(&format!("sbverify-{name}"));
    let cert = pem(&dir, "cert", cert);
    let path = dir.join("image.efi");
    std::fs::write(&path, image).unwrap();
    let sbverify = std::env::var("FARADAY_SBVERIFY").unwrap_or_else(|_| "sbverify".to_string());
    run(&sbverify, &["--cert", &cert, path.to_str().unwrap()]).0
}

/// One DER element: `tag`, the length and `content`.
fn tlv(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    match content.len() {
        n if n < 0x80 => out.push(n as u8),
        n if n < 0x100 => out.extend([0x81, n as u8]),
        n => out.extend([0x82, (n >> 8) as u8, n as u8]),
    }
    out.extend_from_slice(content);
    out
}
