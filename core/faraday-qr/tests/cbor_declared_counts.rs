//! A CBOR message that declares a long array or map costs what it
//! holds, not what it says: nothing much is reserved for a count before
//! its items are read, and one message builds a bounded number of items.
//! An animated code that mixes many fragments is held in bounded memory.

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

/// Invariant: A CBOR array of more items than one message may hold is refused.
/// Regression: The bound on items counts only nested arrays, so one flat array builds as many items as it declares.
/// Owner: domain
#[test]
fn an_array_of_more_items_than_one_message_may_hold_is_refused() {
    let mut cbor = vec![0x99, 0xff, 0xff];
    cbor.resize(3 + 65_535, 0xf6);
    assert!(Value::decode(&cbor).is_err());
}

/// Invariant: Nested CBOR arrays that each hold a few items but too many together are refused.
/// Regression: The item bound is applied to each array alone, so nesting builds an unbounded number of items.
/// Owner: domain
#[test]
fn nested_arrays_that_are_each_small_but_hold_too_many_items_together_are_refused() {
    // 255 arrays of 255 nulls: 65,281 items, every array far below the
    // limit of one message.
    let mut cbor = vec![0x98, 0xff];
    for _ in 0..255 {
        cbor.extend_from_slice(&[0x98, 0xff]);
        cbor.resize(cbor.len() + 255, 0xf6);
    }
    assert!(Value::decode(&cbor).is_err());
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

/// Invariant: An honest CBOR array of hundreds of items decodes.
/// Regression: The item bound is set below what a real message, such as an account list, holds.
/// Owner: domain
#[test]
fn an_honest_array_of_hundreds_of_items_decodes() {
    let mut cbor = vec![0x99, 0x01, 0x00];
    cbor.resize(3 + 256, 0x01);
    assert!(Value::decode(&cbor).is_ok());
}

/// Invariant: A CBOR map with a repeated key, or nested past the depth limit, is refused.
/// Regression: The map reader takes the last of two equal keys, or nesting is followed by recursion without a limit.
/// Owner: domain
#[test]
fn a_map_keeps_its_keys_unique_and_its_depth_limit() {
    assert!(Value::decode(&[0xa2, 0x01, 0x02, 0x01, 0x03]).is_err());
    let mut deep = vec![0x81; 17];
    deep.push(0xf6);
    assert!(Value::decode(&deep).is_err());
    let mut ok = vec![0x81; 16];
    ok.push(0xf6);
    assert!(Value::decode(&ok).is_ok());
}
