//! Units: one amount in every unit (`main`'s `UNITS`, `units_sats`, `units_takes`).

use crate::state::MAX_SATS;

/// Satoshi in one of each unit, in the order the unit row lists them.
pub(crate) const UNITS: [(&str, u64); 4] = [
    ("sat", 1),
    ("BTC", 100_000_000),
    ("mBTC", 100_000),
    ("bits", 100),
];

/// The places after the point an amount in unit `unit` is typed to: none for sat, 8 for BTC, 5
/// for mBTC, 2 for bits, so that the last place is one satoshi.
pub(crate) fn places(unit: u8) -> usize {
    UNITS
        .get(usize::from(unit))
        .map_or(0, |(_, f)| f.ilog10() as usize)
}

/// The satoshi an amount typed in unit `unit` is, up to every satoshi there will be: the whole
/// part and up to [`places`] after the point; nothing typed, or only a point, is 0.
pub(crate) fn sats(typed: &str, unit: u8) -> u64 {
    let factor = UNITS.get(usize::from(unit)).map_or(1, |(_, f)| *f);
    let (whole, frac) = typed.split_once('.').unwrap_or((typed, ""));
    // Digits too many for a u64 are more than every satoshi there will be, never nothing.
    let whole: u64 = if whole.is_empty() {
        0
    } else {
        whole.parse().unwrap_or(u64::MAX)
    };
    let mut part: u64 = 0;
    for k in 0..places(unit) {
        let d = frac
            .as_bytes()
            .get(k)
            .filter(|b| b.is_ascii_digit())
            .map_or(0, |b| u64::from(b - b'0'));
        part = part * 10 + d;
    }
    whole
        .saturating_mul(factor)
        .saturating_add(part)
        .min(MAX_SATS)
}

/// Whether the whole text is an amount the field takes: digits, and one point in a unit with
/// places after it, no more places than reach one satoshi.
pub(crate) fn valid(typed: &str, unit: u8) -> bool {
    match typed.split_once('.') {
        Some((whole, frac)) => {
            places(unit) > 0
                && whole.bytes().all(|b| b.is_ascii_digit())
                && frac.bytes().all(|b| b.is_ascii_digit())
                && frac.len() <= places(unit)
        }
        None => typed.bytes().all(|b| b.is_ascii_digit()),
    }
}

/// The text with the places the unit does not have dropped (a unit change).
pub(crate) fn cut(typed: &str, unit: u8) -> &str {
    match typed.find('.') {
        Some(at) => {
            let p = places(unit);
            &typed[..if p == 0 {
                at
            } else {
                (at + 1 + p).min(typed.len())
            }]
        }
        None => typed,
    }
}

/// The four spellings of `sats`, in the order the unit row lists them.
pub(crate) fn spelled(sats: u64) -> [String; 4] {
    [
        thousands(sats),
        format!("{}.{:08}", sats / 100_000_000, sats % 100_000_000),
        format!("{}.{:05}", sats / 100_000, sats % 100_000),
        format!("{}.{:02}", sats / 100, sats % 100),
    ]
}

/// `1234567` as `1,234,567`.
pub(crate) fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}
