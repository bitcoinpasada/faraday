#!/usr/bin/env python3
"""The manifest's checker (docs/CRYPTO-LEARN.md §2 to §7, §10.2).

    check.py check [--inventory FILE] [--all]
        coverage, schema, truth of what an entry names
    check.py --self-test
        the checker over a small fixture manifest and inventory

The inventory is `crypto-inventory`'s JSON lines (tools/costs-lint,
docs/CRYPTO-LEARN.md §4.3), read from FILE or, by default, made by
`cargo run -q --locked -p costs-lint --bin crypto-inventory -- --roots LIST`,
LIST being the roots the manifest names (so a root in a crate that is not
cryptographic is found, with its closure), which costs one read and parse
of every source file. Standard library only
(`tomllib`, Python 3.11).

Schema 5 (docs/ESTABLISHED.md §2.2): each `written_here` piece gives one of the four reasons and
names its decision; each library the actions name is established (a trusted publisher or an
imported audit) or has a `[[not_established]]` entry; both counts only fall.

Schema 6 (docs/spec/10-migration.md §8): what an action names on `main` and `next` does not yet
hold sits in its `[action.on_main]` table (`functions`, `tests`, `screens`). Rule MG10: a path
there is checked at the tag `history/main-2026-11` (it must peel to d89dde5de, MG1) and refused
when it also resolves on `next` or, for a function or a screen, when its file's mapping row
(docs/migration/mapping.toml) is done; a test there is refused when its row is a copy that is
done, since `main`'s tests are not ported (TS4) and their drop rows are done once written. Every
other path is checked on `next`, and coverage is over `next`'s tree only. `code` may name an
`on_main` function, which the generated places write as "on `main`".

A screen on `next` is a crate of the application whose role is `feature` or `composite` (a
page, a flow or a sheet declares itself there, section 04 K22), by its package name; a screen
of `on_main.screens` is a `Screen` variant of `faraday/faraday-core/src/lib.rs` at the tag, or a
Starter page.

Checked places (§3.2): docs/AUDIT.md §1's and §4's crate rows and §1's "written here"
claims against `implementation.written_here`,
every `Reveal` variant named by an action and the count in words (AUDIT, KEYS,
CLAUDE.md), docs/COMPUTE.md §2.3's roots (read at the tag while `next`'s COMPUTE.md has no such
table), the Tools tiles' tags (`app/composites/faraday-tools-area/src/catalog.rs`), and the
ratchet in tools/lint-crypto.counts. A tile's tag and COMPUTE's table are read
from their text; a function that takes `&Compute` counting a `Work` kind is not
checked (the inventory does not record parameters).

The screens list (§9.2) is checked by `gen_how.screens_check`; the Learn pages a screen
opens (§9.1) by a test that is not on `next` yet.
The generated places of §3.1 are written by `docs/crypto/gen.py`; `gen.py check` holds them.

    check.py inventory
        the inventory the manifest's roots ask for, to a file for --inventory
    check.py release
        MG10 before a release: no action has an `on_main` table (docs/spec/10-migration.md §8);
        tools/lint-crosscheck.sh runs it, as `just lint-release` does
"""

import importlib.util
import json
import pathlib
import re
import subprocess
import sys
import tempfile
import tomllib

ROOT = pathlib.Path(__file__).resolve().parents[2]
MANIFEST = "docs/crypto/actions.toml"
GEN = "docs/crypto/gen.py"

STATUSES = {"Deployed", "Complete", "Draft", "Closed", "Informational", "Convention",
            "Proposed Standard", "Internet Standard", "Best Current Practice",
            "Faraday's own", "Not published", "Status not checked"}
KINDS = {"Conservative", "Neutral", "Novel"}
# The cfg a test may sit under and still be built by `just test` on Linux.
CFG_OK = {"cfg(test)", 'cfg(target_pointer_width = "64")', "cfg(unix)",
          'cfg(target_os = "linux")', 'cfg(target_arch = "x86_64")'}

# `main` is read only at this tag, which must peel to FROZEN (docs/spec/10-migration.md §1, MG1).
TAG = "history/main-2026-11"
FROZEN = "d89dde5de"
MAPPING_TOOL = "tools/migration.py"
# What an action names on `main` and `next` does not yet hold (schema 6, 10 §8).
ON_MAIN_KEYS = {"functions", "tests", "screens"}
SESSION = "core/faraday-keys/src/session.rs"
MAIN_SCREENS = "faraday/faraday-core/src/lib.rs"     # at the tag: the Screen enum and its code map
MAIN_STARTER = "faraday/faraday-starter/src/lib.rs"  # at the tag: the Starter's pages
CATALOG = "app/composites/faraday-tools-area/src/catalog.rs"
SCREEN_ROLES = {"feature", "composite"}

TOP_KEYS = {"schema", "standard", "row", "action", "not_crypto", "vector_no_action", "hold",
            "tag_no_standard", "construction", "name_with_digits", "open_item", "library",
            "vector", "not_established"}
# Schema 5 (ESTABLISHED §2): `implementation.written_here` is an array of tables, one per piece
# Faraday writes itself, and `[[not_established]]` lists the libraries that are not established.
# Schema 6 (10 §8): `[action.on_main]`, what an action names on `main` and `next` does not yet hold.
SCHEMA = 6
WHY_VALUES = ("own-specification", "none-established", "does-not-fit", "only-part-used")
WRITTEN_KEYS = {"what", "why", "note", "unfit", "tier", "decision"}
NOT_ESTABLISHED_KEYS = {"crate", "reason", "decision"}
DECISIONS_DIR = "docs/decisions"
AUDITS = "supply-chain/audits.toml"
IMPORTS = "supply-chain/imports.lock"
# What an action's cross-check compares Faraday with (F160, F177, schema 4): an outside
# implementation, an outside one and, for a part (`ours`), one Faraday's authors wrote, or
# only one Faraday's authors wrote.
INDEPENDENCE = {"outside", "outside-and-own", "own"}
INDEPENDENCE_KEYS = {"class", "author", "ours"}
# The tag an action of Faraday's own specification carries until an outside review (F177).
LABELS = {"own specification, not yet reviewed outside Faraday"}
# Who wrote a library an action names (F177): `[library.<name>]`.
LIBRARY_KEYS = {"author"}
# Whose answers a vector folder an action names holds (F177): `[vector.<folder>]`.
VECTOR_KEYS = {"source", "by", "own"}
VECTOR_SOURCES = {"published", "outside", "own"}
# A construction (§18): how a format several actions share is built, drawn on the Cryptography tab.
CONSTRUCTION_KEYS = {"id", "title", "actions", "section"}
SECTION_KEYS = {"heading", "para"}
PARA_KEYS = {"text", "table", "words", "planned", "until", "piece", "does", "instead", "why"}
OPEN_ITEM_KEYS = {"spec", "names"}
NAME_DIGITS_KEYS = {"name", "pattern", "reason"}
HOLD_KEYS = {"action", "check", "case", "decision"}
COUNTS = "tools/lint-crypto.counts"
STANDARD_KEYS = {"name", "status", "checked", "source"}
# A standard may also list `tags`: the spellings a Tools tile names it by (catalog.rs).
STANDARD_OPTIONAL = {"tags"}
# A row describes its own actions (theirs `row` is its id), or other rows' actions it `uses`,
# or none (`no_action`: work not built, or work that computes nothing of its own).
ROW_KEYS = {"id", "section", "what", "completeness", "standard_note", "uses", "no_action",
            "standard", "verified", "own"}
ROW_TEXTS = ("standard", "verified", "own")
STARTER_PAGES = {"write", "confirm", "writing", "done", "start"}
ACTION_KEYS = {"id", "name", "screens_not", "action", "row", "standards", "screens", "functions", "code",
               "novel_rank", "implementation", "checked", "secrets", "limits", "own", "review", "label", "from_step",
               "on_main"}
IMPL_KEYS = {"crate", "libraries", "through", "adds", "written_here"}
CHECKED_KEYS = {"vectors", "tests", "crosscheck", "not_crosschecked", "selftest", "fuzz",
                "fuzz_none", "other", "independence", "against"}
SECRETS_KEYS = {"reveal", "constant_time", "wiped"}
OWN_KEYS = {"text", "kind", "decision"}
# Crates whose closures stop at glue (§4.4): faraday-core's screens and state. On `next` no crate
# has that name, so the rule holds nothing until a crate of `next` needs it.
GLUE_CRATES = {"faraday-core"}


def is_glue_method(r):
    """A method of `Faraday`, the app's top-level state: the glue between areas
    (docs/STRUCTURE-PASS.md §7.3), where a closure in a GLUE_CRATES crate stops
    unless the method is itself a root."""
    return r["name"].startswith("Faraday::")


REVIEW_KEYS = {"places"}


class Errors:
    """Failures, each with a category and, where it belongs to one, an action."""

    def __init__(self):
        self.items = []

    def add(self, cat, msg, action=None):
        self.items.append((cat, action, msg))

    def of(self, action):
        return [e for e in self.items if e[1] == action]


# ---------------------------------------------------------------- inventory

class Inventory:
    def __init__(self, lines):
        self.fns = {}
        self.tests = []
        self.sites = []
        for n, line in enumerate(lines, 1):
            line = line.strip()
            if not line:
                continue
            try:
                r = json.loads(line)
            except ValueError as e:
                raise SystemExit(f"inventory line {n}: not JSON: {e}")
            if r.get("kind") == "fn":
                self.fns[r["id"]] = r
            elif r.get("kind") == "test":
                self.tests.append(r)
            elif r.get("kind") == "call_site":
                self.sites.append(r)
        self.cryptographic = {i for i, r in self.fns.items() if r["rules"]}

    def find_test(self, spec):
        """The test `file::name` names: the inventory's name is module-qualified
        (`tests::name`), so the last segments may stand for it, if only one fits."""
        file, _, name = spec.partition("::")
        hits = [t for t in self.tests if t["file"] == file and t["name"] == name]
        if not hits:
            hits = [t for t in self.tests
                    if t["file"] == file and t["name"].endswith("::" + name)]
        return hits[0] if len(hits) == 1 else None


def manifest_roots(text):
    """Every function the manifest names as a root (an action's `functions`) or as not
    cryptographic: the inventory prints these, and what they reach, in any crate (§4.1)."""
    try:
        data = tomllib.loads(text)
    except tomllib.TOMLDecodeError:
        return []
    roots = []
    for a in data.get("action", []):
        if isinstance(a, dict):
            roots.extend(f for f in as_list(a.get("functions")) if isinstance(f, str))
    for n in data.get("not_crypto", []):
        if isinstance(n, dict) and isinstance(n.get("function"), str):
            roots.append(n["function"])
    return sorted(set(roots))


def cargo_inventory(root, roots=()):
    with tempfile.TemporaryDirectory() as d:
        listing = pathlib.Path(d) / "roots.txt"
        listing.write_text("".join(r + "\n" for r in roots))
        try:
            p = subprocess.run(["cargo", "run", "-q", "--locked", "-p", "costs-lint", "--bin",
                                "crypto-inventory", "--", "--roots", str(listing)],
                               cwd=root, capture_output=True, text=True)
        except FileNotFoundError:
            raise SystemExit("check.py: no cargo here; give --inventory FILE or run it where cargo is")
    if p.returncode != 0:
        sys.stderr.write(p.stderr)
        raise SystemExit("check.py: crypto-inventory failed (a source file did not parse?)")
    return p.stdout.splitlines()


def read_inventory(root, path):
    if path:
        text = sys.stdin.read() if path == "-" else pathlib.Path(path).read_text()
        return Inventory(text.splitlines())
    try:
        manifest = (pathlib.Path(root) / MANIFEST).read_text()
    except OSError:
        manifest = ""
    return Inventory(cargo_inventory(root, manifest_roots(manifest)))


# ---------------------------------------------------------------- context

class MainTree:
    """`main` as the tag `history/main-2026-11` holds it, and the rows of docs/migration/mapping.toml,
    both read through tools/migration.py (MG1, MG10). Read only when an action has an `on_main`
    table; the self-test gives its own tree with the same four calls."""

    def __init__(self, root):
        self.root = pathlib.Path(root)
        self._mig = None
        self._files = None
        self._dirs = None
        self._by_main = {}
        self._done = {}
        self._text = {}
        self.problem = None

    def _load(self):
        if self._mig is not None or self.problem:
            return
        spec = importlib.util.spec_from_file_location("faraday_migration", self.root / MAPPING_TOOL)
        if spec is None or not (self.root / MAPPING_TOOL).exists():
            self.problem = f"{MAPPING_TOOL} does not exist"
            return
        mig = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mig)
        try:
            files = mig.main_files(self.root)
        except mig.Stop as err:
            self.problem = str(err)
            return
        fails = []
        rows = mig.load_rows(self.root, fails)
        if fails:
            self.problem = "; ".join(fails)
            return
        self._mig, self._files = mig, files
        self._fileset = set(files)
        self._dirs = {f.rsplit("/", n)[0] for f in files for n in range(1, f.count("/") + 1)}
        self._by_main = mig.index(rows)

    def absent(self):
        """The tag is not in this clone (a snapshot without history, such as a build machine's): what
        reads `main` is then noted and skipped, and a full clone (GitHub's checkout) checks it."""
        r = subprocess.run(["git", "-C", str(self.root), "rev-parse", "-q", "--verify", f"{TAG}^{{commit}}"],
                           capture_output=True, text=True)
        return r.returncode != 0

    def exists(self, path):
        """A file or a folder of `main` at the tag."""
        self._load()
        return bool(self._files) and (path in self._fileset or path.rstrip("/") in self._dirs)

    def text(self, path):
        self._load()
        if not self._files or path not in self._fileset:
            return None
        if path not in self._text:
            self._text[path] = self._mig.main_blob(self.root, path).decode("utf-8", "replace")
        return self._text[path]

    def row(self, path):
        """(row's `main`, fate, done) of the row that owns a path of `main`, or None."""
        self._load()
        if not self._files:
            return None
        r = self._mig.owner_fast(self._by_main, path)
        if r is None:
            return None
        if r.i not in self._done:
            self._done[r.i] = self._mig.row_state(self.root, r, self._files, self._by_main)[0]
        return r.main, r.fate, self._done[r.i]


def main_absent(c):
    """Whether `main`'s tag is missing from this clone (`MainTree.absent`); a self-test's tree never is."""
    if not hasattr(c, "_main_absent"):
        probe = getattr(c.main, "absent", None)
        c._main_absent = bool(probe and probe())
    return c._main_absent


class Ctx:
    def __init__(self, root, inv, manifest_text=None, main=None):
        self.root = pathlib.Path(root)
        self.inv = inv
        self.main = main if main is not None else MainTree(root)
        self.errors = Errors()
        self.notes = []
        self.text = manifest_text if manifest_text is not None else self.read(MANIFEST)
        try:
            self.data = tomllib.loads(self.text)
        except tomllib.TOMLDecodeError as e:
            raise SystemExit(f"{MANIFEST}: not TOML: {e}")
        self.actions = self.data.get("action", [])
        self.by_id = {a.get("id"): a for a in self.actions if isinstance(a, dict)}
        self._cargo = None
        self.analyse()

    def read(self, rel):
        try:
            return (self.root / rel).read_text()
        except OSError:
            return ""

    def exists(self, rel):
        return (self.root / rel).exists()

    # --- coverage, closures, uses

    def analyse(self):
        inv = self.inv
        self.owner = {}                 # root id -> [action ids]
        for a in self.actions:
            for f in as_list(a.get("functions")):
                self.owner.setdefault(f, []).append(a.get("id"))
        self.closure = {}
        self.uses = {}
        leads = self.leads_to_crypto()
        for a in self.actions:
            i = a.get("id")
            roots = [f for f in as_list(a.get("functions")) if f in inv.fns]
            others = {f for f, o in self.owner.items() if any(x != i for x in o)} - set(roots)
            seen, stack, used = set(), list(roots), set()
            while stack:
                f = stack.pop()
                if f in seen:
                    continue
                seen.add(f)
                r = inv.fns[f]
                for c in r["callees"]:
                    if c in others:
                        used.update(x for x in self.owner[c] if x != i)
                    elif c in inv.fns and (inv.fns[c]["crate"] not in GLUE_CRATES
                                           or (c in leads and not is_glue_method(inv.fns[c]))):
                        stack.append(c)
                for c in r["cross"]:
                    for t in self.cross_roots(c):
                        used.update(x for x in self.owner.get(t, []) if x != i and t not in roots)
            self.closure[i] = seen
            self.uses[i] = used
        self.not_crypto = {n.get("function") for n in self.data.get("not_crypto", [])
                           if isinstance(n, dict)}

    def leads_to_crypto(self):
        """The functions of a crate in GLUE_CRATES that a closure passes through (§4.4):
        those from which a call path within the crate reaches a cryptographic function,
        an action's root, a call site of another crate's cryptographic function, or a
        cross-crate call to an action's root. The rest is the crate's glue (a toast, the
        Outbox, a screen's state), where a closure stops."""
        inv = self.inv
        glue = {f for f, r in inv.fns.items() if r["crate"] in GLUE_CRATES}
        hits = {f for f in glue if f in inv.cryptographic or f in self.owner}
        hits |= {s["in"] for s in inv.sites if s.get("in") in glue}
        hits |= {f for f in glue if any(self.cross_roots(c) for c in inv.fns[f]["cross"])}
        callers = {}
        for f in glue:
            for c in inv.fns[f]["callees"]:
                if c in glue:
                    callers.setdefault(c, []).append(f)
        seen, stack = set(), list(hits)
        while stack:
            f = stack.pop()
            if f in seen:
                continue
            seen.add(f)
            stack.extend(callers.get(f, ()))
        return seen

    def cross_roots(self, call):
        """The action roots a cross-crate call `crate::path::name` can name (§4.4)."""
        crate, _, rest = call.partition("::")
        segs = rest.split("::")
        out = []
        for f in self.owner:
            r = self.inv.fns.get(f)
            if not r or r["crate"] != crate:
                continue
            parts = r["name"].split("::")
            if parts[-1] != segs[-1]:
                continue
            ty = parts[-2] if len(parts) > 1 else None
            prev = segs[-2] if len(segs) > 1 else None
            if prev is None or ty is None or ty == prev:
                out.append(f)
        return out

    def trans_uses(self, i):
        seen, stack = set(), list(self.uses.get(i, ()))
        while stack:
            x = stack.pop()
            if x not in seen and x != i:
                seen.add(x)
                stack.extend(self.uses.get(x, ()))
        return seen

    # --- Cargo.lock

    def cargo_lock(self):
        if self._cargo is None:
            try:
                d = tomllib.loads(self.read("Cargo.lock"))
            except tomllib.TOMLDecodeError:
                d = {}
            self._cargo = {}
            for p in d.get("package", []):
                self._cargo.setdefault(p["name"], []).append(
                    (p.get("version", ""), p.get("checksum", "")))
        return self._cargo


def as_list(v):
    return v if isinstance(v, list) else ([] if v is None else [v])


# ------------------------------------------------------------ schema, truth

def str_ok(v):
    return isinstance(v, str) and v.strip() != ""


def unknown(e, where, d, allowed, who=None):
    for k in d:
        if k not in allowed:
            e.add("schema", f"{where}: unknown key `{k}`", who)


def check_schema(c):
    e = c.errors
    d = c.data
    if d.get("schema") != SCHEMA:
        e.add("schema", f"{MANIFEST}: `schema = {SCHEMA}` is required")
    unknown(e, MANIFEST, d, TOP_KEYS)
    for name, s in d.get("standard", {}).items():
        w = f"standard.{name}"
        if not isinstance(s, dict):
            e.add("schema", f"{w}: not a table")
            continue
        unknown(e, w, s, STANDARD_KEYS | STANDARD_OPTIONAL)
        if "tags" in s and not (isinstance(s["tags"], list) and all(str_ok(x) for x in s["tags"])):
            e.add("schema", f"{w}: `tags` is not a list of strings")
        for k in STANDARD_KEYS:
            if not str_ok(s.get(k)):
                e.add("schema", f"{w}: `{k}` is missing or empty")
        if str_ok(s.get("status")) and s["status"].split(" (")[0] not in STATUSES:
            e.add("schema", f"{w}: status `{s['status']}` is not one of {sorted(STATUSES)}")
        if str_ok(s.get("checked")) and not re.fullmatch(r"\d{4}-\d{2}-\d{2}", s["checked"]):
            e.add("schema", f"{w}: `checked` is not a date")
    rows = set()
    for r in d.get("row", []):
        w = f"row {r.get('id')}"
        unknown(e, w, r, ROW_KEYS)
        for k in ("id", "what", "completeness"):
            if not str_ok(r.get(k)):
                e.add("schema", f"{w}: `{k}` is missing or empty")
        if r.get("section") not in (2, 3, 4, 5):
            e.add("schema", f"{w}: `section` is 2 to 5")
        if r.get("id") in rows:
            e.add("schema", f"{w}: id twice")
        rows.add(r.get("id"))
        for k in ("standard_note", "no_action") + ROW_TEXTS:
            if k in r and not str_ok(r[k]):
                e.add("schema", f"{w}: `{k}` is empty")
        if "uses" in r and not (isinstance(r["uses"], list) and r["uses"]
                                and all(str_ok(x) for x in r["uses"])):
            e.add("schema", f"{w}: `uses` is not a list of action ids")
    ids = set()
    for a in c.actions:
        i = a.get("id")
        if not (str_ok(i) and re.fullmatch(r"[a-z0-9]+(-[a-z0-9]+)*", i)):
            e.add("schema", f"action id `{i}` is not lower-case words with hyphens")
            continue
        if i in ids:
            e.add("schema", "id twice", i)
        ids.add(i)
        schema_action(c, a, i)
    used_rows = {a.get("row") for a in c.actions}
    for r in d.get("row", []):
        w, own_acts = f"row {r.get('id')}", r.get("id") in used_rows
        kinds = [k for k in ("uses", "no_action") if k in r]
        if len(kinds) > 1 or (kinds and own_acts):
            e.add("schema", f"{w}: a row has its own actions, or `uses` others', or "
                  "`no_action`: one of the three")
        elif not kinds and not own_acts:
            e.add("schema", f"{w} has no action: give an action this row, `uses` with the "
                  "actions it describes, or `no_action` with its reason")
        elif not kinds and any(k in r for k in ROW_TEXTS):
            e.add("schema", f"{w}: a row with its own actions takes its cells from them; "
                  f"`{'`, `'.join(k for k in ROW_TEXTS if k in r)}` is for a row that `uses` "
                  "others' actions or has none")
        if "no_action" in r and not all(str_ok(r.get(k)) for k in ROW_TEXTS):
            e.add("schema", f"{w}: a row with no action gives `standard`, `verified` and `own`")
        for u in as_list(r.get("uses")):
            if u not in ids:
                e.add("schema", f"{w}: `uses` names {u}, which is not an action")
    for n in d.get("not_crypto", []):
        unknown(e, "not_crypto", n, {"function", "reason"})
        if not str_ok(n.get("function")) or not str_ok(n.get("reason")):
            e.add("schema", f"not_crypto {n.get('function')}: `function` and `reason` are required")
    for h in d.get("hold", []):
        unknown(e, "hold", h, HOLD_KEYS)
        if not all(str_ok(h.get(k)) for k in HOLD_KEYS):
            e.add("schema", f"hold {h.get('action')}: `action`, `check`, `case` and `decision` "
                  "are all required")
        elif h["action"] not in ids:
            e.add("schema", f"hold: action `{h['action']}` is not an action")
        elif not (re.fullmatch(r"F\d+", h["decision"]) and c.exists(f"docs/decisions/{h['decision']}.md")):
            e.add("schema", f"hold {h['action']}: decision {h['decision']} is not a file "
                  "under docs/decisions/")
    for n in d.get("tag_no_standard", []):
        unknown(e, "tag_no_standard", n, {"tag", "reason"})
        if not str_ok(n.get("tag")) or not str_ok(n.get("reason")):
            e.add("schema", "tag_no_standard: `tag` and `reason` are required")
    for n in d.get("vector_no_action", []):
        unknown(e, "vector_no_action", n, {"folder", "reason"})
        if not str_ok(n.get("folder")) or not str_ok(n.get("reason")):
            e.add("schema", "vector_no_action: `folder` and `reason` are required")
    schema_sources(e, d)


def schema_sources(e, d):
    """`[library.*]` and `[vector.*]` (F177): each library and vector folder an action names
    says whose it is, and none is given for a library or folder no action names."""
    libs = d.get("library", {}) if isinstance(d.get("library", {}), dict) else {}
    vecs = d.get("vector", {}) if isinstance(d.get("vector", {}), dict) else {}
    named_libs, named_vecs = set(), set()
    for a in d.get("action", []):
        impl = a.get("implementation", {}) if isinstance(a.get("implementation"), dict) else {}
        chk = a.get("checked", {}) if isinstance(a.get("checked"), dict) else {}
        named_libs |= {x for x in as_list(impl.get("libraries")) if isinstance(x, str)}
        named_libs |= {t.get("library") for t in as_list(impl.get("through"))
                       if isinstance(t, dict) and isinstance(t.get("library"), str)}
        named_vecs |= {x for x in as_list(chk.get("vectors")) if isinstance(x, str)}
    for k, v in libs.items():
        w = f"library.{k}"
        if not isinstance(v, dict):
            e.add("schema", f"{w}: not a table")
            continue
        unknown(e, w, v, LIBRARY_KEYS)
        if not str_ok(v.get("author")):
            e.add("schema", f"{w}: `author`, who wrote it, is missing or empty")
        if k not in named_libs:
            e.add("schema", f"{w}: no action names this library")
    for k in sorted(named_libs - set(libs)):
        e.add("schema", f"library {k}: an action names it and it has no [library.{k}] "
                        "with its `author` (F177)")
    for k, v in vecs.items():
        w = f"vector.{k}"
        if not isinstance(v, dict):
            e.add("schema", f"{w}: not a table")
            continue
        unknown(e, w, v, VECTOR_KEYS)
        src = v.get("source")
        if src not in VECTOR_SOURCES:
            e.add("schema", f"{w}: `source` is one of {sorted(VECTOR_SOURCES)}")
        if src in ("published", "outside") and not str_ok(v.get("by")):
            e.add("schema", f"{w}: `by`, who published or computed it, is missing or empty")
        if src == "own" and ("by" in v or "own" in v):
            e.add("schema", f"{w}: an `own` folder has no `by` and no `own`")
        if "own" in v and not str_ok(v.get("own")):
            e.add("schema", f"{w}: `own` is empty")
        if k not in named_vecs:
            e.add("schema", f"{w}: no action names this folder")
    for k in sorted(named_vecs - set(vecs)):
        e.add("schema", f"tools/vectors/{k}: an action names it and it has no [vector.{k}] "
                        "saying whose answers it holds (F177)")


def decision_problem(c, value):
    """Why a `decision` value is not accepted, else None: it names decisions (`F178`, or
    `F190, F206` for a piece two decisions accept), each a file in docs/decisions/ whose Status is
    Active or Amended by. A decision moved to history is not one."""
    if not (str_ok(value) and re.fullmatch(r"F\d+(, F\d+)*", value)):
        return f"`decision` {value!r} is not a decision (F178) or decisions (F190, F206)"
    for n in re.findall(r"F\d+", value):
        text = c.read(f"{DECISIONS_DIR}/{n}.md")
        m = re.search(r"^\*\*Status:\*\*\s*(.*)$", text, re.M)
        if not text:
            return f"`decision` {n} has no file in {DECISIONS_DIR}/"
        if not (m and (m.group(1).startswith("Active") or m.group(1).startswith("Amended by"))):
            return f"`decision` {n} is not Active or Amended by ({m.group(1) if m else 'no Status'})"
    return None


def check_piece(c, where, p, i=None):
    """One `written_here` piece (ESTABLISHED §2.2, item 1): what, why, note and decision; why is
    one of the four reasons; unfit exactly when why is does-not-fit; tier only `carries`."""
    e = c.errors
    unknown(e, where, p, WRITTEN_KEYS, i)
    for k in ("what", "why", "note", "decision"):
        if not str_ok(p.get(k)):
            e.add("schema", f"{where}: `{k}` is missing or empty", i)
    if str_ok(p.get("why")) and p["why"] not in WHY_VALUES:
        e.add("schema", f"{where}: why `{p['why']}` is not one of {', '.join(WHY_VALUES)}", i)
    if (p.get("why") == "does-not-fit") != ("unfit" in p):
        e.add("schema", f"{where}: `unfit` is given exactly when why is does-not-fit", i)
    elif "unfit" in p and not str_ok(p["unfit"]):
        e.add("schema", f"{where}: `unfit` is empty", i)
    if "tier" in p and p["tier"] != "carries":
        e.add("schema", f"{where}: tier `{p['tier']}` is not carries", i)
    if str_ok(p.get("decision")):
        why = decision_problem(c, p["decision"])
        if why:
            e.add("schema", f"{where}: {why}", i)


def check_not_established(c):
    """`[[not_established]]` entries: crate, reason, decision (ESTABLISHED §2.2, item 4)."""
    e = c.errors
    entries = c.data.get("not_established", [])
    if not isinstance(entries, list):
        e.add("schema", "not_established is not an array of tables")
        return
    seen = set()
    for n, t in enumerate(entries):
        where = f"not_established[{n + 1}]"
        if not isinstance(t, dict):
            e.add("schema", f"{where} is not a table")
            continue
        unknown(e, where, t, NOT_ESTABLISHED_KEYS)
        for k in NOT_ESTABLISHED_KEYS:
            if not str_ok(t.get(k)):
                e.add("schema", f"{where}: `{k}` is missing or empty")
        if t.get("crate") in seen:
            e.add("schema", f"{where}: {t['crate']} is named twice")
        seen.add(t.get("crate"))
        if str_ok(t.get("decision")):
            why = decision_problem(c, t["decision"])
            if why:
                e.add("schema", f"{where}: {why}")


def schema_action(c, a, i):
    e = c.errors

    def bad(msg):
        e.add("schema", msg, i)

    unknown(e, f"action {i}", a, ACTION_KEYS, i)
    for k in ("name", "action", "row"):
        if not str_ok(a.get(k)):
            bad(f"`{k}` is missing or empty")
    if str_ok(a.get("name")) and not 2 <= len(a["name"].split()) <= 6:
        bad("`name` is the block's heading, 2 to 6 words")
    sn = a.get("screens_not", [])
    if not isinstance(sn, list):
        bad("`screens_not` is not an array of tables")
        sn = []
    for n in sn:
        unknown(e, f"action {i}.screens_not", n, {"screen", "reason"}, i)
        if not str_ok(n.get("screen")) or not str_ok(n.get("reason")):
            bad("screens_not: `screen` and `reason` are required")
    fs = a.get("from_step", [])
    if not isinstance(fs, list):
        bad("`from_step` is not an array of tables")
        fs = []
    for f in fs:
        unknown(e, f"action {i}.from_step", f, {"screen", "step"}, i)
        if (not str_ok(f.get("screen")) or not isinstance(f.get("step"), int)
                or isinstance(f.get("step"), bool) or not 0 <= f["step"] <= 255):
            bad("from_step: `screen` and a `step` from 0 to 255 are required")
        elif f["screen"] not in as_list(a.get("screens")) + as_list(
                (a.get("on_main") or {}).get("screens") if isinstance(a.get("on_main"), dict) else []):
            bad(f"from_step: {f['screen']} is not in `screens` or `on_main.screens`")
    for k in ("standards", "screens", "functions", "code"):
        if not isinstance(a.get(k), list) or not all(str_ok(x) for x in a[k]):
            bad(f"`{k}` is not a list of strings")
    om = a.get("on_main", {})
    if not isinstance(om, dict):
        bad("`on_main` is not a table (schema 6, 10 §8)")
        om = {}
    unknown(e, f"action {i}.on_main", om, ON_MAIN_KEYS, i)
    for k in ON_MAIN_KEYS & set(om):
        if not (isinstance(om[k], list) and om[k] and all(str_ok(x) for x in om[k])):
            bad(f"on_main.{k} is not a list of strings, or is empty")
    if "on_main" in a and not om:
        bad("`on_main` is empty: leave the table out")
    main_fns = as_list(om.get("functions"))
    if not a.get("functions") and not main_fns:
        bad("`functions` is empty")
    for f in set(as_list(a.get("functions"))) & set(main_fns):
        bad(f"{f} is in `functions` and `on_main.functions`")
    for f in as_list(a.get("code")):
        if f not in as_list(a.get("functions")) and f not in main_fns:
            bad(f"`code` names {f}, which is not in `functions` or `on_main.functions`")
    if not a.get("code"):
        bad("`code` is empty")
    if "novel_rank" in a and not isinstance(a["novel_rank"], int):
        bad("`novel_rank` is not a number")
    tables = (("implementation", IMPL_KEYS), ("checked", CHECKED_KEYS),
              ("secrets", SECRETS_KEYS), ("review", REVIEW_KEYS))
    for t, keys in tables:
        v = a.get(t)
        if t == "review" and v is None:
            continue
        if not isinstance(v, dict):
            bad(f"table `{t}` is missing")
            continue
        unknown(e, f"action {i}.{t}", v, keys, i)
    impl, chk, sec = a.get("implementation", {}), a.get("checked", {}), a.get("secrets", {})
    if isinstance(impl, dict):
        for k in ("crate", "adds"):
            if not str_ok(impl.get(k)):
                bad(f"implementation.{k} is missing or empty")
        if not isinstance(impl.get("libraries", []), list):
            bad("implementation.libraries is not a list")
        through = impl.get("through", [])
        if not isinstance(through, list):
            bad("implementation.through is not a list")
            through = []
        pairs = set()
        for n, t in enumerate(through):
            w = f"implementation.through[{n}]"
            if not isinstance(t, dict):
                bad(f"{w} is not a table")
                continue
            unknown(e, f"action {i}.{w}", t, THROUGH_KEYS, i)
            if not (str_ok(t.get("library")) and str_ok(t.get("crate"))):
                bad(f"{w}: `library` and `crate` are both required (F179)")
                continue
            if t["crate"] == impl.get("crate"):
                bad(f"{w}: {t['crate']} is the action's own crate; name {t['library']} in "
                    "`libraries`")
            if t["library"] in as_list(impl.get("libraries")):
                bad(f"{w}: {t['library']} is in `libraries` already")
            if (t["library"], t["crate"]) in pairs:
                bad(f"{w}: {t['library']} through {t['crate']} is named twice")
            pairs.add((t["library"], t["crate"]))
        if "written_here" in impl:
            pieces = impl["written_here"]
            if not (isinstance(pieces, list) and pieces and all(isinstance(p, dict) for p in pieces)):
                bad("implementation.written_here is not a list of tables, one per piece "
                    "(schema 5, ESTABLISHED §2.1)")
            else:
                for n, p in enumerate(pieces):
                    check_piece(c, f"action {i}.implementation.written_here[{n + 1}]", p, i)
    if isinstance(chk, dict):
        for k in ("vectors", "tests", "selftest", "fuzz", "other"):
            if k in chk and not (isinstance(chk[k], list) and all(str_ok(x) for x in chk[k])):
                bad(f"checked.{k} is not a list of strings")
        if bool(chk.get("crosscheck")) == bool(chk.get("not_crosschecked")):
            bad("checked: exactly one of `crosscheck` and `not_crosschecked`")
        if bool(chk.get("fuzz")) == bool(chk.get("fuzz_none")):
            bad("checked: exactly one of `fuzz` and `fuzz_none`")
        ind = chk.get("independence")
        if chk.get("crosscheck"):
            if not isinstance(ind, dict):
                bad("checked: `independence = { class, author }` is missing (F160, F177)")
                ind = {}
            unknown(e, f"action {i}.checked.independence", ind, INDEPENDENCE_KEYS, i)
            cls = ind.get("class")
            if cls not in INDEPENDENCE:
                bad(f"checked: `independence.class` is one of {sorted(INDEPENDENCE)} (F177)")
            if cls in ("outside", "outside-and-own") and not str_ok(ind.get("author")):
                bad("checked: `independence.author`, the outside implementation, is missing or empty")
            if cls == "own" and "author" in ind:
                bad("checked: an `own` class names no outside `author`")
            if cls == "outside" and "ours" in ind:
                bad("checked: an `outside` class has no `ours`")
            if cls in ("outside-and-own", "own") and not str_ok(ind.get("ours")):
                bad("checked: `independence.ours`, the part Faraday's authors wrote, is missing or empty")
        elif ind is not None:
            bad("checked: `independence` is for an action with a cross-check area")
    if "label" in a and a["label"] not in LABELS:
        bad(f"`label` is one of {sorted(LABELS)}")
    if "novel_rank" in a and "label" not in a:
        bad("an action with `novel_rank` carries the `label` of an own specification (F160, F177)")
    if isinstance(sec, dict):
        rv = sec.get("reveal")
        if not (rv == "none" or (isinstance(rv, list) and rv and all(str_ok(x) for x in rv))):
            bad('secrets.reveal is "none" or a list of `Reveal::…`')
        for k in ("constant_time", "wiped"):
            if not str_ok(sec.get(k)):
                bad(f"secrets.{k} is missing or empty")
    lim = a.get("limits")
    if not (isinstance(lim, dict) and isinstance(lim.get("lines"), list) and lim["lines"]
            and all(str_ok(x) for x in lim["lines"])):
        bad("limits.lines is missing or empty")
    own = a.get("own", [])
    if not isinstance(own, list):
        bad("`own` is not an array of tables")
        own = []
    for o in own:
        unknown(e, f"action {i}.own", o, OWN_KEYS, i)
        if not str_ok(o.get("text")):
            bad("own: `text` is missing")
        if o.get("kind") not in KINDS:
            bad(f"own: `kind` is one of {sorted(KINDS)}")
    if not a.get("standards") and not own:
        bad("no standard and no own call: a standard, or the own call that says it is Faraday's own")


def enum_variants(text, name):
    m = re.search(rf"pub enum {name}\b[^{{]*\{{(.*?)\n\}}", text, re.S)
    if not m:
        return None
    return set(re.findall(r"^    ([A-Z]\w*)\b", m.group(1), re.M))


# The two fuzz workspaces on `next`, and where `main` held each. A copy row brings them (10 §2); while
# one is not on `next`, its targets are read at the tag.
FUZZ = (("fuzz/Cargo.toml", "fuzz/Cargo.toml"), ("fuzz/faraday/Cargo.toml", "faraday/fuzz/Cargo.toml"))


def fuzz_targets(c):
    out = set()
    for rel, at_main in FUZZ:
        text = c.read(rel) if c.exists(rel) else (c.main.text(at_main) or "")
        try:
            d = tomllib.loads(text)
        except tomllib.TOMLDecodeError:
            continue
        out.update(b.get("name") for b in d.get("bin", []))
    return out


def screen_crates(c):
    """The screens of `next`: each crate of the application whose role is `feature` or
    `composite`, by package name, and its folder (04 K22)."""
    out = {}
    for toml in sorted((c.root / "app").glob("*/*/Cargo.toml")):
        try:
            d = tomllib.loads(toml.read_text())
        except (OSError, tomllib.TOMLDecodeError):
            continue
        meta = d.get("package", {}).get("metadata", {}).get("faraday", {})
        if meta.get("role") in SCREEN_ROLES:
            out[d["package"]["name"]] = toml.parent.relative_to(c.root).as_posix()
    return out


def main_screens(c):
    """`main`'s Screen variants at the tag, and the file of `main` its code map gives each."""
    text = c.main.text(MAIN_SCREENS) or ""
    variants = enum_variants(text, "Screen") or set()
    files = {}
    for name, rel in re.findall(r"^//! \| `(\w+)` \| `([^`]+)` \|", text, re.M):
        files[name] = "faraday/faraday-core/src/" + rel
    return variants, files


def split_fn(spec):
    """(file, type or None, name) of a function id `file::Type::name` or `file::name`."""
    file, _, rest = spec.partition("::")
    parts = rest.split("::")
    return file, (parts[-2] if len(parts) > 1 else None), parts[-1]


def check_on_main(c):
    """MG10: what an action names on `main` is there at the tag, is not on `next`, and its
    file's mapping row is not done."""
    e, inv = c.errors, c.inv
    tables = [(a.get("id"), a["on_main"]) for a in c.actions
              if isinstance(a.get("on_main"), dict) and a["on_main"]]
    if not tables:
        return
    m = c.main
    if main_absent(c):
        c.notes.append(f"`main`'s tag {TAG} is not in this clone: the on_main tables are not checked here; "
                       "a full clone checks them (MG10)")
        return
    m.exists("")
    if m.problem:
        e.add("on_main", f"MG10: `main` cannot be read: {m.problem}")
        return
    variants, code_map = main_screens(c)

    def done_row(path, i, what):
        r = m.row(path)
        if r is None:
            e.add("on_main", f"MG10: {what}: no mapping row owns {path}", i)
            return None
        return r

    for i, om in tables:
        for f in as_list(om.get("functions")):
            file, ty, name = split_fn(f)
            if f in inv.fns or c.exists(file):
                e.add("on_main", f"MG10: on_main function {f} resolves on `next`: name it in "
                      "`functions`", i)
                continue
            text = m.text(file)
            if text is None:
                e.add("on_main", f"MG10: on_main function {f}: {file} is not a file at {TAG}", i)
                continue
            if not re.search(rf"\bfn {re.escape(name)}\b", text) or (
                    ty and not re.search(rf"\b{re.escape(ty)}\b", text)):
                e.add("on_main", f"MG10: on_main function {f} is not in {file} at {TAG}", i)
                continue
            r = done_row(file, i, f)
            if r and r[2]:
                e.add("on_main", f"MG10: on_main function {f}: its row ({r[0]}, {r[1]}) is done, so "
                      "the function is on `next` or gone: name it there or drop it", i)
        for t in as_list(om.get("tests")):
            file, _, name = split_fn(t)
            if inv.find_test(t) is not None or c.exists(file):
                e.add("on_main", f"MG10: on_main test {t} resolves on `next`: name it in "
                      "`checked.tests`", i)
                continue
            text = m.text(file)
            if text is None or not re.search(rf"\bfn {re.escape(name)}\b", text):
                e.add("on_main", f"MG10: on_main test {t} is not a test of {file} at {TAG}", i)
                continue
            r = done_row(file, i, t)
            # `main`'s tests are not ported (TS4): a drop row is done once written and keeps
            # them here; a copy row that is done has brought the file to `next`.
            if r and r[2] and r[1] == "copy":
                e.add("on_main", f"MG10: on_main test {t}: its row ({r[0]}, copy) is done, so the "
                      "test is on `next`: name it in `checked.tests`", i)
        screens = as_list(c.by_id.get(i, {}).get("screens"))
        for s in as_list(om.get("screens")):
            if s in screens:
                e.add("on_main", f"MG10: screen {s} is in `screens` and `on_main.screens`", i)
            if s.startswith("starter:"):
                if s[8:] not in STARTER_PAGES:
                    e.add("on_main", f"MG10: on_main screen {s} is not a Starter page", i)
                continue
            if s not in variants:
                e.add("on_main", f"MG10: on_main screen {s} is not a Screen variant of "
                      f"{MAIN_SCREENS} at {TAG}", i)
                continue
            file = code_map.get(s)
            if file is None:
                e.add("on_main", f"MG10: on_main screen {s} has no row in {MAIN_SCREENS}'s code map", i)
                continue
            r = done_row(file, i, s)
            if r and r[2]:
                e.add("on_main", f"MG10: on_main screen {s}: its row ({r[0]}, {r[1]}) is done: name "
                      "the screen crate it became in `screens`", i)


def selftest_checks(c):
    return set(re.findall(r"^fn (\w+)\(_?c: &Compute\) -> bool", c.read(
        "core/faraday-selftest/src/lib.rs"), re.M))


def areas_present(c):
    d = c.root / "tools" / "crosscheck"
    return {p.name[5:-3] for p in d.glob("area_*.py")} if d.is_dir() else set()


def check_truth(c):
    e, inv = c.errors, c.inv
    reveals = enum_variants(c.read(SESSION), "Reveal")
    screens = set(screen_crates(c))
    fuzz = fuzz_targets(c)
    selftest = selftest_checks(c)
    areas = areas_present(c)
    standards = c.data.get("standard", {})
    rows = {r.get("id") for r in c.data.get("row", [])}
    for a in c.actions:
        i = a.get("id")
        if not str_ok(i):
            continue
        om = a.get("on_main") if isinstance(a.get("on_main"), dict) else {}
        main_fns = as_list(om.get("functions"))
        for f in as_list(a.get("functions")) + [x for x in as_list(a.get("code")) if x not in main_fns]:
            if f not in inv.fns:
                e.add("untrue", f"{f} is not a function the inventory finds", i)
        crate = a.get("implementation", {}).get("crate")
        if crate and not (c.root / crate).is_dir():
            # An action all of whose functions are still on `main` names its crate there (MG10).
            if as_list(a.get("functions")) or not main_fns or not (main_absent(c) or c.main.exists(crate)):
                e.add("untrue", f"implementation.crate {crate} does not exist", i)
        for lib in as_list(a.get("implementation", {}).get("libraries")):
            if lib not in c.cargo_lock():
                e.add("untrue", f"library {lib} is not in Cargo.lock", i)
        check_through(c, a, i)
        for s in as_list(a.get("standards")):
            if s not in standards:
                e.add("untrue", f"standard {s} has no [standard.\"{s}\"] table", i)
        if a.get("row") not in rows:
            e.add("untrue", f"row {a.get('row')} has no [[row]]", i)
        chk = a.get("checked", {}) if isinstance(a.get("checked"), dict) else {}
        for t in as_list(chk.get("tests")):
            r = inv.find_test(t)
            if r is None:
                e.add("untrue", f"test {t} is not a #[test] function", i)
            elif r["ignored"]:
                e.add("untrue", f"test {t} is #[ignore]d", i)
            elif any(p not in CFG_OK for p in r["cfg"].split(" & ") if p):
                e.add("untrue", f"test {t} sits under {r['cfg']}, which `just test` may not build", i)
        for v in as_list(chk.get("vectors")):
            if not (c.root / "tools" / "vectors" / v).is_dir():
                e.add("untrue", f"vector folder tools/vectors/{v} does not exist", i)
        if chk.get("crosscheck") and chk["crosscheck"] not in areas:
            e.add("untrue", f"cross-check area tools/crosscheck/area_{chk['crosscheck']}.py "
                  "does not exist", i)
        for t in as_list(chk.get("fuzz")):
            if t not in fuzz:
                e.add("untrue", f"fuzz target {t} is not a [[bin]] of fuzz/ or fuzz/faraday/", i)
        for t in as_list(chk.get("selftest")):
            if t not in selftest:
                e.add("untrue", f"self-test check {t} is not in core/faraday-selftest/src/lib.rs", i)
        rv = a.get("secrets", {}).get("reveal") if isinstance(a.get("secrets"), dict) else None
        for r in as_list(rv) if rv != "none" else []:
            m = re.fullmatch(r"Reveal::(\w+)", str(r))
            if not m or reveals is None or m.group(1) not in reveals:
                e.add("untrue", f"reveal {r} is not a variant of Reveal", i)
        for s in as_list(a.get("screens")) + [n.get("screen") for n in as_list(a.get("screens_not"))]:
            if s not in screens and s not in as_list(om.get("screens")):
                e.add("untrue", f"screen {s} is not a screen crate of `next` (an app crate whose "
                      "role is feature or composite)", i)
        for n in as_list(a.get("screens_not")):
            if n.get("screen") in as_list(a.get("screens")):
                e.add("untrue", f"screen {n.get('screen')} is in `screens` and `screens_not`", i)
        for o in as_list(a.get("own")):
            d = o.get("decision")
            if d and d != "no decision":
                if not (re.fullmatch(r"F\d+", d) and c.exists(f"docs/decisions/{d}.md")):
                    e.add("untrue", f"decision {d} is not a file under docs/decisions/", i)
        rv = a.get("review", {}) if isinstance(a.get("review"), dict) else {}
        for p in as_list(rv.get("places")):
            path, _, heading = str(p).partition("#")
            if not c.exists(path):
                e.add("untrue", f"review place {path} does not exist", i)
            elif heading and not has_heading(c.read(path), heading):
                e.add("untrue", f"review place {path} has no heading `{heading}`", i)
    for n in c.data.get("not_crypto", []):
        f = n.get("function")
        if f not in inv.fns:
            e.add("untrue", f"not_crypto {f} is not a function the inventory finds")
        elif f in c.owner:
            e.add("untrue", f"not_crypto {f} is also a root of {c.owner[f]}")


def has_heading(text, heading):
    want = heading.strip().lower()
    return any(re.sub(r"^#+\s*", "", ln).strip().lower() == want
               for ln in text.splitlines() if ln.startswith("#"))


# ----------------------------------------------------------------- coverage

def check_coverage(c):
    e = c.errors
    for f, who in sorted(c.owner.items()):
        if len(who) > 1:
            e.add("coverage", f"{f} is the root of {len(who)} actions: {', '.join(who)}")
    covered = set().union(*c.closure.values()) if c.closure else set()
    for f in sorted(c.inv.cryptographic - covered - c.not_crypto):
        r = c.inv.fns[f]
        e.add("uncovered", f"{f} is cryptographic (rule {', '.join(map(str, r['rules']))}) and no "
              "action covers it: add it to an action's functions, or to [[not_crypto]] with its reason")
    named_v = {v for a in c.actions for v in as_list(a.get("checked", {}).get("vectors"))}
    named_v |= {n.get("folder") for n in c.data.get("vector_no_action", [])}
    vdir = c.root / "tools" / "vectors"
    for p in sorted(vdir.iterdir()) if vdir.is_dir() else []:
        if p.is_dir() and p.name not in named_v:
            e.add("unnamed", f"vector folder tools/vectors/{p.name} is named by no action "
                  "and not in [[vector_no_action]]")
    named_a = {a.get("checked", {}).get("crosscheck") for a in c.actions}
    for n in sorted(areas_present(c) - named_a):
        e.add("unnamed", f"cross-check area {n} is named by no action")
    named_s = {s for a in c.actions for s in as_list(a.get("checked", {}).get("selftest"))}
    for n in sorted(selftest_checks(c) - named_s):
        e.add("unnamed", f"self-test check {n} is named by no action")


def primitive_crates(c):
    m = re.search(r"const PRIMITIVE_CRATES[^=]*=\s*&\[(.*?)\];",
                  c.read("tools/costs-lint/src/inventory.rs"), re.S)
    return set(re.findall(r'"([^"]+)"', m.group(1))) if m else set()


def check_deps(c):
    """A deps page that says `computes` names a crate in the inventory's PRIMITIVE_CRATES (§4.1),
    and a listed crate that has a page says it."""
    prim = primitive_crates(c)
    pages = c.root / "docs" / "deps"
    for p in sorted(pages.glob("*.md")) if pages.is_dir() else []:
        says = re.search(r"^\*\*Cryptography:\*\* computes\s*$", p.read_text(), re.M) is not None
        if says and p.stem not in prim:
            c.errors.add("deps", f"docs/deps/{p.name} says computes, and {p.stem} is not in "
                         "PRIMITIVE_CRATES (tools/costs-lint/src/inventory.rs)")
        if p.stem in prim and not says:
            c.errors.add("deps", f"docs/deps/{p.name}: {p.stem} is in PRIMITIVE_CRATES, and the "
                         "page lacks the line `**Cryptography:** computes`")


# ------------------------------------------------- the places checked (§3.2)

NUMBER_WORDS = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
                "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen",
                "seventeen", "eighteen", "nineteen", "twenty", "twenty-one", "twenty-two",
                "twenty-three", "twenty-four", "twenty-five", "twenty-six", "twenty-seven",
                "twenty-eight", "twenty-nine", "thirty"]
# Where the count of `Reveal` variants is written in words.
REVEAL_COUNT_FILES = ("docs/AUDIT.md", "docs/KEYS.md", "CLAUDE.md", "README.md",
                      "docs/SECURITY-MODEL.md")
# The Work kinds of COMPUTE §2.3 whose roots an action must cover.
COMPUTE_KINDS = {"WordsParse", "Kdf", "MasterKey", "KeyDerive", "DescriptorParse", "Address",
                 "PsbtParse", "PsbtInspect", "Sign", "QrEncode", "QrDecode", "FileHash"}
# The screen crate(s) a Tools tile (`Tool::…` in the tools area's catalog.rs) leads to: the page
# faraday-device's `go` opens for it, or, for a tool that is a step of a flow, the flow's page.
TILE_SCREENS = {
    "Sign": ("faraday-spend",), "NonceCheck": ("faraday-decode", "faraday-spend"),
    "SignerCheck": ("faraday-decode", "faraday-spend"), "Decode": ("faraday-decode",),
    "CreateWallet": ("faraday-create",), "SingleKey": ("faraday-create",),
    "Multisig": ("faraday-create",), "TaprootMultisig": ("faraday-create",),
    "Musig2": ("faraday-create",), "RestoreWallet": ("faraday-restore",),
    "BackUpWallet": ("faraday-backup-flow", "faraday-backup"), "ReadCoreWallet": ("faraday-core-import",),
    "SpendBackup": ("faraday-spend-backup",), "Silent": ("faraday-silent",),
    "Explore": ("faraday-addresses",), "CheckAddress": ("faraday-addresses",),
    "AddKey": ("faraday-add-key",), "SeedQr": ("faraday-add-key",),
    "RestoreSlip39": ("faraday-add-key",), "SeedXor": ("faraday-add-key",),
    "NewKey": ("faraday-keygen",), "NewShares": ("faraday-keygen",),
    "Codex32": ("faraday-codex-shares",), "MakeCodex32": ("faraday-codex-shares",),
    "MakeSeedXor": ("faraday-convert",), "Convert": ("faraday-convert",),
    "Bip85": ("faraday-bip85",), "KruxCode": ("faraday-krux",), "Vanity": ("faraday-vanity",),
    "Sweep": ("faraday-seeds",), "Check": ("faraday-checks-area",),
    "SeedCheck": ("faraday-seed-checks",), "MultisigCheck": ("faraday-seed-checks",),
    "SignMessage": ("faraday-messages",), "CheckMessage": ("faraday-messages",),
    "LightningNode": ("faraday-lightning",), "Invoice": ("faraday-lightning",),
    "CheckTimestamp": ("faraday-ots-check",),
    # The vault list's two ways in: Create a vault and Unlock.
    "Vaults": ("faraday-vault-list", "faraday-vault-unlock"), "Codes": ("faraday-totp",),
    "KeepassExport": ("faraday-vault-contents",), "GpgKey": ("faraday-gpg",),
    "SecureBoot": ("faraday-secure-boot",), "Scan": ("faraday-scan",),
    # The calculators and word lists, on the Tools page itself.
    **{t: ("faraday-calculators",) for t in ("Hashes", "Encodings", "Descriptor", "ConvertXpub",
                                             "Units", "Miniscript", "Diceware", "Bip39Words",
                                             "EffLarge", "EffShort1", "EffShort2")},
}
# The Tools page: the catalog, and the calculators' page (06 §3.3).
TOOLS_PAGE = {"faraday-tools-area", "faraday-calculators"}


def audit_section(text, n):
    m = re.search(rf"^## {n}\..*?(?=^## {n + 1}\.)", text, re.S | re.M)
    return m.group(0) if m else ""


def audit_crate_rows(c, section=1):
    """{crate: the row's 'written here' claim} from the tables of a section of docs/AUDIT.md."""
    rows = {}
    for ln in audit_section(c.read("docs/AUDIT.md"), section).split("\n"):
        m = re.match(r"\| `([a-z0-9-]+)` \|", ln)
        if m:
            cells = ln.split("|")
            what = cells[3] if len(cells) > 3 else ""
            claim = re.search(r"written here", re.sub(r"[Nn]o primitive is written here", "", what),
                              re.I) is not None
            rows[m.group(1)] = claim
    return rows


def package_name(c, crate_dir):
    """The package name of a crate directory (its Cargo.toml), else the directory's name."""
    try:
        return tomllib.loads(c.read(f"{crate_dir}/Cargo.toml"))["package"]["name"]
    except (tomllib.TOMLDecodeError, KeyError):
        return crate_dir.rsplit("/", 1)[-1]


# ----------------------------------- libraries reached through another crate (F179)

THROUGH_KEYS = {"library", "crate"}


def crate_dir_of(file):
    """The crate directory of a source file: `core/faraday-crypto` for its `src/hash.rs`."""
    return file.split("/src/", 1)[0]


def crate_deps(c, crate_dir):
    """The packages a crate directory's Cargo.toml lists under `[dependencies]`."""
    try:
        t = tomllib.loads(c.read(f"{crate_dir}/Cargo.toml"))
    except tomllib.TOMLDecodeError:
        return set()
    deps = t.get("dependencies", {})
    return {v.get("package", k) if isinstance(v, dict) else k for k, v in deps.items()}


def resolve_cross(inv, call):
    """The inventory's functions a cross-crate call `crate::path::name` can name: a method
    by its type, a function under a module by that module, a bare name by any free
    function of the crate (a re-export at its root)."""
    crate, _, rest = call.partition("::")
    segs = rest.split("::")
    prev = segs[-2] if len(segs) > 1 else None
    out = []
    for f, r in inv.fns.items():
        if r["crate"] != crate:
            continue
        parts = r["name"].split("::")
        if parts[-1] != segs[-1]:
            continue
        ty = parts[-2] if len(parts) > 1 else None
        if prev and prev[:1].isupper():
            if ty == prev:
                out.append(f)
        elif ty is None:
            mod = r["file"].split("/src/", 1)[-1][:-3].split("/")
            mod = mod[:-1] if mod[-1] in ("lib", "main", "mod") else mod
            if prev is None or mod[-1:] == [prev]:
                out.append(f)
    return out


def reached_crates(c, a):
    """Costs a walk of the inventory's call graph from the action's functions, across
    crates: the crate directories whose functions the action reaches, and the names of the
    crates it calls, a function the inventory leaves out (one reaching nothing cryptographic)
    included."""
    inv = c.inv
    seen, stack, called = set(), [f for f in as_list(a.get("functions")) if f in inv.fns], set()
    while stack:
        f = stack.pop()
        if f in seen:
            continue
        seen.add(f)
        r = inv.fns[f]
        stack += [x for x in r["callees"] if x in inv.fns and x not in seen]
        for call in r["cross"]:
            called.add(call.partition("::")[0])
            stack += [x for x in resolve_cross(inv, call) if x not in seen]
    return {crate_dir_of(inv.fns[f]["file"]) for f in seen}, called


def check_through(c, a, i):
    """Each `implementation.through` entry is true: the crate exists, its Cargo.toml
    depends on the library, the library is in Cargo.lock, and the action's functions
    reach a function of that crate (F179). Whether every library the action reaches
    through another crate is listed is not checked."""
    entries = [t for t in as_list(a.get("implementation", {}).get("through"))
               if isinstance(t, dict) and str_ok(t.get("library")) and str_ok(t.get("crate"))]
    reached, called = reached_crates(c, a) if entries else (set(), set())
    for t in entries:
        lib, crate = t["library"], t["crate"]
        if not (c.root / crate / "Cargo.toml").is_file():
            c.errors.add("untrue", f"implementation.through: crate {crate} does not exist", i)
            continue
        if lib not in crate_deps(c, crate):
            c.errors.add("untrue", f"implementation.through: {crate} does not depend on {lib}", i)
        if lib not in c.cargo_lock():
            c.errors.add("untrue", f"implementation.through: library {lib} is not in Cargo.lock", i)
        package = tomllib.loads(c.read(f"{crate}/Cargo.toml")).get("package", {}).get("name", "")
        if crate not in reached and package not in called:
            c.errors.add("untrue", f"implementation.through: the action's functions reach no "
                         f"function of {crate}", i)


def written_pieces(a):
    """The `written_here` pieces (tables) of an action."""
    impl = a.get("implementation")
    pieces = impl.get("written_here") if isinstance(impl, dict) else None
    return [p for p in pieces if isinstance(p, dict)] if isinstance(pieces, list) else []


def audit_untouched_crates(c):
    """The crates AUDIT §4 lists (touch cryptographic bytes, compute none) and §5 names in its
    prose (no cryptographic involvement): a format they write carries bytes and computes nothing."""
    out = set(audit_crate_rows(c, 4))
    out |= set(re.findall(r"`([a-z0-9-]+)`", audit_section(c.read("docs/AUDIT.md"), 5)))
    return out


def check_audit_crates(c):
    """AUDIT §1, §4 and §5: a row for every crate an action names, an action for every row of §1,
    and §1's 'written here' agrees with its actions' pieces. A crate of §4 or §5 (it computes
    nothing) writes only pieces that carry a format (`tier = "carries"`, ESTABLISHED §2.2), and
    such a piece on a crate of §4 or §5 is marked so; a crate only of §1 carries none."""
    e = c.errors
    rows, carries = audit_crate_rows(c, 1), audit_untouched_crates(c)
    if not rows:
        e.add("audit", "docs/AUDIT.md §1 has no crate rows (| `crate` | … |)")
        return
    named = {}
    for a in c.actions:
        crate = a.get("implementation", {}).get("crate") if isinstance(a.get("implementation"), dict) else None
        if crate:
            named.setdefault(package_name(c, crate), []).append(a)
    for crate, acts in sorted(named.items()):
        ids = ", ".join(a.get("id") for a in acts[:4]) + (", …" if len(acts) > 4 else "")
        pieces = [(a.get("id"), p) for a in acts for p in written_pieces(a)]
        here = [i for i, p in pieces if p.get("tier") != "carries"]
        for i, p in pieces:
            if p.get("tier") == "carries" and crate not in carries:
                e.add("audit", f"docs/AUDIT.md §1 has `{crate}`, not §4 or §5, and the piece "
                      f"`{p.get('what')}` carries a format: remove its tier", i)
        if crate in carries and crate not in rows:
            if here:
                e.add("audit", f"docs/AUDIT.md §4 has `{crate}` computing nothing, and the action(s) "
                      f"{', '.join(dict.fromkeys(here))} write a piece that does not carry a format: move "
                      "the crate's row to §1, or give the piece tier = \"carries\"")
            continue
        if crate not in rows:
            e.add("audit", f"docs/AUDIT.md §1 and §4 have no row for `{crate}`, which the actions "
                  f"{ids} name as their implementation: add a row to the table of its tier "
                  f"(or change implementation.crate)")
            continue
        if here and not rows[crate]:
            e.add("audit", f"docs/AUDIT.md §1: the row for `{crate}` does not say 'written here', "
                  f"and the action(s) {', '.join(dict.fromkeys(here))} give implementation.written_here: "
                  "say in the row what is written here, or remove it from the actions")
        if rows[crate] and not here:
            e.add("audit", f"docs/AUDIT.md §1: the row for `{crate}` says 'written here', and no "
                  "action of that crate gives implementation.written_here: change the row, or say "
                  "in the action what is written here")
    for crate in sorted(set(rows) - set(named)):
        e.add("audit", f"docs/AUDIT.md §1 has a row for `{crate}`, and no action's "
              "implementation.crate names it: remove the row, or add the action")


# ------------------------------------------- what is established (ESTABLISHED §1.2, §2.2)

def parse_toml(text):
    try:
        return tomllib.loads(text)
    except tomllib.TOMLDecodeError:
        return {}


def lock_packages(c):
    """{package name: [Cargo.lock package tables]}."""
    out = {}
    for p in parse_toml(c.read("Cargo.lock")).get("package", []):
        out.setdefault(p.get("name"), []).append(p)
    return out


def versions_named(c, lib, crate_dirs):
    """The versions of `lib` the crates `crate_dirs` depend on, read from Cargo.lock's dependency
    edges ("name" when the lock holds one version, "name version" when it holds several); when no
    such crate has an edge, the lock's version if it holds one, else the one version this
    workspace's own crates take, else nothing."""
    pk = lock_packages(c)
    found = set()
    for d in crate_dirs:
        for p in pk.get(package_name(c, d), []):
            for dep in p.get("dependencies", []):
                t = dep.split(" ")
                if t[0] == lib:
                    found.add(t[1] if len(t) > 1 else pk[lib][0]["version"])
    if not found and len(pk.get(lib, [])) == 1:
        found.add(pk[lib][0]["version"])
    if not found:
        # A crate still on `main` (MG10) is not in this lock: the version this workspace's own
        # crates take, when they all take one.
        own = set()
        for ps in pk.values():
            for p in ps:
                if "source" in p:
                    continue
                for dep in p.get("dependencies", []):
                    t = dep.split(" ")
                    if t[0] == lib:
                        own.add(t[1] if len(t) > 1 else pk[lib][0]["version"])
        if len(own) == 1:
            found = own
    return found


def criteria_ok(v):
    return v == "safe-to-deploy" or (isinstance(v, list) and "safe-to-deploy" in v)


def publisher_matches(entry, pub):
    """A trust entry or wildcard audit names the publisher recorded for a version, and the version
    was published within the entry's start and end."""
    same = ("user-id" in entry and entry["user-id"] == pub.get("user-id")) or \
        ("trusted-publisher" in entry and entry["trusted-publisher"] == pub.get("trusted-publisher"))
    return same and str(entry.get("start", "")) <= str(pub.get("when", "")) <= str(entry.get("end", ""))


def established_by(audits, imports, lib, version):
    """How `lib` at `version` is established (ESTABLISHED §1.2), else None: a trusted publisher of
    audits.toml, an imported audit (full, or a chain of deltas from a full one) or an imported
    wildcard audit, each with criteria safe-to-deploy. An exemption or an audit of Faraday's own
    is not."""
    pubs = [p for p in imports.get("publisher", {}).get(lib, []) if p.get("version") == version]
    for t in audits.get("trusted", {}).get(lib, []):
        if criteria_ok(t.get("criteria")) and any(publisher_matches(t, p) for p in pubs):
            return "a trusted publisher"
    full, edges = set(), {}
    for src in imports.get("audits", {}).values():
        for w in src.get("wildcard-audits", {}).get(lib, []):
            if criteria_ok(w.get("criteria")) and any(publisher_matches(w, p) for p in pubs):
                return "an imported wildcard audit"
        for au in src.get("audits", {}).get(lib, []):
            if not criteria_ok(au.get("criteria")):
                continue
            if "version" in au:
                full.add(au["version"])
            elif "delta" in au:
                x, _, y = (q.strip() for q in au["delta"].partition("->"))
                edges.setdefault(x, set()).add(y)
                edges.setdefault(y, set()).add(x)
    seen, todo = set(full), list(full)
    while todo:
        for y in edges.get(todo.pop(), ()):
            if y not in seen:
                seen.add(y)
                todo.append(y)
    return "an imported audit" if version in seen else None


def libraries_named(c):
    """{library: {version: [action ids]}} for every library an action names in `libraries` or
    `through`, at the versions the crate that depends on it names (Cargo.lock)."""
    out = {}
    for a in c.actions:
        impl = a.get("implementation") if isinstance(a.get("implementation"), dict) else {}
        i = a.get("id")
        dirs = [impl.get("crate")] + [crate_dir_of(f.split("::")[0]) for f in as_list(a.get("functions"))]
        dirs = [d for d in dict.fromkeys(dirs) if isinstance(d, str) and d]
        wants = [(lib, dirs) for lib in as_list(impl.get("libraries"))]
        wants += [(t.get("library"), [t.get("crate")]) for t in as_list(impl.get("through"))
                  if isinstance(t, dict)]
        for lib, where in wants:
            if not isinstance(lib, str):
                continue
            vs = versions_named(c, lib, [w for w in where if isinstance(w, str)]) or {"?"}
            for v in vs:
                out.setdefault(lib, {}).setdefault(v, [])
                if i not in out[lib][v]:
                    out[lib][v].append(i)
    return out


def check_established(c):
    """ESTABLISHED §2.2, item 4: every library an action names is established at the version
    checked, or has a `[[not_established]]` entry; an entry for a library that has become
    established is stale; and the counts of pieces and entries only fall."""
    e = c.errors
    audits, imports = parse_toml(c.read(AUDITS)), parse_toml(c.read(IMPORTS))
    entries = {t.get("crate"): t for t in c.data.get("not_established", []) if isinstance(t, dict)}
    named = libraries_named(c)
    for lib, versions in sorted(named.items()):
        missing = []
        for v, ids in sorted(versions.items()):
            if v == "?":
                e.add("untrue", f"library {lib}: its version cannot be read from Cargo.lock "
                      f"(no crate of the action names it, and the lock holds several)", ids[0])
            elif not established_by(audits, imports, lib, v):
                missing.append(v)
        if missing and lib not in entries:
            ids = sorted({i for v in missing for i in versions[v]})
            e.add("untrue", f"library {lib} {', '.join(missing)} is not established (ESTABLISHED "
                  f"§1.2: a trusted publisher, an imported audit or an imported wildcard audit) and "
                  f"has no [[not_established]] entry; the action(s) {', '.join(ids[:4])} name it", ids[0])
        if lib in entries and not missing and "?" not in versions:
            e.add("untrue", f"[[not_established]] {lib} is stale: {lib} is established at "
                  f"{', '.join(sorted(versions))}; remove the entry")
    for crate in sorted(set(entries) - set(named)):
        e.add("untrue", f"[[not_established]] {crate} is named by no action's libraries or through")
    check_ratchet_line(c, "written_here", sum(len(written_pieces(a)) for a in c.actions))
    check_ratchet_line(c, "not_established", len(entries))


def count_word(n):
    return NUMBER_WORDS[n] if n < len(NUMBER_WORDS) else str(n)


def check_reveals(c):
    """Every Reveal variant is named by an action; the count in words is the variants' count."""
    e = c.errors
    variants = enum_variants(c.read(SESSION), "Reveal")
    if variants is None:
        e.add("reveal", f"{SESSION} has no `pub enum Reveal`")
        return
    named = set()
    for a in c.actions:
        sec = a.get("secrets") if isinstance(a.get("secrets"), dict) else {}
        for r in as_list(sec.get("reveal")):
            m = re.fullmatch(r"Reveal::(\w+)", str(r))
            if m:
                named.add(m.group(1))
    for v in sorted(variants - named):
        e.add("reveal", f"Reveal::{v} is named by no action's secrets.reveal: add "
              f"\"Reveal::{v}\" to the action that reveals it")
    word = count_word(len(variants))
    for rel in REVEAL_COUNT_FILES:
        text = c.read(rel)
        for m in re.finditer(r"\b([A-Za-z][A-Za-z-]*) (?:named (?:reasons|reveals)|`Reveal` variants)",
                             text):
            # Only a count is held: "its named reveals" names none.
            said = m.group(1).lower()
            if (said in NUMBER_WORDS or said.isdigit()) and said != word:
                line = text.count("\n", 0, m.start()) + 1
                e.add("reveal", f"{rel}:{line} says `{m.group(0)}`, and Reveal has {len(variants)} "
                      f"variants: write `{word}`")


def strip_parens(s):
    """The text without its parenthesised prose; backticked spans are kept whole."""
    out, depth, tick = [], 0, False
    for ch in s:
        if ch == "`":
            tick = not tick
        if not tick and ch == "(":
            depth += 1
        elif not tick and ch == ")" and depth:
            depth -= 1
        elif depth == 0:
            out.append(ch)
    return "".join(out)


def compute_text(c):
    """docs/COMPUTE.md, or `main`'s at the tag while `next`'s has no table of roots in §2.3."""
    text = c.read("docs/COMPUTE.md")
    if re.search(r"^### 2\.3", text, re.M):
        return text
    return c.main.text("docs/COMPUTE.md") or text


def compute_roots(c):
    """[(kind-cell, token, crate hint, path tail, bare)] from the table of COMPUTE §2.3."""
    m = re.search(r"^### 2\.3.*?(?=^## )", compute_text(c), re.S | re.M)
    out = []
    for ln in (m.group(0) if m else "").split("\n"):
        cells = ln.split("|")
        if len(cells) < 4 or not cells[1].strip().startswith("`"):
            continue
        kinds = set(re.findall(r"`(\w+)`", cells[1]))
        roots = strip_parens(re.split(r"Through these", cells[2], maxsplit=1, flags=re.I)[0])
        carry = (None, [])
        for seg in roots.split(";"):
            carry = (carry[0], [])
            for tok in re.findall(r"`([^`]+)`", seg):
                tok = re.sub(r"\(.*", "", tok).strip()
                parts = tok.split("::")
                if "-" in tok and len(parts) == 1:
                    continue                      # a crate's name, not a function
                crate = None
                if parts[0].startswith("faraday_"):
                    crate = parts[0].replace("_", "-")
                    parts = parts[1:]
                if len(parts) == 1:
                    crate = crate or carry[0]
                    tail = carry[1] + parts
                else:
                    tail = parts
                carry = (crate, tail[:-1])
                out.append((kinds, tok, crate, tail))
    return out


def fns_for_root(c, crate, tail):
    last = tail[-1]
    prev = tail[-2] if len(tail) > 1 else None
    hits = []
    for r in c.inv.fns.values():
        if crate and r["crate"].replace("_", "-") != crate:
            continue
        name = r["name"]
        if prev and prev[:1].isupper():
            ok = name == f"{prev}::{last}" or name.endswith(f"::{prev}::{last}")
        elif prev:
            stem = r["file"].rsplit("/", 1)[-1].removesuffix(".rs")
            parent = r["file"].rsplit("/", 2)[-2] if r["file"].count("/") >= 2 else ""
            ok = (name == last or name.endswith("::" + last)) and prev in (stem, parent)
        else:
            ok = name == last
        if ok:
            hits.append(r["id"])
    return hits


def check_compute(c):
    """COMPUTE §2.3: each root of the listed kinds is a function some action covers."""
    e = c.errors
    roots = compute_roots(c)
    if not roots and main_absent(c):
        c.notes.append(f"docs/COMPUTE.md has no §2.3 and `main`'s tag {TAG} is not in this clone: "
                       "the roots are not checked here; a full clone checks them")
        return
    if not roots:
        e.add("compute", "docs/COMPUTE.md §2.3 has no table of roots")
        return
    covered = set().union(*c.closure.values()) if c.closure else set()
    covered |= c.not_crypto
    for kinds, tok, crate, tail in roots:
        want = sorted(kinds & COMPUTE_KINDS)
        if not want:
            continue
        hits = fns_for_root(c, crate, tail)
        kind = "/".join(want)
        if not hits:
            e.add("compute", f"docs/COMPUTE.md §2.3 names `{'::'.join(tail)}` ({kind}), and the inventory "
                  "finds no function of that name: write the root in full, or remove it from the table")
            continue
        for f in hits:
            if f not in covered:
                e.add("compute", f"docs/COMPUTE.md §2.3 root `{'::'.join(tail)}` ({kind}) is {f}, which no "
                      "action covers: add it to an action's functions, or to [[not_crypto]] with its reason")


def tile_tags(c):
    """[(tag, Tool variant)] for every tile of the Tools page."""
    text = c.read(CATALOG)
    out = []
    for m in re.finditer(r"Tool::(\w+)\s*=>\s*def\((.*?)\)\s*,", text, re.S):
        lists = re.findall(r"&\[(.*?)\]", m.group(2), re.S)
        for t in re.findall(r'"([^"]*)"', lists[-1] if lists else ""):
            out.append((t, m.group(1)))
    return out


def tag_standard(tag, standards):
    m = re.fullmatch(r"(BIP|RFC|SLIP)[- ]?0*(\d+)", tag)
    if m:
        for k in standards:
            mk = re.fullmatch(r"(BIP|RFC|SLIP)[- ]?0*(\d+)", k)
            if mk and mk.groups() == m.groups():
                return k
        return None

    def n(s):
        return re.sub(r"[^a-z0-9]", "", s.lower())

    for k, v in standards.items():
        if tag in as_list(v.get("tags")):
            return k
    for k, v in standards.items():
        if n(tag) and (n(tag) in n(k) or n(tag) in n(v.get("name", ""))):
            return k
    return None


def check_tiles(c):
    """Each tag on a Tools tile is a standard of an action whose screens include the tile's."""
    e = c.errors
    tags = tile_tags(c)
    if not tags:
        e.add("tiles", f"{CATALOG} has no tile with tags")
        return
    standards = c.data.get("standard", {})
    no_standard = {n.get("tag") for n in c.data.get("tag_no_standard", [])}
    seen = set()
    for tag, go in tags:
        if tag in no_standard:
            continue
        if (tag, go) in seen:
            continue
        seen.add((tag, go))
        screens = TILE_SCREENS.get(go)
        if screens is None:
            e.add("tiles", f"catalog.rs: a tile leads to Tool::{go}, which check.py's TILE_SCREENS "
                  "does not know: add the screens it opens")
            continue
        std = tag_standard(tag, standards)
        if std is None:
            e.add("tiles", f"catalog.rs: the tag \"{tag}\" on a Tool::{go} tile is no standard of the "
                  "manifest: remove the tag, or add its [standard] and an action")
            continue
        # A tile is on the Tools page and opens its flow's screen: an action on either backs it.
        want = set(screens) | TOOLS_PAGE
        if not any(std in as_list(a.get("standards")) and want & set(as_list(a.get("screens")))
                   for a in c.actions):
            e.add("tiles", f"catalog.rs: the tag \"{tag}\" ({std}) on a Tool::{go} tile: no action "
                  f"with {std} has {' or '.join(sorted(want))} among its screens: remove the "
                  "tag, or back the standard with an action on that screen")


def check_ratchet_line(c, key, n):
    """`key N` of tools/lint-crypto.counts only falls."""
    m = re.search(rf"^{key}\s+(\d+)\s*$", c.read(COUNTS), re.M)
    if not m:
        c.errors.add("ratchet", f"{COUNTS} has no line `{key} N`")
    elif n > int(m.group(1)):
        c.errors.add("ratchet", f"{n} `{key}` entries and {COUNTS} allows {m.group(1)}: have "
                     "the owner raise the count (recorded in DECISIONS)")
    elif n < int(m.group(1)):
        c.notes.append(f"{COUNTS} allows {m.group(1)} `{key}` entries and there are {n}: "
                       f"lower the count to {n}")


def check_ratchet(c):
    """tools/lint-crypto.counts holds the count of [[not_crypto]] entries; it only falls."""
    check_ratchet_line(c, "screens_not",
                       sum(len(as_list(a.get("screens_not"))) for a in c.actions))
    n = len(c.data.get("not_crypto", []))
    m = re.search(r"^not_crypto\s+(\d+)\s*$", c.read(COUNTS), re.M)
    if not m:
        c.errors.add("ratchet", f"{COUNTS} has no line `not_crypto N`")
    elif n > int(m.group(1)):
        c.errors.add("ratchet", f"[[not_crypto]] has {n} entries and {COUNTS} allows {m.group(1)}: "
                     "cover the function with an action, or have the owner raise the count "
                     "(recorded in DECISIONS)")
    elif n < int(m.group(1)):
        c.notes.append(f"{COUNTS} allows {m.group(1)} [[not_crypto]] entries and there are {n}: "
                       f"lower the count to {n}")


def check_screens(c):
    """§9.2: a screen whose code calls an action's root is in its `screens` or `screens_not`."""
    sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
    try:
        import gen_how  # noqa: PLC0415
        found = gen_how.screens_check(c.root, c.data)
    finally:
        sys.path.pop(0)
    for a, s, f in found:
        c.errors.add("screens", f"{s} calls a root of the action ({f}) and is in neither "
                     "`screens` nor `screens_not`", a)


# ------------------------------------------------------- constructions (§18)

_GEN = None


def gen_module():
    """docs/crypto/gen.py, loaded by path (`-I` keeps this directory off sys.path): its
    placeholders and tables are what check holds a construction to."""
    global _GEN
    if _GEN is None:
        import importlib.util
        spec = importlib.util.spec_from_file_location(
            "crypto_gen", pathlib.Path(__file__).resolve().parent / "gen.py")
        _GEN = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(_GEN)
    return _GEN


def constructions(c):
    v = c.data.get("construction", [])
    return [x for x in v if isinstance(x, dict)] if isinstance(v, list) else []


def open_line(c, spec):
    m = re.search(r"^\*\*Open:\*\*(.*)$", c.read(spec), re.M)
    return m.group(1) if m else None


def digit_free(c, text):
    """`text` without its placeholders, its standards' keys and the names that hold
    digits ([[name_with_digits]]): a digit left in it was typed."""
    g = gen_module()
    out, last = [], 0
    for s, e_, _ in g.placeholders(text):
        out.append(text[last:s] + " ")
        last = e_
    out.append(text[last:])
    t = "".join(out)
    for k in sorted(c.data.get("standard", {}), key=len, reverse=True):
        t = t.replace(k, " ")
    for n in c.data.get("name_with_digits", []):
        if isinstance(n, dict) and str_ok(n.get("name")):
            t = t.replace(n["name"], " ")
        if isinstance(n, dict) and str_ok(n.get("pattern")):
            t = re.sub(n["pattern"], " ", t)
    return t


def check_constructions(c):
    """§18.6: a construction's schema, the actions it names, its open items,
    that no number is typed, and that every placeholder and table resolves."""
    e, g = c.errors, gen_module()
    v = c.data.get("construction", [])
    if not isinstance(v, list):
        e.add("construction", "`construction` is not an array of tables ([[construction]])")
        return
    items = c.data.get("open_item", {})
    if not isinstance(items, dict):
        e.add("construction", "`open_item` is not a table of items ([open_item.<key>])")
        items = {}
    for k, it in items.items():
        if not isinstance(it, dict):
            e.add("construction", f"open_item.{k}: not a table")
            continue
        unknown(e, f"open_item.{k}", it, OPEN_ITEM_KEYS)
        if not (str_ok(it.get("spec")) and str_ok(it.get("names"))):
            e.add("construction", f"open_item.{k}: `spec` and `names` are required")
            continue
        line = open_line(c, it["spec"])
        if line is None:
            e.add("construction", f"open_item.{k}: {it['spec']} has no **Open:** line, so the item "
                  "is built: rewrite its paragraphs as built, drop their `until` paragraphs and "
                  "the item")
        elif it["names"] not in line:
            e.add("construction", f"open_item.{k}: {it['spec']}'s Open line no longer names "
                  f"\"{it['names']}\", so the item is built: rewrite its `planned` paragraphs as "
                  "built, drop its `until` paragraphs and the item")
    for n in c.data.get("name_with_digits", []):
        if not isinstance(n, dict):
            continue
        unknown(e, "name_with_digits", n, NAME_DIGITS_KEYS)
        if not str_ok(n.get("reason")) or str_ok(n.get("name")) == str_ok(n.get("pattern")):
            e.add("construction", f"name_with_digits {n.get('name') or n.get('pattern')}: a `name` "
                  "or a `pattern`, and its `reason`")
    used = {k: False for k in items}
    seen = set()
    for con in v:
        i = con.get("id") if isinstance(con, dict) else None
        if not (str_ok(i) and re.fullmatch(r"[a-z0-9]+(-[a-z0-9]+)*", i)):
            e.add("construction", f"construction id `{i}` is not lower-case words with hyphens")
            continue
        if i in seen or i in c.by_id:
            e.add("construction", "the id is another construction's or an action's", i)
        seen.add(i)
        unknown(e, f"construction {i}", con, CONSTRUCTION_KEYS, i)
        for k in ("title",):
            if not str_ok(con.get(k)):
                e.add("construction", f"`{k}` is missing or empty", i)
        acts = con.get("actions")
        if not (isinstance(acts, list) and acts and all(str_ok(a) for a in acts)):
            e.add("construction", "`actions` is not a list of action ids", i)
            acts = []
        for a in acts:
            if a not in c.by_id:
                e.add("construction", f"action {a} does not exist", i)
        secs = con.get("section")
        if not (isinstance(secs, list) and secs):
            e.add("construction", "no [[construction.section]]", i)
            continue
        for s in secs:
            unknown(e, f"construction {i}.section", s, SECTION_KEYS, i)
            h = s.get("heading")
            if not str_ok(h):
                e.add("construction", "a section has no heading", i)
            elif re.search(r"\d", digit_free(c, h)):
                e.add("construction", f"the heading \"{h}\" holds a digit", i)
            paras = s.get("para")
            if not (isinstance(paras, list) and paras):
                e.add("construction", f"section \"{h}\" has no [[construction.section.para]]", i)
                continue
            for p in paras:
                check_para(c, g, i, h, p, items, used)
        try:
            render = g.render_construction(c.root, con)
        except Exception as x:              # a shape the generator does not know
            e.add("construction", f"gen.py cannot render it: {x}", i)
            continue
        for msg in render[1]:
            e.add("construction", msg, i)
    for k, u in used.items():
        if not u:
            e.add("construction", f"open_item.{k} is named by no paragraph's `planned` or `until`")


def check_para(c, g, i, h, p, items, used):
    e = c.errors
    where = f"section \"{h}\""
    unknown(e, f"construction {i}.para", p, PARA_KEYS, i)
    piece = [k for k in ("piece", "does", "instead", "why") if k in p]
    if sum(1 for x in (("text" in p), ("table" in p), bool(piece)) if x) != 1:
        e.add("construction", f"{where}: a paragraph has `text`, `table` or the four of a piece "
              "(`piece`, `does`, `instead`, `why`), one of the three", i)
        return
    if piece:
        for k in ("piece", "does", "instead", "why"):
            if not str_ok(p.get(k)):
                e.add("construction", f"{where}: a piece entry has no `{k}`", i)
                return
    if "planned" in p and "until" in p:
        e.add("construction", f"{where}: a paragraph is `planned` or `until`, not both", i)
    for k in ("planned", "until"):
        if k in p:
            if p[k] not in items:
                e.add("construction", f"{where}: `{k} = \"{p[k]}\"` names no [open_item.{p[k]}]: "
                      "an item of a Spec's Open line", i)
            else:
                used[p[k]] = True
    if "words" in p and p.get("table") != "diceware-bits":
        e.add("construction", f"{where}: `words` is for the table diceware-bits", i)
    if "table" in p:
        if p["table"] not in g.TABLE_KINDS:
            e.add("construction", f"{where}: table `{p['table']}` is not one gen.py writes "
                  f"({', '.join(g.TABLE_KINDS)})", i)
        return
    text = g.para_source(p)
    if not str_ok(text):
        e.add("construction", f"{where}: an empty paragraph", i)
        return
    if "`" in text:
        e.add("construction", f"{where}: a code name in backticks is not a placeholder: "
              f"\"{text[:60]}…\"", i)
    try:
        rest = digit_free(c, text)
    except g.Unresolved as x:
        e.add("construction", f"{where}: {x}", i)
        return
    m = re.search(r"\S*\d\S*", rest)
    if m:
        e.add("construction", f"{where}: `{m.group(0)}` is a number typed: a placeholder gives it, "
              "or a name that holds digits is in [[name_with_digits]] with its reason", i)


def learn_section_12(text):
    """CRYPTO-LEARN §12 as (intro, rows): rows are (line, group, first cell) of each table row."""
    lines = text.splitlines()
    start = next((i for i, ln in enumerate(lines)
                  if re.match(r"## 12\. The actions found in the code\s*$", ln)), None)
    if start is None:
        return None
    end = next((i for i in range(start + 1, len(lines)) if lines[i].startswith("## ")), len(lines))
    intro, rows, group = [], [], None
    for i in range(start + 1, end):
        ln = lines[i]
        if ln.startswith("### "):
            group = ln[4:].strip()
        elif ln.startswith("|"):
            cell = ln.strip().strip("|").split("|")[0].strip().strip("`")
            if cell and cell != "Id" and not set(cell) <= set("-: "):
                rows.append((i + 1, group, cell))
        elif group is None:
            intro.append(ln)
    return "\n".join(intro), rows


def check_learn_actions(c):
    """CRYPTO-LEARN §12 lists every manifest action once, only manifest actions, and counts them."""
    e = c.errors
    rel = "docs/CRYPTO-LEARN.md"
    sec = learn_section_12(c.read(rel))
    if sec is None:
        e.add("learn-list", f"{rel} has no `## 12. The actions found in the code` heading")
        return
    intro, rows = sec
    where = {}
    for line, group, i in rows:
        if i not in c.by_id:
            e.add("learn-list", f"{rel}:{line} (### {group}) has a row for `{i}`, "
                  "which is no manifest action: remove the row or fix the id")
        where.setdefault(i, []).append((line, group))
    for i in sorted(c.by_id):
        at = where.get(i, [])
        if not at:
            e.add("learn-list", f"action `{i}` is in no table of {rel} §12: add its row")
        elif len(at) > 1:
            e.add("learn-list", f"action `{i}` is in {len(at)} tables of {rel} §12 "
                  f"({', '.join(f'line {n}, ### {g}' for n, g in at)}): keep one row")
    m = re.search(r"The manifest's ([A-Za-z0-9-]+) actions", intro)
    if not m:
        e.add("learn-list", f"{rel} §12's intro has no `The manifest's N actions`")
    elif m.group(1).lower() != count_word(len(c.by_id)):
        e.add("learn-list", f"{rel} §12 says `{m.group(0)}`, and the manifest has "
              f"{len(c.by_id)} actions: write `{count_word(len(c.by_id))}`")


def run_checks(c):
    check_screens(c)
    check_on_main(c)
    check_deps(c)
    check_schema(c)
    check_not_established(c)
    check_constructions(c)
    check_truth(c)
    check_coverage(c)
    check_audit_crates(c)
    check_established(c)
    check_reveals(c)
    check_learn_actions(c)
    check_compute(c)
    check_tiles(c)
    check_ratchet(c)
    return c.errors


def report(errors, show_all=False, out=sys.stdout):
    cats = {}
    for cat, a, msg in errors.items:
        cats.setdefault(cat, []).append((a, msg))
    for cat in ("deps", "schema", "construction", "untrue", "coverage", "uncovered", "unnamed",
                "audit", "reveal", "compute", "tiles", "screens", "ratchet",
                "learn-list", "on_main"):
        items = cats.get(cat, [])
        if not items:
            continue
        print(f"{cat}: {len(items)}", file=out)
        for a, msg in items if show_all else items[:15]:
            print(f"  {a + ': ' if a else ''}{msg}", file=out)
        if len(items) > 15 and not show_all:
            print(f"  … {len(items) - 15} more (--all lists them)", file=out)


def release_problems(text):
    """The actions that still name code on `main`: a release refuses any (MG10)."""
    return [a.get("id", f"action {i}") for i, a in enumerate(tomllib.loads(text).get("action", []))
            if "on_main" in a]


def cmd_release(root):
    left = release_problems((root / MANIFEST).read_text())
    for i in left:
        print(f"MG10: action {i} has an `on_main` table: its code is not ported yet")
    print(f"{len(left)} actions name code on `main`")
    return 1 if left else 0


def cmd_inventory(root):
    """The inventory the manifest's roots ask for, as JSON lines (for --inventory FILE)."""
    try:
        manifest = (pathlib.Path(root) / MANIFEST).read_text()
    except OSError:
        manifest = ""
    sys.stdout.write("\n".join(cargo_inventory(root, manifest_roots(manifest))) + "\n")
    return 0


def cmd_check(root, inv_path, show_all):
    inv = read_inventory(root, inv_path)
    c = Ctx(root, inv)
    run_checks(c)
    report(c.errors, show_all)
    for n in c.notes:
        print(f"note: {n}")
    n_unc = sum(1 for x in c.errors.items if x[0] == "uncovered")
    print(f"{len(c.actions)} actions; {len(inv.cryptographic)} cryptographic functions, "
          f"{n_unc} uncovered; {len(c.errors.items)} failures")
    return 1 if c.errors.items else 0


# ---------------------------------------------------------------- self-test

def fn_rec(file, name, rules=(3,), callees=(), cross=(), crate="c"):
    return {"kind": "fn", "crate": crate, "file": file, "name": name, "id": f"{file}::{name}",
            "line": 1, "public": True, "rules": list(rules),
            "callees": list(callees),
            "cross": list(cross)}


FIXTURE_MANIFEST = '''schema = 6

[standard."BIP 1"]
name = "A standard"
status = "Deployed"
checked = "2026-10-23"
source = "bips master"

[[row]]
id = "row-one"
section = 2
what = "Thing"
completeness = "All"

[[action]]
id = "one"
name = "Do one"
action = "Does one."
row = "row-one"
standards = ["BIP 1"]
screens = ["faraday-spend"]
functions = ["src/a.rs::f"]
code = ["src/a.rs::f"]

[action.implementation]
crate = "src"
libraries = ["lib1"]
adds = "Nothing."

[action.checked]
vectors = ["v1"]
tests = ["src/a.rs::tests::t_one"]
not_crosschecked = "none here"
selftest = []
fuzz_none = "none here"

[action.secrets]
reveal = "none"
constant_time = "not stated by the library"
wiped = "nothing held"

[action.limits]
lines = ["One."]

[[action.own]]
text = "Refuses it."
kind = "Conservative"
decision = "no decision"

[action.review]
places = []

[[action]]
id = "two"
name = "Do two"
action = "Does two."
row = "row-one"
standards = ["BIP 1"]
screens = []
functions = ["src/a.rs::g"]
code = ["src/a.rs::g"]

[action.implementation]
crate = "src"
libraries = []
adds = "Nothing."

[[action.implementation.written_here]]
what = "The second thing (`src::two`)"
why = "none-established"
note = "No established implementation of it exists."
decision = "F1"

[action.checked]
vectors = []
tests = []
not_crosschecked = "none here"
selftest = []
fuzz_none = "none here"

[action.secrets]
reveal = ["Reveal::Words"]
constant_time = "not stated by the library"
wiped = "nothing held"

[action.limits]
lines = ["Two."]

[library.lib1]
author = "its authors"

[vector.v1]
source = "published"
by = "its authors"
'''

SUPPLY_AUDITS = '''
[[trusted.lib1]]
criteria = "safe-to-deploy"
trusted-publisher = "github:org/lib1"
start = "2025-01-01"
end = "2027-01-01"
'''

SUPPLY_IMPORTS = '''
[[publisher.lib1]]
version = "1.0.0"
when = "2025-06-01"
trusted-publisher = "github:org/lib1"
'''

FIXTURE_FILES = {
    "docs/AUDIT.md": "# Audit\n\n## 1. Crates\n\n| Crate | Computes | Written here | Checked |\n"
                     "|---|---|---|---|\n| `src` | things | **written here** | v |\n\n"
                     "## 2. The key boundary\n\nA secret leaves through one named reasons.\n\n## 3. x\n",
    "docs/CRYPTO-LEARN.md": "## 12. The actions found in the code\n\nThe manifest's two actions.\n\n"
                            "### Keys\n\n| Id | Action |\n|---|---|\n| one | x |\n\n"
                            "### Signing\n\n| Id | Action |\n|---|---|\n| two | y |\n\n## 13. Other\n",
    "docs/KEYS.md": "- it leaves through these one named reasons;\n",
    "CLAUDE.md": "its one named reveals (F70)\n",
    "core/faraday-keys/src/session.rs": "pub enum Reveal {\n    Words,\n}\n",
    "app/features/faraday-spend/Cargo.toml": "[package]\nname = \"faraday-spend\"\n\n"
                                             "[package.metadata.faraday]\nrole = \"feature\"\n",
    "docs/COMPUTE.md": "### 2.3 What takes a token\n\n| Kind | Roots |\n|---|---|\n"
                       "| `Sign` | `a::g` |\n| Faraday's own | `plan::map` |\n\n## 3. Who\n",
    CATALOG: "fn tile(tool: Tool) -> Tile {\n    match tool {\n        Tool::Sign => def(\n"
             "            s.common,\n            s.sign,\n            s.line,\n            s.words,\n"
             "            &[\"BIP-1\"],\n        ),\n    }\n}\n",
    "tools/lint-crypto.counts": "not_crypto 0\nscreens_not 0\nwritten_here 1\nnot_established 0\n",
    "docs/decisions/F1.md": "# F1 A decision\n\n**Kind:** Record\n**Status:** Active\n",
    "docs/decisions/F2.md": "# F2 Another\n\n**Kind:** Record\n**Status:** Amended by F3\n",
    "docs/decisions/F9.md": "# F9 Withdrawn\n\n**Kind:** Record\n**Status:** Withdrawn\n",
    "supply-chain/audits.toml": SUPPLY_AUDITS,
    "supply-chain/imports.lock": SUPPLY_IMPORTS,
    "src/k.rs": "pub const SIDES: usize = 2 + EXTRA;\nconst EXTRA: usize = 4;\n"
                "pub static WORDS: [&str; 3] = [\"a\", \"b\", \"c\"];\n",
    "docs/SPEC.md": "# A spec\n\n**Kind:** Spec\n**Status:** Specified\n"
                    "**Open:** the dice of §2, the coins of §3\n",
}

FIXTURE_CONSTRUCTION = '''
[open_item.dice]
spec = "docs/SPEC.md"
names = "the dice of §2"

[[name_with_digits]]
name = "SHA-256"
reason = "A name."

[[construction]]
id = "dice"
title = "How dice are read"
actions = ["one"]

[[construction.section]]
heading = "The dice"

[[construction.section.para]]
text = "A die has {c:src/k.rs::SIDES} sides, {c:src/k.rs::SIDES|words} in words; SHA-256 (BIP 1) of {len:src/k.rs::WORDS} words is {f:log2({c:src/k.rs::SIDES} * 2)} bits."

[[construction.section.para]]
text = "they are thrown {planned:3} times."
planned = "dice"
'''

FIXTURE_CARGO = '''[[package]]
name = "src"
version = "0.1.0"
dependencies = [
 "lib1",
]

[[package]]
name = "lib1"
version = "1.0.0"
checksum = "abc"
'''


class FakeMain:
    """A `main` for the self-test: {path: text} at the tag and {row's `main`: (main, fate, done)}."""

    def __init__(self, files, rows, problem=None):
        self.files, self.rows, self.problem = files, rows, problem

    def exists(self, path):
        p = path.rstrip("/")
        return not self.problem and (p in self.files or any(f.startswith(p + "/") for f in self.files))

    def text(self, path):
        return None if self.problem else self.files.get(path)

    def row(self, path):
        hits = [k for k in self.rows if path == k or path.startswith(k + "/")]
        return self.rows[max(hits, key=len)] if hits else None


def fixture_inventory(moved=False, extra=False,
                      ignored=False, test=True):
    fl = "src/b.rs" if moved else "src/a.rs"
    recs = [
        fn_rec(fl, "f", callees=["src/a.rs::h", "src/a.rs::g"]),
        fn_rec("src/a.rs", "g"),
        fn_rec("src/a.rs", "h", rules=()),
    ]
    if extra:
        recs.append(fn_rec("src/a.rs", "k"))
    if test:
        recs.append({"kind": "test", "crate": "c", "file": "src/a.rs", "name": "tests::t_one",
                     "line": 9, "ignored": ignored, "cfg": "cfg(test)"})
    return Inventory(json.dumps(r) for r in recs)


def self_test():
    failures = []

    def expect(cond, what):
        print(f"  {'ok  ' if cond else 'FAIL'} {what}")
        if not cond:
            failures.append(what)

    def msgs(c, cat=None):
        return [m for k, _, m in c.errors.items if cat is None or k == cat]

    with tempfile.TemporaryDirectory() as d:
        root = pathlib.Path(d)
        (root / "docs/crypto").mkdir(parents=True)
        (root / "tools/vectors/v1").mkdir(parents=True)
        (root / "tools/vectors/v1/data.txt").write_text("vector\n")
        (root / "Cargo.lock").write_text(FIXTURE_CARGO)
        for rel, text in FIXTURE_FILES.items():
            (root / rel).parent.mkdir(parents=True, exist_ok=True)
            (root / rel).write_text(text)
        (root / "src").mkdir(exist_ok=True)
        (root / MANIFEST).write_text(FIXTURE_MANIFEST)

        def check(inv):
            c = Ctx(root, inv)
            run_checks(c)
            return c

        base = fixture_inventory()
        c = check(base)
        expect(not c.errors.items, f"the fixture passes {msgs(c)}")
        expect(sorted(c.uses["one"]) == ["two"], "one uses two (f calls g)")

        print("a closure in faraday-core stops at glue (§4.4):")
        core = "faraday-core"
        c = Ctx(root, Inventory(json.dumps(r) for r in [
            fn_rec("src/a.rs", "f", crate=core,
                   callees=["src/a.rs::h", "src/a.rs::q", "src/a.rs::Faraday::t"]),
            fn_rec("src/a.rs", "g", crate=core),
            fn_rec("src/a.rs", "h", rules=(), crate=core),
            fn_rec("src/a.rs", "q", rules=(), crate=core, callees=["src/a.rs::g"]),
            fn_rec("src/a.rs", "Faraday::t", rules=(), crate=core,
                   callees=["src/a.rs::k"]),
            fn_rec("src/a.rs", "k", crate=core),
        ]))
        expect(c.closure["one"] == {"src/a.rs::f", "src/a.rs::q"},
               f"a helper reaching no crypto and a Faraday method are left out: {sorted(c.closure['one'])}")
        expect(sorted(c.uses["one"]) == ["two"], "a helper on the way to another root is kept")

        print("coverage:")
        c = check(fixture_inventory(extra=True))
        expect(any("src/a.rs::k is cryptographic" in m for m in msgs(c, "uncovered")),
               "an uncovered function fails")

        print("a function that is not where the manifest says:")
        c = check(fixture_inventory(moved=True))
        expect(any("is not a function the inventory finds" in m for m in msgs(c, "untrue")),
               "a root the inventory does not find fails as untrue")

        print("a missing test or vector:")
        c = check(fixture_inventory(test=False))
        expect(any("t_one" in m for m in msgs(c, "untrue")), "a missing test fails")
        c = check(fixture_inventory(ignored=True))
        expect(any("#[ignore]" in m for m in msgs(c, "untrue")), "an ignored test fails")
        (root / "tools/vectors/v1/data.txt").rename(root / "tools/vectors/v1/other.txt")
        (root / "tools/vectors/v1").rename(root / "tools/vectors/v2")
        c = check(base)
        expect(any("tools/vectors/v1" in m for m in msgs(c, "untrue")), "a missing vector folder fails")
        (root / "tools/vectors/v2").rename(root / "tools/vectors/v1")
        (root / "tools/vectors/v1/other.txt").rename(root / "tools/vectors/v1/data.txt")

        print("what is still on main (schema 6, MG10):")
        on_main = ('code = ["src/a.rs::f"]\n\n[action.on_main]\n'
                   'functions = ["faraday/x/src/old.rs::T::run"]\n'
                   'tests = ["faraday/x/tests/all/t.rs::holds"]\nscreens = ["Check"]\n')
        main_files = {
            "faraday/x/src/old.rs": "impl T {\n    fn run() {}\n}\n",
            "faraday/x/tests/all/t.rs": "#[test]\nfn holds() {}\n",
            MAIN_SCREENS: "//! | `Check` | `screens/check.rs` |\npub enum Screen {\n    Check,\n}\n",
        }
        main_rows = {"faraday/x/src": ("faraday/x/src", "port", False),
                     "faraday/x/tests": ("faraday/x/tests", "drop", True),
                     "faraday/faraday-core/src/screens": ("faraday/faraday-core/src/screens", "port",
                                                          False)}

        def mg10(old, new, files=None, rows=None, problem=None, extra=None):
            """The fixture with `on_main` added, `old` replaced by `new`, read against a `main`
            of `files` and `rows`: the failures of every category."""
            path = root / MANIFEST
            before = path.read_text()
            text = before.replace('code = ["src/a.rs::f"]\n', on_main, 1).replace(old, new, 1)
            path.write_text(text)
            made = root / extra if extra else None
            if made:
                made.parent.mkdir(parents=True, exist_ok=True)
                made.write_text("fn run() {}\n")
            try:
                c = Ctx(root, base, main=FakeMain(main_files if files is None else files,
                                                  main_rows if rows is None else rows, problem))
                run_checks(c)
            finally:
                path.write_text(before)
                if made:
                    made.unlink()
            return msgs(c)

        m = mg10("", "")
        expect(not m, f"a function, a test and a screen still on main pass {m}")
        m = mg10('code = ["src/a.rs::f"]', 'code = ["src/a.rs::f", "faraday/x/src/old.rs::T::run"]')
        expect(not m, f"`code` may name a function on main {m}")
        m = mg10('code = ["src/a.rs::f"]', 'code = ["src/a.rs::f", "faraday/x/src/old.rs::T::gone"]')
        expect(any("which is not in `functions` or `on_main.functions`" in x for x in m),
               "`code` names only a function the action names")
        m = mg10("", "", rows=dict(main_rows, **{"faraday/x/src": ("faraday/x/src", "port", True)}))
        expect(any("T::run: its row (faraday/x/src, port) is done" in x for x in m),
               "a function whose row is done fails")
        m = mg10("T::run", "T::walk")
        expect(any("T::walk is not in faraday/x/src/old.rs" in x for x in m),
               "a function that is not in its file at the tag fails")
        m = mg10("", "", extra="faraday/x/src/old.rs")
        expect(any("resolves on `next`" in x for x in m), "a path that also resolves on next fails")
        m = mg10("", "", rows=dict(main_rows, **{"faraday/x/tests": ("faraday/x/tests", "copy", True)}))
        expect(any("holds: its row (faraday/x/tests, copy) is done" in x for x in m),
               "a test whose copy row is done fails; a drop row's never moves (TS4)")
        m = mg10('screens = ["Check"]', 'screens = ["Gone"]')
        expect(any("Gone is not a Screen variant" in x for x in m), "a screen that was not on main fails")
        m = mg10("", "", rows=dict(main_rows, **{"faraday/faraday-core/src/screens": (
            "faraday/faraday-core/src/screens", "port", True)}))
        expect(any("screen Check: its row" in x for x in m), "a screen whose row is done fails")
        m = mg10('screens = ["Check"]', 'screens = ["starter:write"]')
        expect(not m, f"a Starter page is a screen on main {m}")
        m = mg10("", "", problem="MG1: the tag is missing")
        expect(any("MG10: `main` cannot be read: MG1" in x for x in m), "a missing tag fails")
        m = mg10('[action.on_main]\n', '[action.on_main]\nfuzz = ["x"]\n')
        expect(any("fuzz" in x for x in m), "on_main holds functions, tests and screens only")

        print("the checked places (§3.2), each broken in turn:")

        def broken(rel, old, new, cat, needle, inv=None):
            """Check with `old` replaced by `new` in a file; True if `needle` is among the
            failures of `cat`. The file is put back."""
            path = root / rel
            before = path.read_text()
            assert old in before, (rel, old)
            path.write_text(before.replace(old, new, 1) if old else before + new)
            try:
                c = check(inv or base)
            finally:
                path.write_text(before)
            return any(needle in m for m in msgs(c, cat)), c

        c = check(base)
        expect(not c.errors.items and not c.notes, f"the fixture's places agree {msgs(c)}")
        ok, _ = broken("docs/AUDIT.md", "| `src` | things", "| `other` | things", "audit",
                       "no row for `src`")
        expect(ok, "AUDIT §1: a crate an action names with no row fails")
        ok, _ = broken("docs/AUDIT.md", "| v |\n", "| v |\n| `gone` | x | y | z |\n", "audit",
                       "row for `gone`")
        expect(ok, "AUDIT §1: a row no action names fails")
        ok, _ = broken("docs/AUDIT.md", "**written here**", "a crate", "audit",
                       "does not say 'written here'")
        expect(ok, "AUDIT §1: an action that writes here and a row that does not say so fails")
        ok, _ = broken("docs/AUDIT.md", "**written here**", "No primitive is written here", "audit",
                       "does not say 'written here'")
        expect(ok, "AUDIT §1: 'No primitive is written here' is not the claim")
        tail = "\n\n## 2. The key boundary\n\nA secret leaves through one named reasons.\n\n## 3. x\n"
        ok, _ = broken("docs/AUDIT.md", "| `src` | things | **written here** | v |" + tail,
                       "| `other` | things | **written here** | v |" + tail
                       + "\n## 4. Carries\n\n| `src` | carries |\n\n## 5. y\n", "audit",
                       "§4 has `src` computing nothing")
        expect(ok, "AUDIT §4: a crate that computes nothing and an action that writes there fails")
        ok, _ = broken("docs/CRYPTO-LEARN.md", "| one | x |\n", "", "learn-list",
                       "action `one` is in no table")
        expect(ok, "CRYPTO-LEARN §12: an action with no row fails")
        ok, _ = broken("docs/CRYPTO-LEARN.md", "| one | x |\n", "| one | x |\n| nine | z |\n",
                       "learn-list", "row for `nine`")
        expect(ok, "CRYPTO-LEARN §12: a row for an id that is no action fails")
        ok, _ = broken("docs/CRYPTO-LEARN.md", "| two | y |\n", "| two | y |\n| one | x |\n",
                       "learn-list", "action `one` is in 2 tables")
        expect(ok, "CRYPTO-LEARN §12: an action in two groups fails")
        ok, _ = broken("docs/CRYPTO-LEARN.md", "manifest's two actions", "manifest's three actions",
                       "learn-list", "write `two`")
        expect(ok, "CRYPTO-LEARN §12: a count that differs from the manifest's fails")
        ok, _ = broken("docs/CRYPTO-LEARN.md", "## 12. The actions", "## 12. The things",
                       "learn-list", "no `## 12.")
        expect(ok, "CRYPTO-LEARN §12: a missing heading fails")
        ok, _ = broken(SESSION, "    Words,\n", "    Words,\n    Seed,\n",
                       "reveal", "Reveal::Seed is named by no action")
        expect(ok, "a Reveal variant no action names fails")
        ok, _ = broken("docs/KEYS.md", "one named", "fourteen named", "reveal", "write `one`")
        expect(ok, "the count of reveals in words must be the variants' count")
        ok, _ = broken("CLAUDE.md", "one named reveals", "two named reveals", "reveal", "CLAUDE.md:1")
        expect(ok, "and in CLAUDE.md")
        ok, _ = broken("CLAUDE.md", "its one named reveals", "its named reveals", "reveal", "CLAUDE.md")
        expect(not ok, "a phrase with no count in it holds none")
        ok, _ = broken("docs/COMPUTE.md", "| Faraday's own", "| `Kdf` | `a::zzz` |\n| Faraday's own",
                       "compute", "names `a::zzz`")
        expect(ok, "COMPUTE §2.3: a root the inventory does not find fails")
        ok, _ = broken("docs/COMPUTE.md", "| Faraday's own", "| `Kdf` | `a::k` |\n| Faraday's own",
                       "compute", "which no action covers", fixture_inventory(extra=True))
        expect(ok, "COMPUTE §2.3: a root no action covers fails")
        ok, _ = broken("docs/COMPUTE.md", "| Faraday's own", "| `Other` | `a::zzz` |\n| Faraday's own",
                       "compute", "zzz")
        expect(not ok, "COMPUTE §2.3: a kind outside the list is not checked")
        ok, _ = broken(CATALOG, '"BIP-1"', '"BIP-1", "BIP-370"', "tiles",
                       "\"BIP-370\"")
        expect(ok, "a Tools tag that is no standard of the manifest fails")
        ok, _ = broken(CATALOG, '"BIP-1"', '"BIP-1", "sat"', "tiles",
                       '"sat"')
        expect(ok, "a tag that names no standard fails")
        ok, c = broken("docs/crypto/actions.toml", "", '\n[[tag_no_standard]]\ntag = "sat"\n'
                       'reason = "A unit."\n', "tiles", '"sat"')
        expect(not ok, f"and passes once [[tag_no_standard]] gives its reason {msgs(c, 'tiles')}")
        catalog = root / CATALOG
        before = catalog.read_text()
        catalog.write_text(before.replace('"BIP-1"', '"BIP-1", "One"'))
        try:
            ok, c = broken("docs/crypto/actions.toml", 'name = "A standard"', 'name = "A standard"\n'
                           'tags = ["One"]', "tiles", '"One"')
        finally:
            catalog.write_text(before)
        expect(not ok, f"a tag a standard lists in `tags` names it {msgs(c, 'tiles')}")
        ok, _ = broken(CATALOG, "Tool::Sign", "Tool::Decode", "tiles",
                       "\"BIP-1\" (BIP 1) on a Tool::Decode tile")
        expect(ok, "a Tools tag no action on the tile's screen backs fails")
        ok, _ = broken(CATALOG, "Tool::Sign", "Tool::Mystery", "tiles",
                       "TILE_SCREENS")
        expect(ok, "a tile that leads somewhere check.py does not know fails")
        ok, c = broken("docs/crypto/actions.toml", "", '\n[[not_crypto]]\nfunction = "src/a.rs::h"\n'
                       'reason = "A lookup."\n', "ratchet", "allows 0")
        expect(ok, "the not_crypto count rising above tools/lint-crypto.counts fails")
        ok, c = broken("tools/lint-crypto.counts", "not_crypto 0", "not_crypto 3", "ratchet", "allows")
        expect(not ok and any("lower the count to 0" in n for n in c.notes),
               "the count falling is a note to lower the file")
        ok, _ = broken("docs/crypto/actions.toml", "", '\n[[hold]]\naction = "nope"\ncheck = "x"\n'
                       'case = "y"\ndecision = "F1"\n', "schema", "action `nope` is not an action")
        expect(ok, "a [[hold]] names an action")
        row2 = '\n[[row]]\nid = "row-two"\nsection = 3\nwhat = "W"\ncompleteness = "C"\n'
        ok, _ = broken("docs/crypto/actions.toml", "", row2, "schema", "row-two has no action")
        expect(ok, "a row with no action, no `uses` and no `no_action` fails")
        ok, c = broken("docs/crypto/actions.toml", "", row2 + 'no_action = "Not built."\n'
                       'standard = "S"\nverified = "None"\nown = "None"\n', "schema", "row-two")
        expect(not ok, f"a row with no action and its three texts passes {msgs(c, 'schema')}")
        ok, _ = broken("docs/crypto/actions.toml", "", row2 + 'no_action = "Not built."\n', "schema",
                       "gives `standard`, `verified` and `own`")
        expect(ok, "a row with no action gives its three texts")
        ok, c = broken("docs/crypto/actions.toml", "", row2 + 'uses = ["one"]\n', "schema", "row-two")
        expect(not ok, f"a row that uses another row's action passes {msgs(c, 'schema')}")
        ok, _ = broken("docs/crypto/actions.toml", "", row2 + 'uses = ["nope"]\n', "schema",
                       "names nope, which is not an action")
        expect(ok, "a row uses only actions that exist")
        ok, _ = broken("docs/crypto/actions.toml", 'completeness = "All"\n',
                       'completeness = "All"\nown = "Typed."\n', "schema", "takes its cells from them")
        expect(ok, "a row with its own actions types no cell")
        print("independence (F160, F177):")
        nocc = 'not_crosschecked = "none here"\nselftest'
        ok, _ = broken("docs/crypto/actions.toml", nocc,
                       'not_crosschecked = "none here"\nindependence = { class = "outside" }\nselftest',
                       "schema", "`independence` is for an action with a cross-check area")
        expect(ok, "an action with no area states no independence")
        ok, _ = broken("docs/crypto/actions.toml", nocc, 'crosscheck = "x"\nselftest', "schema",
                       "`independence = { class, author }` is missing")
        expect(ok, "an action with an area states its reference's independence")
        ok, _ = broken("docs/crypto/actions.toml", nocc, 'crosscheck = "x"\nindependence = '
                       '{ class = "outside" }\nselftest', "schema", "`independence.author`")
        expect(ok, "an action with an area names who wrote its reference")
        ok, _ = broken("docs/crypto/actions.toml", nocc, 'crosscheck = "x"\nindependence = '
                       '{ class = "own" }\nselftest', "schema", "`independence.ours`")
        expect(ok, "a check against Faraday's own second implementation names what it covers")
        ok, _ = broken("docs/crypto/actions.toml", nocc, 'crosscheck = "x"\nindependence = '
                       '{ class = "own", author = "us", ours = "x" }\nselftest', "schema",
                       "names no outside `author`")
        expect(ok, "an own class names no outside author")
        ok, _ = broken("docs/crypto/actions.toml", nocc, 'crosscheck = "x"\nindependence = '
                       '{ class = "outside", author = "them", ours = "x" }\nselftest', "schema",
                       "has no `ours`")
        expect(ok, "an outside reference names no part of Faraday's")
        ok, _ = broken("docs/crypto/actions.toml", 'row = "row-one"\nstandards',
                       'row = "row-one"\nnovel_rank = 1\nstandards', "schema", "carries the `label`")
        expect(ok, "a novel action carries the own-specification label")
        ok, _ = broken("docs/crypto/actions.toml", '[library.lib1]\nauthor = "its authors"\n', "",
                       "schema", "has no [library.lib1]")
        expect(ok, "a library an action names says who wrote it")
        ok, _ = broken("docs/crypto/actions.toml", 'source = "published"\nby = "its authors"\n',
                       'source = "published"\n', "schema", "`by`, who published")
        expect(ok, "a published vector folder says by whom")
        ok, _ = broken("docs/crypto/actions.toml",
                       '[vector.v1]\nsource = "published"\nby = "its authors"\n', "",
                       "schema", "has no [vector.v1]")
        expect(ok, "a vector folder an action names says whose answers it holds")

        print("the pieces written here and what is established (ESTABLISHED §2.2):")
        piece = "[[action.implementation.written_here]]\n"
        two = ("what = \"The second thing (`src::two`)\"\nwhy = \"none-established\"\n"
               "note = \"No established implementation of it exists.\"\ndecision = \"F1\"\n")
        for old, new, needle, what in (
                ("why = \"none-established\"", "why = \"because\"", "is not one of",
                 "a reason outside the four fails"),
                ("why = \"none-established\"", "why = \"does-not-fit\"", "exactly when why",
                 "does-not-fit without unfit fails"),
                ("decision = \"F1\"\n", "decision = \"F1\"\nunfit = \"x 1.0\"\n", "exactly when why",
                 "unfit on another reason fails"),
                ("decision = \"F1\"\n", "decision = \"F1\"\ntier = \"computes\"\n", "is not carries",
                 "a tier other than carries fails"),
                ("note = \"No established implementation of it exists.\"\n", "", "`note` is missing",
                 "a piece without a note fails"),
                ("decision = \"F1\"\n", "decision = \"F1\"\nwhat2 = \"x\"\n", "unknown key `what2`",
                 "a key the schema does not have fails"),
                ("decision = \"F1\"\n", "decision = \"F9\"\n", "F9 is not Active",
                 "a withdrawn decision fails"),
                ("decision = \"F1\"\n", "decision = \"F77\"\n", "F77 has no file",
                 "a decision with no file fails"),
                ("decision = \"F1\"\n", "decision = \"F1, F9\"\n", "F9 is not Active",
                 "a piece with two decisions checks each")):
            ok, _ = broken("docs/crypto/actions.toml", piece + two, piece + two.replace(old, new, 1),
                           "schema", needle)
            expect(ok, what)
        ok, _ = broken("docs/crypto/actions.toml", piece + two,
                       piece + two.replace('decision = "F1"', 'decision = "F1, F2"', 1), "schema", "")
        expect(not ok and not msgs(check(base), "schema"), "a piece with two decisions passes")
        ok, _ = broken("docs/crypto/actions.toml", piece + two,
                       piece + two + "tier = \"carries\"\n", "audit", "not §4 or §5")
        expect(ok, "tier carries on a crate AUDIT §4 and §5 do not list fails")
        ok, _ = broken("tools/lint-crypto.counts", "written_here 1", "written_here 0", "ratchet",
                       "allows 0")
        expect(ok, "more pieces than tools/lint-crypto.counts allows fails")
        trusted = SUPPLY_AUDITS
        ok, _ = broken(AUDITS, trusted, "", "untrue", "lib1 1.0.0 is not established")
        expect(ok, "a library with no trust entry, audit or wildcard audit fails")
        ok, _ = broken(AUDITS, "github:org/lib1", "github:org/other", "untrue", "is not established")
        expect(ok, "a trust entry for another publisher than the lock records fails")
        ok, _ = broken(IMPORTS, "2025-06-01", "2024-06-01", "untrue", "is not established")
        expect(ok, "a version published before the entry's start fails")
        ok, _ = broken(AUDITS, "safe-to-deploy", "safe-to-run", "untrue", "is not established")
        expect(ok, "a trust entry for other criteria fails")

        def supplied(audits, imports, extra=""):
            """The messages about lib1 with the supply-chain files replaced."""
            a0, i0, m0 = (root / AUDITS).read_text(), (root / IMPORTS).read_text(), (root / MANIFEST).read_text()
            (root / AUDITS).write_text(audits)
            (root / IMPORTS).write_text(imports)
            (root / MANIFEST).write_text(m0 + extra)
            try:
                return [m for m in msgs(check(base), "untrue") + msgs(check(base), "ratchet")]
            finally:
                (root / AUDITS).write_text(a0)
                (root / IMPORTS).write_text(i0)
                (root / MANIFEST).write_text(m0)

        def imported(*lines):
            return "\n".join(lines) + "\n"

        full = imported("[[audits.src.audits.lib1]]", 'criteria = "safe-to-deploy"', 'version = "1.0.0"')
        out = supplied("", full)
        expect(not out, f"an imported full audit establishes a version {out}")
        chain = imported("[[audits.src.audits.lib1]]", 'criteria = "safe-to-deploy"', 'version = "0.9.0"',
                         "[[audits.src.audits.lib1]]", 'criteria = "safe-to-deploy"', 'delta = "0.9.0 -> 1.0.0"')
        expect(not supplied("", chain), "a delta chain from a full audit establishes a version")
        bare = imported("[[audits.src.audits.lib1]]", 'criteria = "safe-to-deploy"', 'delta = "0.9.0 -> 1.0.0"')
        expect(any("is not established" in m for m in supplied("", bare)),
               "a chain of deltas with no full audit does not")
        run = full.replace("safe-to-deploy", "safe-to-run")
        expect(any("is not established" in m for m in supplied("", run)),
               "an imported audit for other criteria does not")
        wild = imported("[[publisher.lib1]]", 'version = "1.0.0"', 'when = "2025-06-01"', "user-id = 7",
                        "[[audits.src.wildcard-audits.lib1]]", 'criteria = "safe-to-deploy"', "user-id = 7",
                        'start = "2025-01-01"', 'end = "2027-01-01"')
        expect(not supplied("", wild), "an imported wildcard audit for the recorded publisher establishes it")
        late = wild.replace("2027-01-01", "2025-03-01")
        expect(any("is not established" in m for m in supplied("", late)),
               "a wildcard audit that ended before the version was published does not")
        entry = ('\n[[not_established]]\ncrate = "lib1"\nreason = "R."\ndecision = "F1"\n')
        out = supplied("", "", entry)
        expect(not any("is not established" in m for m in out) and any("allows 0" in m for m in out),
               f"an entry stands for a library that is not established, within its count {out}")
        expect(any("[[not_established]] lib1 is stale" in m for m in supplied(trusted, SUPPLY_IMPORTS, entry)),
               "an entry for a library that has become established is stale")

        print("a library reached through another crate (F179):")
        (root / "lib/t/src").mkdir(parents=True)
        (root / "lib/t/Cargo.toml").write_text('[package]\nname = "t"\n\n[dependencies]\nlib2 = "1"\n')
        (root / "lib/u/src").mkdir(parents=True)
        (root / "lib/u/Cargo.toml").write_text('[package]\nname = "u"\n\n[dependencies]\n')
        recs = [json.loads(json.dumps(r)) for r in base.fns.values()] + base.tests
        for r in recs:
            if r.get("id") == "src/a.rs::f":
                r["cross"] = ["t::w"]
        via_inv = Inventory(json.dumps(r) for r in recs + [
            fn_rec("lib/t/src/lib.rs", "w", crate="t"),
            fn_rec("lib/u/src/lib.rs", "w", crate="u")])
        cargo_before = (root / "Cargo.lock").read_text()
        (root / "Cargo.lock").write_text(cargo_before + '\n[[package]]\nname = "lib2"\n'
                                         'version = "2.0.0"\nchecksum = "def"\n')
        table = '[library.lib1]\n'
        lib2 = '[library.lib2]\nauthor = "its authors"\n\n[library.lib1]\n'
        impl = 'libraries = ["lib1"]\n'

        def through_case(entry, inv, tables=True):
            path = root / MANIFEST
            before = path.read_text()
            text = before.replace(impl, impl + f"through = [{entry}]\n", 1)
            path.write_text(text.replace(table, lib2, 1) if tables else text)
            try:
                c = check(inv)
            finally:
                path.write_text(before)
            return [m for m in msgs(c) if ("through" in m or "lib2" in m) and "established" not in m]

        good = '{ library = "lib2", crate = "lib/t" }'
        out = through_case(good, via_inv)
        expect(not out, f"a library the action reaches through a crate that depends on it passes {out}")
        out = through_case(good, base)
        expect(any("reach no function of lib/t" in m for m in out),
               f"a crate the action's functions do not reach fails {out}")
        recs_out = [json.loads(json.dumps(r)) for r in recs]
        for r in recs_out:
            if r.get("id") == "src/a.rs::f":
                r["cross"] = ["t::not_printed"]
        out = through_case(good, Inventory(json.dumps(r) for r in recs_out))
        expect(not out, f"a call into a crate reaches it when the inventory leaves the callee out {out}")
        out = through_case('{ library = "lib2", crate = "lib/u" }', via_inv)
        expect(any("lib/u does not depend on lib2" in m for m in out),
               f"a crate that does not depend on the library fails {out}")
        out = through_case('{ library = "lib2", crate = "src" }', via_inv)
        expect(any("the action's own crate" in m for m in out), f"the action's own crate fails {out}")
        out = through_case('{ library = "lib1", crate = "lib/t" }', via_inv)
        expect(any("in `libraries` already" in m for m in out), f"a library named twice fails {out}")
        out = through_case(good, via_inv, tables=False)
        expect(any("has no [library.lib2]" in m for m in out),
               f"a library reached through a crate says who wrote it {out}")
        (root / "Cargo.lock").write_text(cargo_before)
        c = check(base)
        expect(not c.errors.items, f"and the fixture is whole again {msgs(c)}")

        print("a construction (§18.6):")
        m0 = (root / MANIFEST).read_text()
        (root / MANIFEST).write_text(m0 + FIXTURE_CONSTRUCTION)
        c = check(base)
        expect(not c.errors.items, f"a whole construction passes {msgs(c)}")
        g = gen_module()
        secs, probs = g.render_construction(root, tomllib.loads(
            (root / MANIFEST).read_text())["construction"][0])
        expect(not probs and secs[0][1] == [
            ("para", "A die has 6 sides, six in words; SHA-256 (BIP 1) of 3 words is 3.6 bits."),
            ("para", "Not in the app yet: they are thrown 3 times.")],
            f"its placeholders are filled from the code, a planned paragraph led as planned {secs}")
        cases = [
            ("{c:src/k.rs::SIDES} sides", "{c:src/k.rs::NOPE} sides", "has no constant",
             "a placeholder that does not resolve fails"),
            ("{c:src/k.rs::SIDES} sides", "{c:src/gone.rs::SIDES} sides", "no such file",
             "a placeholder naming a file that does not exist fails"),
            ("{c:src/k.rs::SIDES} sides", "6 sides", "`6` is a number typed",
             "a typed digit fails"),
            ("A die has", "A `die` has", "backticks", "a code name in backticks fails"),
            ('planned = "dice"', 'planned = "dice"\n\n[[construction.section.para]]\npiece = "Die"\n'
             'does = "Rolls"\ninstead = "a coin"', "no `why`", "a piece entry missing a field fails"),
            ('planned = "dice"', 'planned = "dice"\n\n[[construction.section.para]]\npiece = "Die"\n'
             'does = "Rolls 4"\ninstead = "a coin"\nwhy = "It is not fair."', "is a number typed",
             "a piece entry's field holds the digit rule"),
            ('planned = "dice"', 'planned = "coins"', "names no [open_item.coins]",
             "a planned item that is no open item fails"),
            ('names = "the dice of §2"', 'names = "the dice of §9"', "no longer names",
             "an open item no Spec's Open line names fails"),
            ("in words;", "in words, {planned:7};", "only for a planned paragraph",
             "a number of work not built outside a planned paragraph fails"),
            ('actions = ["one"]', 'actions = ["nine"]', "action nine does not exist",
             "an action that does not exist fails"),
            ("[[construction.section.para]]\ntext = \"they",
             "[[construction.section.para]]\ntable = \"plates\"\n\n[[construction.section.para]]\n"
             "text = \"they", "table `plates`", "a table gen.py does not write fails"),
        ]
        for old, new, needle, what in cases:
            ok, c = broken(MANIFEST, old, new, "construction", needle)
            expect(ok, f"{what} {msgs(c, 'construction')[:2] if not ok else ''}")
        (root / MANIFEST).write_text(m0)
    print("the roots the inventory is asked for:")
    sample = ('[[action]]\nid = "a"\nfunctions = ["x/src/a.rs::f", "y/src/b.rs::T::g"]\n'
              '[[action]]\nid = "b"\nfunctions = ["x/src/a.rs::f"]\n'
              '[[not_crypto]]\nfunction = "z/src/c.rs::h"\nreason = "r"\n')
    expect(manifest_roots(sample) == ["x/src/a.rs::f", "y/src/b.rs::T::g", "z/src/c.rs::h"],
           "every root and not_crypto function, once, in any crate")
    expect({"Proposed Standard", "Internet Standard", "Best Current Practice"} <= STATUSES,
           "the RFC statuses are accepted")
    expect(release_problems('[[action]]\nid = "a"\n[action.on_main]\ntests = ["t"]\n'
                            '[[action]]\nid = "b"\n') == ["a"],
           "a release refuses the action with an on_main table, and only it (MG10)")
    if failures:
        print(f"\n{len(failures)} self-test checks failed")
        return 1
    print("\nself-test passed")
    return 0


def main(argv):
    if argv[:1] == ["--self-test"]:
        return self_test()
    inv_path, show_all, rest = None, False, []
    it = iter(argv)
    for x in it:
        if x == "--inventory":
            inv_path = next(it, None)
        elif x == "--all":
            show_all = True
        else:
            rest.append(x)
    if rest[:1] == ["check"] and len(rest) == 1:
        return cmd_check(ROOT, inv_path, show_all)
    if rest[:1] == ["inventory"] and len(rest) == 1:
        return cmd_inventory(ROOT)
    if rest[:1] == ["release"] and len(rest) == 1:
        return cmd_release(ROOT)
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
