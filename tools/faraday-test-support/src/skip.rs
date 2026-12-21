//! The one way a test is skipped: with a reason, which the run lists at its end.

use std::ffi::OsStr;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

/// The variable naming the file skips are written to; `tools/skips.py` sets it and prints the file
/// when the run ends.
pub const SKIPS_FILE_VAR: &str = "FARADAY_SKIPS_FILE";

/// Skips the calling test, which lacks `thing` (`JUDGES`, `VIVID`), for `reason`: the test returns
/// right after. `FARADAY_<thing>_REQUIRED` set to `1` makes it a failure instead; unset or empty
/// skips.
///
/// # Panics
///
/// When the variable is `1`, when it is anything but `1` or empty, and when the file of skips
/// cannot be written.
pub fn skip(thing: &str, reason: &str) {
    let var = format!("FARADAY_{thing}_REQUIRED");
    if let Err(why) = verdict(&var, std::env::var_os(&var).as_deref(), reason) {
        panic!("{why}");
    }
    let crate_name = std::env::var("CARGO_PKG_NAME").unwrap_or_default();
    let test = std::thread::current()
        .name()
        .unwrap_or("a test")
        .to_string();
    let line = format!("{crate_name} {test}: {reason}");
    eprintln!("skipped: {line}");
    if let Some(file) = std::env::var_os(SKIPS_FILE_VAR) {
        record(Path::new(&file), &line)
            .unwrap_or_else(|e| panic!("{SKIPS_FILE_VAR} cannot be written: {e}"));
    }
}

/// Whether the value of `var` lets the test be skipped.
fn verdict(var: &str, value: Option<&OsStr>, reason: &str) -> Result<(), String> {
    match value {
        None => Ok(()),
        Some(v) if v.is_empty() => Ok(()),
        Some(v) if v == "1" => Err(format!("{var} is 1, so the test is not skipped: {reason}")),
        Some(v) => Err(format!(
            "{var} is `{}`: the value it accepts is 1 (unset or empty skips)",
            v.to_string_lossy()
        )),
    }
}

/// Adds a line to the file of skips. One write of an appending handle, so that tests running side by
/// side do not cut each other's lines.
fn record(file: &Path, line: &str) -> std::io::Result<()> {
    let mut out = OpenOptions::new().create(true).append(true).open(file)?;
    out.write_all(format!("{line}\n").as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: A skip is a failure where its REQUIRED variable is 1, a skip where it is unset or empty, and a failure naming the variable and the accepted value otherwise.
    /// Regression: Any value counts as required, or `true` or `0` quietly skips, so a run meant to require a judge passes without it.
    /// Owner: domain
    #[test]
    fn only_1_requires_and_only_nothing_skips() {
        let var = "A_VARIABLE";
        let of = |v: Option<&str>| verdict(var, v.map(OsStr::new), "no tool");
        assert_eq!(of(None), Ok(()));
        assert_eq!(of(Some("")), Ok(()));
        assert!(of(Some("1")).unwrap_err().contains("no tool"));
        for bad in ["0", "true", "yes"] {
            let why = of(Some(bad)).unwrap_err();
            assert!(why.contains(var) && why.contains("accepts is 1"), "{why}");
        }
    }

    /// Invariant: Every skip of a run is kept, one line each, for the run to list at its end.
    /// Regression: Each skip overwrites the file, so only the last test skipped is listed.
    /// Owner: domain
    #[test]
    fn each_skip_adds_a_line() {
        let file = std::env::temp_dir().join(format!("faraday-skips-{}", std::process::id()));
        let _ = std::fs::remove_file(&file);
        record(&file, "one: no tool").unwrap();
        record(&file, "two: no tool").unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "one: no tool\ntwo: no tool\n"
        );
        std::fs::remove_file(&file).unwrap();
    }
}
