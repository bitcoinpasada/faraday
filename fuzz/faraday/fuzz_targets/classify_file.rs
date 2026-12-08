//! Every file that comes into Files: `faraday_scan_part::classify`
//! (`app/parts/faraday-scan-part/src/files.rs`) over any bytes under a
//! chosen name. It runs the vault file, PDF, Core wallet, KDBX, EFI image,
//! PSBT, sheet, GPG, signed message, multisig share, wallet, key, words,
//! entries, seed part, raw transaction, key line and KEF tests in order, on
//! every file of a visited or booted stick.
//!
//! The first byte picks the name's extension. Run it with
//! `-max_len=1048576 -rss_limit_mb=2048 -timeout=10` so a size that
//! multiplies shows.

#![no_main]

use faraday_crypto::work::Compute;
use faraday_scan_part::classify;
use libfuzzer_sys::fuzz_target;

const NAMES: [&str; 8] = [
    "a.txt", "a.psbt", "a.efi", "a.csv", "a.kdbx", "a.json", "a.png", "a.apk",
];

fuzz_target!(|data: &[u8]| {
    let Some((&first, rest)) = data.split_first() else {
        return;
    };
    let c = Compute::unchecked();
    let _ = classify(&c, NAMES[usize::from(first) % NAMES.len()], rest);
});
