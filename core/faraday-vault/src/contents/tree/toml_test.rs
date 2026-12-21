//! The reader against toml-test's TOML v1.0.0 cases for tables, inline
//! tables, arrays, keys and strings (`tools/vectors/toml/`): every invalid
//! document is refused and every valid one is accepted; and the reader's
//! own limits.

extern crate std;

use std::fs;
use std::path::{Path, PathBuf};
use std::string::String;
use std::vec::Vec;

use super::parse;

fn files(kind: &str) -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/vectors/toml/testdata")
        .join(kind);
    let mut out = Vec::new();
    for dir in fs::read_dir(&root).expect("the vendored cases") {
        for f in fs::read_dir(dir.unwrap().path()).unwrap() {
            out.push(f.unwrap().path());
        }
    }
    out.sort();
    out
}

fn name(p: &Path) -> String {
    let d = p.parent().unwrap().file_name().unwrap().to_string_lossy();
    std::format!("{d}/{}", p.file_name().unwrap().to_string_lossy())
}

/// Invariant: Every document toml-test calls invalid TOML 1.0.0 is refused.
/// Regression: A key given twice, a table opened again or a form TOML 1.1 added was read.
/// Owner: domain
#[test]
fn every_invalid_case_of_toml_test_is_refused() {
    let list = files("invalid");
    assert!(list.len() > 200);
    let mut wrongly = Vec::new();
    for p in &list {
        // A document that is not UTF-8 is refused before the reader.
        let ok = fs::read(p)
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
            .is_some_and(|t| parse(&t).is_ok());
        if ok {
            wrongly.push(name(p));
        }
    }
    assert!(wrongly.is_empty(), "accepted: {wrongly:?}");
}

/// Invariant: Every document toml-test calls valid TOML 1.0.0 is read.
/// Regression: A rule across keys was made too strict, so a dotted key or an array of tables was refused.
/// Owner: domain
#[test]
fn every_valid_case_of_toml_test_is_accepted() {
    let list = files("valid");
    assert!(list.len() > 100);
    let mut wrongly = Vec::new();
    for p in &list {
        let text = String::from_utf8(fs::read(p).unwrap()).unwrap();
        if parse(&text).is_err() {
            wrongly.push(name(p));
        }
    }
    assert!(wrongly.is_empty(), "refused: {wrongly:?}");
}

/// Invariant: A key longer than 128 bytes is refused, and one of 128 is read.
/// Regression: The bound on a key was dropped, so a long header was compared again at every line below it.
/// Owner: domain
#[test]
fn a_key_part_over_128_bytes_is_refused() {
    let key = |n: usize| std::format!("{} = 1\n", "k".repeat(n));
    assert!(parse(&key(128)).is_ok());
    assert!(parse(&key(129)).is_err());
}

/// Invariant: A table of more than 64 keys is refused, whichever way its keys are written.
/// Regression: One of the ways a key enters a table lost its bound, so a crafted value took quadratic time to read.
/// Owner: domain
#[test]
fn a_table_of_more_than_64_keys_is_refused() {
    let lines = |n: usize, line: &dyn Fn(usize) -> String| (0..n).map(line).collect::<String>();
    let forms: [&dyn Fn(usize) -> String; 4] = [
        &|i| std::format!("k{i} = 1\n"),
        &|i| std::format!("k{i}.a = 1\n"),
        &|i| std::format!("[k{i}]\n"),
        &|i| std::format!("[k{i}.a]\n"),
    ];
    for form in forms {
        assert!(parse(&lines(64, form)).is_ok(), "{}", form(0));
        assert!(parse(&lines(65, form)).is_err(), "{}", form(0));
    }
}

/// Invariant: A value nested thousands deep is refused, and a few levels are read.
/// Regression: The parser ran without its depth guard, so a small crafted value exhausted the stack.
/// Owner: domain
#[test]
fn a_value_nested_too_deep_is_refused() {
    let nested = |n: usize| std::format!("v = {}{}\n", "[".repeat(n), "]".repeat(n));
    assert!(parse(&nested(8)).is_ok());
    assert!(parse(&nested(10_000)).is_err());
}
