//! `faraday_codec::readings` over a file's bytes: every text form a file on a stick may take,
//! read for a secret before it goes to a stick unsealed.

#![no_main]

use faraday_codec::readings;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let text = readings::reads_as_text(data);
    let forms = readings::readings(data);
    // Bytes that are UTF-8 as they are with no capital have no other reading.
    if let Ok(t) = core::str::from_utf8(data)
        && !t.starts_with('\u{feff}')
        && !t.chars().any(char::is_uppercase)
        && !t.contains('\0')
    {
        assert!(forms.is_empty());
    }
    // Printable UTF-8 reads as text.
    if core::str::from_utf8(data).is_ok_and(|t| {
        t.chars()
            .all(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t'))
    }) {
        assert!(text);
    }
});
