//! Check a timestamp run whole by drawn presses with files the boot stick's Import brought: a real
//! proof, the file it stamps and the block header it names.

use faraday_ots_check::{Press as Check, Which};
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::inbox_loader::{WIDE, drawn, imported_at, kit, pulled};
use super::messages_ways::open_by_search;
use super::{ORDINARY, Run};
use crate::{AppPress, Press};

const PROOF: &[u8] = include_bytes!(
    "../../../../../tools/vectors/opentimestamps/examples/different-blockchains.txt.ots"
);
const FILE: &[u8] = include_bytes!(
    "../../../../../tools/vectors/opentimestamps/examples/different-blockchains.txt"
);
const HEADER: &str = include_str!("../../../../../tools/vectors/opentimestamps/headers/455605.hex");
/// A proof whose path takes the file through SHA-256 only, eleven steps to block 912095.
const LONG_PROOF: &[u8] =
    include_bytes!("../../../../../tools/vectors/opentimestamps/examples/gdp2q25-2nd.pdf.ots");
const LONG_HEADER: &[u8] =
    include_bytes!("../../../../../tools/vectors/opentimestamps/headers/912095.hex");
/// What [`LONG_PROOF`] hashes at its fourth step, at `STEP`: 64 bytes that are no text.
const BINARY: &str = "60a3d2a2191bc1dcafb947ce4bf6f918b819d39eb622a162cb6c6c244ca503eab525e690ce5dadcc52281df4ab9e6dc1cb96b2a17ad05c13b3674d0ddaa78374";
const STEP: usize = 0x137;

fn unhex(text: &str) -> Vec<u8> {
    faraday_crypto::hex::decode_vec(text.trim()).expect("the fixture's hex")
}

/// The proof of [`BINARY`]: [`LONG_PROOF`] from the step that hashes it on.
fn proof_of_the_binary() -> Vec<u8> {
    let mut proof = LONG_PROOF[..33].to_vec();
    proof.extend_from_slice(&faraday_crypto::sha256(&unhex(BINARY)));
    proof.extend_from_slice(&LONG_PROOF[STEP + 1..]);
    proof
}

/// The rows a card draws, as the presses that pick them, in their order.
fn rows(run: &mut Run, which: Which) -> Vec<Press> {
    run.scroll_where(|p| picks(p, which));
    let mut out: Vec<Press> = Vec::new();
    for hit in run.runtime.hits() {
        if picks(&hit.press, which) && !out.contains(&hit.press) {
            out.push(hit.press.clone());
        }
    }
    out
}

fn picks(p: &Press, which: Which) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Tools(
            faraday_tools_area::Press::OtsCheck(FlowPress::Own(Check::Pick(w, _)))
        ))) if *w == which
    )
}

fn pick(run: &mut Run, row: &Press) {
    run.scroll_to(row);
    run.touch(row);
    run.rest();
}

/// Check a timestamp open with `files` brought in from the boot stick, which is out again.
fn opened(tag: &str, files: &[(&str, &[u8])], size: (u16, u16, u16)) -> (super::Kit, Run) {
    let kit = kit(tag, files);
    let mut run = imported_at(&kit, size);
    pulled(&mut run);
    open_by_search(&mut run, "timestamp", faraday_kernel::Tool::CheckTimestamp);
    (kit, run)
}

/// Invariant: From files brought in, a real proof is offered and read, a damaged one says why, and with the file it stamps and the block's raw 80 bytes the check says the header commits to the file; a seed in a file is offered on no card.
/// Regression: A proof and a raw header are binary, so they were held as secrets and never offered: the Proof card said "No file in Files".
/// Owner: app
#[test]
fn a_real_proof_and_a_raw_header_from_files_reach_the_result() {
    let seed: Vec<u8> = ORDINARY.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let header = unhex(HEADER);
    let (_kit, mut run) = opened(
        "timestamp-proof",
        &[
            ("a.ots", PROOF),
            ("b-cut.ots", &PROOF[..PROOF.len() - 1]),
            ("c.txt", FILE),
            ("d-block.bin", header.as_slice()),
            ("e-seed.bin", seed.as_slice()),
        ],
        (480, 640, 286),
    );
    let proofs = rows(&mut run, Which::Proof);
    assert_eq!(proofs.len(), 2, "{:?}", run.texts());
    pick(&mut run, &proofs[1]);
    let why = run.page_lines().join(" ");
    assert!(why.contains(EN.ots_err_truncated), "{why}");
    pick(&mut run, &proofs[0]);
    let files = rows(&mut run, Which::File);
    assert_eq!(files.len(), 2, "the text and the header: {:?}", run.texts());
    pick(&mut run, &files[0]);
    let headers = rows(&mut run, Which::Header);
    assert_eq!(headers.len(), 1, "{:?}", run.texts());
    pick(&mut run, &headers[0]);
    let result = run.page_lines().join(" ");
    assert!(result.contains(EN.ots_committed), "{result}");
    assert!(result.contains("455605"), "{result}");
}

/// Invariant: A binary file brought in is compared with the proof that stamps it and the check says the header commits to it; another binary file, one with a seed's text among its bytes, is said not to be the file the proof states, and neither its text nor its digest is drawn.
/// Regression: A stamped file that is binary was held as a secret and never offered, so only a text file could be checked.
/// Owner: app
#[test]
fn a_binary_file_is_checked_against_its_proof() {
    let (binary, proof) = (unhex(BINARY), proof_of_the_binary());
    let seed = [b"\xff\x01 ".as_slice(), ORDINARY.as_bytes(), b" \x02\xfe"].concat();
    for (tag, file, says) in [
        ("timestamp-binary", &binary, EN.ots_committed),
        ("timestamp-seed", &seed, EN.ots_file_differs),
    ] {
        let files: [(&str, &[u8]); 3] =
            [("a.zip", file), ("b.ots", &proof), ("c.hex", LONG_HEADER)];
        let (_kit, mut run) = opened(tag, &files, WIDE);
        let mut seen = String::new();
        for which in [Which::Proof, Which::File, Which::Header] {
            let row = rows(&mut run, which).into_iter().next();
            let row = row.unwrap_or_else(|| panic!("no row: {:?}", run.texts()));
            pick(&mut run, &row);
            seen.push_str(&run.page_lines().join(" "));
        }
        assert!(drawn(&run, says), "{tag}: {:?}", run.texts());
        if *file == seed {
            let digest = faraday_crypto::hex::encode_string(&faraday_crypto::sha256(file));
            assert!(!seen.contains(&digest.as_str()[..8]), "{seen}");
            let words: Vec<&str> = ORDINARY.split(' ').take(2).collect();
            assert!(!seen.contains(&words.join(" ")), "{seen}");
        }
    }
}
