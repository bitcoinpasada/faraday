//! The schema every request and answer of the cross-check is held to (docs/CROSSCHECK.md
//! §10.2, 07 TS27). `tools/crosscheck/schema.json` is the one description; this file and
//! `tools/crosscheck/schema.py` are its two readers, and they apply the same rules and use the
//! same names for what they refuse.
//!
//! A request names its `op` (`area.name`) and carries the fields the schema lists for it, each
//! of its type. An answer is `{"id", "ok": value}` or `{"id", "err": text}`; an `ok` value is
//! held to the op's `answer`. A request or an answer that does not fit is refused at once, with
//! a named error, and never reaches a handler or a comparison.
//!
//! A spec is: a scalar kind (`text`, `hex`, `int`, `float`, `bool`, `null`, `any`), kinds joined
//! with `|`; a one-element list, the spec of every item; a list of two or more specs, any one of
//! them; or an object of field specs, a field whose name ends in `?` being optional.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::OnceLock;

use serde_json::Value;

const SCHEMA: &str = include_str!("../schema.json");

/// What a refused request or answer is named: the part of the exchange, the kind of fault and
/// where in the value it is.
#[derive(Debug, PartialEq, Eq)]
pub struct SchemaError {
    /// `request` or `answer`.
    pub side: &'static str,
    /// `bad_envelope`, `unknown_op`, `missing_field`, `unexpected_field` or `wrong_type`.
    pub kind: &'static str,
    pub op: String,
    pub path: String,
    pub detail: String,
}

impl fmt::Display for SchemaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "schema {} {}: {} {}: {}",
            self.side, self.kind, self.op, self.path, self.detail
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    Hex,
    Int,
    Float,
    Bool,
    Null,
    Any,
}

enum Spec {
    Scalar(Vec<Kind>),
    List(Box<Spec>),
    Either(Vec<Spec>),
    Object(Fields),
}

type Fields = BTreeMap<String, (bool, Spec)>;

struct Op {
    request: Fields,
    /// What an `ok` answer holds; `None` where no check of the corpus has seen the op answer.
    answer: Option<Spec>,
}

fn kind_of(name: &str) -> Kind {
    match name {
        "text" => Kind::Text,
        "hex" => Kind::Hex,
        "int" => Kind::Int,
        "float" => Kind::Float,
        "bool" => Kind::Bool,
        "null" => Kind::Null,
        "any" => Kind::Any,
        other => panic!("schema.json: no kind {other}"),
    }
}

fn spec(v: &Value) -> Spec {
    match v {
        Value::String(s) => Spec::Scalar(s.split('|').map(kind_of).collect()),
        Value::Array(items) if items.len() == 1 => Spec::List(Box::new(spec(&items[0]))),
        Value::Array(items) if items.len() > 1 => Spec::Either(items.iter().map(spec).collect()),
        Value::Object(map) => Spec::Object(fields(map)),
        _ => panic!("schema.json: a spec is a kind, a list or an object"),
    }
}

fn fields(map: &serde_json::Map<String, Value>) -> Fields {
    map.iter()
        .map(|(k, v)| match k.strip_suffix('?') {
            Some(name) => (name.to_string(), (true, spec(v))),
            None => (k.clone(), (false, spec(v))),
        })
        .collect()
}

fn ops() -> &'static BTreeMap<String, Op> {
    static OPS: OnceLock<BTreeMap<String, Op>> = OnceLock::new();
    OPS.get_or_init(|| {
        let doc: Value = serde_json::from_str(SCHEMA).expect("schema.json is JSON");
        doc["ops"]
            .as_object()
            .expect("schema.json has ops")
            .iter()
            .map(|(name, o)| {
                let request = fields(o["request"].as_object().expect("an op has a request"));
                let answer = (!o["answer"].is_null()).then(|| spec(&o["answer"]));
                (name.clone(), Op { request, answer })
            })
            .collect()
    })
}

fn is_hex(s: &str) -> bool {
    s.len().is_multiple_of(2) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn describe(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(n) if n.is_f64() => "a float",
        Value::Number(_) => "an integer",
        Value::String(_) => "text",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
    }
}

fn matches(kind: Kind, v: &Value) -> bool {
    match kind {
        Kind::Any => true,
        Kind::Null => v.is_null(),
        Kind::Bool => v.is_boolean(),
        Kind::Int => v.is_i64() || v.is_u64(),
        Kind::Float => v.is_f64(),
        Kind::Text => v.is_string(),
        Kind::Hex => v.as_str().is_some_and(is_hex),
    }
}

type Fault = (&'static str, String, String);

fn fault(kind: &'static str, path: &str, detail: String) -> Fault {
    (kind, path.to_string(), detail)
}

fn check_fields(want: &Fields, got: &Value, path: &str) -> Result<(), Fault> {
    let Some(map) = got.as_object() else {
        return Err(fault(
            "wrong_type",
            path,
            format!("is {}, not an object", describe(got)),
        ));
    };
    for (name, (optional, s)) in want {
        match map.get(name) {
            Some(v) => check(s, v, &format!("{path}.{name}"))?,
            None if *optional => {}
            None => {
                return Err(fault(
                    "missing_field",
                    &format!("{path}.{name}"),
                    "is not there".to_string(),
                ));
            }
        }
    }
    if let Some(extra) = map.keys().find(|k| !want.contains_key(k.as_str())) {
        return Err(fault(
            "unexpected_field",
            &format!("{path}.{extra}"),
            "is not in the schema".to_string(),
        ));
    }
    Ok(())
}

fn check(want: &Spec, got: &Value, path: &str) -> Result<(), Fault> {
    match want {
        Spec::Scalar(kinds) => {
            if kinds.iter().any(|k| matches(*k, got)) {
                Ok(())
            } else {
                Err(fault(
                    "wrong_type",
                    path,
                    format!("is {}, the schema says another kind", describe(got)),
                ))
            }
        }
        Spec::List(item) => {
            let Some(items) = got.as_array() else {
                return Err(fault(
                    "wrong_type",
                    path,
                    format!("is {}, not a list", describe(got)),
                ));
            };
            items
                .iter()
                .enumerate()
                .try_for_each(|(i, v)| check(item, v, &format!("{path}[{i}]")))
        }
        Spec::Either(branches) => {
            if branches.iter().any(|b| check(b, got, path).is_ok()) {
                Ok(())
            } else {
                Err(fault(
                    "wrong_type",
                    path,
                    format!("is {}, which none of the schema's kinds is", describe(got)),
                ))
            }
        }
        Spec::Object(fields) => check_fields(fields, got, path),
    }
}

fn named(side: &'static str, op: &str, (kind, path, detail): Fault) -> SchemaError {
    SchemaError {
        side,
        kind,
        op: op.to_string(),
        path,
        detail,
    }
}

/// The op of a request that fits the schema: its envelope (`id`, `op`), a known op, and every
/// field of that op, each of its type and no other.
pub fn check_request(req: &Value) -> Result<&str, SchemaError> {
    let side = "request";
    let Some(map) = req.as_object() else {
        return Err(named(
            side,
            "",
            fault("bad_envelope", "$", "is not an object".to_string()),
        ));
    };
    let Some(op) = map.get("op").and_then(Value::as_str) else {
        return Err(named(
            side,
            "",
            fault("bad_envelope", "$.op", "is not text".to_string()),
        ));
    };
    if !map.get("id").is_some_and(|i| i.is_u64() || i.is_i64()) {
        return Err(named(
            side,
            op,
            fault("bad_envelope", "$.id", "is not an integer".to_string()),
        ));
    }
    let Some(known) = ops().get(op) else {
        return Err(named(
            side,
            op,
            fault("unknown_op", "$.op", "is in no area".to_string()),
        ));
    };
    let mut body = map.clone();
    body.remove("id");
    body.remove("op");
    check_fields(&known.request, &Value::Object(body), "$").map_err(|f| named(side, op, f))?;
    Ok(op)
}

/// An `ok` value of `op` that fits the schema.
pub fn check_answer(op: &str, value: &Value) -> Result<(), SchemaError> {
    let Some(want) = ops().get(op).and_then(|o| o.answer.as_ref()) else {
        return Ok(());
    };
    check(want, value, "$").map_err(|f| named("answer", op, f))
}

/// Every op the schema names.
#[cfg(test)]
pub fn op_names() -> impl Iterator<Item = &'static str> {
    ops().keys().map(String::as_str)
}
