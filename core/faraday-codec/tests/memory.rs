//! The memory a hostile message makes the decoders hold: a CBOR array or map costs what it holds
//! and not the count it declares, and an animated code that mixes many fragments is bounded. A
//! binary of its own, since it installs the counting allocator (`docs/spec/07-tests.md` §2.6).

use faraday_codec::cbor::Value;

#[global_allocator]
static ALLOC: faraday_alloc_count::Counting = faraday_alloc_count::Counting;

fn largest_allocation_of(bytes: &[u8]) -> (bool, usize) {
    faraday_alloc_count::reset_largest_allocation();
    let ok = Value::decode(bytes).is_ok();
    (ok, faraday_alloc_count::largest_allocation())
}

/// Invariant: A CBOR map that declares many pairs reserves little memory before it fails.
/// Regression: The decoder reserves room for a map's declared count before reading its pairs, so a few bytes ask for gigabytes (main e4f4f1589).
/// Owner: domain
#[test]
fn a_map_that_declares_many_pairs_reserves_little_before_it_fails() {
    // 30000 pairs declared and the bytes for them present, but the first
    // pair's value is not an item.
    let mut cbor = vec![0xb9, 0x75, 0x30, 0xf6, 0xff];
    cbor.resize(3 + 60_000, 0xf6);
    let (ok, largest) = largest_allocation_of(&cbor);
    assert!(!ok);
    assert!(largest <= 16 * 1024, "one allocation of {largest} bytes");
}

/// Invariant: A CBOR array that declares many items reserves little memory before it fails.
/// Regression: The decoder reserves room for an array's declared count before reading its items.
/// Owner: domain
#[test]
fn an_array_that_declares_many_items_reserves_little_before_it_fails() {
    let mut cbor = vec![0x99, 0x75, 0x30, 0xff];
    cbor.resize(3 + 30_000, 0xf6);
    let (ok, largest) = largest_allocation_of(&cbor);
    assert!(!ok);
    assert!(largest <= 16 * 1024, "one allocation of {largest} bytes");
}

/// Invariant: An animated code of 2048 mixed fragments with no plain part is held in bounded memory.
/// Regression: The fountain decoder keeps every mixed fragment's index set in full, so a hostile animated code holds hundreds of megabytes (main e4f4f1589).
/// Owner: domain
#[test]
fn an_animated_code_of_2048_fragments_whose_plain_parts_are_all_missing_is_held_in_bounded_memory()
{
    let message = vec![0x5a; 2048 * 16];
    let mut encoder = faraday_codec::ur::Encoder::bytes(&message, 16).unwrap();
    let mut decoder = faraday_codec::ur::Decoder::new();
    let baseline = faraday_alloc_count::live_bytes();
    let mut peak = 0;
    for _ in 0..(4 * 2048 + 200) {
        let part = encoder.next_part();
        if encoder.emitted() <= encoder.fragment_count() {
            continue;
        }
        let ended = decoder.receive(part.as_str());
        peak = peak.max(faraday_alloc_count::live_bytes() - baseline);
        if matches!(ended, Ok(true) | Err(_)) {
            break;
        }
    }
    // The 4n+64 held parts of 256 bytes of index and 16 of data each,
    // with the maps around them, are a few megabytes; the encoder's own
    // fragments are in the baseline.
    assert!(peak < 16 << 20, "the decoder held {peak} bytes");
}
