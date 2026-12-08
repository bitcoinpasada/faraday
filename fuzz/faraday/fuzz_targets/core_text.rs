//! Small readers of text in the app: a derivation path as Explore takes
//! it (`faraday_addresses::parse_path`,
//! `app/features/faraday-addresses/src/path.rs`), a program's `--version`
//! output as the Starter reads a file it finds
//! (`faraday_settings::parse_version_output`,
//! `app/owners/faraday-settings/src/version.rs`), and recovery words in
//! each language (`faraday_keys::words::parse`).

#![no_main]

use faraday_bip::bip39::Language;
use faraday_crypto::work::Compute;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let _ = faraday_addresses::parse_path(text);
    let _ = faraday_settings::parse_version_output(text);
    let c = Compute::unchecked();
    for lang in Language::ALL {
        let _ = faraday_keys::words::parse(&c, lang, text);
    }
});
