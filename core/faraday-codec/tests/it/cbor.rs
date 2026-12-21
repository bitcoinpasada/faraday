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
