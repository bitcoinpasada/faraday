//! Faraday's side of the crypto cross-check (F79, `docs/CROSSCHECK.md`
//! §10): one JSON request a line on stdin, one JSON answer a line on
//! stdout, each computed by Faraday's own code. `tools/crosscheck/crosscheck.py`
//! sends the requests and recomputes every answer with the vendored
//! references in `tools/reference/`.
//!
//! A request is `{"id": n, "op": "area.name", ...}`; the answer is
//! `{"id": n, "ok": {...}}`, or `{"id": n, "err": "..."}` when Faraday
//! refuses the input. `schema.json` says every op's fields and answer (`schema`): a request or
//! an answer that does not fit is `{"id": n, "fatal": "schema ..."}`. The cross-check compares refusals as well as
//! results: a refusal one side makes and the other does not is a
//! disagreement.
//!
//! Test-only: nothing ships this, and the secrets it handles are test
//! data. `FARADAY_CROSSCHECK_SABOTAGE=<op>` changes every answer to that
//! operation, which is how the harness's self-test proves that a wrong
//! answer is caught.

// The server answers each request with the domain functions themselves, on published vectors and
// with a token that counts nothing (a tool, section 01 R2): the key boundary and the mint rule are
// for the app.
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "a tool that calls the domain functions on published vectors"
)]

mod addr;
mod bip32;
mod bip85;
mod codex32;
mod compile;
mod core_wallet;
mod entropy;
mod hash;
mod import;
mod json;
mod kef;
mod lightning;
mod miniscript;
mod msg;
mod musig;
mod ots;
mod parts;
mod psbt;
mod review;
mod schema;
mod seedqr;
mod sign;
mod sign_check;
mod silent;
mod slip39;
mod sqlite;
mod taproot;
mod totp;
mod tx;
mod ur;
mod vanity;
mod vault;
mod xor;

use std::io::{BufRead, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};

use serde_json::{Map, Value, json};

/// The answer to one request: the result, or why Faraday refused it.
pub type Answer = Result<Value, String>;

fn dispatch(op: &str, req: &Value) -> Answer {
    let (area, name) = op.split_once('.').ok_or("an op is area.name")?;
    match area {
        "musig" => musig::handle(name, req),
        "bip85" => bip85::handle(name, req),
        "bip39" => bip32::handle_bip39(name, req),
        "bip32" => bip32::handle_bip32(name, req),
        "addr" => addr::handle(name, req),
        "tx" => tx::handle(name, req),
        "psbt" => psbt::handle(name, req),
        "review" => review::handle(name, req),
        "import" => import::handle(name, req),
        "sign" => sign::handle(name, req),
        "sign-check" => sign_check::handle(name, req),
        "taproot" => taproot::handle(name, req),
        "miniscript" => miniscript::handle(name, req),
        "compile" => compile::handle(name, req),
        "msg" => msg::handle(name, req),
        "slip39" => slip39::handle(name, req),
        "codex32" => codex32::handle(name, req),
        "xor" => xor::handle(name, req),
        "hash" => hash::handle(name, req),
        "sp" => silent::handle(name, req),
        "vault" => vault::handle(name, req),
        "entropy" => entropy::handle(name, req),
        "seedqr" => seedqr::handle(name, req),
        "bbqr" => parts::handle_bbqr(name, req),
        "specter" => parts::handle_specter(name, req),
        "totp" => totp::handle(name, req),
        "ur" => ur::handle(name, req),
        "vanity" => vanity::handle(name, req),
        "kef" => kef::handle(name, req),
        "sqlite" => sqlite::handle(name, req),
        "core_wallet" => core_wallet::handle(name, req),
        "lightning" => lightning::handle(name, req),
        "ots" => ots::handle(name, req),
        _ => Err(format!("unknown area {area}")),
    }
}

/// Changes one value of an answer so that it is wrong: the first string
/// (its last character), boolean or number found, depth first.
fn sabotage(v: &mut Value) -> bool {
    match v {
        Value::String(s) => {
            let last = s.pop().unwrap_or('0');
            s.push(if last == '0' { '1' } else { '0' });
            true
        }
        Value::Bool(b) => {
            *b = !*b;
            true
        }
        Value::Number(n) => {
            *v = json!(n.as_i64().unwrap_or(0) + 1);
            true
        }
        Value::Array(items) => items.iter_mut().any(sabotage),
        Value::Object(map) => map.values_mut().any(sabotage),
        Value::Null => {
            *v = json!("sabotaged");
            true
        }
    }
}

/// The answer to one line: `{"id", "ok"}`, `{"id", "err"}`, or `{"id", "fatal"}` when the harness
/// itself is wrong: a request or an answer the schema (`schema.json`) refuses, or a panic.
fn answer(line: &str, sabotaged: Option<&str>) -> Value {
    let req: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(e) => return json!({"id": null, "fatal": format!("bad request: {e}")}),
    };
    let id = req.get("id").cloned().unwrap_or(Value::Null);
    let mut out = Map::new();
    out.insert("id".into(), id);
    let op = match schema::check_request(&req) {
        Ok(op) => op.to_string(),
        Err(e) => {
            out.insert("fatal".into(), Value::String(e.to_string()));
            return Value::Object(out);
        }
    };
    let result = catch_unwind(AssertUnwindSafe(|| dispatch(&op, &req)));
    match result {
        Ok(Ok(mut v)) => {
            if let Err(e) = schema::check_answer(&op, &v) {
                out.insert("fatal".into(), Value::String(e.to_string()));
                return Value::Object(out);
            }
            if sabotaged == Some(op.as_str()) {
                sabotage(&mut v);
            }
            out.insert("ok".into(), v);
        }
        Ok(Err(e)) => {
            out.insert("err".into(), Value::String(e));
        }
        Err(_) => {
            out.insert("fatal".into(), Value::String(format!("{op} panicked")));
        }
    }
    Value::Object(out)
}

fn main() {
    // A panic is reported in the answer; the default hook's message on
    // stderr would only repeat it.
    std::panic::set_hook(Box::new(|_| {}));
    let sabotaged = std::env::var("FARADAY_CROSSCHECK_SABOTAGE").ok();
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let out = answer(&line, sabotaged.as_deref());
        if writeln!(stdout, "{out}")
            .and_then(|()| stdout.flush())
            .is_err()
        {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const G: &str = "0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    const TWO_G: &str = "02c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5";

    fn fatal(line: &str) -> String {
        let out = answer(line, None);
        out["fatal"]
            .as_str()
            .unwrap_or_else(|| panic!("not refused: {out}"))
            .to_string()
    }

    /// Invariant: A request that fits the schema is answered by Faraday's own code.
    /// Regression: The schema check refuses a request every area sends, or stops the answer.
    /// Owner: domain
    #[test]
    fn a_request_that_fits_is_answered() {
        let line = format!(r#"{{"id": 7, "op": "musig.key_sort", "pubkeys": ["{TWO_G}", "{G}"]}}"#);
        assert_eq!(
            answer(&line, None),
            json!({"id": 7, "ok": {"pubkeys": [G, TWO_G]}})
        );
    }

    /// Invariant: A request missing a field of its op is refused by name and never reaches the handler.
    /// Regression: A handler reads a field by hand and a request without it panics, or reads a default.
    /// Owner: domain
    #[test]
    fn a_request_missing_a_field_is_refused_by_name() {
        let e = fatal(r#"{"id": 1, "op": "musig.key_sort"}"#);
        assert!(
            e.starts_with("schema request missing_field: musig.key_sort $.pubkeys"),
            "{e}"
        );
    }

    /// Invariant: A request with a field of the wrong type is refused by name.
    /// Regression: A field the schema types as a list is read as one string, or the reverse, unnoticed.
    /// Owner: domain
    #[test]
    fn a_request_with_a_field_of_the_wrong_type_is_refused_by_name() {
        let e = fatal(&format!(
            r#"{{"id": 1, "op": "musig.key_sort", "pubkeys": "{G}"}}"#
        ));
        assert!(
            e.starts_with("schema request wrong_type: musig.key_sort $.pubkeys"),
            "{e}"
        );
        let e = fatal(r#"{"id": 1, "op": "musig.key_sort", "pubkeys": ["not hex"]}"#);
        assert!(
            e.starts_with("schema request wrong_type: musig.key_sort $.pubkeys[0]"),
            "{e}"
        );
    }

    /// Invariant: A request with a field its op does not have, or an op in no area, is refused by name.
    /// Regression: A misspelt field or op is ignored and the area compares the wrong request.
    /// Owner: domain
    #[test]
    fn a_request_with_an_unknown_field_or_op_is_refused_by_name() {
        let e = fatal(&format!(
            r#"{{"id": 1, "op": "musig.key_sort", "pubkeys": ["{G}"], "extra": 1}}"#
        ));
        assert!(
            e.starts_with("schema request unexpected_field: musig.key_sort $.extra"),
            "{e}"
        );
        let e = fatal(r#"{"id": 1, "op": "musig.nothing"}"#);
        assert!(
            e.starts_with("schema request unknown_op: musig.nothing"),
            "{e}"
        );
        let e = fatal(r#"{"id": 1}"#);
        assert!(e.starts_with("schema request bad_envelope"), "{e}");
    }

    /// Invariant: An answer that does not fit its op's schema is refused by name, not sent.
    /// Regression: A handler's answer changes shape and the area compares the new shape without notice.
    /// Owner: domain
    #[test]
    fn an_answer_that_does_not_fit_is_refused_by_name() {
        let e = schema::check_answer("musig.key_sort", &json!({"pubkeys": "02"})).unwrap_err();
        assert_eq!((e.side, e.kind), ("answer", "wrong_type"));
        let e = schema::check_answer("musig.key_sort", &json!({})).unwrap_err();
        assert_eq!((e.side, e.kind), ("answer", "missing_field"));
        let e =
            schema::check_answer("musig.key_sort", &json!({"pubkeys": [], "more": 1})).unwrap_err();
        assert_eq!((e.side, e.kind), ("answer", "unexpected_field"));
    }

    /// Invariant: Every op the schema names is one an area dispatches to.
    /// Regression: An op is renamed in a handler and the schema keeps the old name.
    /// Owner: domain
    #[test]
    fn every_op_of_the_schema_is_dispatched() {
        for op in schema::op_names() {
            let refused = catch_unwind(AssertUnwindSafe(|| dispatch(op, &json!({}))));
            if let Ok(Err(e)) = refused {
                assert!(
                    !e.starts_with("unknown") && !e.starts_with("an op is"),
                    "{op}: {e}"
                );
            }
        }
    }
}
