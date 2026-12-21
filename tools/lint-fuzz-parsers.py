#!/usr/bin/env python3
"""Each fuzz target has its row in its crate's README table, and its parser has a mutation sweep
(tools/README.md; docs/spec/07-tests.md §7.4).

Fails when the "The targets" table of fuzz/README.md or fuzz/faraday/README.md lacks a `[[bin]]`
target of its Cargo.toml, or lists one that is not there, and when either folder has no crate (no
Cargo.toml): its corpus then feeds nothing.

A target's sweep is `sweep("<target>", …)` of `faraday-test-support`, called in a test whose name
starts `hostile_`, so that the run before a release can name the sweeps. Fails on a target with no
sweep that is not on tools/fuzz-sweeps.missing, on a listed target that has one or is none, on a
sweep that names no target and on one in a test of another name. The list only falls. Run from
anywhere; `just lint` does. The standard library only.
"""
import importlib.util
import pathlib
import re
import sys
import tomllib

sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent
FUZZ_DIRS = ("fuzz", "fuzz/faraday")
SWEEPS_LIST = "tools/fuzz-sweeps.missing"
# Where Rust tests live, and the crate whose own sweeps are of no parser.
SOURCES = ("adapters", "app", "core", "kit", "roots", "runtime", "tools")
SUPPORT = "tools/faraday-test-support"


def _load(name):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), HERE / f"{name}.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def targets(directory):
    """The names of the `[[bin]]` targets of a fuzz crate."""
    manifest = tomllib.loads((ROOT / directory / "Cargo.toml").read_text(encoding="utf-8"))
    return {b["name"] for b in manifest.get("bin", [])}


def readme_targets(directory):
    """The failures of one fuzz README's target table against its Cargo.toml. A folder with no
    Cargo.toml is one failure: its corpus feeds no target."""
    if not (ROOT / directory / "Cargo.toml").is_file():
        return [f"{directory}: no Cargo.toml, so no fuzz crate (its corpus feeds no target)"]
    bins = targets(directory)
    text = (ROOT / directory / "README.md").read_text(encoding="utf-8")
    table = text.split("## The targets", 1)[-1].split("\n## ", 1)[0]
    rows = set(re.findall(r"^\| `(\w+)` \|", table, re.M))
    return ([f"{directory}/README.md: target `{n}` is not in the table" for n in sorted(bins - rows)]
            + [f"{directory}/README.md: `{n}` is in the table but not a target of Cargo.toml"
               for n in sorted(rows - bins)])


def sweeps():
    """The targets the tests of the tree sweep, and the failures of sweeps in a test whose name does
    not start `hostile_`."""
    headers = _load("lint-test-headers")
    lex = headers.lex
    found, failures = {}, []
    for top in SOURCES:
        for f in sorted((ROOT / top).rglob("*.rs")):
            rel = f.relative_to(ROOT).as_posix()
            if rel.startswith(SUPPORT + "/") or "/target/" in rel:
                continue
            src = f.read_text(encoding="utf-8", errors="replace")
            if "sweep(" not in src:
                continue
            toks = lex.tokenize(src, docs=True)
            for test in headers.find_tests(f, toks):
                body = test.body
                for i, t in enumerate(body[:-2]):
                    if (t.kind == "id" and t.text == "sweep" and body[i + 1].text == "("
                            and body[i + 2].kind == "str" and (i == 0 or body[i - 1].text != ".")):
                        found.setdefault(body[i + 2].text, []).append(f"{rel}:{t.line}")
                        if not test.name.startswith("hostile_"):
                            failures.append(f"{rel}:{t.line}: the test `{test.name}` sweeps a parser and its name "
                                            "does not start `hostile_`, so the run before a release misses it")
    return found, failures


def sweep_failures():
    """The failures of the sweeps against the fuzz targets and the list of those with none."""
    all_targets = set()
    for d in FUZZ_DIRS:
        if (ROOT / d / "Cargo.toml").is_file():
            all_targets |= targets(d)
    try:
        lines = (ROOT / SWEEPS_LIST).read_text(encoding="utf-8").splitlines()
    except OSError:
        lines = []
    missing = {ln.strip() for ln in lines if ln.strip() and not ln.startswith("#")}
    found, failures = sweeps()
    for name in sorted(set(found) - all_targets):
        failures.append(f"{found[name][0]}: the sweep of `{name}` names no fuzz target")
    for name in sorted(all_targets - set(found) - missing):
        failures.append(f"target `{name}`: its parser has no sweep (`faraday_test_support::sweep`, 07 §7.4)")
    for name in sorted(missing & set(found)):
        failures.append(f"{SWEEPS_LIST}: `{name}` has its sweep, so it is taken off the list")
    for name in sorted(missing - all_targets):
        failures.append(f"{SWEEPS_LIST}: `{name}` is no fuzz target")
    return failures


def main():
    failures = []
    for d in FUZZ_DIRS:
        failures += readme_targets(d)
    failures += sweep_failures()
    for m in failures:
        print(m)
    if failures:
        print(f"lint-fuzz-parsers: {len(failures)} failure(s)", file=sys.stderr)
        return 1
    print("lint-fuzz-parsers: ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
