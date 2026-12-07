#!/usr/bin/env python3
"""lint-stubs: a release has no stub (docs/spec/08-conventions.md §3.5).

No crate a root depends on holds a `todo!()` in a release. For each root crate (`layer = "root"`),
this reads its resolved graph as `lint-layers` does (the workspace crates it reaches over normal
and build edges, the root included) and looks in the Rust source of each (`src/` and a `build.rs`)
for `todo!(`. Comments, the insides of strings and the items `#[cfg(test)]` guards are left out, and
so are the files a `#[cfg(test)] mod name;` brings in: a test's stub ships in nothing. Every hit is
reported as the file and line, with the roots that reach it, in one run. Exit 1 if any.

Run before a release by `tools/lint-crosscheck.sh`, which `just lint-release` runs. While `next`
is being ported this fails by design: the ported features still hold `todo!()` bodies.

Standard library only: run as `python3 -I -B tools/lint-stubs.py`. `--metadata FILE` reads a
`cargo metadata --format-version 1 --no-deps` document instead of running cargo; `--root DIR`
reads another checkout.
"""

import argparse
import importlib.util
import json
import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent


def _load(name):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), HERE / f"{name}.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


layers = _load("lint-layers")
lex = layers.lex


def stubs_in(path):
    """The lines of `path` that call `todo!` outside comments, strings and `#[cfg(test)]` items."""
    toks = lex.drop_test_items(layers.read_toks(path))
    out = []
    for i in range(len(toks) - 2):
        if toks[i].kind == "id" and toks[i].text == "todo" and toks[i + 1].text == "!" and toks[i + 2].text in ("(", "[", "{"):
            out.append(toks[i].line)
    return out


def files_of(c):
    tests = layers.test_only_files(c)
    for f in layers.source_files(c):
        if f not in tests and not any(p.name == "tests" for p in f.relative_to(c.dir).parents):
            yield f
    build = c.dir / "build.rs"
    if build.is_file():
        yield build


def run(meta, root):
    crates = layers.load(meta, root)
    roots = sorted(n for n, c in crates.items() if c.layer == "root")
    reached = {}
    for r in roots:
        for n in layers.closure(crates, r) | {r}:
            reached.setdefault(n, []).append(r)
    hits = []
    for n in sorted(reached):
        c = crates[n]
        for f in files_of(c):
            for line in stubs_in(f):
                hits.append((layers._rel(f, root), line, reached[n]))
    return roots, hits


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--metadata", help="a `cargo metadata --no-deps` JSON file instead of running cargo")
    ap.add_argument("--root", default=str(HERE.parent), help="the workspace root")
    args = ap.parse_args(argv)
    if args.metadata:
        meta = json.loads(Path(args.metadata).read_text())
    else:
        p = subprocess.run(
            ["cargo", "metadata", "--format-version", "1", "--no-deps", "--locked"],
            cwd=args.root, capture_output=True, text=True,
        )  # fmt: skip
        if p.returncode != 0:
            print(p.stderr, file=sys.stderr)
            print("lint-stubs: cargo metadata failed", file=sys.stderr)
            return 2
        meta = json.loads(p.stdout)
    roots, hits = run(meta, args.root)
    if not roots:
        print("lint-stubs: no root crate found", file=sys.stderr)
        return 2
    for f, line, by in hits:
        print(f"{f}:{line}: `todo!()` in a crate the root(s) {', '.join(by)} depend on (08 §3.5)")
    if hits:
        files = len({f for f, _, _ in hits})
        print(f"lint-stubs: {len(hits)} `todo!()` in {files} files a root reaches", file=sys.stderr)
        return 1
    print(f"lint-stubs: no `todo!()` in the graph of {len(roots)} roots")
    return 0


if __name__ == "__main__":
    sys.exit(main())
