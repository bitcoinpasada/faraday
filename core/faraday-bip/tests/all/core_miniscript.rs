//! Bitcoin Core's miniscript unit tests (`tools/vectors/miniscript/`),
//! read through `WalletPolicy::parse_any`, the reader a wallet or descriptor import goes through.
//! Core's keys are bare public keys, which a wallet takes no key as (its keys are extended keys
//! with an origin): so a miniscript that is sane is read as a miniscript and then refused for
//! its keys (`Error::Key`, or `Error::Placeholder` when it names none), and one that is not is refused as a template (`Error::Template`).

use faraday_bip::policy::{Error, WalletPolicy};
use faraday_crypto::work::Compute;
use serde_json::Value;

const VECTORS: &str = include_str!("../../../../tools/vectors/miniscript/core-miniscript.json");

/// BIP-341's unspendable internal key, which carries a leaf as the
/// only way to spend.
const NUMS: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

/// Core's sane miniscripts that `miniscript` (the outside library
/// Faraday reads them with) refuses, so Faraday does: one with no
/// satisfaction at all, and a `d:` used as a unit under Tapscript, which
/// Core types `u` there and `miniscript` does not. Each is asserted
/// still refused, so one that becomes readable is noticed.
const NOT_READ: [(&str, &str); 2] = [
    ("wsh", "or_b(0,a:0)"),
    (
        "tap",
        "thresh(2,dv:older(42),s:pk(025cbdf0646e5db4eaa398f365f2ea7a0e3d419b7e0330e39ce92bddedcac4f9bc),s:pk(03d30199d74fb5a22d47b6e054e2f378cedacffcb89904a61d75d0dbd407143e65))",
    ),
];

/// The keys a miniscript names, as a Tapscript leaf holds them (x-only).
fn keys(text: &str, tap: bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('(') {
        let name_start = rest[..open]
            .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .map_or(0, |i| i + 1);
        let name = &rest[name_start..open];
        let close = rest[open..].find(')').map_or(rest.len(), |i| open + i);
        let args = &rest[open + 1..close];
        match name {
            "pk_k" | "pk_h" | "pkh" | "pk" => out.push(args.to_string()),
            "multi" | "multi_a" => out.extend(args.split(',').skip(1).map(str::to_string)),
            _ => {}
        }
        rest = &rest[open + 1..];
    }
    // `pk(` also matches inside `pk_k(`: the walk above names each
    // opening bracket once, so a key is listed once.
    out.retain(|k| k.len() == 66 && k.bytes().all(|b| b.is_ascii_hexdigit()));
    if tap {
        out.iter().map(|k| k[2..].to_string()).collect()
    } else {
        out
    }
}

/// With each 33-byte key in its x-only form, as Tapscript writes it.
fn x_only(text: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    let bytes = text.as_bytes();
    while at < text.len() {
        let key = text[at..].len() >= 66
            && text[at..at + 66].bytes().all(|b| b.is_ascii_hexdigit())
            && (text[at..].starts_with("02") || text[at..].starts_with("03"))
            && (at == 0 || !bytes[at - 1].is_ascii_alphanumeric())
            && text[at + 66..]
                .bytes()
                .next()
                .is_none_or(|b| !b.is_ascii_alphanumeric());
        if key {
            out.push_str(&text[at + 2..at + 66]);
            at += 66;
        } else {
            out.push(text[at..].chars().next().unwrap());
            at += text[at..].chars().next().unwrap().len_utf8();
        }
    }
    out
}

/// What the wallet reader says of `ms` under `ctx`, the error it refuses with.
fn refusal(ms: &str, tap: bool) -> Error {
    let c = Compute::unchecked();
    let text = if tap {
        format!("tr({NUMS},{})", x_only(ms))
    } else {
        format!("wsh({ms})")
    };
    match WalletPolicy::parse_any(&c, &text) {
        Ok(_) => panic!("{text}: a wallet of bare keys is read"),
        Err(e) => e,
    }
}

/// Invariant: A miniscript Bitcoin Core calls valid and sane under a context passes the wallet reader's miniscript rules (and is refused only for its bare keys), and one Core calls invalid or not sane is refused as a template.
/// Regression: A rule of the wallet reader's miniscript check (types, sanity, timelock mixing, repeated keys) loosened or tightened away from Core's, a valid wallet refused or an unspendable one accepted.
/// Owner: domain
#[test]
fn the_wallet_reader_tells_cores_valid_miniscripts_from_its_invalid_ones() {
    let data: Value = serde_json::from_str(VECTORS).expect("the vector file");
    let flag = |name: &str| data["flags"][name].as_u64().expect("a flag");
    let (valid, nonmal, needsig, mix, wsh_invalid, tap_invalid) = (
        flag("TESTMODE_VALID"),
        flag("TESTMODE_NONMAL"),
        flag("TESTMODE_NEEDSIG"),
        flag("TESTMODE_TIMELOCKMIX"),
        flag("TESTMODE_P2WSH_INVALID"),
        flag("TESTMODE_TAPSCRIPT_INVALID"),
    );
    let cases = data["cases"].as_array().expect("cases");
    assert!(!cases.is_empty());
    let (mut read, mut refused, mut not_read) = (0, 0, 0);
    for case in cases {
        let ms = case["ms"].as_str().expect("a miniscript");
        let mode = case["mode"].as_u64().expect("a mode");
        for (ctx, tap) in [("wsh", false), ("tap", true)] {
            let ok = mode & valid != 0 && mode & if tap { tap_invalid } else { wsh_invalid } == 0;
            let names = keys(ms, tap);
            let mut distinct = names.clone();
            distinct.sort();
            distinct.dedup();
            let ops = case["ops"].as_u64();
            let stack = case["stack"].as_u64();
            let sane = ok
                && mode & nonmal != 0
                && mode & needsig != 0
                && mode & mix == 0
                && distinct.len() == names.len()
                && !(!tap && ops.is_some_and(|n| n > 201))
                && !(!tap && stack.is_some_and(|n| n > 100));
            let got = refusal(ms, tap);
            let line = case["line"].as_u64().unwrap_or(0);
            if NOT_READ.contains(&(ctx, ms)) {
                assert!(
                    sane && got == Error::Template,
                    "{ctx} {ms} (line {line}) was refused by name and is now read or not sane"
                );
                not_read += 1;
                continue;
            }
            if !sane {
                assert_eq!(
                    got,
                    Error::Template,
                    "{ctx} {ms} (line {line}): Core refuses it"
                );
                refused += 1;
                continue;
            }
            // A sane one is refused for its bare keys, or, naming none, for being no wallet.
            let why = if names.is_empty() {
                Error::Placeholder
            } else {
                Error::Key
            };
            assert_eq!(got, why, "{ctx} {ms} (line {line}): Core reads it");
            read += 1;
        }
    }
    assert_eq!(read + refused + not_read, cases.len() * 2);
    assert!(read > 0 && refused > 0 && not_read == NOT_READ.len());
}
