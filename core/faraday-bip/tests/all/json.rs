//! `faraday_bip::json` against RFC 8259's own examples and the cases its
//! grammar refuses, and over the wallet files other wallets write
//! (`tools/vectors/interop/`).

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

/// Invariant: A JSON number reads as the decimal text of its value, and only a whole number that is not negative reads as an integer.
/// Regression: A number's text is kept as written, so `1e3` and `1000` read as two values.
/// Owner: domain
#[test]
fn a_number_reads_as_the_decimal_text_of_its_value() {
    let v = json::parse(r#"[1e3,-0.5,12,-7,1.0]"#).unwrap();
    let texts: Vec<_> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|n| match n {
            Value::Number(t) => t.as_ref(),
            _ => "",
        })
        .collect();
    assert_eq!(texts, ["1000", "-0.5", "12", "-7", "1"]);
    assert_eq!(v.as_array().unwrap()[0].as_u64(), Some(1000));
    assert_eq!(v.as_array().unwrap()[1].as_u64(), None);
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

/// Invariant: A JSON number outside the range of a 64-bit float is refused.
/// Regression: A number out of range is read as infinity or as the largest float.
/// Owner: domain
#[test]
fn a_number_out_of_the_f64_range_is_refused() {
    for bad in ["1e400", "-1e400", "[1e309]", r#"{"a":1e999}"#] {
        assert!(json::parse(bad).is_err(), "{bad:?} was read");
    }
    assert!(json::parse("[1e308]").is_ok());
}

/// Invariant: An object that names a key twice is refused when one of the two is written with an escape or the object sits in an array, and so is an object nested past the depth limit.
/// Regression: Keys are compared before their escapes are undone, so a wallet file names one field twice and the reader takes either.
/// Owner: domain
#[test]
fn a_key_written_two_ways_is_still_named_twice() {
    assert_eq!(
        json::parse(r#"{"a":1,"\u0061":2}"#),
        Err(Error::DuplicateKey)
    );
    assert_eq!(
        json::parse(r#"{"x":[{"a":1,"a":1}]}"#),
        Err(Error::DuplicateKey)
    );
    let deep_object = format!(
        "{}1{}",
        r#"{"a":"#.repeat(MAX_DEPTH + 1),
        "}".repeat(MAX_DEPTH + 1)
    );
    assert_eq!(json::parse(&deep_object), Err(Error::TooDeep));
}

/// Invariant: Every JSON escape reads as the character it names, and a string quoted by the reader's own writer reads back as itself.
/// Regression: An escape such as a surrogate pair is read as other characters, or a control character is written unescaped.
/// Owner: domain
#[test]
fn every_escape_is_undone_and_quote_writes_it_back() {
    let v = json::parse(r#""a\"b\\c\/d\b\f\n\r\t\u00e9\ud83d\ude00""#).unwrap();
    let s = "a\"b\\c/d\u{8}\u{c}\n\r\té😀";
    assert_eq!(v, Value::String(faraday_text::Text::of(s)));
    assert_eq!(json::parse(&json::quote(s)), Ok(v));
    assert_eq!(json::quote("x\u{1}"), "\"x\\u0001\"");
}

/// Invariant: Text that RFC 8259's grammar does not allow is refused as a syntax error.
/// Regression: The reader takes trailing commas, single quotes, leading zeros or bare words, so a broken file is read as a wallet.
/// Owner: domain
#[test]
fn text_the_grammar_does_not_allow_is_refused() {
    for bad in [
        "",
        "{",
        "[1,]",
        "{\"a\":1,}",
        "{'a':1}",
        "01",
        "1.",
        ".5",
        "-",
        "1e",
        "+1",
        "tru",
        "nul",
        "\"a",
        "\"\\x\"",
        "\"\\u12\"",
        "\"\\ud800\"",
        "\"\\ud800\\u0041\"",
        "\"tab\there\"",
        "{\"a\" 1}",
        "{1:2}",
        "[1 2]",
        "1 2",
        "{} x",
    ] {
        assert!(
            matches!(json::parse(bad), Err(Error::Syntax(_))),
            "{bad:?} was read"
        );
    }
}

/// Invariant: A JSON text that names a key twice in one object, nests past the depth limit or runs past the size limit is refused, and one key in two objects is not.
/// Regression: A limit is checked one step late, or keys are compared across objects, so a crafted file is read or a good one refused.
/// Owner: domain
#[test]
fn a_key_named_twice_too_deep_or_too_long_is_refused() {
    assert_eq!(json::parse(r#"{"a":1,"a":2}"#), Err(Error::DuplicateKey));
    assert!(json::parse(r#"{"a":{"b":1},"b":{"b":2}}"#).is_ok());
    let deep = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
    assert!(json::parse(&deep(MAX_DEPTH)).is_ok());
    assert_eq!(json::parse(&deep(MAX_DEPTH + 1)), Err(Error::TooDeep));
    let long = format!("\"{}\"", "a".repeat(json::MAX_SIZE));
    assert_eq!(json::parse(&long), Err(Error::TooLarge));
    assert!(json::parse("\u{feff} {} \n").is_ok());
}

/// Invariant: The JSON files other wallets write read as JSON, with their writer's fields where each file puts them.
/// Regression: The reader refuses a form another wallet writes, such as a field nested in a list, so that wallet's file is not read.
/// Owner: domain
/// Every JSON file other wallets wrote, among the interop vectors, reads
/// as JSON, and its writer's fields are where the file puts them.
#[test]
fn other_wallets_files_read_as_json() {
    let generic =
        include_str!("../../../../tools/vectors/interop/bluewallet/coldcardmk4-generic.json");
    let v = json::parse(generic).unwrap();
    assert_eq!(v.get("xfp").and_then(Value::as_str), Some("086EE178"));
    assert!(v.get("bip84").and_then(|a| a.get("first")).is_some());
    let core = include_str!("../../../../tools/vectors/interop/core/listdescriptors.json");
    let v = json::parse(core).unwrap();
    assert!(v.strings_named("desc").len() >= 2);
    for text in [
        include_str!("../../../../tools/vectors/interop/sparrow/specter-wallet.json"),
        include_str!("../../../../tools/vectors/interop/sparrow/electrum-multisig-wallet.json"),
        include_str!("../../../../tools/vectors/interop/sparrow/caravan-multisig-export-1.json"),
        include_str!("../../../../tools/vectors/interop/bluewallet/coldcardQ.json"),
    ] {
        assert!(json::parse(text).is_ok());
    }
}

/// Invariant: An object of many members is checked for repeated keys in a time that grows no faster than its size.
/// Regression: Each key is compared with every key before it, so a crafted wallet file of many members stalls the device.
/// Owner: domain
#[test]
fn an_object_of_many_members_is_checked_for_repeats_in_little_time() {
    let mut text = String::from("{");
    for n in 0..70_000 {
        if n > 0 {
            text.push(',');
        }
        text.push_str(&format!("\"{n}\":0"));
    }
    text.push('}');
    let start = std::time::Instant::now();
    assert!(json::parse(&text).is_ok());
    assert!(
        start.elapsed().as_millis() < 1000,
        "took {:?}",
        start.elapsed()
    );
    let repeated = text.replacen("\"69999\"", "\"0\"", 1);
    assert_eq!(json::parse(&repeated), Err(Error::DuplicateKey));
}
