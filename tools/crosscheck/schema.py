"""The schema every request and answer of the cross-check is held to (docs/CROSSCHECK.md
§10.2, 07 TS27): one file, `schema.json`, read by this module and by the Rust command
(`src/schema.rs`), which apply the same rules and name what they refuse the same way.

A request names its `op` (`area.name`) and carries the fields the schema lists for it, each of
its type. An answer is `{"id", "ok": value}` or `{"id", "err": text}` (`{"id", "fatal": text}`
when the Rust command found the harness itself wrong); an `ok` value is held to the op's
`answer`. What does not fit is refused at once with a `SchemaError`, never compared.

A spec is a scalar kind (`text`, `hex`, `int`, `float`, `bool`, `null`, `any`), kinds joined
with `|`; a one-element list, the spec of every item; a list of two or more specs, any one of
them; or an object of field specs, a field whose name ends in `?` being optional.

Standard library only. `use()` points it at another file: the harness's own tests, with a
stand-in for the Rust command and ops of their own.
"""

import json
import pathlib
import re

from common import HarnessError

PATH = pathlib.Path(__file__).resolve().parent / "schema.json"
KINDS = ("text", "hex", "int", "float", "bool", "null", "any")
HEX = re.compile(r"^([0-9a-fA-F]{2})*$")


class SchemaError(HarnessError):
    """A request or an answer the schema refuses. `side` is `request` or `answer`, `kind` one
    of `bad_envelope`, `unknown_op`, `missing_field`, `unexpected_field` or `wrong_type`."""

    def __init__(self, side, kind, op, path, detail):
        super().__init__(f"schema {side} {kind}: {op} {path}: {detail}")
        self.side, self.kind, self.op, self.path, self.detail = side, kind, op, path, detail


_OPS = {}


def use(path):
    """Reads the schema from `path` from now on."""
    global PATH
    PATH = pathlib.Path(path)
    _OPS.clear()


def ops():
    """The schema's ops, read once: name -> {"request": ..., "answer": ...}."""
    if not _OPS:
        _OPS.update(json.loads(PATH.read_text())["ops"])
    return _OPS


def _describe(v):
    if v is None:
        return "null"
    if isinstance(v, bool):
        return "a boolean"
    if isinstance(v, int):
        return "an integer"
    if isinstance(v, float):
        return "a float"
    if isinstance(v, str):
        return "text"
    if isinstance(v, (list, tuple)):
        return "a list"
    return "an object"


def _kind_matches(kind, v):
    if kind == "any":
        return True
    if kind == "null":
        return v is None
    if kind == "bool":
        return isinstance(v, bool)
    if kind == "int":
        return isinstance(v, int) and not isinstance(v, bool)
    if kind == "float":
        return isinstance(v, float)
    if kind == "text":
        return isinstance(v, str)
    if kind == "hex":
        return isinstance(v, str) and HEX.match(v) is not None
    raise HarnessError(f"schema.json: no kind {kind}")


def _fault(kind, path, detail):
    return (kind, path, detail)


def _check_fields(want, got, path):
    if not isinstance(got, dict):
        return _fault("wrong_type", path, f"is {_describe(got)}, not an object")
    names = set()
    for key, spec in want.items():
        name = key[:-1] if key.endswith("?") else key
        names.add(name)
        if name in got:
            f = _check(spec, got[name], f"{path}.{name}")
            if f:
                return f
        elif not key.endswith("?"):
            return _fault("missing_field", f"{path}.{name}", "is not there")
    for name in got:
        if name not in names:
            return _fault("unexpected_field", f"{path}.{name}", "is not in the schema")
    return None


def _check(spec, got, path):
    if isinstance(spec, str):
        if any(_kind_matches(k, got) for k in spec.split("|")):
            return None
        return _fault("wrong_type", path, f"is {_describe(got)}, the schema says another kind")
    if isinstance(spec, list) and len(spec) > 1:
        faults = [_check(branch, got, path) for branch in spec]
        if None in faults:
            return None
        return _fault("wrong_type", path, f"is {_describe(got)}, which none of the schema's kinds is")
    if isinstance(spec, list):
        if not isinstance(got, (list, tuple)):
            return _fault("wrong_type", path, f"is {_describe(got)}, not a list")
        for i, item in enumerate(got):
            f = _check(spec[0], item, f"{path}[{i}]")
            if f:
                return f
        return None
    return _check_fields(spec, got, path)


def check_request(op, args):
    """Refuses a request of `op` whose fields are not the schema's."""
    known = ops().get(op)
    if known is None:
        raise SchemaError("request", "unknown_op", op, "$.op", "is in no area")
    f = _check_fields(known["request"], args, "$")
    if f:
        raise SchemaError("request", f[0], op, f[1], f[2])


def check_answer(op, out, value=True):
    """Refuses an answer line that is not one of the three shapes, or (with `value`) whose `ok`
    value is not the schema's for `op`. Returns `out`."""
    if not isinstance(out, dict):
        raise SchemaError("answer", "bad_envelope", op, "$", "is not an object")
    shapes = [k for k in ("ok", "err", "fatal") if k in out]
    extra = sorted(set(out) - {"id", "ok", "err", "fatal"})
    if len(shapes) != 1 or extra:
        raise SchemaError("answer", "bad_envelope", op, "$",
                          f"holds {shapes + extra}, not id and one of ok, err, fatal")
    if not isinstance(out.get("id"), int) or isinstance(out.get("id"), bool):
        raise SchemaError("answer", "bad_envelope", op, "$.id", "is not an integer")
    if shapes[0] in ("err", "fatal") and not isinstance(out[shapes[0]], str):
        raise SchemaError("answer", "wrong_type", op, f"$.{shapes[0]}", "is not text")
    known = ops().get(op)
    if value and shapes[0] == "ok" and known is not None and known["answer"] is not None:
        f = _check(known["answer"], out["ok"], "$")
        if f:
            raise SchemaError("answer", f[0], op, f[1], f[2])
    return out
