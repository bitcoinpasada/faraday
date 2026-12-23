//! The file classifier over damaged copies of the files it reads (`docs/spec/07-tests.md` §7.4),
//! seeded from its fuzz target's corpus.

macro_rules! seed {
    ($name:literal) => {
        include_bytes!(concat!(
            "../../../../../fuzz/faraday/corpus/classify_file/",
            $name
        ))
        .as_slice()
    };
}

/// Invariant: No damaged copy of a file that comes in makes the classifier panic or hang.
/// Regression: A check of a file's kind reads a length, a line or a word past the end of what it was given.
/// Owner: app
/// Slow (over 0.1 s): the sweep runs its share of the damaged copies.
#[test]
fn hostile_classify_file() {
    let mut krux = vec![0];
    krux.extend(faraday_testkit::krux_code(b"inside", "krux test", b"id").expect("it is sealed"));
    let seeds = [
        seed!("bsms-descriptor.txt"),
        seed!("codex32-share.txt"),
        seed!("cosigner-key.txt"),
        seed!("entries.txt"),
        seed!("raw-transaction.txt"),
        seed!("sheet.txt"),
        seed!("signed-message.txt"),
        seed!("slip39-share.txt"),
        seed!("wallet-config.txt"),
        seed!("words.txt"),
        krux.as_slice(),
    ];
    faraday_test_support::sweep("classify_file", &seeds, |bytes| {
        // The fuzz target's first byte picks the name: its corpus files open with one. A `.kef`
        // name goes through every check a text file's does, and the Krux code's after them.
        let bytes = bytes.get(1..).unwrap_or_default();
        let _ = faraday_scan_part::classify(faraday_app_test::test_compute(), "a.kef", bytes);
    });
}
