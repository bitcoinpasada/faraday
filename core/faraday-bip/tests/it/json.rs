//! `faraday_bip::json` against RFC 8259's own examples, and the limits and
//! repeats it refuses itself. The grammar is serde_json's, and the wallet
//! files other wallets write are read by their readers' tests.

use faraday_bip::json::{self, Error, MAX_DEPTH, Value};

/// RFC 8259 §13, the first example.
const RFC_OBJECT: &str = r#"{
  "Image": {
    "Width":  800,
    "Height": 600,
    "Title":  "View from 15th Floor",
    "Thumbnail": {
      "Url":    "http://www.example.com/image/481989943",
      "Height": 125,
      "Width":  100
    },
    "Animated" : false,
    "IDs": [116, 943, 234, 38793]
  }
}"#;

/// RFC 8259 §13, the second example.
const RFC_ARRAY: &str = r#"[
  {
    "precision": "zip",
    "Latitude":  37.7668,
    "Longitude": -122.3959,
    "Address":   "",
    "City":      "SAN FRANCISCO",
    "State":     "CA",
    "Zip":       "94107",
    "Country":   "US"
  },
  {
    "precision": "zip",
    "Latitude":  37.371991,
    "Longitude": -122.026020,
    "Address":   "",
    "City":      "SUNNYVALE",
    "State":     "CA",
    "Zip":       "94085",
    "Country":   "US"
  }
]"#;

/// Invariant: RFC 8259's two examples read as the objects, arrays, numbers, strings and booleans they write.
/// Regression: The JSON reader misreads a nested object, an array or a number, so a wallet file's fields are read wrong.
/// Owner: domain
#[test]
fn the_rfcs_examples_read_as_the_values_they_write() {
    let v = json::parse(RFC_OBJECT).unwrap();
    let image = v.get("Image").unwrap();
    assert_eq!(image.get("Width").and_then(Value::as_u64), Some(800));
    assert_eq!(
        image.get("Title").and_then(Value::as_str),
        Some("View from 15th Floor")
    );
    assert_eq!(image.get("Animated"), Some(&Value::Bool(false)));
    let ids: Vec<u64> = image
        .get("IDs")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .filter_map(Value::as_u64)
        .collect();
    assert_eq!(ids, [116, 943, 234, 38793]);
    // The first "Height" in the order written is the image's own.
    assert_eq!(v.find("Height").and_then(Value::as_u64), Some(600));

    let v = json::parse(RFC_ARRAY).unwrap();
    assert_eq!(v.strings_named("City"), ["SAN FRANCISCO", "SUNNYVALE"]);
    let first = &v.as_array().unwrap()[0];
    assert_eq!(
        first.get("Longitude"),
        Some(&Value::Number(faraday_text::Text::of("-122.3959")))
    );
    assert_eq!(first.get("Latitude").and_then(Value::as_u64), None);
}

/// Invariant: A large JSON number reads as one value whether it is written with an exponent or in full.
/// Regression: A number is read through a float, so `5e111` reads one step from its value (main 6d64494fe)
/// Owner: domain
#[test]
fn a_large_number_reads_the_same_written_either_way() {
    let digits = format!("5{}", "0".repeat(111));
    assert_eq!(
        json::parse("5e111"),
        Ok(Value::Number(faraday_text::Text::of(&digits)))
    );
    assert_eq!(
        json::parse(&digits),
        Ok(Value::Number(faraday_text::Text::of(&digits)))
    );
}

/// Invariant: An object nested past the depth limit is refused, as an array is.
/// Regression: The depth is counted for arrays alone, so a file of nested objects runs the reader past its limit.
/// Owner: domain
#[test]
fn an_object_nested_past_the_depth_limit_is_refused() {
    let deep_object = format!(
        "{}1{}",
        r#"{"a":"#.repeat(MAX_DEPTH + 1),
        "}".repeat(MAX_DEPTH + 1)
    );
    assert_eq!(json::parse(&deep_object), Err(Error::TooDeep));
}

/// Invariant: A string the JSON writer quotes reads back as itself, whatever characters it escapes.
/// Regression: The writer leaves a quote, a backslash or a control character unescaped, so a file Faraday writes (Core's import file, a Caravan export) is not JSON.
/// Owner: domain
#[test]
fn a_string_the_writer_quotes_reads_back_as_itself() {
    let s = "a\"b\\c/d\u{8}\u{c}\n\r\t\u{1}\u{1f}é😀";
    assert_eq!(
        json::parse(&json::quote(s)),
        Ok(Value::String(faraday_text::Text::of(s)))
    );
}

/// Invariant: A JSON text that names a key twice in one object, next to each other or far apart, nests past the depth limit or runs past the size limit is refused, and one key in two objects is not.
/// Regression: A limit is checked one step late, or keys are compared across objects, so a crafted file is read or a good one refused.
/// Owner: domain
#[test]
fn a_key_named_twice_too_deep_or_too_long_is_refused() {
    assert_eq!(json::parse(r#"{"a":1,"a":2}"#), Err(Error::DuplicateKey));
    assert_eq!(
        json::parse(r#"{"a":1,"b":2,"a":3}"#),
        Err(Error::DuplicateKey)
    );
    assert!(json::parse(r#"{"a":{"b":1},"b":{"b":2}}"#).is_ok());
    let deep = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
    assert!(json::parse(&deep(MAX_DEPTH)).is_ok());
    assert_eq!(json::parse(&deep(MAX_DEPTH + 1)), Err(Error::TooDeep));
    let long = format!("\"{}\"", "a".repeat(json::MAX_SIZE));
    assert_eq!(json::parse(&long), Err(Error::TooLarge));
    assert!(json::parse("\u{feff} {} \n").is_ok());
}
