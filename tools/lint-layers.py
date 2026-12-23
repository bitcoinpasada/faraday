#!/usr/bin/env python3
"""lint-layers: every crate declares its layer, and every edge and every path a layer names is one
the layers allow (docs/spec/01-layers.md §1 to §11 and the `lint-layers` rows of sections 02 to 06
and 09).

It reads `cargo metadata --format-version 1 --no-deps --locked` (or a file given with
`--metadata`), each crate's manifest for `[lints]`, and the Rust source of each crate (`src/`; `tests/`
for rule A9). Every refusal names the crate, the edge or the file and line, and the rule number; all
of them are reported in one run. Exit 1 if any.

Standard library only: run as `python3 -I -B tools/lint-layers.py`.
"""

import argparse
import functools
import importlib.util
import json
import re
import subprocess
import sys
import tomllib
from collections import defaultdict
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent


def _load(name):
    spec = importlib.util.spec_from_file_location(name, HERE / f"{name}.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


lex = _load("rustlex")

# ---------------------------------------------------------------------------------------------
# The vocabulary of section 01 §1 and 09 §1.3.

LAYERS = ("domain", "port", "kit", "app", "runtime", "adapter", "root", "tool")
LEVELS = ("tokens", "atoms", "molecules", "organisms", "templates")
ROLES = ("kernel", "present", "part", "feature", "composite", "product")
CHECKS = ("domain", "kit", "app", "runtime", "adapter", "root")  # 07 §3.1: the six owners
LEVEL_RANK = {name: i for i, name in enumerate(LEVELS)}

# key -> (what its value must be, the layer that may carry it or None for any)
KEYS = {
    "layer": ("layer", None),
    "level": ("level", "kit"),
    "role": ("role", "app"),
    "owner": ("true", "app"),
    "online": ("true", None),
    "offline": ("true", "root"),
    "ships": ("false", "root"),
    "checks": ("checks", "tool"),
    "no_std": ("true", None),
    "boundary": ("true", "domain"),
    "wording": ("true", "domain"),
    "process": ("true", "adapter"),
    "values": ("str", "port"),
    "reexports": ("strlist", "kit"),
}

# D2 (01 §2.1): the crates that are `no_std` on `main` and stay so. `faraday-codec` is `no_std` only
# without its `decode` feature, so its metadata is not required here. The kit's crates made from
# `faraday-draw` are the tokens and the draw crates (09 §3.1).
D2_CRATES = (
    "faraday-text", "faraday-crypto", "faraday-bip", "faraday-psbt", "faraday-entropy",
    "faraday-selftest", "faraday-kef", "faraday-pgp", "faraday-fat", "faraday-ots", "faraday-sb",
    "faraday-vault", "faraday-port", "faraday-tokens", "faraday-draw",
)  # fmt: skip

# §2.2 and §2.3: the crates whose metadata names `wording` and `boundary`.
WORDING_CRATES = ("faraday-strings", "faraday-guide")
BOUNDARY_CRATES = ("faraday-keys", "faraday-vault")

# U2 (01 §10): the closed list of crates that set `unsafe_code = "deny"` and allow it on one item.
UNSAFE_CRATES = (
    "faraday-crypto", "faraday-storage", "faraday-grant", "faraday-v4l2", "faraday-mediafoundation",
    "faraday-window", "faraday-os-adapter", "faraday-alloc-count",
    "faraday-leak-scan",
)  # fmt: skip

# K1 (01 §6.2): a kit crate may depend on a crate of its own level only where the manifest names the
# edge (09 §3.1: the atoms level is three crates: the drawing base, the derive and the controls).
SAME_LEVEL_EDGES = (("faraday-atoms", "faraday-draw"), ("faraday-atoms", "faraday-atoms-derive"))

# §2.2: a wording crate depends only on these domain crates and the other wording crate.
WORDING_MAY_DEPEND = ("faraday-text", "faraday-crypto", "faraday-bip")
# §2.3: the input parsers and the registry a boundary crate may not depend on, nor depend on a crate that does.
BOUNDARY_NEVER = ("faraday-intake", "faraday-forms")
# P5: the port's own dependencies among the workspace's crates.
PORT_MAY_DEPEND = ("faraday-text", "faraday-crypto")
# 01 §1: the presentation kernel may name the passphrase part, for `pass_model` through its read view (A3).
PASS_FIELD_CRATE = "faraday-pass-field"
WORD_GRID_CRATE = "faraday-word-grid"
# 01 §1: and the key-making part, for `making`, the ways and entry pads New key and Create share.
KEY_MAKING_CRATE = "faraday-key-making"
# 01 §1: and the nonce check part, for `nonce_card`, the one wording of a check, through `NonceCheck`'s public findings.
NONCE_CHECK_CRATE = "faraday-nonce-check"
# 01 §1: and the paperkey part, for `paperkey`, the one card of a restore's lines, through `Live`'s accessors.
PAPERKEY_CRATE = "faraday-paperkey"
# 01 §1: and the backup board, for `board`, the one drawing of it, through its `BoardView` and `BoardState`.
BOARD_CRATE = "faraday-board"
TEXT_FIELD_CRATE = "faraday-text-field"
PASS_FIELD_READ_VIEW = "Read"
# S10: the device composite.
DEVICE_COMPOSITE = "faraday-device"

# 01 §5 and 04 §2.2: the modules of a feature crate, and the modules each never names.
MODULES = ("state", "msg", "update", "model", "present", "page")
SIBLINGS_NEVER = {
    "state": ("present", "model", "page"),
    "msg": ("present", "model", "page"),
    "update": ("present", "model", "page"),
    "model": ("state", "update"),
    "present": ("update", "page"),
    "page": ("state", "update", "present"),
}


class Crate:
    def __init__(self, pkg, root):
        self.pkg = pkg
        self.name = pkg["name"]
        self.ident = lex.crate_ident(self.name)
        self.manifest = Path(pkg["manifest_path"])
        self.dir = self.manifest.parent
        self.rel = _rel(self.dir, root)
        faraday = (pkg.get("metadata") or {}).get("faraday")
        self.has_meta = faraday is not None
        self.md = faraday if isinstance(faraday, dict) else {}
        self.layer = self.md.get("layer")
        self.level = self.md.get("level")
        self.role = self.md.get("role")
        self.deps = []  # (target name, kind, rename)

    def flag(self, key):
        return self.md.get(key) is True

    @property
    def ships(self):
        return self.layer == "root" and self.md.get("ships", True) is not False

    def level_rank(self):
        return LEVEL_RANK.get(self.level, -1)


def _rel(path, root):
    try:
        return str(Path(path).resolve().relative_to(Path(root).resolve()))
    except ValueError:
        return str(path)


class Refusals:
    def __init__(self):
        self.items = []
        self.notes = []

    def add(self, rule, where, why):
        self.items.append((rule, where, why))


def load(meta, root):
    members = set(meta.get("workspace_members", []))
    pkgs = [p for p in meta["packages"] if not members or p["id"] in members]
    crates = {p["name"]: Crate(p, root) for p in pkgs}
    for c in crates.values():
        for d in c.pkg.get("dependencies", []):
            if d["name"] in crates and (d.get("path") or d.get("source") is None):
                c.deps.append((d["name"], d.get("kind") or "normal", d.get("rename")))
    return crates


# ---------------------------------------------------------------------------------------------
# 01 §1, 09 §1.3: the metadata.


def check_metadata(crates, r):
    for c in crates.values():
        where = c.rel
        if not c.has_meta or "layer" not in c.md:
            r.add("§1", where, "the crate has no `[package.metadata.faraday] layer`")
            continue
        for key, val in c.md.items():
            if key not in KEYS:
                r.add("§1", where, f"the key `{key}` is not one the layers' table allows")
                continue
            kind, only = KEYS[key]
            ok = (
                (kind == "layer" and val in LAYERS)
                or (kind == "level" and val in LEVELS)
                or (kind == "role" and val in ROLES)
                or (kind == "checks" and val in CHECKS)
                or (kind == "true" and val is True)
                or (kind == "false" and val is False)
                or (kind == "str" and isinstance(val, str) and val)
                or (kind == "strlist" and isinstance(val, list) and all(isinstance(x, str) for x in val))
            )
            if not ok:
                r.add("§1", where, f"`{key} = {json.dumps(val)}` is not a value the table allows ({kind})")
            if only and c.layer != only:
                r.add("§1", where, f"`{key}` is for `layer = \"{only}\"` crates, this crate is `{c.layer}`")
        if c.layer == "kit" and c.level is None:
            r.add("K1", where, "a kit crate has no `level`")
        if c.layer == "app" and c.role is None:
            r.add("§1", where, "an application crate has no `role`")
        if c.layer == "tool" and "checks" not in c.md:
            pass  # a tool crate that holds tests needs `checks`: lint-test-headers (07 §4, check 3) holds it
        for name in D2_CRATES:
            if name == c.name and not c.flag("no_std"):
                r.add("D2", where, "a crate that is `no_std` on `main` does not say `no_std = true`")
        if c.name in WORDING_CRATES and not c.flag("wording"):
            r.add("§2.2", where, "a wording crate does not say `wording = true`")
        if c.name in BOUNDARY_CRATES and not c.flag("boundary"):
            r.add("§2.3", where, "a key-boundary crate does not say `boundary = true`")
        for dep, kind, rename in c.deps:
            if rename:
                r.add("09 §1.2", f"{c.rel} -> {dep}", f"the workspace dependency is renamed `{rename}`; none is, so the module rule reads exact paths")
        if c.flag("online") and c.layer in ("port", "runtime"):
            r.add("S8", where, f"a `{c.layer}` crate is marked `online`")


# ---------------------------------------------------------------------------------------------
# 01 §1 to §8: the edges.


def _klass(c):
    if c.layer == "app":
        return c.role or "app"
    return c.layer


def _kit_ok_for_page(b):
    """K6: a feature's kit edges are the templates and organisms."""
    return b.level in ("organisms", "templates")


def edge_refusals(a, b, kind, crates):
    """[(rule, why)] for one edge of workspace crate `a` onto `b`. `kind` is normal, build or dev."""
    out = []
    dev = kind == "dev"
    la, lb = a.layer, b.layer
    ka, kb = _klass(a), _klass(b)

    # Rules that hold for every kind of edge.
    if ka == "feature" and kb == "feature":
        out.append(("A5", "a feature crate never depends on another feature crate"))
    if kb == "feature" and la not in ("app", "tool") or (kb == "feature" and la == "app" and ka not in ("composite", "product")):
        out.append(("A6", f"only a composite or a product depends on a feature; this is {ka}"))
    if kb == "product" and la not in ("root", "tool"):
        out.append(("A6", f"only a root or a tool depends on a product; this is {ka}"))
    if b.flag("owner") and not (a.flag("owner") or ka == "product" or la == "tool"):
        out.append(("A8", "an `owner` crate is named only by another owner, a product or a tool"))
    if b.flag("process"):
        out.append(("S2", "nothing depends on a disk or grant process: the root's adapters speak to it over a pipe"))
    if a.flag("process") and lb not in ("domain", "tool"):
        out.append(("S2", f"a `process` adapter depends on the domain only, not on a `{lb}` crate"))
    if la == "root" and lb == "root":
        out.append(("S3", "a root never depends on another root"))
    if la == "tool" and lb == "root":
        out.append(("T1", "a tool never depends on a root"))
    if lb == "tool" and la != "tool" and not dev and not (la == "root" and not a.ships):
        out.append(("T1", "nothing that ships depends on a tool except as a dev-dependency; only the tour root (`ships = false`) names one normally"))
    if a.flag("wording") and not dev and not (b.flag("wording") or b.name in WORDING_MAY_DEPEND):
        out.append(("§2.2", "a wording crate depends only on faraday-text, faraday-crypto, faraday-bip and the other wording crate"))
    if a.flag("boundary") and b.name in BOUNDARY_NEVER:
        out.append(("§2.3", f"a boundary crate depends on no input parser and not on the registry ({b.name})"))
    if a.layer == "port" and not dev and b.name not in PORT_MAY_DEPEND:
        out.append(("P5", "the port depends on faraday-text and faraday-crypto among the workspace's crates and nothing else"))

    # The table of §1 (and the sections' rows), for normal and build edges; dev edges (D4, T2) may
    # also name test support (a tool) and a crate of the crate's own layer.
    why = _table(a, b, ka, kb, dev)
    if why and not (dev and (lb == "tool" or (la == lb and not out))):
        out.append(why)
    return out


def _table(a, b, ka, kb, dev):
    """The table of 01 §1 for a normal edge: None if allowed, else (rule, why)."""
    la, lb = a.layer, b.layer
    if la == "tool":
        return None
    if la == "domain":
        if lb == "domain":
            return None
        if lb == "kit" and b.level == "tokens":
            return None
        if lb == "kit":
            return ("§6.3", "the tokens crate is the one kit crate a domain crate may depend on")
        return ("D1", f"a domain crate depends on domain crates only, not on a `{lb}` crate")
    if la == "port":
        return None if lb == "domain" else ("P2", f"the port depends on domain crates only, not on a `{lb}` crate")
    if la == "kit":
        if lb in ("domain", "port"):
            return None
        if lb == "kit":
            if a.level == "tokens":
                return ("K2", "the tokens crate depends on nothing")
            ra, rb = a.level_rank(), b.level_rank()
            if rb < ra:
                return None
            if rb == ra and (a.name, b.name) in SAME_LEVEL_EDGES:
                return None
            if rb == ra:
                return ("K1", f"a kit crate depends on its own level ({a.level}) only where the manifest names the edge")
            return ("K1", f"a {a.level} crate depends on lower levels, not on {b.level}")
        return ("K3", f"no kit crate names an app type: an edge onto a `{lb}` crate")
    if la == "app":
        if lb in ("domain", "port"):
            return None
        if lb in ("adapter", "root"):
            return ("P3", f"no application crate depends on an adapter or a root ({lb})")
        if lb == "runtime":
            return None if ka == "product" else ("§1", "only a product crate depends on the runtime")
        if lb == "kit":
            if ka in ("kernel", "part"):
                return ("K3" if ka == "kernel" else "A2", f"a {ka} crate names no kit crate")
            if ka == "present" or ka in ("feature", "composite", "product"):
                return None if _kit_ok_for_page(b) else ("K6", f"a {ka} crate depends on the kit's templates and organisms only, not on `{b.level}`")
            return None
        # lb == app
        if ka == "kernel":
            return None if kb == "kernel" else ("A1", f"the kernel depends on no {kb} crate")
        if ka == "present":
            if kb == "kernel":
                return None
            if kb == "part" and b.name in (
                PASS_FIELD_CRATE,
                K9_WAYS_IN_CRATE,
                WORD_GRID_CRATE,
                KEY_MAKING_CRATE,
                NONCE_CHECK_CRATE,
                PAPERKEY_CRATE,
                BOARD_CRATE,
                TEXT_FIELD_CRATE,
            ):
                return None
            return ("§1", f"the presentation kernel depends on the kernel, the passphrase part, the ways-in part, the word grid part, the key-making part, the nonce check part, the paperkey part, the board part and the text field part, not on a {kb} crate")
        if ka == "part":
            return None if kb in ("kernel", "part") else ("A2", f"a part depends on the kernel and other parts, not on a {kb} crate")
        if ka == "feature":
            return None if kb in ("kernel", "present", "part") else ("A4", f"a feature depends on the kernel, the presentation kernel and parts, not on a {kb} crate")
        if ka == "composite":
            return None if kb in ("kernel", "present", "part", "feature", "composite") else ("A6", f"a composite depends on its children, parts and the kernels, not on a {kb} crate")
        if ka == "product":
            return None if kb in ("kernel", "present", "part", "feature", "composite") else ("§1", f"a product depends on composites, features, parts and the kernels, not on a {kb} crate")
        return None
    if la == "runtime":
        if lb in ("domain", "port"):
            return None
        if lb == "kit":
            return None if b.level in ("tokens", "atoms") else ("R1", f"the runtime names the kit's atoms (`Ui`) and nothing above, not `{b.level}`")
        if lb == "app":
            return None if kb == "kernel" else ("R1", f"the runtime depends on the kernel only, not on a {kb} crate (no feature, no presentation kernel, no product)")
        return ("R1", f"the runtime does not depend on a `{lb}` crate")
    if la == "adapter":
        if lb in ("domain", "port", "adapter"):
            return None
        if lb == "kit":
            return None if b.level == "tokens" else ("§6.3", "an adapter may name the kit's tokens and nothing above")
        return ("P3", f"no adapter depends on the application, the runtime or a root ({lb})")
    if la == "root":
        if dev:
            return None if lb != "root" else ("S3", "a root never depends on another root")
        if lb in ("domain", "kit") and not a.ships:
            return None
        if not a.ships:
            return None if lb != "root" else ("S3", "a root never depends on another root")
        if lb == "port" or lb == "adapter" or lb == "runtime":
            return None
        if kb == "product":
            return None
        return ("S5", f"a shipping root depends on its product crate, the runtime, the port and its adapters, not on a `{lb}` crate ({b.name})")
    return None


def check_edges(crates, r):
    for a in crates.values():
        if not a.layer:
            continue
        for dep, kind, _ in a.deps:
            b = crates[dep]
            if not b.layer:
                continue
            for rule, why in edge_refusals(a, b, kind, crates):
                r.add(rule, f"{a.rel} -> {b.rel} ({kind})", why)


def closure(crates, start, kinds=("normal", "build")):
    """Names reachable from `start` over the given kinds of edge, `start` excluded."""
    seen, stack = set(), [start]
    while stack:
        n = stack.pop()
        for dep, kind, _ in crates[n].deps:
            if kind in kinds and dep not in seen:
                seen.add(dep)
                stack.append(dep)
    return seen


def check_graph(crates, r):
    # Cycles, over normal and build edges (a dev cycle is allowed by D4 and T1).
    index, low, on, stack, sccs, counter = {}, {}, set(), [], [], [0]

    def strong(v):
        index[v] = low[v] = counter[0]
        counter[0] += 1
        stack.append(v)
        on.add(v)
        for w, kind, _ in crates[v].deps:
            if kind == "dev":
                continue
            if w not in index:
                strong(w)
                low[v] = min(low[v], low[w])
            elif w in on:
                low[v] = min(low[v], index[w])
        if low[v] == index[v]:
            comp = []
            while True:
                w = stack.pop()
                on.discard(w)
                comp.append(w)
                if w == v:
                    break
            if len(comp) > 1:
                sccs.append(sorted(comp))

    sys.setrecursionlimit(10000)
    for v in sorted(crates):
        if v not in index:
            strong(v)
    for comp in sccs:
        layers = {crates[n].layer for n in comp}
        roles = {crates[n].role for n in comp}
        rule = "A2" if roles == {"part"} else "S1" if layers == {"adapter"} else "K1" if layers == {"kit"} else "§1"
        r.add(rule, ", ".join(comp), "these crates depend on each other in a cycle")

    roots = [c for c in crates.values() if c.layer == "root"]
    # T1 and S8 over each root's resolved graph; S5's one product; S7 across roots.
    products_of = {}
    for root in roots:
        graph = closure(crates, root.name)
        if root.ships:
            for n in sorted(graph):
                if crates[n].layer == "tool":
                    r.add("T1", f"{root.rel} -> {crates[n].rel}", "a root that ships has a tool in its graph")
            prods = [d for d, k, _ in root.deps if k == "normal" and crates[d].role == "product"]
            if len(prods) != 1:
                r.add("S5", root.rel, f"a root that ships depends on exactly one product crate, not {len(prods)}")
            products_of[root.name] = (set(prods) | {root.name})
        if root.flag("offline"):
            for n in sorted(graph):
                if crates[n].flag("online"):
                    r.add("S8", f"{root.rel} -> {crates[n].rel}", "an `online` crate is in the graph of the device root (`offline = true`)")
    for root in roots:
        if not root.ships:
            continue
        graph = closure(crates, root.name)
        for other, held in products_of.items():
            if other != root.name and graph & held:
                n = sorted(graph & held)[0]
                r.add("S7", f"{root.rel} -> {crates[n].rel}", "a product's root depends on a crate of another product's product or root")

    # §2.3: a boundary crate depends on no crate that depends on an input parser or the registry.
    for c in crates.values():
        if c.flag("boundary"):
            for n in sorted(closure(crates, c.name)):
                if n in BOUNDARY_NEVER:
                    r.add("§2.3", f"{c.rel} -> {crates[n].rel}", "a boundary crate depends on an input parser or the registry through its dependencies")
    # S10: the device composite names no product and no online crate.
    dev = crates.get(DEVICE_COMPOSITE)
    if dev is not None:
        for n in sorted(closure(crates, dev.name)):
            m = crates[n]
            if m.flag("online") or m.role == "product" or m.name.startswith("faraday-starter"):
                r.add("S10", f"{dev.rel} -> {m.rel}", "the device composite holds no Transfer, no strip, no Starter feature and no product")
    # A8 / T3 / D4 over dev edges are in edge_refusals.


# ---------------------------------------------------------------------------------------------
# The Rust source of each crate: U1, D2, P22, and the module rule.


def target_roots(c):
    out = []
    for t in c.pkg.get("targets", []):
        kinds = set(t.get("kind", []))
        if kinds & {"lib", "proc-macro", "rlib", "cdylib", "staticlib"}:
            out.append(Path(t["src_path"]))
    if not out:
        for t in c.pkg.get("targets", []):
            if "bin" in t.get("kind", []):
                out.append(Path(t["src_path"]))
                break
    return out


def read_toks(path, docs=False):
    """The tokens of a file, read once and shared by the rules: no rule changes the list."""
    try:
        st = path.stat()
        return _file_toks(path, docs, st.st_mtime_ns, st.st_size)
    except OSError:
        return []


@functools.cache
def _file_toks(path, docs, _mtime, _size):
    return lex.tokenize(path.read_text(encoding="utf-8", errors="replace"), docs)


def source_files(c, tests=False):
    dirs = [c.dir / "src"] + ([c.dir / "tests"] if tests else [])
    for d in dirs:
        if d.is_dir():
            yield from sorted(d.rglob("*.rs"))


@functools.cache
def test_only_files(c):
    """Files behind a `#[cfg(test)] mod name;` of the crate's own source."""
    out = set()
    for f in source_files(c):
        toks = read_toks(f)
        base = f.parent if f.name in ("lib.rs", "main.rs", "mod.rs") else f.parent / f.stem
        for i in range(len(toks) - 2):
            if toks[i].text == "#" and i + 1 < len(toks) and toks[i + 1].text == "[":
                close = lex._match_close(toks, i + 1)
                if lex._is_test_cfg(toks[i + 2 : close]):
                    j = close + 1
                    while j < len(toks) and toks[j].text in ("pub", "(", ")", "crate"):
                        j += 1
                    if j + 2 < len(toks) and toks[j].text == "mod" and toks[j + 2].text == ";":
                        out.add(base / f"{toks[j + 1].text}.rs")
                        out.add(base / toks[j + 1].text / "mod.rs")
    return out


def check_manifests(crates, root, r):
    rootman = Path(root) / "Cargo.toml"
    try:
        top = tomllib.loads(rootman.read_text())
    except (OSError, tomllib.TOMLDecodeError):
        top = None
    if top is not None:
        forbid = (((top.get("workspace") or {}).get("lints") or {}).get("rust") or {}).get("unsafe_code")
        if forbid != "forbid":
            r.add("U1", "Cargo.toml", '`[workspace.lints.rust] unsafe_code` is not "forbid"')
    for name in UNSAFE_CRATES:
        c = crates.get(name)
        if c is not None and c.layer in ("app", "kit", "port", "runtime"):
            r.add("U2", c.rel, "no crate of the application, the kit, the port or the runtime is on the unsafe list")
    for c in crates.values():
        try:
            man = tomllib.loads(c.manifest.read_text())
        except (OSError, tomllib.TOMLDecodeError) as e:
            r.add("U1", c.rel, f"the manifest cannot be read ({e})")
            continue
        lints = man.get("lints") or {}
        inherits = lints.get("workspace") is True
        own = (lints.get("rust") or {}).get("unsafe_code")
        if c.name in UNSAFE_CRATES:
            if own != "deny":
                r.add("U2", c.rel, 'a crate on the unsafe list sets `unsafe_code = "deny"` in its own `[lints.rust]`')
            if inherits:
                r.add("U2", c.rel, "a crate on the unsafe list does not inherit the workspace lints")
        elif not inherits:
            r.add("U1", c.rel, "the crate does not inherit the workspace lints (`[lints] workspace = true`) and is not on the unsafe list")


def _attrs_inner(toks):
    """Inner attributes `#![...]` of a file: a list of token lists."""
    out = []
    for i in range(len(toks) - 2):
        if toks[i].text == "#" and toks[i + 1].text == "!" and toks[i + 2].text == "[":
            close = lex._match_close(toks, i + 2)
            out.append(toks[i + 3 : close])
    return out


def check_roots(crates, r):
    for c in crates.values():
        for f in target_roots(c):
            toks = read_toks(f)
            attrs = _attrs_inner(toks)
            where = f"{c.rel}/{_rel(f, c.dir)}"
            if c.flag("no_std") and not any(any(t.text == "no_std" for t in a) for a in attrs):
                r.add("D2", where, "the crate says `no_std = true` and its root has no `#![no_std]`")
            if c.layer in ("port", "app", "runtime"):
                want = {"unwrap_used", "expect_used", "panic"}
                ok = any(
                    a and a[0].text == "cfg_attr"
                    and [t.text for t in a[:7]] == ["cfg_attr", "(", "not", "(", "test", ")", ","]
                    and any(t.text == "deny" for t in a)
                    and want <= {t.text for t in a}
                    for a in attrs
                )
                if not ok:
                    r.add("P22", where, "the crate root lacks `#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic))]`")


@functools.cache
def module_of(c, f):
    """The first module under `src/` that holds the file ('' for the crate root)."""
    try:
        rel = f.relative_to(c.dir / "src")
    except ValueError:
        return None
    parts = rel.parts
    if len(parts) == 1:
        stem = Path(parts[0]).stem
        return "" if stem in ("lib", "main") else stem
    return parts[0]


def names(path, crate_ident, seq, globbed=()):
    """Does the resolved `path` name `seq` in crate `crate_ident` (through the crate's path, or bare
    where the file globs from that crate)?"""
    if path and path[0] == crate_ident and lex.has_seq(path[1:], seq):
        return True
    return crate_ident in globbed and path[: len(seq)] == tuple(seq)


class SourceFile:
    def __init__(self, c, f, keep_tests=False):
        self.c, self.f = c, f
        toks = read_toks(f)
        if not keep_tests:
            toks = lex.drop_test_items(toks)
        self.toks = toks
        self.uses, self.rest = lex.split_uses(toks)
        self.amap = lex.alias_map(self.uses)
        self.globbed = {g[0] for g in lex.globs(self.uses) if g}
        self.named = [(tuple(u.path), u.line) for u in self.uses]
        self.named += [(lex.resolve(p, self.amap), line) for p, line in lex.paths(self.rest)]
        self.where = f"{c.rel}/{_rel(f, c.dir)}"

    def hits(self, crate_ident, seq):
        return [line for p, line in self.named if names(p, crate_ident, seq, self.globbed)]

    def hits_pred(self, pred):
        return [(p, line) for p, line in self.named if pred(p)]


@functools.cache
def source_file(c, f):
    """The file as every rule reads it, read once a run: no rule changes what it holds."""
    return SourceFile(c, f)


# The crates that may send `session::AddKept` (F254's named way past the wallet sheet): the session
# that answers it, the vault crates (a vault's own wallets) and the strip (Practice's samples).
ADD_KEPT_CRATES = {"faraday-session", "faraday-vault-list", "faraday-vault-unlock", "faraday-vault-contents", "faraday-vaults", "faraday-strip"}

# The crates that may send `session::AddLoaded` (a vault's keys, whole): the session that answers it
# and the vault crates. The strip reads the vaults and sends no keys.
ADD_LOADED_CRATES = ADD_KEPT_CRATES - {"faraday-strip"}


def check_sources(crates, root, r):
    port = next((c for c in crates.values() if c.layer == "port"), None)
    values_mod = port.md.get("values") if port else None
    kit_low = {c.ident for c in crates.values() if c.layer == "kit" and c.level in ("tokens", "atoms", "molecules")}
    kit_idents = {c.ident: c for c in crates.values() if c.layer == "kit"}
    feature_like = {c.ident for c in crates.values() if c.role in ("feature", "composite", "product")}

    for c in sorted(crates.values(), key=lambda x: x.name):
        skip = test_only_files(c)
        files = [f for f in source_files(c) if f not in skip]
        for f in files:
            sf = source_file(c, f)
            module = module_of(c, f)
            _module_rule(c, sf, module, crates, kit_low, kit_idents, r)
            _wherever_rules(c, sf, crates, r, port, values_mod)
        _owner_rules(c, [source_file(c, f) for f in files], r)
        if c.layer == "domain":
            for f in files:
                _io_rule(c, source_file(c, f), r)
        _a9(c, crates, feature_like, r)


IO_NAMES = (
    ("std", "fs"), ("std", "net"), ("std", "process"), ("std", "env"),
    ("std", "thread", "spawn"), ("std", "time", "SystemTime", "now"), ("std", "time", "Instant", "now"),
)  # fmt: skip


def _io_rule(c, sf, r):
    """D1: the domain's library code names no I/O."""
    for p, line in sf.named:
        for name in IO_NAMES:
            if p[: len(name)] == name:
                r.add("D1", f"{sf.where}:{line}", f"a domain crate's library code names `{'::'.join(name)}`")


def _wherever_rules(c, sf, crates, r, port, values_mod):
    # V7: no `pub use` of the wording crate outside it.
    if c.ident != "faraday_strings":
        for u in sf.uses:
            if u.vis and u.path and u.path[0] == "faraday_strings":
                r.add("V7", f"{sf.where}:{u.line}", f"`{u.vis} use {'::'.join(u.path)}` re-exports the wording crate")
    # K7: a kit crate's `pub use` of a lower level is listed in its `reexports`.
    if c.layer == "kit":
        listed = set(c.md.get("reexports") or [])
        for u in sf.uses:
            if not u.vis or not u.path:
                continue
            tgt = next((k for k in crates.values() if k.layer == "kit" and k.ident == u.path[0]), None)
            if tgt is not None and tgt.level_rank() < c.level_rank():
                text = "::".join(u.path)
                if text not in listed:
                    r.add("K7", f"{sf.where}:{u.line}", f"`pub use {text}` re-exports a lower level and is not in this crate's `reexports`")
        # P4: a kit crate names only the port's values module.
        if port is not None:
            for p, line in sf.named:
                if p and p[0] == "faraday_port" and (len(p) < 2 or p[1] != values_mod):
                    r.add("P4", f"{sf.where}:{line}", f"a kit crate names `{'::'.join(p)}`; only `faraday_port::{values_mod}` is the kit's")
    # R6, A24, vaults::Close: names only some crates may use.
    if c.layer == "app":
        for seq, what in ((("Order", "Exit"), "Order::Exit"), (("Order", "Clean"), "Order::Clean"), (("Ask", "Keep"), "Ask::Keep"), (("Ask", "Forget"), "Ask::Forget")):
            for line in sf.hits("faraday_port", seq):
                r.add("R6", f"{sf.where}:{line}", f"an application crate names `{what}`; only the runtime does (S11 for Exit)")
        for p, line in sf.named:
            if p and p[0] == "faraday_port" and p[-1] == "Exit" and "Order" not in p:
                r.add("R6", f"{sf.where}:{line}", "an application crate names `port::Exit`; only the runtime does")
        if c.role != "kernel":
            if not c.flag("owner"):
                for line in sf.hits("faraday_kernel", ("Top", "Shared")):
                    r.add("R6", f"{sf.where}:{line}", "only an owner's crate names `Top::Shared`")
                for line in sf.hits("faraday_kernel", ("Fx", "Done")):
                    r.add("A24", f"{sf.where}:{line}", "only a crate with `owner = true` names `Fx::Done`")
                for line in sf.hits("faraday_kernel", ("Effects", "done")):
                    r.add("A24", f"{sf.where}:{line}", "only a crate with `owner = true` names `Effects::done`")
                for i, t in enumerate(sf.toks[:-2]):
                    if t.kind == "p" and t.text == "." and sf.toks[i + 1].text == "done" and sf.toks[i + 2].text == "(":
                        r.add("A24", f"{sf.where}:{sf.toks[i + 1].line}", "only a crate with `owner = true` calls `Effects::done`")
            # A42: the flow container draws Continue; a feature names no `FlowPress::Forward`.
            for line in sf.hits("faraday_present", ("FlowPress", "Forward")):
                r.add("A42", f"{sf.where}:{line}", "a feature names `FlowPress::Forward`; the flow container draws Continue from `StepFlow::onward`")
            # A42, the type's twin: `FlowPress::Forward` holds a `Seal` only the container makes, so a
            # card cannot build it; the one named way for a test is `continue_hit`, never in a page.
            for t in sf.toks:
                if t.kind == "id" and t.text in ("continue_hit", "onward_button") and c.name != "faraday-present":
                    r.add("A42", f"{sf.where}:{t.line}", f"a feature names `{t.text}`, the test's way to find the container's Continue")
            if c.name != "faraday-vaults":
                for line in sf.hits("faraday_kernel", ("vaults", "Close")):
                    r.add("A22", f"{sf.where}:{line}", "no application crate but the vault owner's names `vaults::Close`")
            if c.name not in ADD_LOADED_CRATES:
                for line in sf.hits("faraday_kernel", ("session", "AddLoaded")):
                    r.add("A22", f"{sf.where}:{line}", "only the session owner and the vault crates name `session::AddLoaded`, the one way a vault's keys come in")
            if c.name not in ADD_KEPT_CRATES:
                for line in sf.hits("faraday_kernel", ("session", "AddKept")):
                    r.add("A22", f"{sf.where}:{line}", "only the session owner, the vault crates and the samples' crate name `session::AddKept`, the one way a wallet comes in past F254's sheet")
    # S6: a root builds no port Event.
    if c.layer == "root":
        for p, line in sf.named:
            if p and p[0] == "faraday_port" and "Event" in p[1:-1]:
                r.add("S6", f"{sf.where}:{line}", f"a root crate builds or matches `{'::'.join(p)}`; every event comes from an adapter's `poll`")


def _module_rule(c, sf, module, crates, kit_low, kit_idents, r):
    if c.layer != "app" or c.role not in ("feature", "composite", "product") or module not in MODULES:
        return
    where = sf.where
    for p, line in sf.named:
        if p and p[0] in ("crate", "super") and len(p) > 1:
            segs = [s for s in p if s not in ("crate", "super", "self")]
            if segs and segs[0] in SIBLINGS_NEVER[module]:
                r.add("V1" if module == "page" else "§5", f"{where}:{line}", f"the `{module}` module names `{segs[0]}` (`{'::'.join(p)}`)")

    def refuse(rule, line, what):
        r.add(rule, f"{where}:{line}", f"the `{module}` module names {what}")

    if module in ("state", "msg", "update"):
        for p, line in sf.named:
            if p and p[0] == "faraday_strings":
                refuse("A30", line, "`faraday_strings`")
            elif p and p[0] in kit_idents:
                refuse("§5", line, f"the kit crate `{p[0]}`")
        for line in sf.hits("faraday_kernel", ("Show",)):
            refuse("A30", line, "`Show`")
        for line in sf.hits("faraday_kernel", ("Memo",)):
            refuse("§5", line, "`Memo`")
        for line in sf.hits("faraday_kernel", ("Worded",)):
            refuse("A30", line, "`Worded` (an update forms no text)")
    if module in ("model", "present"):
        for p, line in sf.named:
            if p and (p[0] in kit_low or p[0] == "faraday_tokens"):
                refuse("V9" if p[0] in ("faraday_draw", "faraday_tokens") else "§5", line, f"the kit's drawing or tokens (`{'::'.join(p)}`)")
            if p and p[0] == "faraday_draw" and lex.has_seq(p, ("geom",)):
                refuse("V9", line, "`faraday_draw::geom`")
            if p and p[-1] == "Ui" and (p[0] in kit_idents or len(p) == 1):
                refuse("§5", line, "`Ui`")
    if module == "present":
        for p, line in sf.named:
            if p and p[-1] == "Compute" and (p[0] == "faraday_crypto" or len(p) == 1):
                refuse("V2", line, "`Compute`")
    if module == "page":
        for p, line in sf.named:
            if p and p[0] == "faraday_strings":
                refuse("V4", line, "`faraday_strings`")
            elif p and p[0] in kit_low:
                refuse("K6", line, f"the kit below organisms (`{'::'.join(p)}`)")
        for item in ("View", "Show", "Ctx"):
            for line in sf.hits("faraday_kernel", (item,)):
                refuse("V1", line, f"`{item}`")
    if module in ("model", "present", "page") and c.name != PASS_FIELD_CRATE:
        for p, line in sf.named:
            if p and p[0] == "faraday_pass_field" and len(p) > 1 and p[1] in ("State", "update"):
                refuse("A3", line, "the passphrase field's state; only its read view")


def _a9(c, crates, feature_like, r):
    """A9: outside the kernel, only a feature's own crate names its `update`, tests included."""
    if c.role == "kernel":
        return
    for f in source_files(c, tests=True):
        sf = SourceFile(c, f, keep_tests=True)
        for p, line in sf.named:
            if len(p) > 1 and p[0] in feature_like and p[0] != c.ident and p[1] == "update":
                r.add("A9", f"{sf.where}:{line}", f"`{'::'.join(p)}`: only {p[0].replace('_', '-')} names its own `update`")


# A11: a struct derives `AtLock`. These keep a hand-written impl, keyed by crate, then by the file
# (under `src/`) and the type, for the reason given: a `holds` read off a condition across fields, a
# state rebuilt whole, or a type's own wipe method. A struct leaves the list when it is switched to
# the derive. A hand impl that holds nothing (on a struct or an enum) is refused for the kernel's
# declarations, `plain_at_lock!` and `reset_at_lock!`, as is a crate's own `macro_rules!` that writes
# an `impl AtLock` and a `Holds { .. }` literal that sets nothing (A44).
HAND_WRITTEN_AT_LOCK = {
    "faraday_addresses": {
        "explore/shown.rs:Shown": "`holds` reads whether any eye is open (`any()`); `hide` and the lock both drop every secret held (`clear()`, each `Held` wiping as it drops); its fields are secrets of types with no `AtLock` of their own",
    },
    "faraday_backup": {
        "copy.rs:Copy": "`hide` closes the reveal part and drops what it showed (the words, the passphrase, the SeedQR) but keeps what is typed, and hides the typed check through its own `AtLock`: a rule across fields a derive's marks cannot say; the lock drops all and the part's ask, keeping the part's count so no later ask has an earlier one's gate (`put_away`)",
        "state.rs:Lost": "a generic cell over any `T` (no `AtLock` bound): it is the field type that says session while `up` and puts `value` back to `fresh()`; its own fields are not states to mark",
        "codex32/mod.rs:Strings": "`hide` puts the string away and, only when nothing is typed, returns to the list (`list()`: resets `at`, `found` and the skip caution): a condition across `typed` and the view fields; the lock rebuilds it by `Strings::new(seed)`, which keeps `seed`",
    },
    "faraday_codex_shares": {
        "state.rs:State": "`make` is a worksheet (`Make`, no `AtLock`) whose `holds_any` reads eight of its fields and whose `mask` and `hide_qr` reset others; `open` goes back to false by the lock rebuilding the state whole",
    },
    "faraday_create": {
        "state.rs:MakeWallet": "`asks_first` comes from a condition inside `Draft` (`keys_kept_nowhere`: `built()`, what is unchosen, `filled()`), and `Draft` has no `AtLock`; `typed` reads `card.making.entered_any()`, `hide` resets `card.revealing`, and `at` must go back to `Kind` with the state rebuilt whole",
    },
    "faraday_device": {
        "find.rs:Find": "it holds the text field part, whose own `holds` says typed; the one search's words are not secret, so `holds` says session (a lock loses them, the Lock sheet does not name them), which no field mark can say of a part that marks itself typed",
    },
    "faraday_present": {
        "kef_options.rs:Rounds": "it holds the text field part, whose own `holds` says typed; the Rounds count is public digits, so `holds` never says typed (a stick after boot still gets its visit) and says session while the count is not the default, and the lock puts back the default count (100000) rather than an empty field, which no field mark can say of a part that marks itself typed and wipes at a lock",
    },
    "faraday_restore": {
        "state.rs:Restore": "holds nothing secret; the lock rebuilds it whole (`Restore::new`: `m` and `n` start at 1) and its test holds that each field, `kind` and `at` included, is back at its start, which a `public` mark (left standing) would break and no field type here resets to a start value",
    },
    "faraday_seed_checks": {
        "flow.rs:Flow": "holds the check's key store (`Keys`, no `AtLock`); `kept` reads whether its check slot holds a key and the lock forgets it, which no field type says",
    },
    "faraday_scan": {
        "state.rs:State": "the part it holds (`faraday_scan_part::State`) is locked by its own rule and the ask and the camera stream beside it go back to none: a lock ends the scan whole, and no derive can say that one field resets the others",
    },
    "faraday_scan_part": {
        "state.rs:State": "`holds` is typed while a transfer in parts is under way, a single code, a card of a secret or a code not yet taken is kept (`Parts` holds the codec's `Decoder` and the QR crate's `Assembler`, which have no `AtLock`), `hide` only shuts the card's eye, and the lock rebuilds the state whole",
    },
    "faraday_seeds": {
        "read.rs:Read": "its `Sheet` holds a Krux `Envelope` (a codec type: no `AtLock` can be written for it here) and an open sheet counts as typed whatever its source; `seq` stays across a lock",
        "shape.rs:Shape": "session while `keys` is non-empty or a cosigner is typed, and the lock puts every field back to its default: no field type says either, and the struct is `Public` whole",
        "sweep.rs:Sweep": "its `Sheet` holds a key store (`Keys`) and QR matrices, none with an `AtLock`, and `hide` clears the typed key only while the key read stays",
    },
    "faraday_wallets": {
        "state.rs:Cards": "session if any held wallet's `KeyChecks` has a tick set (`KeyChecks` is a cache of derived rows with no `AtLock`; its ticks are one `Vec<bool>` among its fields)",
    },
    "faraday_session": {
        "store.rs:Store": "`holds` reads whether the key store holds secret material and whether anything is held; the lock clears the store through its own method",
        "wallets.rs:Wallets": "`holds` is session if views or asked are non-empty; the lock clears several collections through the type's own rules",
        "files.rs:Files": "`holds` reads each inbox view's kind and secret flag",
        "random.rs:Random": "`holds` is session while an own source exists; the lock puts it back",
    },
    "faraday_totp": {
        "state.rs:Held": "`holds` is `any()` over the codes held; `hide` and the lock call the type's own methods",
    },
    "faraday_vanity": {
        "state.rs:Vanity": "`hide` takes the suffix of a find off the screen and keeps the find, and the lock rebuilds the state whole (its find's suffix wipes as it drops) but keeps the ask counter; no field type says either",
    },
    "faraday_vault_contents": {
        "code_row.rs:Codes": "`holds` is `any()` over the codes; `hide` and the lock reset several fields differently",
        "copy.rs:Copying": "`holds` reads whether a hold is set; the lock rebuilds it whole",
        "export.rs:Exports": "`holds` reads the prompt's pass field; `hide` calls the type's own `hide`",
        "key_file.rs:KeyFiles": "holds nothing and the lock rebuilds it whole; its fields (`More`, `Wait`) have no `AtLock` of their own",
        "stick.rs:Stick": "holds nothing and the lock rebuilds it whole; its fields (`Save`, `Pending`) have no `AtLock` of their own",
        "form.rs:Forms": "`holds` reads whether a secret slot is typed; `hide` reaches each secret slot of the form's fields",
        "state.rs:Place": "holds nothing and the lock rebuilds it whole; its fields are plain data with no `AtLock` leaf",
        "state.rs:Secrets": "`holds`, `hide` and the lock all go through the type's own `any()` and `drop_all()`",
        "state.rs:Loads": "`holds` reads the prompt's pass field; `hide` reaches it",
    },
    "faraday_vault_list": {
        "form.rs:Create": "`holds` reads the form's secret fields and the dice; `hide` reaches each phrase field of the form",
        "state.rs:Pending": "`holds` is whether either `Option` is `Some`; the lock clears through the type's own `clear()`, and `UnlockParts` has no `AtLock` leaf",
        "state.rs:Waiting": "`holds` is whether either `Option` is `Some`; the lock clears through the type's own `clear()`",
    },
    "faraday_vault_unlock": {
        "state.rs:Held": "`holds` is whether either `Option` is `Some`; the lock clears through the type's own `clear()`",
        "state.rs:MadeParts": "a tuple struct over `Option<UnlockParts>`, held while `Some`; `UnlockParts` has no `AtLock` leaf",
    },
    "faraday_vaults": {
        "state.rs:Open": "`holds` is kept while vaults are open and asks first when one has changes; it reads the store, not one field's own `holds`",
    },
    "faraday_key_making": {
        "state.rs:State": "`holds` is `entered_any()` across fields and `hide` resets `shown` and the pass field",
    },
    "faraday_pass_field": {
        "state.rs:State": "`holds` is `holds_any()` and the lock is the type's own `clear()`; the state wraps a wiping text type",
    },
    "faraday_secrets": {
        "state.rs:State": "`holds` is typed unless the output still waits to be visited; the lock is `clear()`",
    },
    "faraday_ways_in": {
        "state.rs:State": "the lock also resets `form` and `other_forms`, which hold nothing, beside the grid",
    },
    "faraday_text_field": {
        "state.rs:State": "`holds` is whether the text is non-empty; the lock is `clear()`",
        "plain.rs:Plain": "it wraps `State` but says what it holds as `session`, never `typed` (a file's new name typed while a stick is in must not shut the stick's page); a derive would pass `State`'s `typed` through",
    },
    "faraday_word_grid": {
        "state.rs:State": "`holds` is `holds_any()` and the lock is `wipe()`, over several cells",
    },
}


def _impl_rows(toks):
    """(trait name, type name, line) for each `impl Trait for Type` in a token list."""
    out = []
    for i, t in enumerate(toks):
        if t.kind == "id" and t.text == "impl":
            j, depth, trait, saw_for = i + 1, 0, None, False
            if j < len(toks) and toks[j].text == "<":  # the impl's own generics
                d = 0
                while j < len(toks):
                    d += toks[j].text == "<"
                    d -= toks[j].text == ">"
                    j += 1
                    if d == 0:
                        break
            while j < len(toks) and toks[j].text not in ("{", ";"):
                tj = toks[j]
                if tj.text == "<":
                    depth += 1
                elif tj.text == ">":
                    depth -= 1
                elif tj.kind == "id" and tj.text == "for" and depth == 0:
                    saw_for = True
                    k = j + 1
                    while k < len(toks) and toks[k].text in ("&", "mut", "crate", "::", "self", "super"):
                        k += 1
                    if k < len(toks) and toks[k].kind == "id":
                        m = k
                        while m + 2 < len(toks) and toks[m + 1].text == "::" and toks[m + 2].kind == "id":
                            m += 2
                        out.append((trait, toks[m].text, t.line))
                    break
                elif tj.kind == "id" and depth == 0 and tj.text not in ("unsafe", "where"):
                    trait = tj.text
                j += 1
            _ = saw_for
    return out



def _fn_bodies(toks, lo, hi):
    """{name: body tokens} of each `fn` directly in the block `toks[lo:hi]`."""
    out, k = {}, lo
    while k < hi:
        if toks[k].kind == "id" and toks[k].text == "fn" and k + 1 < hi:
            name = toks[k + 1].text
            b = k + 2
            while b < hi and toks[b].text not in ("{", ";"):
                b += 1
            if b < hi and toks[b].text == "{":
                close = lex._match_close(toks, b)
                out[name] = [t.text for t in toks[b + 1 : close]]
                k = close
        k += 1
    return out


def _empty_at_lock(toks):
    """(type, line) of each hand `impl AtLock for T` that holds nothing: `holds` is `Holds::NONE`,
    `hide` and `stick_arrived` are empty, and `at_lock` is empty or puts back one value."""
    out = []
    for i, t in enumerate(toks):
        if not (t.kind == "id" and t.text == "impl"):
            continue
        j = i + 1
        while j < len(toks) and toks[j].text not in ("{", ";", "for"):
            j += 1
        if j >= len(toks) or toks[j].text != "for" or toks[j - 1].text != "AtLock":
            continue
        b = j
        while b < len(toks) and toks[b].text not in ("{", ";"):
            b += 1
        if b >= len(toks) or toks[b].text != "{":
            continue
        close = lex._match_close(toks, b)
        fns = _fn_bodies(toks, b + 1, close)
        holds = fns.get("holds", [])
        none = holds[-3:] == ["Holds", "::", "NONE"] and all(x in ("faraday_kernel", "crate", "::") for x in holds[:-3])
        at_lock = fns.get("at_lock", [])
        resets = not at_lock or (at_lock[:3] == ["*", "self", "="] and ";" not in at_lock[3:-1])
        if set(fns) <= {"holds", "hide", "stick_arrived", "at_lock"} and none and resets and not fns.get("hide") and not fns.get("stick_arrived"):
            out.append((toks[j + 1].text, t.line))
    return out


def _macro_at_lock(toks):
    """The lines of each `macro_rules!` whose body writes `impl … AtLock for`."""
    out = []
    for i, t in enumerate(toks):
        if t.kind == "id" and t.text == "macro_rules" and i + 3 < len(toks) and toks[i + 1].text == "!":
            o = i + 3
            if toks[o].text not in ("{", "(", "["):
                continue
            close = lex._match_close(toks, o)
            texts = [x.text for x in toks[o:close]]
            if any(texts[k] == "AtLock" and texts[k + 1] == "for" for k in range(len(texts) - 1)):
                out.append(t.line)
    return out


def _empty_holds(toks):
    """The lines of each `Holds { .. }` literal that sets nothing: every field `false` or
    `Losses::NONE`, with or without `..Holds::NONE`."""
    out = []
    for i, t in enumerate(toks[:-1]):
        if t.kind == "id" and t.text == "Holds" and toks[i + 1].text == "{" and (i == 0 or toks[i - 1].text not in ("struct", "for", "->")):
            close = lex._match_close(toks, i + 1)
            body = [x.text for x in toks[i + 2 : close]]
            if not body:
                continue
            parts, cur, depth = [], [], 0
            for x in body:
                depth += x in ("(", "[", "{")
                depth -= x in (")", "]", "}")
                if x == "," and depth == 0:
                    parts.append(cur)
                    cur = []
                else:
                    cur.append(x)
            if cur:
                parts.append(cur)
            def nothing(p):
                if p[:1] == [".."]:
                    return p[1:] in (["Holds", "::", "NONE"], ["faraday_kernel", "::", "Holds", "::", "NONE"])
                return len(p) >= 3 and p[1] == ":" and (p[2:] == ["false"] or p[2:] == ["Losses", "::", "NONE"])
            if all(nothing(p) for p in parts):
                out.append(t.line)
    return out


def _owner_rules(c, sfs, r):
    """V12 and A7, over a crate's library code."""
    if c.layer != "app":
        return
    rows = []
    for sf in sfs:
        rows += [(sf, *row) for row in _impl_rows(sf.toks)]
    flows = {ty for _, tr, ty, _ in rows if tr == "StepFlow"}
    for sf, tr, ty, line in rows:
        if tr in ("Present", "Page") and ty in flows:
            r.add("V12", f"{sf.where}:{line}", f"`impl {tr} for {ty}`, a type that implements `StepFlow`: a flow writes only `ShowFlow`")
    if c.role == "kernel":
        return
    structs = set()
    for sf in sfs:
        for i, t in enumerate(sf.toks[:-1]):
            if t.kind == "id" and t.text in ("struct", "type"):
                structs.add(sf.toks[i + 1].text)  # a type alias counts: it names a struct
            if t.kind == "id" and t.text == "AtLock" and i + 1 < len(sf.toks) and sf.toks[i + 1].text == "as":
                r.add("A11", f"{sf.where}:{t.line}", "`AtLock` imported under another name: the A11 check reads `impl AtLock for`")
    allowed = HAND_WRITTEN_AT_LOCK.get(c.ident, {})
    for sf, tr, ty, line in rows:
        key = f"{sf.where.split('/src/', 1)[-1]}:{ty}"
        if tr == "AtLock" and ty in structs and key not in allowed:
            r.add("A11", f"{sf.where}:{line}", f"`impl AtLock for {ty}`, a struct: derive `AtLock` and mark each field (an enum may write it by hand); a struct whose lock rule a derive cannot say is named in HAND_WRITTEN_AT_LOCK with why")
    for sf in sfs:
        for ty, line in _empty_at_lock(sf.toks):
            r.add("A11", f"{sf.where}:{line}", f"`impl AtLock for {ty}` holds nothing: declare it with `plain_at_lock!({ty})`, or `reset_at_lock!({ty} => value)` where a lock puts it back to one value (A44)")
        for line in _macro_at_lock(sf.toks):
            r.add("A11", f"{sf.where}:{line}", "a `macro_rules!` that writes `impl AtLock`: a lock's wipe is derived, or declared by the kernel's `plain_at_lock!` and `reset_at_lock!` (A44)")
        for line in _empty_holds(sf.toks):
            r.add("A11", f"{sf.where}:{line}", "a `Holds { .. }` literal with nothing set: write `Holds::NONE` (A44)")
    locked = {ty for _, tr, ty, _ in rows if tr == "AtLock"}
    for sf in sfs:
        toks = sf.toks
        for i, t in enumerate(toks):
            if t.kind == "p" and t.text == "#" and i + 1 < len(toks) and toks[i + 1].text == "[":
                close = lex._match_close(toks, i + 1)
                attr = toks[i + 2 : close]
                if attr and attr[0].text == "derive" and any(a.text == "AtLock" for a in attr):
                    j = close + 1
                    while j < len(toks) and toks[j].text == "#":
                        j = lex._match_close(toks, j + 1) + 1
                    while j < len(toks) and toks[j].text in ("pub", "(", ")", "crate"):
                        j += 1
                    if j + 1 < len(toks) and toks[j].text in ("struct", "enum"):
                        locked.add(toks[j + 1].text)
    for sf in sfs:
        toks = sf.toks
        for i, t in enumerate(toks):
            if t.kind == "id" and t.text == "struct" and i + 1 < len(toks) and toks[i + 1].text in locked:
                j = i + 2
                while j < len(toks) and toks[j].text not in ("{", "(", ";"):
                    j += 1
                if j >= len(toks) or toks[j].text == ";":
                    continue
                close = lex._match_close(toks, j)
                depth = 0
                for k in range(j + 1, close):
                    tk = toks[k]
                    if tk.text in "([{" and tk.kind == "p":
                        depth += 1
                    elif tk.text in ")]}" and tk.kind == "p":
                        depth -= 1
                    elif depth == 0 and tk.kind == "id" and tk.text == "pub" and not (k + 1 < close and toks[k + 1].text == "("):
                        r.add("A7", f"{sf.where}:{tk.line}", f"`{toks[i + 1].text}` implements `AtLock` and has a `pub` field")


# ---------------------------------------------------------------------------------------------

# K8 (01 §6.4): step flows draw on the flow template, menu pages on the menu-page template, panes are
# placed by the pane container, and the session pane organism alone draws what the session holds.
# Today's callers are held by a ratchet: `tools/lint-layers-k8.json` names each rule's ceiling, the
# lint fails when a count rises and says so when one falls, and the ceiling is lowered in that change.
K8_FILE = "tools/lint-layers-k8.json"
K8_PANES = ("list_detail", "pair", "pair_by", "fill", "equal", "level", "side_panel_w", "pane_at_right", "home_area")
K8_RULES = {
    "a": "calls `panes::{list_detail, pair, pair_by, fill, equal, level, side_panel_w, pane_at_right, home_area}` outside the pane container",
    "b": "`menu_page::page_span` beside a hand-drawn `content::draw`: a menu page draws on the menu-page template",
    "c": "a session pane row or model made outside the session owner (`SessionPaneModel::empty`, a `SessionPaneModel {` literal, `.holding(`, `SessionRow`, `RowsBox`): the session owner presents the pane and the frame fills it",
    "d": "a flow's `present` iterates the session's keys, wallets or held files (`keys()`, `key_ids()`, `wallets()`, `inbox()`): the session pane draws what the session holds, and the fill lists a step's pick",
    "e": "a `FlowPress::Forward` button built outside the flow container",
    "f": "a page calls a `ui` drawing method itself (only `ui.within`): it draws something itself instead of with a component",
    "g": "a destination badge or the navigation's model built outside the device composite's one fill (`Badge::Count`, `Badge::Dot`, a `NavModel {` or `Dest {` literal): its `nav` module fills the destinations, what waits on them from the session and the flows' `begun()`, the rail, the sidebar and the bar, and the products declare",
}  # fmt: skip
# The two kinds the owner counts apart (2026-12-02), each its own ratchet to zero: "missing component"
# (a screen draws something itself) and "not template-owned" (a screen places or fills a shared part).
K8_KIND = {k: "not template-owned" for k in "abcdeg"} | {"f": "missing component"}
# The one owner of the navigation's fill (04 §12.6): the device composite's badges and nav modules,
# which both products call and declare for; no product frame builds a badge, a `NavModel` or a `Dest`.
K8_FRAME_MODULES = ("badges", "nav")


def _seq(toks, i, texts):
    if i >= len(toks) or toks[i].text != texts[0]:
        return False
    return i + len(texts) <= len(toks) and all(toks[i + k].text == t for k, t in enumerate(texts))


def _k8_hits(c, sfs, flow_crate):
    """(rule letter, where) for each K8 hit in one app crate's library code."""
    out = []
    owner = c.name == "faraday-session"
    for sf in sfs:
        toks = sf.rest
        frame = c.name == "faraday-device" and module_of(c, sf.f) in K8_FRAME_MODULES
        for p, line in sf.named:
            if any(lex.has_seq(p, ("panes", n)) and p[-1] == n for n in K8_PANES):
                out.append(("a", f"{sf.where}:{line}"))
            if not owner and lex.has_seq(p, ("SessionPaneModel", "empty")):
                out.append(("c", f"{sf.where}:{line}"))
        page_span = [line for p, line in sf.named if lex.has_seq(p, ("menu_page", "page_span"))]
        if page_span and any(_seq(toks, i, ("content", "::", "draw")) for i in range(len(toks))):
            out += [("b", f"{sf.where}:{line}") for line in page_span]
        for i, t in enumerate(toks):
            if not owner and t.kind == "id" and t.text in ("SessionRow", "RowsBox"):
                out.append(("c", f"{sf.where}:{t.line}"))
            if not owner and _seq(toks, i, ("SessionPaneModel", "{")):
                out.append(("c", f"{sf.where}:{t.line}"))
            if not owner and _seq(toks, i, (".", "holding", "(")) and not _seq(toks, i + 3, (")",)):
                out.append(("c", f"{sf.where}:{t.line}"))
            if module_of(c, sf.f) == "page" and _seq(toks, i, ("ui", ".")) and i + 2 < len(toks):
                if toks[i + 2].kind == "id" and toks[i + 2].text != "within" and _seq(toks, i + 3, ("(",)):
                    out.append(("f", f"{sf.where}:{t.line}"))
            if _seq(toks, i, ("press", ":", "FlowPress", "::", "Forward")):
                out.append(("e", f"{sf.where}:{t.line}"))
            if not frame and t.kind == "id":
                after = toks[i + 1].text if i + 1 < len(toks) else ""
                before = toks[i - 1].text if i else ""
                if _seq(toks, i, ("Badge", "::", "Count")) or _seq(toks, i, ("Badge", "::", "Dot")):
                    out.append(("g", f"{sf.where}:{t.line}"))
                if t.text in ("NavModel", "Dest") and after == "{" and before not in ("enum", "struct", "impl", "for", "trait"):
                    out.append(("g", f"{sf.where}:{t.line}"))
    if flow_crate:
        for sf in sfs:
            if module_of(c, sf.f) == "present":
                out += [("d", f"{sf.where}:{line}") for line in _k8_d(sf.rest)]
    return out


K8_D_READS = ("keys", "key_ids", "wallets", "inbox")
K8_D_ITERS = ("all", "iter", "into_iter")


def _k8_d(toks):
    """Lines of each iteration of the session's keys, wallets or held files in one `present` module,
    read as tokens (a chain split over lines is one), from `view.session` or a local bound to it, or
    through a local bound to what one of the reads returns (01 §6.4 rule d)."""
    n = len(toks)

    def t(i):
        return toks[i].text if 0 <= i < n else ""

    def session_end(i, names):
        if _seq(toks, i, ("view", ".", "session")) and t(i - 1) != ".":
            return i + 3
        if toks[i].kind == "id" and toks[i].text in names and t(i - 1) != ".":
            return i + 1
        return None

    def read_end(i, names):
        e = session_end(i, names)
        if e is not None and t(e) == "." and t(e + 1) in K8_D_READS and _seq(toks, e + 2, ("(", ")")):
            return e + 4
        return None

    def bound(names, ends):
        """The names bound by `let [mut] name = [&] <expr>;` where `ends` finds the expression's end."""
        got = set()
        for i in range(n):
            if t(i) != "let":
                continue
            j = i + 2 if t(i + 1) == "mut" else i + 1
            if toks[j].kind != "id" or t(j + 1) != "=":
                continue
            k = j + 2 if t(j + 2) != "&" else j + 3
            k += 1 if t(k) == "mut" else 0
            e = ends(k)
            if e is not None and t(e) == ";":
                got.add(toks[j].text)
        return got

    sess = {"session", "sess"} | bound(None, lambda k: session_end(k, {"session", "sess"}))
    colls = bound(None, lambda k: read_end(k, sess))
    out = []
    for i in range(n):
        e = read_end(i, sess)
        if e is None and toks[i].kind == "id" and toks[i].text in colls and t(i - 1) != "." and t(i + 1) != "=":
            e = i + 1
        if e is None:
            continue
        p = i - 1
        while t(p) in ("&", "mut"):
            p -= 1
        after = t(e) == "." and t(e + 1) in K8_D_ITERS and t(e + 2) == "("
        loop = t(p) == "in" and t(e) == "{"
        if after or loop:
            out.append(toks[i].line)
    return out


def check_k8(crates, root, r):
    hits = {k: [] for k in K8_RULES}
    for c in sorted(crates.values(), key=lambda x: x.name):
        if c.layer != "app":
            continue
        skip = test_only_files(c)
        sfs = [source_file(c, f) for f in source_files(c) if f not in skip]
        flow = any(row[0] == "StepFlow" for sf in sfs for row in _impl_rows(sf.toks))
        for k, where in _k8_hits(c, sfs, flow):
            hits[k].append(where)
    try:
        ceiling = json.loads((Path(root) / K8_FILE).read_text())
    except (OSError, ValueError):
        ceiling = {}
    for k, why in K8_RULES.items():
        n, cap = len(hits[k]), ceiling.get(k, 0)
        if n > cap:
            for where in hits[k]:
                r.add("K8", where, f"{K8_KIND[k]}: {why} (rule {k}: {n} hits, the ceiling in {K8_FILE} is {cap}; counts only fall)")
        elif n < cap:
            r.notes.append(f"K8 rule {k} ({K8_KIND[k]}): {n} hits, below the ceiling {cap}: lower it in {K8_FILE}")


# V30 (04 §12.6.7): keys go to the focused field by the one route from the root. A page that has not
# moved onto it builds its field with `KeyFn::root()`, or its passphrase with `pass_model(`, the
# wrapper that declares no route (its keys still reach `Root::input` by page). Each such site is a
# hit, held by a ratchet to zero in `tools/lint-layers-v30.json`.
V30_FILE = "tools/lint-layers-v30.json"


def check_v30(crates, root, r):
    hits = []
    for c in sorted(crates.values(), key=lambda x: x.name):
        if c.layer != "app":
            continue
        skip = test_only_files(c)
        for f in source_files(c):
            if f in skip:
                continue
            sf = source_file(c, f)
            toks = sf.rest
            hits += [f"{sf.where}:{t.line}" for i, t in enumerate(toks) if _seq(toks, i, ("KeyFn", "::", "root", "("))]
            hits += [
                f"{sf.where}:{t.line}"
                for i, t in enumerate(toks)
                if _seq(toks, i, ("pass_model", "(")) and not (i > 0 and toks[i - 1].text == "fn")
            ]
    try:
        cap = json.loads((Path(root) / V30_FILE).read_text()).get("root", 0)
    except (OSError, ValueError):
        cap = 0
    n = len(hits)
    if n > cap:
        for where in hits:
            r.add("V30", where, f"missing route: a field whose keys are not on the route (`KeyFn::root()` or `pass_model(`: {n} hits, the ceiling in {V30_FILE} is {cap}; counts only fall)")
    elif n < cap:
        r.notes.append(f"V30: {n} hits, below the ceiling {cap}: lower it in {V30_FILE}")


# NAV (03 A48, `docs/FLOW-CONTAINER.md`): a step flow's Back and Open are the runner's. A flow that
# names `Navigation::Own` (the default, by leaving `NAVIGATION` out) writes its own `back` and
# `open`; each such `impl StepFlow for` in an app crate's library code is a hit, held per crate by a
# ratchet in `tools/lint-layers-nav.json` (counts only fall, a new flow is a crate or a count that
# is not there). A flow on the runner says `const NAVIGATION: ... = Navigation::Runner(go)`.
NAV_FILE = "tools/lint-layers-nav.json"


def _own_flows(toks):
    """The line of each `impl .. StepFlow for ..` whose body does not name `Navigation::Runner`."""
    out = []
    for i, t in enumerate(toks):
        if t.text != "StepFlow" or i + 1 >= len(toks) or toks[i + 1].text != "for":
            continue
        k = i - 1
        while k >= 0 and toks[k].text not in ("impl", "{", "}", ";"):
            k -= 1
        if k < 0 or toks[k].text != "impl":
            continue
        j = i + 2
        while j < len(toks) and toks[j].text != "{":
            j += 1
        depth, end = 0, j
        while end < len(toks):
            depth += toks[end].text == "{"
            depth -= toks[end].text == "}"
            if depth == 0:
                break
            end += 1
        if not any(_seq(toks, m, ("Navigation", "::", "Runner")) for m in range(j, min(end, len(toks)))):
            out.append(t.line)
    return out


def check_nav(crates, root, r):
    hits = {}
    for c in sorted(crates.values(), key=lambda x: x.name):
        if c.layer != "app":
            continue
        skip = test_only_files(c)
        for f in source_files(c):
            if f in skip:
                continue
            sf = source_file(c, f)
            for line in _own_flows(sf.rest):
                hits.setdefault(c.name, []).append(f"{sf.where}:{line}")
    try:
        caps = json.loads((Path(root) / NAV_FILE).read_text()).get("crates", {})
    except (OSError, ValueError):
        caps = {}
    for name in sorted(set(hits) | set(caps)):
        got, cap = hits.get(name, []), caps.get(name, 0)
        if len(got) > cap:
            for where in got:
                r.add("NAV", where, f"a step flow on `Navigation::Own`: its Back and Open are the runner's (`Navigation::Runner(go)`, 03 A48) ({name}: {len(got)} flows, the ceiling in {NAV_FILE} is {cap}; counts only fall)")
        elif len(got) < cap:
            r.notes.append(f"NAV {name}: {len(got)} flows, below the ceiling {cap}: lower it in {NAV_FILE}")


# AIDS (`docs/MODES.md` §6.3, `docs/DESKTOP-HOST.md` §3): nothing practice-only is drawn in a
# page. A page hands its Practice aids to the frame through `faraday_present::aids` from its
# `Present::aids` or its flow's `ShowFlow::aids` (a function `aids` in an `impl … Present` or
# `impl … ShowFlow` block); an aid's words used anywhere else in the app layer is a page drawing its
# own sample button. And a composite hands the aids of every page it holds (`Hands`): an arm that
# holds a page calls its `Present::aids`, one that holds none hands `Aids::of_no_page` of what it
# holds, so `Aids::none()` written in an `impl … Hands` block, which would drop a page's aids, is a
# hit too. Each such use is a hit, and there are none.
AID_WORDS = ("use_a_sample", "demo_use_faraday", "samples_aid_short", "scan_sample_psbt",
             "scan_sample_signed_elsewhere")


def _fn_of(toks, o):
    """The name of the `fn` whose body's brace opens at `o`, or ''."""
    if toks[o].text != "{":
        return ""
    for k in range(o - 1, max(-1, o - 120), -1):
        if toks[k].text in (";", "}", "{"):
            return ""
        if toks[k].kind == "id" and toks[k].text == "fn" and k + 1 < len(toks):
            return toks[k + 1].text
    return ""


def _impl_head(toks, o):
    """The identifiers of the `impl` header whose body's brace opens at `o`, or None."""
    if toks[o].text != "{":
        return None
    for k in range(o - 1, max(-1, o - 200), -1):
        if toks[k].text in (";", "}", "{"):
            return None
        if toks[k].kind == "id" and toks[k].text == "impl":
            return {t.text for t in toks[k + 1:o] if t.kind == "id"}
    return None


def _in_impl_of(toks, encl, i, traits):
    """Whether token `i` is inside an `impl` block of one of `traits`."""
    return any((_impl_head(toks, o) or set()) & traits for o in _ancestors(encl, i))


def _in_aids_impl(toks, encl, i):
    """Whether token `i` is inside a function `aids` of an `impl … Present` or `impl … ShowFlow`."""
    return any(_fn_of(toks, o) == "aids" and _in_impl_of(toks, encl, o, {"Present", "ShowFlow"})
               for o in _ancestors(encl, i))


def _stmt_mentions(toks, i, word):
    """Whether the statement ending at token `i` names `word` in the 40 tokens before it."""
    for k in range(i - 1, max(-1, i - 40), -1):
        if toks[k].text in (";", "{", "}"):
            return False
        if toks[k].kind == "id" and toks[k].text == word:
            return True
    return False


def check_aids(crates, root, r):
    for c in sorted(crates.values(), key=lambda x: x.name):
        if c.layer != "app":
            continue
        skip = test_only_files(c)
        for f in source_files(c):
            if f in skip:
                continue
            sf = source_file(c, f)
            if sf.where.endswith("faraday-present/src/aids.rs"):
                continue
            toks = sf.rest
            encl = _enclosing(toks)
            for i, t in enumerate(toks):
                if (t.kind == "id" and t.text == "Aids" and i + 2 < len(toks) and toks[i + 1].text == "::"
                        and toks[i + 2].text in ("none", "new", "default") and _in_impl_of(toks, encl, i, {"Hands"})):
                    r.add("AIDS", f"{sf.where}:{t.line}", f"`Aids::{toks[i + 2].text}` in a composite's `Hands`: an arm that holds a page hands that page's `Present::aids`, one that holds none `Aids::of_no_page`")
                    continue
                # The strip is built in one place, faraday-online's `strip`, from the aids of what the
                # product's root shows; a product calls that, and nothing else builds one.
                if (c.name not in ("faraday-online", "faraday-strip") and t.kind == "id" and t.text == "Strip"
                        and i + 2 < len(toks) and toks[i + 1].text == "::" and toks[i + 2].text == "present"):
                    r.add("AIDS", f"{sf.where}:{t.line}", "`Strip::present(` outside faraday-online: the strip is built by `faraday_online::strip` from the aids of what the root shows")
                    continue
                if (c.name not in ("faraday-online", "faraday-strip") and t.text == "host" and i > 0
                        and toks[i - 1].text == "." and i + 1 < len(toks) and toks[i + 1].text == "("
                        and _stmt_mentions(toks, i, "Strip")):
                    r.add("AIDS", f"{sf.where}:{t.line}", "the strip's `.host(` outside faraday-online: the strip is built by `faraday_online::strip`")
                    continue
                if (c.role != "product" and t.kind == "id" and t.text == "faraday_online" and i + 3 < len(toks)
                        and toks[i + 1].text == "::" and toks[i + 2].text == "strip" and toks[i + 3].text == "("):
                    r.add("AIDS", f"{sf.where}:{t.line}", "`faraday_online::strip(` outside a product: only a product's root builds the strip")
                    continue
                if t.kind != "id" or t.text not in AID_WORDS or i == 0 or toks[i - 1].text != ".":
                    continue
                if _in_aids_impl(toks, encl, i):
                    continue
                r.add("AIDS", f"{sf.where}:{t.line}", f"a Practice aid's words (`{t.text}`) outside a `Present::aids` or `ShowFlow::aids`: a page hands its aids to the frame (`faraday_present::aids`) and draws none itself")


# ---------------------------------------------------------------------------------------------

# K9 (01 §6.4): the component rules. "A screen declares; templates place and fill; components draw."
# Each is a ratchet per crate from today's count in `tools/lint-layers-k9.json`, as K8's are but
# per crate: a crate's count above its ceiling fails, and one below it fails until the ceiling is
# lowered in the same change. Each is a "missing component" (a screen draws or holds something
# itself instead of with the component that owns it) or, for a way in a page fills, "not
# template-owned". K9 is its own rule (not K8's g to k) because rules d and e read the kit's
# source too and K8 reads the app layer's alone.
K9_FILE = "tools/lint-layers-k9.json"
K9_RULES = {
    "a": "pass-field-outside: a passphrase held in a `SecretText` or text box field of its own, built as a `PassModel` or `PassView`, or filtered to printable ASCII, outside `faraday-pass-field` and `faraday-present`'s `pass_model`: a typed passphrase is held, filtered and drawn by the pass field alone",
    "b": "form-list-outside: a hand list of two or more key forms (under any enum or row type) outside the forms registry and the ways-in part: a list of forms is `Form::ALL` or an opener's forms",
    "c": "way-in-outside: a way in to a key (a form or Other forms press, Type the words, Type, Scan beside them, or a `WaysInModel`/`WayModel` filled) built in an app crate outside the ways-in part",
    "d": "accent-in-status: text in the accent (`Role::Primary`) in or beside a status, tag, chip or badge: accent text is for presses only and a status is a tag in its container's colours",
    "e": "fact-in-outline: `Ui::pill` or `Ui::pill_in`, or the pill atom's `draw`, an outlined label that takes no press: a fact is a tag",
    "f": "own-fp-or-btc: a `fn` named `fp_text` or `btc`, a `.to_btc()` call or the format `\"{}.{:08}\"` in an app crate: a fingerprint and an amount are the kit's `fp_text` and `btc` (`faraday_organisms::`), spelled one way on every screen",
    "g": "reveal-outside: the device check's answer named `Cleared`, or a `reveal::Answer` made (`Answer::cleared`), in a feature crate: a reveal is the kernel's reveal part (`faraday_kernel::reveal`), which takes the answer to its own ask alone; the feature's message carries `reveal::Answer` and only a composite or root makes one",
    "h": "own-mask: a bullet (`•`, `\\u{2022}`) in a literal, the name `MASK`, a `RevealModel` built, or a secret drawn by hand (`Shown::secret` anywhere but a field's own `text`, which holds what is typed), in a feature crate: a secret is masked and shown by the reveal part's drawing (`faraday_present::reveal::block`, `qr_block`, the kit's `Block::Reveal`)",
    "i": "own-confirm-sheet: the wallet confirmation sheet's hold (`wallet_confirm_hold`) named in an app crate outside `faraday-present`: the sheet is `faraday-present`'s `confirm`, which a flow declares (`ShowFlow::confirm_line`) and the fill places",
    "j": "own-vault-keys: an open vault's key records read (`.vault_keys()`) in an app crate outside `faraday-present`: the open vaults' key rows are `faraday-present`'s `vault_keys`, which looks them up and draws them",
    "l": "own-empty-line: a `Block::Heading` whose string is a \"nothing here\" line (a name with `no`, `none` or `nothing` as a word), in an app crate: what a list says while it has nothing in it is the kit's empty state (`Block::List`, `Block::Empty`, `EmptyModel`: a line and the ways that start the list, DESIGN §4.14, K21), which no screen builds itself",
    "m": "own-field: a `FieldModel { .. }` filled in an app crate outside `faraday-present`: a plain typed field is `faraday_present::text_field_model`, built from the text-field part's read view, so its caret, selection, key route and press-to-place are the part's and no screen fills them wrong (a secret typed is `pass_field_model`)",
    "n": "own-button-or-row: a `ButtonModel { .. }` or `RowModel { .. }` struct literal in an app crate: a button is `ButtonModel::new` (with `faraday_present::button` where the one gate offers it) and a row is `RowModel::info`, `pick` or `opens`, so a new screen cannot get a button's offer or a row's kind wrong",
    "o": "own-refusal-line: a `Block::Refused` in an app crate: a step's refusal is the flow's `ShowFlow::failure`, which the step-flow template stands at the step's foot (04 §12.6.2), so no card draws one; what stays counted is a field's own line, until the content organism draws it from the field's model",
    "p": "own-put-words: a vault's refusal of a put worded by hand (`PutRefusal::Holds` or `PutRefusal::AsksFirst` named) in an app crate outside `faraday-present`: what a refused put says, the open vault's name and the way to a vault where none is open are `faraday_present::vault_put`'s, so a secret saved into a vault reads one way on every screen",
    "k": "own-paragraph: a `Block::Para` in an app crate outside the guide's own crates: a working screen carries labels, values and actions in one line each (DESIGN §2.1), and what explains is in the guide (`docs/guide/`); a warning is a `Block::Caution` and a fact a `Block::Fact`",
}  # fmt: skip
# Shapes of g and h no crate is allowed, whatever its ceiling: a feature that makes its own answer
# opens its reveal without the device check, and the kit's mask by name is a hand-built mask.
K9_ZERO = {"g0": "g", "h0": "h"}
K9_KIND = {"n": "missing component", "o": "missing component", "p": "missing component", "a": "missing component", "b": "missing component", "c": "not template-owned", "d": "missing component", "e": "missing component", "f": "missing component", "g": "missing component", "h": "missing component", "i": "missing component", "j": "missing component", "k": "missing component", "l": "missing component", "m": "missing component"}
# What stays outside the rules, each said once. a: fn parameters (a copy passed in, not a held
# field); the variants of the top-level `msg.rs`'s enums and the fields of the kernel's `shared/`
# (a message's or a job's copy, moved on from the pass field by `take`); the pass field's own crate and `faraday-present`, which
# maps the pass field's read view to the kit's model. b: the forms registry and the ways-in part
# (its openers are the lists). c: the ways-in part itself and a `match` arm or pattern that handles
# the press. d and e: `#[cfg(test)]` code, which the reader drops. f: the kit and core, which own
# the spelling. g and h read the crates whose role is `feature` (or `owner`) alone: the kernel, the
# present crate, the parts, the composites that route the answer and the products are none of them;
# h counts a `Shown::secret` but a field's `text` (a typed secret is the field's, and the pass field's);
# g leaves out `faraday-devices`, the device check that answers, and `faraday-vaults`, the vault
# composite that routes its own gates. i and j read the app layer but `faraday-present`, whose
# `confirm` and `vault_keys` own the sheet and the rows. Doc comments are not read.
K9_PASS_NAME = re.compile(r"^(\w*pass\w*|\w*passphrase\w*|\w*password\w*|\w*phrase|pp|again)$", re.I)
K9_TAG_PARTS = ("tag", "tags", "status", "chip", "chips", "badge", "badges")
K9_FORMS = ("Words", "Slip39", "Codex32", "Xor", "Krux", "Xprv", "HexSeed", "SeedQr")
K9_HELD = ("SecretText", "TextBox")
K9_WAYS_IN_CRATE = "faraday-ways-in"
K9_FORMS_CRATE = "faraday-forms"
K9_PRESENT_CRATE = "faraday-present"
K9_KERNEL_CRATE = "faraday-kernel"
K9_WAY_MODELS = ("WayModel", "WaysInModel")
K9_REVEAL_ROLES = ("feature", "owner")
K9_REVEAL_EXEMPT = ("faraday-devices", "faraday-vaults")
K9_BULLETS = ("\u2022", "\\u{2022}")
K9_WAY_PRESSES = ("Form", "OtherForms", "TypeWords", "TypeIt", "Type")
K9_NOT_FORMS = ("App", "Tool")
K9_ASCII_ENDS = {("' '", "'~'"), ("'\\x20'", "'\\x7e'"), ("32", "126"), ("0x20", "0x7e"), ("0x20", "126"), ("32", "0x7e")}


def _in_fn_params(toks, encl, i):
    """Is token `i` inside a `fn`'s parameter list?"""
    o = encl[i]
    if o < 0 or toks[o].text != "(":
        return False
    for k in range(o - 1, max(-1, o - 40), -1):
        if toks[k].text in (";", "{", "}"):
            return False
        if toks[k].kind == "id" and toks[k].text == "fn":
            return True
    return False


def _enclosing(toks):
    """For each token, the index of the innermost bracket that opens before it (-1 at the top)."""
    out, stack = [], []
    for i, t in enumerate(toks):
        out.append(stack[-1] if stack else -1)
        if t.kind == "p" and t.text in "([{":
            stack.append(i)
        elif t.kind == "p" and t.text in ")]}" and stack:
            stack.pop()
    return out


def _is_pattern_at(toks, j):
    """After a path ending at token `j-1`, with its argument list if any: does `=>` or `|` follow?"""
    if j < len(toks) and toks[j].text == "(":
        j = lex._match_close(toks, j) + 1
    while j < len(toks) and toks[j].text == ")":
        j += 1
    return j < len(toks) and toks[j].text in ("=>", "|", "if")


def _head_of(toks, o, kw):
    """The name after `kw` (`struct`, `enum`, `fn`) in the item whose bracket opens at `o`, or ''."""
    for k in range(o - 1, max(-1, o - 40), -1):
        if toks[k].text in (";", "}", "{"):
            return ""
        if toks[k].kind == "id" and toks[k].text == kw and k + 1 < len(toks):
            return toks[k + 1].text
    return ""


def _ancestors(encl, i):
    o = encl[i]
    while o >= 0:
        yield o
        o = encl[o]


def _parts(name):
    return [p.lower() for p in re.findall(r"[A-Z]?[a-z0-9]+|[A-Z]+(?![a-z])", name)]


def _type_span(toks, j):
    """The tokens of a type or value from `j` to the `,` `}` `)` that closes it (and that token's text)."""
    depth, k = 0, j
    while k < len(toks):
        x = toks[k]
        if x.kind == "p" and x.text in "([{":
            depth += 1
        elif x.kind == "p" and x.text in ")]}":
            if depth == 0:
                return toks[j:k], x.text
            depth -= 1
        elif x.kind == "p" and x.text in (",", "=", ";") and depth == 0:
            return toks[j:k], x.text
        k += 1
    return toks[j:k], ""


def _type_alias_at(toks, i):
    """`type Name<..> = ty;` at `i`: (Name, the tokens of ty), or None."""
    if toks[i].text != "type" or i + 1 >= len(toks) or toks[i + 1].kind != "id":
        return None
    k = i + 2
    while k < len(toks) and toks[k].text not in ("=", ";", "{"):
        k += 1
    if k >= len(toks) or toks[k].text != "=":
        return None
    return toks[i + 1].text, _type_span(toks, k + 1)[0]


def _held_names(sf):
    """The names that stand for `SecretText` or a text box in a file: the types, `use ... as` renames
    and `type X = ...;` aliases."""
    held = set(K9_HELD)
    held |= {n for n, p in sf.amap.items() if p and p[-1] in K9_HELD}
    for i, t in enumerate(sf.rest):
        alias = _type_alias_at(sf.rest, i)
        if alias and any(x.text in held for x in alias[1]):
            held.add(alias[0])
    return held


def _k9_local_names(sfs, targets):
    """Every name the crate's files give a type in `targets`: the type itself, a `use ... as` rename
    or a re-export of one (`pub use ... as X`, then `use crate::X`), and a `type X = ...;` alias."""
    names = set(targets)
    for _ in range(3):
        for sf in sfs:
            names |= {n for n, p in sf.amap.items() if p and p[-1] in names}
            for i, t in enumerate(sf.rest):
                alias = _type_alias_at(sf.rest, i)
                if alias and any(x.text in names for x in alias[1]):
                    names.add(alias[0])
    return names


def _k9_doc_says_pass(sf, line):
    """Does the doc comment directly above source line `line` say it holds a passphrase?"""
    try:
        lines = sf.f.read_text(encoding="utf-8", errors="replace").splitlines()
    except OSError:
        return False
    k, text = line - 2, ""
    while 0 <= k < len(lines) and lines[k].strip().startswith(("///", "#[")):
        text += lines[k]
        k -= 1
    return bool(re.search(r"\b(a|the|its) passphrase\b(?! card)", text.lower()))


def _k9_ascii_shape(toks, i):
    """Does a printable-ASCII range (`' '..='~'`, `'\\x20'..='\\x7e'`, `32..=126`) or `is_ascii_graphic` start at `i`?"""
    t = toks[i]
    if t.kind == "id" and t.text == "is_ascii_graphic":
        return True
    if t.kind in ("chr", "num") and i + 2 < len(toks) and toks[i + 1].text in ("..", "..="):
        e = i + 3 if toks[i + 1].text == ".." and toks[i + 2].text == "=" else i + 2
        return e < len(toks) and (t.text.lower(), toks[e].text.lower()) in K9_ASCII_ENDS
    return False


def _k9_pass_near(toks, line, span=3):
    return any(x.kind == "id" and "pass" in x.text.lower() for x in toks if line - span <= x.line <= line + span)


def _k9_a(c, sfs):
    """Rule a: a passphrase held, built as the kit's field model or filtered outside the pass field."""
    out = []
    kernel = c.name == K9_KERNEL_CRATE
    helpers = {}
    models, views = _k9_local_names(sfs, ("PassModel",)), _k9_local_names(sfs, ("PassView",))
    for sf in sfs:
        encl = _enclosing(sf.rest)
        for i in range(len(sf.rest)):
            if _k9_ascii_shape(sf.rest, i):
                for o in _ancestors(encl, i):
                    name = _head_of(sf.rest, o, "fn")
                    if name:
                        helpers.setdefault(name, []).append((sf, sf.rest[i].line))
                        break
    for sf in sfs:
        toks, held, encl = sf.rest, _held_names(sf), None
        encl = _enclosing(toks)
        rel = _rel(sf.f, c.dir / "src")
        for i, t in enumerate(toks):
            where = f"{sf.where}:{t.line}"
            if _k9_ascii_shape(toks, i) and _k9_pass_near(toks, t.line):
                out.append(("a", where))
            if t.kind == "id" and t.text in helpers and i + 1 < len(toks) and toks[i + 1].text == "(" and (i == 0 or toks[i - 1].text != "fn") and _k9_pass_near(toks, t.line):
                out.append(("a", where))
            if t.kind != "id":
                continue
            if t.text in models and i + 1 < len(toks) and toks[i + 1].text == "{":
                out.append(("a", where))
            elif t.text in views and i + 2 < len(toks) and toks[i + 1].text == "::" and toks[i + 2].text in ("dots", "revealed", "public"):
                out.append(("a", where))
            is_field = i + 2 < len(toks) and toks[i + 1].text == ":" and toks[i + 2].text != ":"
            by_name = bool(K9_PASS_NAME.match(t.text))
            by_what = is_field and (
                _k9_doc_says_pass(sf, t.line)
                or "pass" in _parts(_head_of(toks, encl[i], "struct") if encl[i] >= 0 and toks[encl[i]].text == "{" else "")
                or any("pass" in _parts(_head_of(toks, a, "enum")) for a in _ancestors(encl, i) if toks[a].text == "{")
            )
            held_field = is_field and (by_name or by_what or t.text == "text")
            tuple_field = t.text == "struct" and i + 2 < len(toks) and toks[i + 2].text == "("
            variant_field = (
                not tuple_field
                and i + 1 < len(toks)
                and toks[i + 1].text == "("
                and encl[i] >= 0
                and toks[encl[i]].text == "{"
                and bool(_head_of(toks, encl[i], "enum"))
                and (
                    _k9_doc_says_pass(sf, t.line)
                    or "pass" in _parts(t.text)
                    or "pass" in _parts(_head_of(toks, encl[i], "enum"))
                )
            )
            if not (held_field or tuple_field or variant_field):
                continue
            span, end = _type_span(toks, i + 2 if held_field or variant_field else i + 3)
            ok_held = held if (not held_field or by_name or by_what) else {"TextBox"}
            held_type = any(
                x.kind == "id" and x.text in ok_held and not (k + 1 < len(span) and span[k + 1].text in ("::", "(", "."))
                for k, x in enumerate(span)
            )
            if not held_type or end not in (",", "}", ")", ""):
                continue
            if held_field and _in_fn_params(toks, encl, i):
                continue
            if kernel and rel.startswith("shared/"):
                continue
            if rel == "msg.rs" and any(_head_of(toks, a, "enum") for a in _ancestors(encl, i)):
                continue
            out.append(("a", where))
    return out


def _k9_b(c, sfs):
    """Rule b: two or more key forms in one list (array, slice, `vec!`, of forms, tuples or rows), under any enum."""
    out = []
    for sf in sfs:
        toks, encl = sf.rest, _enclosing(sf.rest)
        bare = any(g and g[-1] == "Form" for g in lex.globs(sf.uses))
        lists = {}
        for i, t in enumerate(toks):
            if t.kind != "id" or t.text not in K9_FORMS:
                continue
            via = i >= 2 and toks[i - 1].text == "::"
            if via and toks[i - 2].text in K9_NOT_FORMS:
                continue
            if not via and not (bare and (i == 0 or toks[i - 1].text not in (".", "::"))):
                continue
            start = i - 2 if via else i
            if (i + 1 < len(toks) and toks[i + 1].text == "|") or (start >= 1 and toks[start - 1].text == "|"):
                continue
            tops = [o for o in _ancestors(encl, i) if toks[o].text == "[" and not (o > 0 and toks[o - 1].text == "#")]
            if tops:
                lists.setdefault(tops[-1], []).append(t.line)
        out += [("b", f"{sf.where}:{lines[0]}") for lines in lists.values() if len(lines) >= 2]
    return out


def _k9_c(c, sfs):
    """Rule c: a way in built in an app crate: the ways-in presses, Scan beside them, a filled `WaysInModel`."""
    out = []
    way_models = _k9_local_names(sfs, K9_WAY_MODELS)
    for sf in sfs:
        toks = sf.rest
        way_in, scans = False, []
        for i, t in enumerate(toks):
            if t.kind != "id":
                continue
            where = f"{sf.where}:{t.line}"
            full = lex.resolve((t.text,), sf.amap)
            if t.text in way_models and i + 1 < len(toks) and (toks[i + 1].text == "{" or toks[i + 1].text == "::" and i + 2 < len(toks) and toks[i + 2].text == "<"):
                way_in = True
                out.append(("c", where))
                continue
            if not (i + 2 < len(toks) and toks[i + 1].text == "::" and toks[i + 2].kind == "id") or (i > 0 and toks[i - 1].text == "."):
                continue
            variant = toks[i + 2].text
            press_like = full[-1] == "Press"
            if variant == "Form" and press_like and i + 4 < len(toks) and toks[i + 3].text == "(" and toks[i + 4].text == "_":
                continue
            if _is_pattern_at(toks, i + 3):
                continue
            if press_like and variant in K9_WAY_PRESSES:
                way_in = True
                out.append(("c", where))
            elif variant == "Scan" and press_like:
                scans.append(t.line)
        if way_in:
            out += [("c", f"{sf.where}:{line}") for line in scans]
    return out


def _k9_de(c, sfs):
    """Rules d and e, read in the app layer and the kit."""
    out = []
    for sf in sfs:
        toks, encl = sf.rest, _enclosing(sf.rest)
        for i, t in enumerate(toks):
            if t.text == "Role" and i + 2 < len(toks) and toks[i + 1].text == "::" and toks[i + 2].text == "Primary":
                near = any(x.kind == "id" and not x.text.isupper() and set(_parts(x.text)) & set(K9_TAG_PARTS) for x in toks if t.line - 2 <= x.line <= t.line + 2)
                held = any(set(_parts(_head_of(toks, o, "struct") or (toks[o - 1].text if o > 0 and toks[o - 1].kind == "id" else ""))) & set(K9_TAG_PARTS) for o in _ancestors(encl, i) if toks[o].text == "{")
                if near or held:
                    out.append(("d", f"{sf.where}:{t.line}"))
            if t.text in ("pill", "pill_in") and i >= 1 and toks[i - 1].text in (".", "::") and i + 1 < len(toks) and toks[i + 1].text == "(":
                out.append(("e", f"{sf.where}:{t.line}"))
            if t.text == "pill" and i + 3 < len(toks) and toks[i + 1].text == "::" and toks[i + 2].text == "draw" and toks[i + 3].text == "(":
                out.append(("e", f"{sf.where}:{t.line}"))
    return out


def _k9_f(c, sfs):
    """Rule f, read in the app layer: a feature's own fingerprint or amount spelling."""
    out = []
    for sf in sfs:
        toks = sf.rest
        for i, t in enumerate(toks):
            own_fn = t.kind == "id" and t.text in ("fp_text", "btc") and i > 0 and toks[i - 1].text == "fn"
            to_btc = t.text == "to_btc" and i > 0 and toks[i - 1].text == "." and i + 1 < len(toks) and toks[i + 1].text == "("
            eight = t.kind == "str" and "{}.{:08}" in t.text
            if own_fn or to_btc or eight:
                out.append(("f", f"{sf.where}:{t.line}"))
    return out


def _k9_ij(c, sfs):
    """Rules i and j, read in the app layer outside `faraday-present`: a wallet confirmation sheet
    or an open vault's key list built by hand."""
    out = []
    for sf in sfs:
        toks = sf.rest
        for i, t in enumerate(toks):
            if t.kind == "id" and t.text == "wallet_confirm_hold" and i > 0 and toks[i - 1].text == ".":
                out.append(("i", f"{sf.where}:{t.line}"))
            if _seq(toks, i, (".", "vault_keys", "(")):
                out.append(("j", f"{sf.where}:{toks[i + 1].line}"))
    return out


def _k9_gh(c, sfs):
    """Rules g and h, read in a feature crate: the device check's answer matched by hand, a mask
    drawn by hand."""
    out = []
    # Every name the crate gives the device check's answer: a rename, a re-export, a type alias.
    answer = _k9_local_names(sfs, {"Answer"})
    for sf in sfs:
        toks = sf.rest
        model = {"RevealModel"} | {a for a, p in sf.amap.items() if p and p[-1] == "RevealModel"}
        for i, t in enumerate(toks):
            if t.kind == "id" and t.text == "Cleared" and c.name not in K9_REVEAL_EXEMPT:
                out.append(("g", f"{sf.where}:{t.line}"))
            # `Answer::cleared(g)`, or the qualified `<path::Answer>::cleared(g)`.
            made = t.text == "cleared" and i >= 2 and toks[i - 1].text == "::" and (
                toks[i - 2].text in answer or (toks[i - 2].text == ">" and i >= 3 and toks[i - 3].text in answer)
            )
            if made and c.name not in K9_REVEAL_EXEMPT:
                out.append(("g0", f"{sf.where}:{t.line}"))
            if t.kind == "id" and t.text == "MASK":
                out.append(("h0", f"{sf.where}:{t.line}"))
            if t.kind in ("str", "chr") and any(b in t.text for b in K9_BULLETS):
                out.append(("h", f"{sf.where}:{t.line}"))
            # `Shown::secret(..)` drawn as a fact's value or a row's: a secret shown by hand, outside
            # the reveal part. A field's `text: Shown::secret(..)` is what is typed, not shown.
            if _seq(toks, i, ("Shown", "::", "secret")) and not (
                i >= 2 and toks[i - 1].text == ":" and toks[i - 2].text == "text"
            ):
                out.append(("h", f"{sf.where}:{t.line}"))
            if t.kind == "id" and t.text in model and i + 1 < len(toks) and (
                toks[i + 1].text == "{" or (toks[i + 1].text == "::" and i + 2 < len(toks) and toks[i + 2].text == "new")
            ):
                out.append(("h", f"{sf.where}:{t.line}"))
    return out


# Rule k reads every app crate but the guide's own, whose paragraphs are the guide's text.
K9_GUIDE_CRATES = ("faraday-guide-sheet", "faraday-starter-guide")


def _k9_k(c, sfs):
    """Rule k: a `Block::Para` named in an app crate outside the guide's."""
    out = []
    if c.name in K9_GUIDE_CRATES:
        return out
    for sf in sfs:
        toks = sf.rest
        for i, t in enumerate(toks):
            if _seq(toks, i, ("Block", "::", "Para")):
                out.append(("k", f"{sf.where}:{t.line}"))
    return out


K9_FIELD_MODEL = "FieldModel"


def _k9_m(c, sfs):
    """Rule m: a `FieldModel` struct literal (under any name the crate gives the type)."""
    out = []
    names = _k9_local_names(sfs, (K9_FIELD_MODEL,))
    for sf in sfs:
        toks = sf.rest
        for i, t in enumerate(toks):
            if t.kind != "id" or t.text not in names or i + 1 >= len(toks) or toks[i + 1].text != "{":
                continue
            before = toks[i - 1].text if i > 0 else ""
            if before in ("struct", "impl", "for", "enum", "type", "use"):
                continue
            out.append(("m", f"{sf.where}:{t.line}"))
    return out


K9_BUTTON_ROW = ("ButtonModel", "RowModel")


def _k9_n(c, sfs):
    """Rule n: a `ButtonModel` or `RowModel` struct literal (under any name the crate gives the type)."""
    out = []
    names = _k9_local_names(sfs, K9_BUTTON_ROW)
    for sf in sfs:
        toks = sf.rest
        for i, t in enumerate(toks):
            if t.kind != "id" or t.text not in names or i + 1 >= len(toks) or toks[i + 1].text != "{":
                continue
            before = toks[i - 1].text if i > 0 else ""
            if before in ("struct", "impl", "for", "enum", "type", "use"):
                continue
            out.append(("n", f"{sf.where}:{t.line}"))
    return out


def _k9_o(c, sfs):
    """Rule o: a `Block::Refused` (any path ending so) in library code."""
    out = []
    for sf in sfs:
        toks = sf.rest
        for i, t in enumerate(toks):
            if t.kind == "id" and t.text == "Refused" and i >= 2 and toks[i - 1].text == "::" and toks[i - 2].text == "Block":
                out.append(("o", f"{sf.where}:{t.line}"))
    return out


def _k9_p(c, sfs):
    """Rule p: `PutRefusal::Holds` or `PutRefusal::AsksFirst` named: a put's refusal worded by hand."""
    out = []
    for sf in sfs:
        toks = sf.rest
        for i, t in enumerate(toks):
            if t.kind == "id" and t.text in ("Holds", "AsksFirst") and i >= 2 and toks[i - 1].text == "::" and toks[i - 2].text == "PutRefusal":
                out.append(("p", f"{sf.where}:{t.line}"))
    return out


K9_NONE_WORD = re.compile(r"(^|_)(no|none|nothing)(_|$)")


def _k9_l(c, sfs):
    """Rule l: a `Block::Heading` whose string is named for nothing being there."""
    out = []
    for sf in sfs:
        toks = sf.rest
        for i, t in enumerate(toks):
            if not _seq(toks, i, ("Block", "::", "Heading", "(")):
                continue
            depth = 1
            for j in range(i + 4, min(i + 24, len(toks))):
                x = toks[j].text
                depth += (x == "(") - (x == ")")
                if depth == 0:
                    break
                if toks[j - 1].text == "." and toks[j].kind == "id" and K9_NONE_WORD.search(x):
                    out.append(("l", f"{sf.where}:{t.line}"))
                    break
    return out


def _k9_hits(c, sfs):
    """(rule letter, where) for each K9 hit in one crate's library code."""
    out = _k9_de(c, sfs)
    if c.layer == "app":
        out += _k9_f(c, sfs)
        out += _k9_k(c, sfs)
        out += _k9_l(c, sfs)
        out += _k9_n(c, sfs)
        out += _k9_o(c, sfs)
        if c.name != K9_PRESENT_CRATE:
            out += _k9_m(c, sfs)
            out += _k9_p(c, sfs)
        if c.role in K9_REVEAL_ROLES:
            out += _k9_gh(c, sfs)
        if c.name not in (PASS_FIELD_CRATE, K9_PRESENT_CRATE):
            out += _k9_a(c, sfs)
        elif c.name == K9_PRESENT_CRATE:
            out += [h for h in _k9_a(c, sfs) if not _k9_present_ok(sfs, h)]
        if c.name not in (K9_WAYS_IN_CRATE, K9_FORMS_CRATE):
            out += _k9_b(c, sfs)
        if c.name != K9_PRESENT_CRATE:
            out += _k9_ij(c, sfs)
        if c.name == K9_PRESENT_CRATE:
            out += [h for h in _k9_c(c, sfs) if not _k9_present_ok(sfs, h, ("ways_model",))]
        elif c.name != K9_WAYS_IN_CRATE:
            out += _k9_c(c, sfs)
    return out


def _k9_present_ok(sfs, hit, names=("pass_model", "pass_model_keyed", "pass_field_model")):
    """`faraday-present` maps a part's read view to the kit's model: its `pass_model`, `pass_model_keyed` and
    `pass_field_model` stay outside rule a, its `ways_model` outside rule c."""
    where = hit[1]
    for sf in sfs:
        if where.startswith(sf.where + ":") and sf.f.name == "help.rs":
            toks = sf.rest
            line = int(where.rsplit(":", 1)[1])
            return any(
                t.text in names and i > 0 and toks[i - 1].text == "fn" and t.line <= line <= _fn_end_line(toks, i)
                for i, t in enumerate(toks)
            )
    return False


def _fn_end_line(toks, i):
    k = i
    while k < len(toks) and toks[k].text != "{":
        k += 1
    return toks[lex._match_close(toks, k)].line if k < len(toks) else toks[i].line


def check_k9(crates, root, r):
    hits = {k: {} for k in [*K9_RULES, *K9_ZERO]}
    for c in sorted(crates.values(), key=lambda x: x.name):
        if c.layer not in ("app", "kit"):
            continue
        skip = test_only_files(c)
        sfs = [source_file(c, f) for f in source_files(c) if f not in skip]
        for k, where in _k9_hits(c, sfs):
            if c.layer == "kit" and k not in "de":
                continue
            hits[k].setdefault(c.name, []).append(where)
    try:
        ceiling = json.loads((Path(root) / K9_FILE).read_text())
    except (OSError, ValueError):
        ceiling = {}
    for k, why in K9_RULES.items():
        caps = ceiling.get(k, {}) if isinstance(ceiling.get(k), dict) else {}
        for name in sorted(set(hits[k]) | set(caps)):
            wheres, cap = hits[k].get(name, []), caps.get(name, 0)
            n = len(wheres)
            if n > cap:
                for where in wheres:
                    r.add("K9", where, f"{K9_KIND[k]}: {why} (rule {k}, {name}: {n} hits, the ceiling in {K9_FILE} is {cap}; counts only fall)")
            elif n < cap:
                r.add("K9", K9_FILE, f"rule {k}, {name}: {n} hits, below the ceiling {cap}: lower it in {K9_FILE} in this change")
    for z, k in K9_ZERO.items():
        for name, wheres in sorted(hits[z].items()):
            for where in wheres:
                r.add("K9", where, f"{K9_KIND[k]}: {K9_RULES[k]} (rule {k}, {name}: {len(wheres)} hits of a shape whose ceiling is 0 in every crate)")


# ---------------------------------------------------------------------------------------------

# D5 (01 §2.4): a key's fingerprint, origin and derivation path are written by their one owner,
# `faraday_bip::origin` (`Fingerprint`, `Path`, `KeyOrigin`), and never beside it. A string literal
# in a crate's library code that writes a path by hand (it starts `m/` and holds a `{`, as
# `format!("m/{}'/…")` or a wording template does) or a value as eight hex digits (`{:08x}`, the
# way a fingerprint is written by hand) is a hit outside the owner's file. Each crate's count is a
# ratchet in `tools/lint-layers-d5.json`, as K9's are: above its ceiling fails, below it fails until
# the ceiling is lowered in the same change. Tools are not counted.
D5_FILE = "tools/lint-layers-d5.json"
D5_OWNER = "core/faraday-bip/src/origin.rs"
D5_WHY = "a path written `m/{…}` or a value written `{:08x}` by hand: a fingerprint, a key origin and a derivation path are written by `faraday_bip::origin` (`Fingerprint`, `Path`, `KeyOrigin`)"


def _d5_hit(text):
    return (text.startswith("m/") and "{" in text) or bool(re.search(r"\{[A-Za-z0-9_.]*:0?8[xX]\}", text))


def check_d5(crates, root, r):
    hits = {}
    for c in sorted(crates.values(), key=lambda x: x.name):
        if c.layer == "tool":
            continue
        skip = test_only_files(c)
        for f in source_files(c):
            if f in skip:
                continue
            sf = source_file(c, f)
            if sf.where == D5_OWNER:
                continue
            for t in sf.toks:
                if t.kind == "str" and _d5_hit(t.text):
                    hits.setdefault(c.name, []).append(f"{sf.where}:{t.line}")
    try:
        ceiling = json.loads((Path(root) / D5_FILE).read_text())
    except (OSError, ValueError):
        ceiling = {}
    for name in sorted(set(hits) | set(ceiling)):
        wheres, cap = hits.get(name, []), ceiling.get(name, 0)
        n = len(wheres)
        if n > cap:
            for where in wheres:
                r.add("D5", where, f"{D5_WHY} ({name}: {n} hits, the ceiling in {D5_FILE} is {cap}; counts only fall)")
        elif n < cap:
            r.add("D5", D5_FILE, f"{name}: {n} hits, below the ceiling {cap}: lower it in {D5_FILE} in this change")


# ---------------------------------------------------------------------------------------------


# V28 (04 §12.6.4): no out a press makes is dropped. A `Route::Drop` in an app crate's routing is a
# hit unless its arm carries a `// quiet: <reason>` comment (a stale press of a control not drawn,
# or an out no press makes). The rest are held by a ratchet per crate in `tools/lint-layers-v28.json`,
# each a press of a way not built, to be wired or left out of its page's model.
V28_FILE = "tools/lint-layers-v28.json"


def _v28_arm_start(toks, i):
    """The index of the first token of the match arm (or block) that holds token i."""
    depth = 0
    j = i - 1
    while j >= 0:
        t = toks[j].text
        if t in (")", "]"):
            depth += 1
        elif t in ("(", "["):
            depth -= 1
            if depth < 0:
                break
        elif t == "}":
            if depth == 0:
                break
            depth += 1
        elif t == "{":
            if depth == 0:
                break
            depth -= 1
        elif t == "," and depth == 0:
            break
        j -= 1
    return j + 1


def check_v28(crates, root, r):
    hits = {}
    for c in sorted(crates.values(), key=lambda x: x.name):
        if c.layer != "app":
            continue
        skip = test_only_files(c)
        for f in source_files(c):
            if f in skip:
                continue
            sf = source_file(c, f)
            toks = sf.rest
            try:
                lines = f.read_text(encoding="utf-8", errors="replace").splitlines()
            except OSError:
                continue
            for i, t in enumerate(toks):
                if not _seq(toks, i, ("Route", "::", "Drop")):
                    continue
                if i + 3 < len(toks) and toks[i + 3].text == "=>":
                    continue
                first = toks[_v28_arm_start(toks, i)].line
                lo = first
                while lo > 1 and lines[lo - 2].strip().startswith("//"):
                    lo -= 1
                if any("quiet:" in ln for ln in lines[lo - 1 : t.line]):
                    continue
                hits.setdefault(c.name, []).append(f"{sf.where}:{t.line}")
    try:
        caps = json.loads((Path(root) / V28_FILE).read_text()).get("crates", {})
    except (OSError, ValueError):
        caps = {}
    for name in sorted(set(hits) | set(caps)):
        got, cap = hits.get(name, []), caps.get(name, 0)
        if len(got) > cap:
            for where in got:
                r.add("V28", where, f"a press's out dropped without a `// quiet: <reason>` ({name}: {len(got)} hits, the ceiling in {V28_FILE} is {cap}; counts only fall)")
        elif len(got) < cap:
            r.notes.append(f"V28 {name}: {len(got)} hits, below the ceiling {cap}: lower it in {V28_FILE}")


# CAM (04 §12.6, the camera's holder; 06 §6.2): no route drops a camera hold. A `Route::Drop` in an
# app crate whose arm names a `Camera(` variant is refused, with no ceiling and no `quiet:` way out:
# a composite records the child that holds the camera, and the frame the top of the path.
def check_cam(crates, root, r):
    for c in sorted(crates.values(), key=lambda x: x.name):
        if c.layer != "app":
            continue
        skip = test_only_files(c)
        for f in source_files(c):
            if f in skip:
                continue
            sf = source_file(c, f)
            toks = sf.rest
            for i in range(len(toks)):
                if not _seq(toks, i, ("Route", "::", "Drop")):
                    continue
                if i + 3 < len(toks) and toks[i + 3].text == "=>":
                    continue
                start = _v28_arm_start(toks, i)
                if any(_seq(toks, j, ("Camera", "(")) for j in range(start, i)):
                    r.add("CAM", f"{sf.where}:{toks[i].line}", "a camera hold dropped: the composite records which child holds the camera and the frame the top (06 §6.2); no route drops one")


# STICK (04 §12.6, device facts): `Facts::stick_in()` is the one predicate for a stick in the way.
# A statement in an app or kit crate outside the kernel that reads `sticks.attached` and
# `sticks.listed.is_empty()` together is a copy of it, held by a ratchet per crate in
# `tools/lint-layers-stick.json` (counts only fall).
STICK_FILE = "tools/lint-layers-stick.json"


def _stick_copies(toks):
    """The lines of the statements that read `sticks.attached` and `sticks.listed.is_empty()`."""
    bounds = {";", "{", "}"}
    found = []
    i = 0
    n = len(toks)
    while i < n:
        lo = i
        while i < n and toks[i].text not in bounds:
            i += 1
        attached = any(_seq(toks, j, ("sticks", ".", "attached")) for j in range(lo, i))
        listed = any(_seq(toks, j, ("sticks", ".", "listed", ".", "is_empty")) for j in range(lo, i))
        if attached and listed:
            found.append(toks[lo].line if lo < n else 0)
        i += 1
    return found


def check_stick(crates, root, r):
    hits = {}
    for c in sorted(crates.values(), key=lambda x: x.name):
        if c.layer not in ("app", "kit") or c.name == "faraday-kernel":
            continue
        skip = test_only_files(c)
        for f in source_files(c):
            if f in skip:
                continue
            sf = source_file(c, f)
            for line in _stick_copies(sf.rest):
                hits.setdefault(c.name, []).append(f"{sf.where}:{line}")
    try:
        caps = json.loads((Path(root) / STICK_FILE).read_text()).get("crates", {})
    except (OSError, ValueError):
        caps = {}
    for name in sorted(set(hits) | set(caps)):
        got, cap = hits.get(name, []), caps.get(name, 0)
        if len(got) > cap:
            for where in got:
                r.add("STICK", where, f"a copy of `Facts::stick_in()`: read the one predicate ({name}: {len(got)} hits, the ceiling in {STICK_FILE} is {cap}; counts only fall)")
        elif len(got) < cap:
            r.notes.append(f"STICK {name}: {len(got)} hits, below the ceiling {cap}: lower it in {STICK_FILE}")


# GATE (SECURITY-MODEL, "A stick plugged in while a vault is open"): with a stick in nothing
# secret is typed, entered, made, loaded or shown, and the shared pieces hold it (the passphrase
# field, the secret text field and the word grid, the key-making part, the reveal's device check,
# the runtime's hide at a stick's arrival and its input route, the device's Pull sheet, the key
# boundary). Every crate under `app/` that asks `stick_in()`, `may_load_keys()` or `no_stick()`
# itself is counted, the shared pieces' own calls included (each piece and each feature has its
# ceiling in `tools/lint-layers-gate.json`), so a new gate anywhere in the app is refused until it
# is named there; counts only fall as gates move onto the shared pieces.
GATE_FILE = "tools/lint-layers-gate.json"


def _gate_calls(toks):
    """The lines of the calls `.stick_in()`, `.may_load_keys()` and `.no_stick()`."""
    return [
        toks[j].line
        for j in range(len(toks))
        if any(_seq(toks, j, (".", name, "(")) for name in ("stick_in", "may_load_keys", "no_stick"))
    ]


def check_gate(crates, root, r):
    hits = {}
    for c in sorted(crates.values(), key=lambda x: x.name):
        if not c.rel.startswith("app/"):
            continue
        skip = test_only_files(c)
        for f in source_files(c):
            if f in skip:
                continue
            sf = source_file(c, f)
            for line in _gate_calls(sf.rest):
                hits.setdefault(c.name, []).append(f"{sf.where}:{line}")
    try:
        caps = json.loads((Path(root) / GATE_FILE).read_text()).get("crates", {})
    except (OSError, ValueError):
        caps = {}
    for name in sorted(set(hits) | set(caps)):
        got, cap = hits.get(name, []), caps.get(name, 0)
        if len(got) > cap:
            for where in got:
                r.add("GATE", where, f"a stick gate of the crate's own: the shared pieces hold it ({name}: {len(got)} hits, the ceiling in {GATE_FILE} is {cap}; counts only fall)")
        elif len(got) < cap:
            r.notes.append(f"GATE {name}: {len(got)} hits, below the ceiling {cap}: lower it in {GATE_FILE}")


# WAIT (03 §8.1, A25): a late answer is dropped by the kernel's `Waiting` and `WaitingSet`, which keep the
# count, refuse an answer of before a reset (`carry`) and end at a lock; a feature that counts its own
# gives up all three, and a count forgotten at a rebuilt state lets a late answer land on the wrong
# screen. What counts, in the library code of every crate under `app/` (the file `handle.rs` of the
# kernel, where `Waiting` counts, excepted; tests are left out):
#   a) a call `.wrapping_add(1)`: the way a hand ticket, round or ask number is stepped (a counter that is
#      no ticket, such as a pane or an edit count, is counted too: it falls when it moves onto a kernel
#      type or is named in the ceilings' reason);
#   b) a field of a struct or an enum variant named `ticket` or ending `_ticket` whose type is `u32`,
#      `u64` or an `Option` of one: the number an answer carries back (the kernel's `Ticket` is not one);
#   c) a field of type `Option<AskId>`: the ask a feature waits on kept by hand beside, or instead of,
#      `Waiting`.
# A function's parameter, a `let` and a struct literal are not fields. Each crate has a ceiling in
# `tools/lint-layers-waits.json`; a crate over its ceiling is refused at each hit, and counts only fall as
# the features move onto `Waiting` and `WaitingSet`.
WAIT_FILE = "tools/lint-layers-waits.json"
WAIT_OWNER = ("faraday-kernel", "src/handle.rs")
_WAIT_NUMBERS = ("u32", "u64")


def _wait_hits(toks):
    """The lines of the hand tickets in `toks`: (a), (b) and (c) above."""
    found = []
    encl = _enclosing(toks)
    for i, t in enumerate(toks):
        if _seq(toks, i, (".", "wrapping_add", "(", "1", ")")):
            found.append(t.line)
            continue
        if t.kind != "id" or i + 2 >= len(toks) or toks[i + 1].text != ":" or encl[i] < 0 or toks[encl[i]].text != "{":
            continue
        if i > 0 and toks[i - 1].text in ("let", "mut", "|", "&"):
            continue
        ty = []
        for tok in toks[i + 2 : i + 8]:
            ty.append(tok.text)
            if tok.text in (",", "}"):
                break
        else:
            continue
        ty = ty[:-1]
        counted = (t.text == "ticket" or t.text.endswith("_ticket")) and (
            ty in (["u32"], ["u64"], ["Option", "<", "u32", ">"], ["Option", "<", "u64", ">"])
        )
        if counted or ty == ["Option", "<", "AskId", ">"]:
            found.append(t.line)
    return found


def check_waits(crates, root, r):
    hits = {}
    for c in sorted(crates.values(), key=lambda x: x.name):
        if not c.rel.startswith("app/"):
            continue
        skip = test_only_files(c)
        for f in source_files(c):
            if f in skip:
                continue
            sf = source_file(c, f)
            if (c.name, "src/" + sf.where.split("/src/", 1)[-1]) == WAIT_OWNER:
                continue
            for line in _wait_hits(sf.rest):
                hits.setdefault(c.name, []).append(f"{sf.where}:{line}")
    try:
        caps = json.loads((Path(root) / WAIT_FILE).read_text()).get("crates", {})
    except (OSError, ValueError):
        caps = {}
    for name in sorted(set(hits) | set(caps)):
        got, cap = hits.get(name, []), caps.get(name, 0)
        if len(got) > cap:
            for where in got:
                r.add("WAIT", where, f"a ticket or ask number kept by hand: use `Waiting` or `WaitingSet` ({name}: {len(got)} hits, the ceiling in {WAIT_FILE} is {cap}; counts only fall)")
        elif len(got) < cap:
            r.notes.append(f"WAIT {name}: {len(got)} hits, below the ceiling {cap}: lower it in {WAIT_FILE}")


# WIPE (`docs/KEYS.md` §4): a secret type wipes through faraday-crypto's derive, `#[derive(Wipe)]`,
# which writes its `Zeroize`, its `Drop` and a `Debug` that prints the name alone, so a new type
# cannot forget one of them. A hand-written `impl Drop for` whose body names `zeroize` or `Zeroize`
# is a hit outside test code. Today's are held by a ratchet per crate in `tools/lint-layers-wipe.json`,
# and counts only fall as the types move onto the derive. Not caught: a hand `Drop` that wipes
# through a function of another name.
WIPE_FILE = "tools/lint-layers-wipe.json"
WIPE_WORDS = ("zeroize", "Zeroize")


def _hand_wipes(toks):
    """The lines of each `impl … Drop for …` whose body names `zeroize` or `Zeroize`."""
    out = []
    for i, t in enumerate(toks):
        if t.kind != "id" or t.text != "impl":
            continue
        j, depth, drop = i + 1, 0, False
        while j < len(toks) and not (toks[j].text in ("{", ";") and depth == 0):
            tj = toks[j]
            depth += (tj.text == "<") - (tj.text == ">")
            if depth == 0 and tj.kind == "id" and tj.text == "Drop" and j + 1 < len(toks) and toks[j + 1].text == "for":
                drop = True
            j += 1
        if not drop or j >= len(toks) or toks[j].text != "{":
            continue
        close = lex._match_close(toks, j)
        if any(toks[k].text in WIPE_WORDS for k in range(j + 1, close)):
            out.append(t.line)
    return out


def check_wipe(crates, root, r):
    hits = {}
    for c in sorted(crates.values(), key=lambda x: x.name):
        skip = test_only_files(c)
        for f in source_files(c):
            if f in skip:
                continue
            sf = source_file(c, f)
            hits.setdefault(c.name, []).extend(f"{sf.where}:{line}" for line in _hand_wipes(sf.toks))
    try:
        ceiling = json.loads((Path(root) / WIPE_FILE).read_text())
    except (OSError, ValueError):
        ceiling = {}
    for name in sorted(set(hits) | {k for k in ceiling if k != "notes"}):
        got, cap = hits.get(name, []), ceiling.get(name, 0)
        if len(got) > cap:
            for where in got:
                r.add("WIPE", where, f"a hand-written `Drop` that zeroizes: derive `faraday_crypto::Wipe` instead ({name}: {len(got)} hits, the ceiling in {WIPE_FILE} is {cap}; counts only fall)")
        elif len(got) < cap:
            r.notes.append(f"WIPE {name}: {len(got)} hits, below the ceiling {cap}: lower it in {WIPE_FILE}")


# INTAKE (docs/AUDIT.md, faraday-intake: "Reads every scan, paste and file first"): what a scan, a
# paste or a file is, is decided once, in faraday-intake, so two features cannot read the same bytes
# two ways and an audit reads one crate. A crate under `app/` that names a reader of faraday-codec or
# faraday-bip itself (a classifier, a parser of what arrives: the paths in INTAKE_READERS, called or
# imported, outside test code; a wallet policy built from a description the app made is no reading
# of what arrived) is counted against its ceiling in `tools/lint-layers-intake.json`, and
# counts only fall as the readings move into the intake. Not caught: a reader reached through
# another crate's re-export or wrapper, and `str::parse` into a type of `bitcoin`.
INTAKE_FILE = "tools/lint-layers-intake.json"
INTAKE_READERS = {
    "faraday_codec": [
        ("classify", "classify"), ("classify", "is_compact_seedqr"), ("classify", "looks_like_entries"),
        ("seedqr", "from_digits"), ("seedqr", "from_entropy"),
        ("kef", "recognize"), ("kef", "base43_decode"), ("kef", "base32_decode"), ("kef", "base64_decode"),
        ("vault_file", "is_vault_file"), ("vault_file", "is_older_kdbx"), ("vault_file", "kdbx_major"),
        ("otpauth", "is_otpauth"), ("ur", "is_ur"), ("ur", "decode_single"),
        ("bip21", "parse"), ("bolt11", "decode"), ("bolt12", "decode"), ("pieces", "read"),
        ("address_text", "find"),
    ],
    "faraday_bip": [
        ("codex32", "Codex32", "parse"), ("bip39", "Mnemonic", "parse"), ("slip39", "Share", "parse"),
        ("base64", "decode"), ("base64", "starts_like_psbt"), ("base58", "decode"), ("base58", "decode_check"),
        ("slip132", "key_facts"), ("slip132", "network_kind"),
        ("policy", "PolicyKey", "parse"), ("address", "is_address_prefix"),
    ],
}


def _intake_reader(p):
    """Whether a resolved path names a reader of `INTAKE_READERS`: its crate, and its last segments."""
    if not p or p[0] not in INTAKE_READERS:
        return False
    return any(len(p) > len(tail) and tuple(p[-len(tail):]) == tail for tail in INTAKE_READERS[p[0]])


def check_intake(crates, root, r):
    hits = {}
    for c in sorted(crates.values(), key=lambda x: x.name):
        if not c.rel.startswith("app/"):
            continue
        skip = test_only_files(c)
        # A test module's own children (`src/tests/*.rs` under `#[cfg(test)] mod tests;`) are test code too.
        under = [s.parent / s.stem for s in skip]
        for f in source_files(c):
            if f in skip or any(d in f.parents for d in under):
                continue
            sf = source_file(c, f)
            hits.setdefault(c.name, []).extend(f"{sf.where}:{line}" for _, line in sf.hits_pred(_intake_reader))
    try:
        caps = json.loads((Path(root) / INTAKE_FILE).read_text()).get("crates", {})
    except (OSError, ValueError):
        caps = {}
    for name in sorted(set(hits) | set(caps)):
        got, cap = hits.get(name, []), caps.get(name, 0)
        if len(got) > cap:
            for where in got:
                r.add("INTAKE", where, f"a scan, paste or file read by a feature: ask faraday-intake, the one classifier ({name}: {len(got)} hits, the ceiling in {INTAKE_FILE} is {cap}; counts only fall)")
        elif len(got) < cap:
            r.notes.append(f"INTAKE {name}: {len(got)} hits, below the ceiling {cap}: lower it in {INTAKE_FILE}")


# ANCH (04 §2, V17, V19; 09 §4.2): every anchor a screen draws is declared once, and no two crates
# share one. An `Anchor` is a scope and a number; a kept scroll, a fade and a laid fact key on it, so two
# crates that draw the same anchor share one's kept state, and an anchor the crate's `ANCHORS` does not
# list is one no one can see numbered twice. A crate's `ANCHORS` holds each anchor it draws, as a literal
# or as a `const` of the crate; an anchor whose number is worked out (a scroll per round, a key per
# device) is declared by one entry of its scope. Refused: an anchor drawn and not declared, one declared
# twice (in one crate or two), and one scope used by two crates. Nothing is held by a ratchet: a miss is
# refused outright.


# The roles whose anchors are declared in an `ANCHORS`; the kit's and the kernel's own scopes are only owned.
ANCH_ROLES = ("feature", "composite", "product")


def _anchor_literals(toks):
    """Each `Anchor { scope: .., n: .. }` literal of `toks` as (line, scope or None, n or None, index
    just past it); `n` is None when it is worked out, and `scope` is None when it is not a string."""
    out = []
    for i, t in enumerate(toks):
        if t.text != "Anchor" or t.kind != "id" or i + 3 >= len(toks) or toks[i + 1].text != "{":
            continue
        if toks[i + 2].text != "scope" or toks[i + 3].text != ":":
            continue
        close = lex._match_close(toks, i + 1)
        body = toks[i + 4 : close]
        scope = body[0].text if len(body) > 1 and body[0].kind == "str" and body[1].text == "," else None
        n = None
        field = body[2:] if scope is not None else []
        if len(field) >= 3 and field[0].text == "n" and field[1].text == ":":
            value = [x for x in field[2:] if x.text != ","] if field[-1].text == "," else field[2:]
            if len(value) == 1 and value[0].kind == "num":
                digits = value[0].text.replace("_", "")
                n = int(digits) if digits.isdigit() else None
        out.append((t.line, scope, n, close + 1))
    return out


def _anchors_list(toks):
    """The elements of `pub const ANCHORS: &[Anchor] = &[..];` as token lists, or None."""
    for i, t in enumerate(toks):
        if t.text == "ANCHORS" and i > 0 and toks[i - 1].text == "const":
            j = i
            while j < len(toks) and toks[j].text != "=":
                j += 1
            k = j + 1
            while k < len(toks) and toks[k].text != "[":
                k += 1
            close = lex._match_close(toks, k)
            elems, cur, depth = [], [], 0
            for x in toks[k + 1 : close]:
                if x.kind == "p" and x.text in "([{":
                    depth += 1
                elif x.kind == "p" and x.text in ")]}":
                    depth -= 1
                if x.text == "," and depth == 0:
                    elems.append(cur)
                    cur = []
                else:
                    cur.append(x)
            if cur:
                elems.append(cur)
            return elems
    return None


def check_anchors(crates, root, r):
    owner = {}  # scope -> {crate name: first place}
    declared = {}  # (scope, n) -> [(crate name, where)]
    for c in sorted(crates.values(), key=lambda x: x.name):
        if c.layer not in ("app", "kit", "runtime", "adapter"):
            continue
        skip = test_only_files(c)
        files = [f for f in source_files(c) if f not in skip]
        consts, lits, lists = {}, [], []  # a const's name -> [(scope, n, stem)], every literal, each list's elements
        for f in files:
            sf = source_file(c, f)
            toks = sf.toks
            found = _anchor_literals(toks)
            for line, scope, n, end in found:
                where = f"{sf.where}:{line}"
                lits.append((where, scope, n))
                if scope:
                    owner.setdefault(scope, {}).setdefault(c.name, where)
                if scope is None and c.role in ANCH_ROLES:
                    r.add("ANCH", where, "an anchor whose scope is not a string literal: it is declared by its scope, written out")
            for i, t in enumerate(toks):
                if t.text == "const" and i + 3 < len(toks) and toks[i + 1].kind == "id" and toks[i + 2].text == ":" and toks[i + 3].text == "Anchor":
                    got = [x for x in found if x[3] > i and x[0] >= t.line]
                    if got and got[0][1]:
                        consts.setdefault(toks[i + 1].text, []).append((got[0][1], got[0][2], f.stem, f.parent.name, f))
            elems = _anchors_list(toks)
            if elems is not None:
                lists.append((sf.where, toks, elems, f))
        if not lists:
            for where, scope, n in lits:
                if scope and c.role in ANCH_ROLES:
                    r.add("ANCH", where, f"an anchor drawn and not declared: {c.name} has no `pub const ANCHORS`")
            continue
        mine = []  # (scope, n or None, where)
        for where, toks, elems, lf in lists:
            for el in elems:
                el = [x for x in el if x.kind != "doc"]
                if not el:
                    continue
                lit = _anchor_literals(el)
                if lit:
                    mine.append((lit[0][1], lit[0][2], f"{where}"))
                    continue
                ids = [x.text for x in el if x.kind == "id"]
                name = ids[-1] if ids else ""
                cand = consts.get(name, [])
                if len(ids) > 1:
                    cand = [x for x in cand if ids[-2] in (x[2], x[3])]
                else:
                    cand = [x for x in cand if x[4] == lf] or cand  # a bare name: this file's, else one `use`d
                if not cand:
                    r.add("ANCH", where, f"an entry of ANCHORS that is neither an `Anchor` literal nor a `const` of {c.name} (`{' '.join(x.text for x in el)}`)")
                for scope, n, _, _, _ in cand:
                    mine.append((scope, n, where))
        have = {}
        for scope, n, where in mine:
            if scope is None or n is None:
                continue
            if (scope, n) in have:
                r.add("ANCH", where, f"anchor ({scope}, {n}) declared twice in {c.name}'s ANCHORS")
            have[(scope, n)] = where
            declared.setdefault((scope, n), []).append((c.name, where))
            owner.setdefault(scope, {}).setdefault(c.name, where)
        scopes = {s for s, _ in have}
        if c.role not in ANCH_ROLES:
            continue
        for where, scope, n in lits:
            if scope is None or scope in ("",):
                continue
            if n is None:
                if scope not in scopes:
                    r.add("ANCH", where, f"anchor scope {scope} drawn with a number worked out and not declared: {c.name}'s ANCHORS holds no entry of that scope")
            elif (scope, n) not in have:
                r.add("ANCH", where, f"anchor ({scope}, {n}) drawn and not declared in {c.name}'s ANCHORS")
    for (scope, n), who in sorted(declared.items()):
        crates_of = sorted({w[0] for w in who})
        if len(crates_of) > 1:
            r.add("ANCH", who[1][1], f"anchor ({scope}, {n}) declared by {' and '.join(crates_of)}: two crates share one kept scroll and fade")
    for scope, who in sorted(owner.items()):
        if len(who) > 1:
            first = sorted(who.items())[1]
            r.add("ANCH", first[1], f"anchor scope {scope} is used by {' and '.join(sorted(who))}: one scope belongs to one crate")


# PUB (03 §3.1, A14, A45): the kernel's `public_domain!` is the explicit list of the domain's types
# that are `Public` without a mirror. Adding one is a security-relevant edit: each listed type is
# resolved through the kernel file's `use`s to its definition in its domain crate, and refused when
# it (or a type of its own crate it holds, three deep) names a secret type of
# `tools/secret-names.txt` in a field's type, derives `Wipe`, `Zeroize` or `ZeroizeOnDrop`, or
# implements `Wipe` or `ZeroizeOnDrop`; a type the lint cannot find is refused too. The compiler refuses a
# `ZeroizeOnDrop` type at the list itself.
SECRET_NAMES = HERE / "secret-names.txt"
PUB_WIPES = {"Wipe", "Zeroize", "ZeroizeOnDrop"}


def _secret_names():
    try:
        lines = SECRET_NAMES.read_text().splitlines()
    except OSError:
        return []
    return [x.strip() for x in lines if x.strip() and not x.startswith("#")]


def _is_secret_name(name, names):
    return any(name == n or (n.endswith("*") and name.startswith(n[:-1]) and len(name) > len(n) - 1) for n in names)


def _listed_public(toks):
    """The names `public_domain!( .. )` lists, with their lines."""
    for i in range(len(toks) - 2):
        if toks[i].text == "public_domain" and toks[i + 1].text == "!" and toks[i + 2].text == "(":
            if i > 0 and toks[i - 1].text == "macro_rules":
                continue
            close = lex._match_close(toks, i + 2)
            return [(t.text, t.line) for t in toks[i + 3 : close] if t.kind == "id"]
    return []


def _type_words(kind, body):
    """The names in type position of a definition's body: not a variant's name, not a field's, not
    an attribute's."""
    out, depth, i = [], 0, 0
    while i < len(body):
        t = body[i]
        if t.text == "#" and i + 1 < len(body) and body[i + 1].text == "[":
            i = lex._match_close(body, i + 1) + 1
            continue
        if t.text in ("(", "[", "{", "<"):
            depth += 1
        elif t.text in (")", "]", "}", ">"):
            depth -= 1
        elif t.kind == "id" and t.text not in ("pub", "crate", "super", "self", "in", "dyn", "impl", "mut", "const"):
            named = i + 1 < len(body) and body[i + 1].text == ":"
            variant = kind == "enum" and depth == 0
            if not named and not variant:
                out.append(t.text)
        i += 1
    return out


def _definitions(c, name):
    """(attribute words, type words) of each `struct`, `enum` or `type` named `name` in `c`, whether
    the crate implements a wipe for that name, and the paths a `use … as name` there stands for."""
    defs, wipes, via = [], False, []
    for f in source_files(c):
        toks = read_toks(f)
        # A file that never writes the name defines, wipes and re-exports nothing under it.
        if not any(t.text == name for t in toks):
            continue
        toks = lex.drop_test_items(toks)
        uses, _ = lex.split_uses(toks)
        for u in uses:
            if u.name == name and u.path and u.path[-1] != "*":
                via.append(tuple(u.path))
        for i in range(len(toks) - 1):
            t = toks[i]
            if t.kind == "id" and t.text in ("struct", "enum", "type") and toks[i + 1].text == name:
                a = i
                while a > 0 and toks[a - 1].text in ("pub", "(", ")", "crate", "super"):
                    a -= 1
                attrs = []
                while a > 1 and toks[a - 1].text == "]":
                    o, depth = a - 1, 0
                    while o > 0:
                        depth += toks[o].text == "]"
                        depth -= toks[o].text == "["
                        if depth == 0:
                            break
                        o -= 1
                    attrs += [x.text for x in toks[o:a]]
                    a = o - 1 if o > 0 and toks[o - 1].text == "#" else o
                j = i + 2
                while j < len(toks) and toks[j].text not in ("{", "(", ";", "="):
                    j += 1
                if j < len(toks) and toks[j].text in ("{", "("):
                    body = toks[j + 1 : lex._match_close(toks, j)]
                elif j < len(toks) and toks[j].text == "=":
                    k = j
                    while k < len(toks) and toks[k].text != ";":
                        k += 1
                    body = toks[j + 1 : k]
                else:
                    body = []
                defs.append((attrs, _type_words(t.text, body)))
            if t.kind == "id" and t.text == "for" and toks[i + 1].text == name and i > 0 and toks[i - 1].text in ("Wipe", "ZeroizeOnDrop"):
                wipes = True
    return defs, wipes, via


def _public_why(crates, c, name, names, seen, depth=0):
    """Why the type `name` of crate `c` may not be `Public`, or None."""
    if (c.name, name) in seen or depth > 3:
        return None
    seen.add((c.name, name))
    defs, wipes, via = _definitions(c, name)
    if wipes:
        return f"`{name}` implements a wipe"
    if not defs:
        by_ident = {x.ident: x for x in crates.values()}
        for path in via:
            owner = by_ident.get(path[0], c)
            if path[0] in by_ident or path[0] not in ("std", "core", "alloc"):
                return _public_why(crates, owner, path[-1], names, seen, depth)
        return None if depth else f"no `struct`, `enum` or `type` `{name}` in {c.name}"
    for attrs, words in defs:
        if "derive" in attrs and any(a in PUB_WIPES for a in attrs):
            return f"`{name}` derives a wipe"
        for word in words:
            if _is_secret_name(word, names):
                return f"`{name}` holds `{word}`, a secret type"
        for word in dict.fromkeys(words):
            if word[:1].isupper() and word != name:
                why = _public_why(crates, c, word, names, seen, depth + 1)
                if why:
                    return f"`{name}` holds {why}"
    return None


def check_public(crates, root, r):
    kernel = next((c for c in crates.values() if c.name == "faraday-kernel"), None)
    if kernel is None:
        return
    names = _secret_names()
    by_ident = {c.ident: c for c in crates.values()}
    for f in source_files(kernel):
        sf = source_file(kernel, f)
        listed = _listed_public(sf.toks)
        for name, line in listed:
            if _is_secret_name(name, names):
                r.add("PUB", f"{sf.where}:{line}", f"`{name}` is a secret type: no secret is `Public` (A14)")
                continue
            path = sf.amap.get(name)
            owner = by_ident.get(path[0]) if path else None
            if owner is None:
                r.add("PUB", f"{sf.where}:{line}", f"`{name}` in `public_domain!` is not imported from a domain crate of the workspace: the list names each type by its `use`, so the lint can read it (A14)")
                continue
            why = _public_why(crates, owner, path[-1], names, set())
            if why:
                r.add("PUB", f"{sf.where}:{line}", f"`{name}` may not be `Public`: {why} (A14; adding to `public_domain!` is a security-relevant edit)")


# ALLOW (03 A26, A32): a feature marks which of its presses Practice and a busy wait refuse, in
# `Feature::allow` (or `StepFlow::allow`), and the kernel refuses them with the one line. The
# default takes every message, so each `impl Feature` or `impl StepFlow` of the app without its own
# `fn allow` is counted against the crate's ceiling in `tools/lint-layers-allow.json` (counts only
# fall), until every feature says it.
ALLOW_FILE = "tools/lint-layers-allow.json"


def _unmarked_impls(toks):
    """The lines of each `impl Feature for` or `impl StepFlow for` block without a `fn allow`."""
    out = []
    for i, t in enumerate(toks):
        if not (t.kind == "id" and t.text == "impl"):
            continue
        j = i + 1
        while j < len(toks) and toks[j].text not in ("{", ";", "for"):
            j += 1
        if j >= len(toks) or toks[j].text != "for" or toks[j - 1].text not in ("Feature", "StepFlow"):
            continue
        b = j
        while b < len(toks) and toks[b].text not in ("{", ";"):
            b += 1
        if b >= len(toks) or toks[b].text != "{":
            continue
        if "allow" not in _fn_bodies(toks, b + 1, lex._match_close(toks, b)):
            out.append(t.line)
    return out


def check_allow(crates, root, r):
    hits = {}
    for c in sorted(crates.values(), key=lambda x: x.name):
        if not c.rel.startswith("app/") or c.role == "kernel":
            continue
        skip = test_only_files(c)
        for f in source_files(c):
            if f in skip:
                continue
            sf = source_file(c, f)
            for line in _unmarked_impls(sf.toks):
                hits.setdefault(c.name, []).append(f"{sf.where}:{line}")
    try:
        caps = json.loads((Path(root) / ALLOW_FILE).read_text()).get("crates", {})
    except (OSError, ValueError):
        caps = {}
    for name in sorted(set(hits) | set(caps)):
        got, cap = hits.get(name, []), caps.get(name, 0)
        if len(got) > cap:
            for where in got:
                r.add("ALLOW", where, f"a feature that does not say which presses Practice and a busy wait refuse: write `fn allow`, a match over its messages ({name}: {len(got)} unmarked, the ceiling in {ALLOW_FILE} is {cap}; counts only fall)")
        elif len(got) < cap:
            r.notes.append(f"ALLOW {name}: {len(got)} unmarked, below the ceiling {cap}: lower it in {ALLOW_FILE}")


# DOMAIN (A45): a refusal whose type is a domain's is worded by that domain's one table in
# `faraday-present`, never by an arm of a feature's own. An arm counts when its pattern names a
# variant of a domain error type below (through whatever `use ... as` name the file gave it) and its
# body says words (reads `EN`, `Text`, `Line` or a strings field `s.`/`st.`). `update`, `state` and
# `msg` modules form no text (A46) and are not read; the presentation crate and the kernel hold the
# tables. Held by a ratchet per crate in `tools/lint-layers-domain.json` (counts only fall).
DOMAIN_FILE = "tools/lint-layers-domain.json"
DOMAIN_TYPES = (
    (("faraday_kernel", "vaults", "PutRefusal"), "a vault's put refusal: `faraday_present::vault_put::put_words`"),
    (("faraday_psbt", "Error"), "a PSBT's refusal: `faraday_present::psbt_error_words`"),
    (("faraday_psbt", "Reason"), "a PSBT input's reason: `faraday_present::psbt_reason_words`"),
    (("faraday_psbt", "musig", "Error"), "a PSBT's MuSig reason: `faraday_present::psbt_reason_words`"),
    (("faraday_psbt", "verify", "Unchecked"), "a signature a PSBT did not check: `faraday_present::psbt_unchecked_words`"),
    (("faraday_port", "system", "Reason"), "a system reason: `faraday_present::system_reason_words`"),
    (("faraday_keys", "Refusal"), "a key's refusal: `faraday_present::refused::refusal_words`"),
    (("faraday_vault", "file", "Error"), "a vault file's error: `faraday_present::vault_error`"),
    (("faraday_vault", "kdbx", "Error"), "a vault file's error: `faraday_present::vault_error`"),
    (("faraday_ots", "Error"), "a time-stamp's refusal: `faraday_present::ots_error_words`"),
    (("faraday_files", "Kind"), "a stick's or file's failure: its words are the `faraday_files::Failed`'s own, said where it was made"),
)  # fmt: skip
DOMAIN_NOT_READ = ("faraday-present", "faraday-kernel")
DOMAIN_FORMS_NO_TEXT = ("update", "state", "msg")


def _domain_of(path):
    """The domain type a resolved path names a variant of: its label, or None."""
    for ty, label in DOMAIN_TYPES:
        if len(path) == len(ty) + 1 and path[: len(ty)] == ty:
            return label
    return None


def _arm_head_start(toks, arrow):
    """The index where the arm whose `=>` is at `arrow` begins: just after the `,` or the opening
    `{` of its match, or the block that ended the arm before it."""
    depth = 0
    j = arrow - 1
    while j >= 0:
        t = toks[j]
        if t.kind == "p":
            if t.text in (")", "]", "}"):
                depth += 1
                if t.text == "}" and depth == 1:
                    # A block that ended the arm before this one is preceded by its `=>`.
                    k = j
                    d = 0
                    while k >= 0:
                        if toks[k].kind == "p" and toks[k].text in (")", "]", "}"):
                            d += 1
                        elif toks[k].kind == "p" and toks[k].text in ("(", "[", "{"):
                            d -= 1
                            if d == 0:
                                break
                        k -= 1
                    if k > 0 and toks[k - 1].text == "=>":
                        return j + 1
            elif t.text in ("(", "[", "{"):
                if depth == 0:
                    return j + 1
                depth -= 1
            elif t.text == "," and depth == 0:
                return j + 1
        j -= 1
    return 0


def _arm_body(toks, arrow):
    """The tokens of the arm's body after the `=>` at `arrow`."""
    i = arrow + 1
    if i < len(toks) and toks[i].text == "{":
        return toks[i : lex._match_close(toks, i) + 1]
    depth = 0
    j = i
    while j < len(toks):
        t = toks[j]
        if t.kind == "p":
            if t.text in ("(", "[", "{"):
                depth += 1
            elif t.text in (")", "]", "}"):
                if depth == 0:
                    break
                depth -= 1
            elif t.text == "," and depth == 0:
                break
        j += 1
    return toks[i:j]


def _says_words(body):
    for k, t in enumerate(body):
        if t.kind == "id" and t.text in ("EN", "Text", "Line"):
            return True
        if t.kind == "id" and t.text in ("s", "st") and k + 1 < len(body) and body[k + 1].text == ".":
            return True
    return False


def _domain_arms(sf):
    """[(line, label)] of the arms of the file that word a domain error's variants themselves."""
    toks = sf.rest
    found = []
    for a, t in enumerate(toks):
        if t.kind != "p" or t.text != "=>":
            continue
        start = _arm_head_start(toks, a)
        head = toks[start:a]
        label = None
        for p, _ in lex.paths(head):
            label = _domain_of(lex.resolve(p, sf.amap))
            if label:
                break
        if label and _says_words(_arm_body(toks, a)):
            found.append((toks[start].line if start < a else t.line, label))
    return found


def check_domain(crates, root, r):
    hits = {}
    for c in sorted(crates.values(), key=lambda x: x.name):
        if c.layer != "app" or c.name in DOMAIN_NOT_READ:
            continue
        skip = test_only_files(c)
        for f in source_files(c):
            if f in skip or module_of(c, f) in DOMAIN_FORMS_NO_TEXT:
                continue
            sf = source_file(c, f)
            for line, label in _domain_arms(sf):
                hits.setdefault(c.name, []).append((f"{sf.where}:{line}", label))
    try:
        caps = json.loads((Path(root) / DOMAIN_FILE).read_text()).get("crates", {})
    except (OSError, ValueError):
        caps = {}
    for name in sorted(set(hits) | set(caps)):
        got, cap = hits.get(name, []), caps.get(name, 0)
        if len(got) > cap:
            for where, label in got:
                r.add("DOMAIN", where, f"an arm that words a variant of {label} (A45; {name}: {len(got)} hits, the ceiling in {DOMAIN_FILE} is {cap}; counts only fall)")
        elif len(got) < cap:
            r.notes.append(f"DOMAIN {name}: {len(got)} hits, below the ceiling {cap}: lower it in {DOMAIN_FILE}")


def run(meta, root):
    for read in (test_only_files, module_of, source_file):
        read.cache_clear()
    r = Refusals()
    crates = load(meta, root)
    check_metadata(crates, r)
    check_edges(crates, r)
    check_graph(crates, r)
    check_manifests(crates, root, r)
    check_roots(crates, r)
    check_sources(crates, root, r)
    check_k8(crates, root, r)
    check_v30(crates, root, r)
    check_nav(crates, root, r)
    check_anchors(crates, root, r)
    check_aids(crates, root, r)
    check_v28(crates, root, r)
    check_cam(crates, root, r)
    check_stick(crates, root, r)
    check_gate(crates, root, r)
    check_public(crates, root, r)
    check_allow(crates, root, r)
    check_k9(crates, root, r)
    check_d5(crates, root, r)
    check_waits(crates, root, r)
    check_wipe(crates, root, r)
    check_domain(crates, root, r)
    check_intake(crates, root, r)
    run.notes = r.notes
    return crates, r.items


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
            print("lint-layers: cargo metadata failed", file=sys.stderr)
            return 2
        meta = json.loads(p.stdout)
    crates, items = run(meta, args.root)
    for n in run.notes:
        print(f"lint-layers: {n}", file=sys.stderr)
    for rule, where, why in sorted(items, key=lambda x: (x[0], x[1])):
        print(f"{rule}: {where}: {why}")
    if items:
        print(f"lint-layers: {len(items)} refusals over {len(crates)} crates", file=sys.stderr)
        return 1
    print(f"lint-layers: {len(crates)} crates, every layer rule holds")
    return 0


if __name__ == "__main__":
    sys.exit(main())
