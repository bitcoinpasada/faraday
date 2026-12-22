//! What a wallet holds, as Bitcoin Core lists it.

use super::{WALLETS, core, read_records, records};

/// Invariant: Every wallet Bitcoin Core made is read whole, and holds the descriptors Core's own `listdescriptors` gives, with their origins and account keys, times, ranges, next indexes and which are the active receive and change ones.
/// Regression: A hardened step, an origin or a cached account key is normalised another way than Core does, or a hash in the script takes a key's place, so the wallet taken is not the one Core has.
/// Owner: domain
#[test]
fn a_wallet_holds_what_core_lists() {
    for (name, _) in WALLETS {
        let wallet = read_records(&records(name)).expect(name);
        assert!(wallet.is_whole(), "{name}: {:?}", wallet.failures);
        let answer = core(name);
        let said = answer["listdescriptors_public"]["descriptors"]
            .as_array()
            .expect("Core's list");
        // A `combo()` is kept apart, and never taken.
        let (combos, said): (Vec<_>, Vec<_>) = said
            .iter()
            .partition(|d| d["desc"].as_str().is_some_and(|d| d.starts_with("combo(")));
        assert_eq!(wallet.kept.len(), combos.len(), "{name}");
        for combo in combos {
            let text = combo["desc"].as_str().expect("text");
            assert!(wallet.kept.iter().any(|k| k.text == text), "{name}: {text}");
        }
        assert_eq!(wallet.descriptors.len(), said.len(), "{name}");
        for d in said {
            let text = d["desc"].as_str().expect("text");
            let held = wallet.descriptors.iter().find(|h| h.listed == text);
            let held = held.unwrap_or_else(|| panic!("{name}: {text}"));
            let number = |v: &serde_json::Value| v.as_i64().and_then(|n| i32::try_from(n).ok());
            assert_eq!(Some(held.creation_time), d["timestamp"].as_u64(), "{text}");
            assert_eq!(
                held.range,
                number(&d["range"][0]).zip(number(&d["range"][1])),
                "{text}"
            );
            if held.range.is_some() {
                assert_eq!(Some(held.next_index), number(&d["next"]), "{text}");
            }
            let active = wallet.active.iter().find(|a| a.id == held.id);
            assert_eq!(active.is_some(), d["active"] == true, "{text}");
            if let Some(active) = active {
                assert_eq!(Some(active.internal), d["internal"].as_bool(), "{text}");
            }
        }
    }
}
