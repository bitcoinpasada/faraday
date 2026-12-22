//! The CBOR reader the UR types are read with (`faraday_codec::cbor`).

use faraday_codec::cbor::Value;

/// Nested arrays `depth` deep around a zero.
fn nested(depth: usize) -> Vec<u8> {
    let mut cbor = vec![0x81; depth];
    cbor.push(0x00);
    cbor
}

/// Invariant: A CBOR message is one item with nothing after it, a map holds each key once, and nesting stops at its bound.
/// Regression: Trailing bytes are left unread, a repeated key's second value is taken, or nesting recurses as deep as the message says.
/// Owner: domain
#[test]
fn a_message_is_one_item_with_each_key_once_and_bounded_nesting() {
    assert!(Value::decode(&[0xa2, 0x01, 0x02, 0x02, 0x03]).is_ok());
    assert!(Value::decode(&[0xa2, 0x01, 0x02, 0x01, 0x03]).is_err());
    assert!(Value::decode(&[0x01, 0x02]).is_err());
    assert!(Value::decode(&nested(16)).is_ok());
    assert!(Value::decode(&nested(17)).is_err());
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
