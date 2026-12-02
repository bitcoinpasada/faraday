//! Every file of `tools/vectors/interop/` (other wallets' own test files) through the file
//! classification and the wallet reader, each held to what `outcomes.txt` says it comes to.

#![expect(
    clippy::disallowed_methods,
    reason = "a test reads the repository's vector files"
)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use faraday_app_test::test_compute;
use faraday_bip::multisig_config;
use faraday_intake::wallet::{Refusal, carried_name, first_address, read_wallet};
use faraday_scan_part::{classify, read_keys};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tools/vectors/interop")
}

/// The files of the set, as paths under it, without the notes and the outcomes themselves.
fn files(dir: &Path, base: &Path, out: &mut Vec<String>) {
    for e in std::fs::read_dir(dir).expect("dir") {
        let p = e.expect("entry").path();
        if p.is_dir() {
            files(&p, base, out);
        } else {
            let rel = p.strip_prefix(base).expect("under base").to_string_lossy();
            if rel != "outcomes.txt" && rel != "README.md" {
                out.push(rel.into_owned());
            }
        }
    }
}

/// What this build makes of one file, in the lines of `outcomes.txt` (without its `slot` lines,
/// which are the key file's keys placed by the wallet creator: `faraday-create`'s tests hold them).
fn outcome(rel: &str) -> String {
    let c = test_compute();
    let bytes = std::fs::read(root().join(rel)).expect("file");
    let text = String::from_utf8_lossy(&bytes);
    let mut out = String::new();
    writeln!(out, "kind {:?}", classify(c, rel, &bytes)).unwrap();
    let mut rebuilt = false;
    match read_wallet(c, &text) {
        Ok(w) => {
            let d = w.same_text();
            writeln!(out, "wallet {}", &*d).unwrap();
            match first_address(c, &w) {
                Some((net, a)) => writeln!(out, "first {} {net:?}", &*a).unwrap(),
                None => writeln!(out, "first none").unwrap(),
            }
            if multisig_config::looks_like_config(&text)
                && let Ok((_, Some(name))) = multisig_config::parse_named(c, &text)
            {
                writeln!(out, "config name {}", &*name).unwrap();
            }
            if let Some(label) = carried_name(&text) {
                writeln!(out, "label {}", &*label).unwrap();
            }
            // A silent payments wallet is written again as its record, any other as its descriptor.
            let again = w.silent().map_or_else(|| d.to_string(), |s| s.to_text());
            rebuilt = read_wallet(c, &again).is_ok_and(|r| r.same_text() == w.same_text());
        }
        Err(Refusal::NotAWallet(why)) => {
            writeln!(out, "refused {}", &*Refusal::NotAWallet(why).text()).unwrap();
        }
    }
    for k in read_keys(&text) {
        writeln!(out, "key {}", &*k).unwrap();
    }
    writeln!(out, "rebuilt {rebuilt}").unwrap();
    out
}

/// Invariant: Each file other wallets write (Sparrow's, BlueWallet's and Bitcoin Core's own test files) is classified, read or refused, and its keys, first address and name come out as `outcomes.txt` records.
/// Regression: A wallet's file stops reading as the wallet it is, reads as another wallet or with another first address, or a file that was refused is taken in.
/// Owner: app
#[test]
fn every_other_wallet_file_comes_to_what_the_outcomes_record() {
    let recorded = std::fs::read_to_string(root().join("outcomes.txt")).expect("outcomes");
    let mut expected: Vec<(String, String)> = Vec::new();
    for line in recorded.lines() {
        if let Some(name) = line.strip_prefix("== ") {
            expected.push((name.to_string(), String::new()));
        } else if !line.starts_with("slot ") {
            let last = expected.last_mut().expect("a file first");
            last.1.push_str(line);
            last.1.push('\n');
        }
    }
    let mut on_disk = Vec::new();
    files(&root(), &root(), &mut on_disk);
    on_disk.sort();
    let mut named: Vec<&str> = expected.iter().map(|(n, _)| n.as_str()).collect();
    named.sort();
    assert_eq!(
        on_disk, named,
        "every file has an outcome and every outcome a file"
    );
    let mut differ = Vec::new();
    for (name, want) in &expected {
        let got = outcome(name);
        if &got != want {
            differ.push(format!("== {name}\nwanted:\n{want}got:\n{got}"));
        }
    }
    assert!(
        differ.is_empty(),
        "{} differ:\n{}",
        differ.len(),
        differ.join("\n")
    );
}
