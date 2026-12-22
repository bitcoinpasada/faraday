//! What the test files share: the test keys, packets taken apart and put together, the fixtures,
//! and a run of an outside tool.

use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::process::Command;

use faraday_pgp::{Armor, Certificate, Key, armor, dearmor};
use faraday_text::Text;

/// May 2026: before any clock this runs on. When the fixtures' keys and signatures were made too.
pub const MADE: u32 = 1_780_000_000;
pub const YEAR: u32 = 31_536_000;

/// A key of the seeds `primary` and `subkey` repeated, made at [`MADE`], that never expires.
pub fn key_of(primary: u8, subkey: u8) -> Key {
    Key {
        primary_seed: [primary; 32],
        created: MADE,
        subkey_seed: [subkey; 32],
        subkey_created: MADE,
        user_ids: vec![Text::of("Test Person <test@example.com>")],
        expiry: 0,
    }
}

/// The key most tests use: it expires after two years.
pub fn key() -> Key {
    let mut k = key_of(0x11, 0x22);
    k.expiry = 2 * YEAR;
    k
}

pub fn hex(fp: &[u8; 20]) -> String {
    fp.iter().map(|b| format!("{b:02X}")).collect()
}

/// A packet with a new-format header.
pub fn packet(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![0xC0 | tag];
    match body.len() {
        n @ 0..=191 => out.push(n as u8),
        n @ 192..=8383 => out.extend([((n - 192) >> 8) as u8 + 192, (n - 192) as u8]),
        n => {
            out.push(0xff);
            out.extend((n as u32).to_be_bytes());
        }
    }
    out.extend_from_slice(body);
    out
}

/// Each packet's tag and body, whichever header format it has.
pub fn packets(bytes: &[u8]) -> Vec<(u8, Vec<u8>)> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let first = bytes[at];
        let b = |n: usize| bytes[at + n] as usize;
        let (tag, head, len) = if first & 0x40 != 0 {
            match b(1) {
                l @ 0..=191 => (first & 0x3f, 2, l),
                l @ 192..=223 => (first & 0x3f, 3, ((l - 192) << 8) + b(2) + 192),
                _ => (first & 0x3f, 6, b(2) << 24 | b(3) << 16 | b(4) << 8 | b(5)),
            }
        } else {
            let tag = (first >> 2) & 0x0f;
            match first & 3 {
                0 => (tag, 2, b(1)),
                1 => (tag, 3, b(1) << 8 | b(2)),
                _ => (tag, 5, b(1) << 24 | b(2) << 16 | b(3) << 8 | b(4)),
            }
        };
        out.push((tag, bytes[at + head..at + head + len].to_vec()));
        at += head + len;
    }
    out
}

/// Packets put together again.
pub fn joined<'a>(packets: impl IntoIterator<Item = &'a (u8, Vec<u8>)>) -> Vec<u8> {
    packets
        .into_iter()
        .flat_map(|(tag, body)| packet(*tag, body))
        .collect()
}

/// `packets` as an armoured file.
pub fn file(kind: Armor, packets: &[u8]) -> Vec<u8> {
    armor(kind, packets).as_bytes().to_vec()
}

/// The certificate `k` writes at `at`, read.
pub fn cert_of(k: &Key, at: u32) -> Certificate {
    Certificate::read(&file(Armor::PublicKey, &k.certificate(at))).expect("reads")
}

/// The packets of an armoured public key or signature.
pub fn unarmored(file: &[u8]) -> Vec<u8> {
    let block = |name: &str| {
        let line = |end: &str| format!("-----{end} PGP {name}-----").into_bytes();
        dearmor(&line("BEGIN"), &line("END"), file)
    };
    block("PUBLIC KEY BLOCK")
        .or_else(|| block("SIGNATURE"))
        .expect("an armoured file")
        .to_vec()
}

/// A file of `tools/vectors/`.
pub fn vector(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/vectors")
        .join(name);
    std::fs::read(path).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// A test's own scratch tree; removed when it drops.
pub struct Scratch(PathBuf);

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

pub fn scratch(name: &str) -> Scratch {
    let dir = std::env::temp_dir().join(format!("faraday-pgp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    Scratch(dir)
}

impl Scratch {
    /// `bytes` written to `name` in the tree, and its path as an argument.
    pub fn put(&self, name: &str, bytes: &[u8]) -> String {
        let path = self.0.join(name);
        std::fs::write(&path, bytes).unwrap();
        path.to_str().unwrap().to_string()
    }
}

/// A tool's run: whether it succeeded, its stdout, and all it said.
pub struct Ran {
    pub ok: bool,
    pub out: Vec<u8>,
    pub said: String,
}

/// Runs `tool`. A machine without it fails the test, so that a check never passes by not running.
pub fn run(tool: &str, cmd: &mut Command) -> Ran {
    match cmd.output() {
        Ok(o) => Ran {
            ok: o.status.success(),
            said: String::from_utf8_lossy(&o.stdout).into_owned()
                + &String::from_utf8_lossy(&o.stderr),
            out: o.stdout,
        },
        Err(e) => panic!("{tool} is not installed ({e}); see docs/DEVELOPING.md"),
    }
}

/// `gpg` in `home` with its clock at `now`, so that no date in a test depends on the day it runs.
/// Its status lines go to stderr, away from what it exports.
pub fn gpg_at(home: &Path, now: u32, args: &[&str]) -> Ran {
    run(
        "gpg",
        Command::new("gpg")
            .arg("--homedir")
            .arg(home)
            .args(["--batch", "--no-tty", "--status-fd", "2"])
            .args(["--pinentry-mode", "loopback", "--faked-system-time"])
            .arg(format!("{now}!"))
            .args(args),
    )
}

/// `gpg` an hour after the keys were made.
pub fn gpg(home: &Path, args: &[&str]) -> Ran {
    gpg_at(home, MADE + 3600, args)
}
