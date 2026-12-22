//! The mutation sweep: every seed as it is, cut at every length, with each bit flipped and with
//! each size a field could hold written over each place. A case fails when the parser panics or
//! does not return.

use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{RecvTimeoutError, sync_channel};
use std::time::Duration;

/// The variable that sets how much of a sweep runs: one case in this many, `1` for every case.
pub const DIVISOR_VAR: &str = "FARADAY_HOSTILE_DIVISOR";

/// The divisor when the variable is unset or empty: the fraction every push runs.
pub const DEFAULT_DIVISOR: u64 = 16;

/// How long one case may take before it counts as a hang.
pub const CASE_LIMIT: Duration = Duration::from_secs(10);

/// A case a parser did not survive: the seed it was made from, by its place in the list, and what
/// was done to it. A sweep is the same every run, so the two make the input again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The parser panicked.
    Panicked {
        /// The seed's place in the list, from 0.
        seed: usize,
        /// What was done to the seed.
        case: String,
    },
    /// The parser did not return within the limit.
    Hung {
        /// The seed's place in the list, from 0.
        seed: usize,
        /// What was done to the seed.
        case: String,
    },
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (what, seed, case) = match self {
            Failure::Panicked { seed, case } => ("panicked", seed, case),
            Failure::Hung { seed, case } => ("did not return", seed, case),
        };
        write!(f, "the parser {what} on seed {seed}, {case}")
    }
}

/// The sizes written over a seed, for each width of a field: nothing, one, everything, the top bit
/// alone, the input's own length and one more than it.
const SIZES: usize = 6;

/// The ways a size is written: one byte, then 2, 4 and 8 bytes in each byte order.
const FIELDS: [(usize, bool); 7] = [
    (1, false),
    (2, false),
    (2, true),
    (4, false),
    (4, true),
    (8, false),
    (8, true),
];

/// One case of a seed.
#[derive(Clone, Copy)]
enum Case {
    Whole,
    Cut(usize),
    Flip(usize, u32),
    Size {
        at: usize,
        width: usize,
        big: bool,
        size: usize,
    },
}

/// How many case numbers a seed of `len` bytes has. A size that would run past the end has a number
/// and no case.
fn cases(len: usize) -> u64 {
    (1 + len + len * 8 + len * FIELDS.len() * SIZES) as u64
}

/// The case of number `k`.
fn case(len: usize, k: u64) -> Case {
    let mut k = k as usize;
    if k == 0 {
        return Case::Whole;
    }
    k -= 1;
    if k < len {
        return Case::Cut(k);
    }
    k -= len;
    if k < len * 8 {
        return Case::Flip(k / 8, (k % 8) as u32);
    }
    k -= len * 8;
    let form = k % (FIELDS.len() * SIZES);
    let (width, big) = FIELDS[form / SIZES];
    Case::Size {
        at: k / (FIELDS.len() * SIZES),
        width,
        big,
        size: form % SIZES,
    }
}

/// The case's input, or `None` where a size would run past the seed's end.
fn input(seed: &[u8], k: u64) -> Option<Vec<u8>> {
    let mut out = seed.to_vec();
    match case(seed.len(), k) {
        Case::Whole => {}
        Case::Cut(n) => out.truncate(n),
        Case::Flip(at, bit) => out[at] ^= 1 << bit,
        Case::Size {
            at,
            width,
            big,
            size,
        } => {
            let field = out.get_mut(at..at + width)?;
            let len = seed.len() as u64;
            let value = [0, 1, u64::MAX, 1 << (width * 8 - 1), len, len + 1][size];
            if big {
                field.copy_from_slice(&value.to_be_bytes()[8 - width..]);
            } else {
                field.copy_from_slice(&value.to_le_bytes()[..width]);
            }
        }
    }
    Some(out)
}

/// What case `k` does to a seed of `len` bytes, in words.
fn describe(len: usize, k: u64) -> String {
    match case(len, k) {
        Case::Whole => "as it is".into(),
        Case::Cut(n) => format!("cut to {n} bytes"),
        Case::Flip(at, bit) => format!("bit {bit} of byte {at} flipped"),
        Case::Size {
            at,
            width,
            big,
            size,
        } => {
            let value = [
                "0",
                "1",
                "all ones",
                "the top bit",
                "the length",
                "the length and one",
            ][size];
            let order = if width == 1 {
                ""
            } else if big {
                " big-endian"
            } else {
                " little-endian"
            };
            format!("{value} written over {width} bytes{order} at byte {at}")
        }
    }
}

/// Whether case `k` is in the fraction `divisor` names. The seed as it is always is. The choice is
/// a hash of the number (SplitMix64), so that a fraction is spread over every kind of case and
/// every byte, and is the same on every machine.
fn picked(k: u64, divisor: u64) -> bool {
    let mut z = k.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    k == 0 || (z ^ (z >> 31)).is_multiple_of(divisor)
}

/// The divisor `value` of the budget variable names.
fn divisor_of(value: Option<&str>) -> Result<u64, String> {
    match value {
        None | Some("") => Ok(DEFAULT_DIVISOR),
        Some(v) => v.parse().ok().filter(|&n| n > 0).ok_or_else(|| {
            format!("{DIVISOR_VAR} is `{v}`: it takes a whole number of at least 1, or nothing")
        }),
    }
}

/// What the thread that runs the cases says.
enum Step {
    Start(usize, u64),
    Panicked,
    Done,
}

/// Runs `read` over one case in `divisor` of every seed, each given at most `limit`, and returns how
/// many ran, or the first that failed. A case that hangs leaves its thread running until the test's
/// process ends.
pub fn run_sweep<F>(seeds: &[&[u8]], divisor: u64, limit: Duration, read: F) -> Result<u64, Failure>
where
    F: Fn(&[u8]) + Send + 'static,
{
    let lens: Vec<usize> = seeds.iter().map(|s| s.len()).collect();
    let owned: Vec<Vec<u8>> = seeds.iter().map(|s| s.to_vec()).collect();
    let (tx, rx) = sync_channel(1024);
    std::thread::spawn(move || {
        for (s, seed) in owned.iter().enumerate() {
            for k in (0..cases(seed.len())).filter(|&k| picked(k, divisor)) {
                let Some(bytes) = input(seed, k) else {
                    continue;
                };
                if tx.send(Step::Start(s, k)).is_err() {
                    return;
                }
                if catch_unwind(AssertUnwindSafe(|| read(&bytes))).is_err() {
                    let _ = tx.send(Step::Panicked);
                    return;
                }
            }
        }
        let _ = tx.send(Step::Done);
    });
    let (mut seed, mut k, mut ran) = (0, 0, 0);
    loop {
        let hung = match rx.recv_timeout(limit) {
            Ok(Step::Start(s, n)) => {
                (seed, k, ran) = (s, n, ran + 1);
                continue;
            }
            Ok(Step::Done) => return Ok(ran),
            Ok(Step::Panicked) | Err(RecvTimeoutError::Disconnected) => false,
            Err(RecvTimeoutError::Timeout) => true,
        };
        let case = describe(lens.get(seed).copied().unwrap_or(0), k);
        return Err(if hung {
            Failure::Hung { seed, case }
        } else {
            Failure::Panicked { seed, case }
        });
    }
}

/// The sweep of one parser, named by its fuzz target (`lint-fuzz-parsers` reads the name): `read`
/// gives the parser the bytes and drops what it answers. Every push runs a fraction of the cases;
/// `FARADAY_HOSTILE_DIVISOR=1` runs them all, as the run before a release does. The test that
/// calls it has a name that starts `hostile_`.
///
/// # Panics
///
/// When there is no seed, when the variable is not a whole number of at least 1, and when a case
/// panics or does not return within `CASE_LIMIT`.
pub fn sweep<F>(target: &str, seeds: &[&[u8]], read: F)
where
    F: Fn(&[u8]) + Send + 'static,
{
    assert!(!seeds.is_empty(), "the sweep of `{target}` has no seed");
    let value = std::env::var_os(DIVISOR_VAR).map(|v| v.to_string_lossy().into_owned());
    let divisor = divisor_of(value.as_deref()).unwrap_or_else(|why| panic!("{why}"));
    if let Err(failure) = run_sweep(seeds, divisor, CASE_LIMIT, read) {
        panic!("the sweep of `{target}`: {failure}");
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    const SEED: &[u8] = &[0x10, 0x20, 0x30, 0x40];

    /// Every input the sweep of `SEED` hands its parser at `divisor`.
    fn handed(divisor: u64) -> Vec<Vec<u8>> {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&seen);
        let ran = run_sweep(&[SEED], divisor, CASE_LIMIT, move |b| {
            kept.lock().unwrap().push(b.to_vec())
        });
        let seen = seen.lock().unwrap().clone();
        assert_eq!(ran, Ok(seen.len() as u64));
        seen
    }

    /// Invariant: A hostile-input sweep hands its parser the seed, the seed cut short, with a bit flipped and with a size field corrupted.
    /// Regression: The case numbers of one kind run into the next, so a whole kind of damage is never tried.
    /// Owner: domain
    #[test]
    fn each_kind_of_damage_reaches_the_parser() {
        let seen = handed(1);
        for want in [
            SEED,
            &[],
            &[0x10, 0x20, 0x30],
            &[0x10, 0x20, 0x30, 0xc0],
            &[0xff, 0xff, 0x30, 0x40],
            &[0x10, 0x20, 0x00, 0x05],
        ] {
            assert!(seen.iter().any(|got| got == want), "never handed {want:?}");
        }
    }

    /// Invariant: A sweep on a fraction of its budget runs that fraction of its cases, the seed as it is among them.
    /// Regression: The divisor is ignored, so every push pays for the full count, or it drops every case but the first.
    /// Owner: domain
    #[test]
    fn a_divisor_runs_a_fraction() {
        let (full, part) = (handed(1), handed(8));
        assert!(
            part.len() > 1 && part.len() * 4 < full.len(),
            "{} of {}",
            part.len(),
            full.len()
        );
        assert_eq!(part[0], SEED);
    }

    /// Invariant: A sweep fails on the case its parser panics on, and names the seed and what was done to it.
    /// Regression: The panic is caught and the sweep passes, or the failure names another case.
    /// Owner: domain
    #[test]
    fn a_panic_fails_the_sweep_at_its_case() {
        let out = run_sweep(&[SEED, SEED], 1, CASE_LIMIT, |b| {
            assert!(b.len() != 2, "boom")
        });
        assert_eq!(
            out,
            Err(Failure::Panicked {
                seed: 0,
                case: "cut to 2 bytes".into()
            })
        );
    }

    /// Invariant: A sweep fails on a case its parser does not return from.
    /// Regression: The sweep waits for the parser, so a loop on a damaged file hangs the run instead of naming the input.
    /// Owner: domain
    #[test]
    fn a_hang_fails_the_sweep_at_its_case() {
        // Over 0.1 s by design: the limit is what is tested.
        let out = run_sweep(&[SEED], 1, Duration::from_millis(500), |b| {
            if b.len() == 1 {
                std::thread::sleep(Duration::from_secs(600));
            }
        });
        assert_eq!(
            out,
            Err(Failure::Hung {
                seed: 0,
                case: "cut to 1 bytes".into()
            })
        );
    }

    /// Invariant: The sweep's budget variable takes a whole number of at least 1 or nothing, and anything else fails naming the variable.
    /// Regression: A mistyped value falls back to the default, so the run before a release tries a fraction and records it as the full count.
    /// Owner: domain
    #[test]
    fn a_bad_divisor_is_refused_by_name() {
        assert_eq!(divisor_of(None), Ok(DEFAULT_DIVISOR));
        assert_eq!(divisor_of(Some("")), Ok(DEFAULT_DIVISOR));
        assert_eq!(divisor_of(Some("1")), Ok(1));
        for bad in ["0", "all", "-1"] {
            assert!(
                divisor_of(Some(bad)).unwrap_err().contains(DIVISOR_VAR),
                "{bad}"
            );
        }
    }
}
