//! `tools/vault/open.py` reads the file vectors with pykeepass, an outside
//! program, and prints every item under §7's names with the values
//! pykeepass reads back; `--field KIND.FIELD --out FILE` writes one value's
//! bytes and nothing else, to a new file only its owner can read
//! (`docs/VAULT.md` §10). Where Python or pykeepass is missing
//! (DEVELOPING.md) the file vectors are skipped, and it is said, under plain
//! `just`, and fail under `just crosscheck` (`judges`).

use crate::judges;

use crate::made as vectors;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

fn vector(name: &str) -> PathBuf {
    repo(&format!("tools/vectors/vault/{name}"))
}

/// open.py on `file` with the passphrase typed at its prompt (one line of
/// stdin); `None` where python3 does not start.
fn run_open_py(file: &Path, passphrase: &str, extra: &[&str]) -> Option<Output> {
    use std::io::Write;
    use std::process::Stdio;
    let child = Command::new("python3")
        .arg("-B")
        .arg(repo("tools/vault/open.py"))
        .arg(file)
        .args(extra)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = judges::started("python3", child)?;
    let _ = child
        .stdin
        .take()?
        .write_all(format!("{passphrase}\n").as_bytes());
    child.wait_with_output().ok()
}

/// open.py on a file vault; `None` where pykeepass is not installed.
fn open_py_on(file: &Path, passphrase: &str, extra: &[&str]) -> Option<Output> {
    let out = run_open_py(file, passphrase, extra)?;
    let err = String::from_utf8_lossy(&out.stderr);
    if !out.status.success()
        && (err.contains("ModuleNotFoundError")
            || err.contains("needs the distribution's pykeepass"))
    {
        judges::missing("pykeepass");
        return None;
    }
    Some(out)
}

fn open_py(vault: &str, passphrase: &str, extra: &[&str]) -> Option<Output> {
    open_py_on(&vector(vault), passphrase, extra)
}

fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).unwrap()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// A test's own scratch directory; removed when it drops.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scratch(name: &str) -> Scratch {
    let dir = std::env::temp_dir().join(format!("faraday-open-py-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Scratch(dir)
}

fn armored() -> String {
    // Built so that no whole armor line of a secret key is in the source.
    let secret = "PRIVATE";
    format!(
        "-----BEGIN PGP {secret} KEY BLOCK-----\n\nxVgEZ0\n-----END PGP {secret} KEY BLOCK-----\n"
    )
}

/// Invariant: Every item, plan, signed amount and nonce record Faraday writes is read by pykeepass under the names VAULT §7 gives them, with the values it was made from.
/// Regression: A field was written under another name or encoding than the document says, which Faraday's own reader, changed with it, would not show.
/// Owner: domain
#[test]
fn open_py_prints_every_item_under_its_name_with_the_values_pykeepass_reads() {
    let Some(out) = open_py(vectors::ALL, vectors::PASSPHRASE, &[]) else {
        return;
    };
    assert!(out.status.success(), "{}", stderr(&out));
    let text = stdout(&out);
    for want in [
        "Vault: Everything",
        "  id: 01010101010101010101010101010101\n",
        "  faraday.format: 1\n",
        "  faraday.seals: 1\n",
        "  faraday.sealed: 2023-11-14T22:13:20Z\n",
        "  faraday.signed.abababababababababababababababababababababababababababababababab: 5000,0\n",
        "  faraday.nonces.cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd: 1010101010101010101010101010101010101010101010101010101010101010:1111111111111111111111111111111111111111111111111111111111111111:1212121212121212121212121212121212121212121212121212121212121212,2020202020202020202020202020202020202020202020202020202020202020:2121212121212121212121212121212121212121212121212121212121212121:2222222222222222222222222222222222222222222222222222222222222222\n",
        "  faraday.plan.1: wallet = \"wpkh([73c5da0a/84h/0h/0h]xpub6CatWdiZiodm",
        "seed (Bitcoin keys) 01010101010101010101010101010101\n  Title: Savings\n  Password: abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about\n  passphrase: TREZOR\n  faraday.load: false\n  faraday.held: true\n",
        "  faraday.codex32: {k = 2, id = \"name\", lengths = [48], unknown = 1, shares = [{index = \"a\", state = \"placed\"}, {index = \"c\", state = \"made\"}]}\n",
        "  faraday.child: {parent = \"01020304\", application = 39, language = 0, words = 12, index = 7}\n",
        "  faraday.xor: {parts = [\"0a0b0c0d\", \"1a1b1c1d\"]}\n",
        "  faraday.slip39: {id = 4660, exponent = 1, threshold = 2, groups = [{threshold = 2, count = 3, made = [0, 2]}, {threshold = 1, count = 1, made = [0]}]}\n",
        "  Title: Key 01020304\n  hex: 5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a\n",
        "wallet (Wallets) ",
        "  policy: wpkh(@0/**)\n[73c5da0a/84h/0h/0h]xpub6Cat",
        "  descriptor: wpkh([73c5da0a/84h/0h/0h]xpub6Cat",
        "note (Notes) ",
        "  Notes: The safe's code is in the drawer.\n",
        "sheet (Recovery sheets) ",
        "  Notes: in the safe\n",
        "gpg (GPG keys) ",
        "  Title: Test <test@example.com>\n",
        "  revoked: 2026-10-28T14:02:00Z\n",
        "secure_boot (Secure Boot) ",
        "  owner: 11111111-1111-1111-1111-111111111111\n",
        "  db_cert: -----BEGIN CERTIFICATE-----\nMAMCAQE=\n-----END CERTIFICATE-----\n",
        "wallet_share (Wallet shares) ",
        "  Title: Family\n  Password: share text\n  index: 1\n  of: 3\n",
        "passphrase (Passphrases) ",
        "  Title: Passphrase for b4e3f5ed\n  Password: TREZOR\n  for: b4e3f5ed\n",
        "share (Codex32 shares) ",
        "  Password: ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn\n  for: fab6868a\n",
        "entry 0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c\n",
        "  UserName: you@example.com\n  Password: hunter2\n  URL: https://mail.example.com\n",
        "  otp: otpauth://totp/Example:you?secret=JBSWY3DPEHPK3PXP&issuer=Example\n",
    ] {
        assert!(text.contains(want), "missing {want:?} in:\n{text}");
    }
    let secret = "PRIVATE";
    assert!(text.contains(&format!(
        "  pk_key: -----BEGIN {secret} KEY-----\nMAMCAQE=\n-----END {secret} KEY-----\n"
    )));
    assert!(text.contains(&armored()));
    // `faraday.kind` names the kind line; it is not printed as a field.
    assert!(!text.contains("faraday.kind"));
}

/// Invariant: A vault changed and sealed again, at the cost a seal writes, is read by pykeepass with its count, its time and the item added.
/// Regression: The second seal wrote what only Faraday reads, while a new vault still opened elsewhere.
/// Owner: domain
#[test]
fn open_py_reads_a_vault_sealed_again() {
    let Some(out) = open_py(vectors::SEALED, vectors::PASSPHRASE, &[]) else {
        return;
    };
    assert!(out.status.success(), "{}", stderr(&out));
    let text = stdout(&out);
    assert!(text.starts_with("Vault: Sealed again\n"), "{text}");
    assert!(text.contains("  faraday.seals: 2\n  faraday.sealed: 2023-11-14T22:14:20Z\n"));
    assert!(text.contains("  Notes: Added at a seal.\n"));
    assert!(text.contains("  UserName: you@example.com\n"));
}

/// Invariant: open.py opens a vault under its passphrase typed with combining accents.
/// Regression: open.py passed the passphrase to pykeepass as typed, which does not put it in NFC, so the documented way out of Faraday failed for an accented passphrase.
/// Owner: domain
#[test]
fn open_py_opens_the_nfd_vector() {
    let Some(out) = open_py(vectors::NFD, vectors::NFD_PASSPHRASE, &[]) else {
        return;
    };
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stdout(&out).starts_with("Vault: Accents\n"));
}

/// Invariant: open.py writes one field's exact bytes to a new file only its owner can read, and prints nothing of the vault.
/// Regression: The file was made with the default permissions, or the secret key was printed to the terminal too.
/// Owner: domain
#[test]
fn field_gpg_key_writes_the_armored_key_and_nothing_else() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("field");
    let to = dir.0.join("gpg-key.asc");
    let to_arg = to.to_str().unwrap();
    let Some(out) = open_py(
        vectors::ALL,
        vectors::PASSPHRASE,
        &["--field", "gpg.key", "--out", to_arg],
    ) else {
        return;
    };
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(out.stdout.is_empty(), "nothing of the vault is printed");
    assert_eq!(std::fs::read_to_string(&to).unwrap(), armored());
    assert_eq!(
        std::fs::metadata(&to).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

/// Invariant: open.py refuses a field several items have until one is chosen, writes the chosen one's, and refuses a number past the last.
/// Regression: The first item's value was written without a word, so a person took one seed's words for another's.
/// Owner: domain
#[test]
fn index_takes_one_of_several_and_a_missing_one_is_refused() {
    let dir = scratch("index");
    let to = dir.0.join("title");
    let to_arg = to.to_str().unwrap();
    // The vault holds two seeds: one needs --index.
    let Some(out) = open_py(
        vectors::ALL,
        vectors::PASSPHRASE,
        &["--field", "seed.Title", "--out", to_arg],
    ) else {
        return;
    };
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("holds 2 of kind seed"),
        "{}",
        stderr(&out)
    );
    assert!(!to.exists());
    // Over a second in all: each run of open.py derives the key in Python's process.
    let out = open_py(
        vectors::ALL,
        vectors::PASSPHRASE,
        &["--field", "seed.Title", "--index", "2", "--out", to_arg],
    )
    .unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(std::fs::read_to_string(&to).unwrap(), "Key 01020304");
    std::fs::remove_file(&to).unwrap();
    let out = open_py(
        vectors::ALL,
        vectors::PASSPHRASE,
        &["--field", "seed.Title", "--index", "3", "--out", to_arg],
    )
    .unwrap();
    assert!(!out.status.success());
    assert!(!to.exists());
}

/// Invariant: open.py refuses a passphrase given on the command line when a secret is to be written out.
/// Regression: The passphrase was taken from the command line, where the shell's history and every process list keep it.
/// Owner: domain
#[test]
fn a_passphrase_on_the_command_line_is_refused_for_a_field() {
    let dir = scratch("argv");
    let to = dir.0.join("out");
    let Some(out) = open_py(
        vectors::ALL,
        vectors::PASSPHRASE,
        &[
            "--passphrase",
            "x",
            "--field",
            "gpg.key",
            "--out",
            to.to_str().unwrap(),
        ],
    ) else {
        return;
    };
    assert!(!out.status.success());
    assert!(stderr(&out).contains("--passphrase is refused with --field"));
    assert!(!to.exists());
}

/// Invariant: open.py never writes over a file that exists.
/// Regression: The file was opened for writing before the check, so a person's earlier export was emptied.
/// Owner: domain
#[test]
fn an_existing_file_is_refused_and_left_alone() {
    let dir = scratch("exists");
    let to = dir.0.join("out");
    std::fs::write(&to, b"keep").unwrap();
    let Some(out) = open_py(
        vectors::ALL,
        vectors::PASSPHRASE,
        &["--field", "gpg.key", "--out", to.to_str().unwrap()],
    ) else {
        return;
    };
    assert!(!out.status.success());
    assert!(stderr(&out).contains("exists; nothing was written"));
    assert_eq!(std::fs::read(&to).unwrap(), b"keep");
}

/// Invariant: open.py says which kind a vault does not hold, and makes no file for it.
/// Regression: The file was made before the item was looked for, so an empty one looked like an export.
/// Owner: domain
#[test]
fn a_kind_the_vault_does_not_hold_writes_nothing() {
    let dir = scratch("none");
    let to = dir.0.join("out");
    let to_arg = to.to_str().unwrap();
    let Some(out) = open_py(
        vectors::SMALL,
        vectors::PASSPHRASE,
        &["--field", "gpg.key", "--out", to_arg],
    ) else {
        return;
    };
    assert!(!out.status.success());
    assert!(stderr(&out).contains("holds no gpg"));
    assert!(!to.exists());
    assert!(out.stdout.is_empty());
}

/// Invariant: open.py prints nothing of a damaged file, and names a wrong passphrase and a file of an older version.
/// Regression: A file cut short was printed as far as it went, so a person took a part of their vault for all of it.
/// Owner: domain
#[test]
fn open_py_refuses_damage_and_an_older_version() {
    let Some(out) = open_py(vectors::CUT, vectors::PASSPHRASE, &[]) else {
        return;
    };
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    let out = open_py("refused-header-hmac.kdbx", vectors::PASSPHRASE, &[]).unwrap();
    assert!(
        stderr(&out).contains("Wrong passphrase."),
        "{}",
        stderr(&out)
    );
    let old = repo("tools/vectors/kdbx/keepassxc-3.1-aeskdf.kdbx");
    let out = open_py_on(&old, "pw", &[]).unwrap();
    assert!(
        stderr(&out).contains("A KeePass file of an older version"),
        "{}",
        stderr(&out)
    );
}
