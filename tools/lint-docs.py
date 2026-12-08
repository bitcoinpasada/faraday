#!/usr/bin/env python3
# Documentation lint (docs/README.md, docs/STRUCTURE-PASS.md phase 2).
#
# On next (docs/spec/08-conventions.md 4.6) the rules are main's, numbered as there, with these
# changes: rule 1 follows 4.1 (a Reference has no Status, a Record has Status, Area and Held by, History
# has Kind History or a Record header, the Migration folders docs/plan/ and docs/migration/ need none);
# rule 2 checks a path that does not resolve in next's tree, in a Spec, a Record, a Migration document
# or a section of docs/spec/, against main's frozen tree (d89dde5de), and a path a decision names that
# was renamed before it landed through RECORD_RENAMES; rule 5 asks a decision numbered above F335 for
# a `**Held by:**` of 5.6's form; rule 7 lets a decision or a Migration document name a recipe of
# main's justfiles at the frozen commit, since it says what `main` ran.
#
# Six rules, so that a document says what kind it is, cites only what
# exists, and holds what is true now or still to be built, not how it was
# built (CLAUDE.md, "Docs").
#
# 1. Header. Every tracked .md under docs/ (not docs/history/
#    or docs/deps/) carries `**Kind:**` in its first 12 lines, a
#    Record a `**Status:**` too and a Spec an `**Open:**`. The root README.md is the project's front
#    page and has none. Each .md under docs/history/
#    carries `**Kind:** History` there.
#
# 2. Paths. Every backticked repository path in a .md file resolves: a
#    span that starts with core/, faraday/, tools/, docs/, fuzz/,
#    third_party/ or supply-chain/, or is a root file
#    (README.md, CLAUDE.md, Cargo.toml, justfile and the like).
#    Before the check a trailing `:123` (or `:12,40`), `#anchor`, ` §...`
#    and trailing punctuation, before and after the line number, are
#    stripped. Not checked:
#      - spans containing * < { … or $ (patterns and templates)
#      - fenced code blocks
#      - anything under docs/history/ as a source (records)
#      - out/ paths and target directories (build outputs)
#    A local/ path anywhere outside CLAUDE.md is an error: local/ is
#    private and never cited.
#
# 3. Open work. A Spec carries `**Open:**` in its first 12 lines, saying
#    what is not built; a Reference or Record carries none. A Spec with
#    nothing open is Reference, and its plan goes to docs/history/.
#
# 4. No plan in a Reference. A Spec is a plan and may hold one; a
#    Reference is what is built, so a heading of plan or build log in it
#    (rules for the implementing agent, batches, order of work, how it
#    gets built, what changes from today, estimates, questions for the
#    owner, docs-and-tour task lists) fails, and so does a line of build
#    log in its text: a dated "Built 2026-10-19", "Specified, not built",
#    or words for the implementing agent. A section whose whole body is a
#    stub naming where it moved is not kept: a section that is only about
#    building is deleted, and a section number is never reused.
#
# 5. Decisions. docs/DECISIONS.md's table has one row per decision, F1
#    upward with none missing or twice; each row links its file, under
#    docs/history/decisions/ when its status is Replaced, Superseded or
#    Withdrawn and under docs/decisions/ otherwise; the file's Status
#    line is the row's; and every file in either folder has a row. The
#    rows are what tools/decisions-index.py makes from the decisions'
#    headers (title, date, Status, Area), in number order.
#
# 7. Recipes. Every `just <recipe>` that starts a backticked span or a line
#    of a fenced block in a .md file (not docs/history/) names a recipe of
#    justfile, build/build.just or an import of them. Variable
#    assignments (`dev=1`) and options (`--fresh`) before the
#    recipe are skipped; its arguments are not checked.
#
# 8. No work list in a Spec or Reference (F214): no table whose first
#    column is Batch, no batch named in an `**Open:**` line, and in a Spec
#    no heading of batches or order of work.
#
# 9. Index. The "Every document" list of docs/README.md is what
#    tools/docs-index.py makes from the documents' headers.
#
# 10. Citations. In a comment of a Rust, TOML, Python or shell file, a
#    citation of section 15 or 16 (the sections of the retired plans that
#    no longer exist under those numbers) names its document or standard
#    on the same line or an earlier line of the same comment block
#    (consecutive `//` or `#` lines): a docs/ document's name (LAYOUT,
#    `docs/LAYOUT.md`), a standard (BIP-174, RFC 9106) or NEW-WALLET. A .md
#    file's own section references are not checked.
#
# Prints `file:line: message` for each failure and exits non-zero if
# there is one. Run from the repository root; `just lint` does (`python3 -I -B tools/lint-docs.py`).

import os
import re
import subprocess
import sys

os.chdir(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

for tool in ("docs-index", "decisions-index"):
    if not os.path.exists(f"tools/{tool}.py"):
        print(f"lint-docs: tools/{tool}.py is missing")
        sys.exit(1)
    for args in (["--self-test"], ["check"]):
        if subprocess.run(
            [sys.executable, "-I", "-B", f"tools/{tool}.py", *args],
            stdout=subprocess.DEVNULL if args == ["--self-test"] else None,
        ).returncode:
            sys.exit(1)

def ls(*args):
    return subprocess.run(["git", "ls-files", *args, "-z"], check=True,
                          capture_output=True, text=True).stdout.split("\0")


# Tracked files, and files not yet added below the root (a document or a
# tool being written is checked before it is committed; a stray file at
# the root is not).
listing = ls("--cached") + [f for f in ls("--others", "--exclude-standard")
                            if "/" in f]
files = sorted(f for f in listing if f and os.path.exists(f))
known = set(files)
dirs = set()
for f in files:
    d = os.path.dirname(f)
    while d:
        dirs.add(d)
        d = os.path.dirname(d)
root_files = {f for f in files if "/" not in f}
ROOT_NAMES = {"README.md", "CLAUDE.md", "Cargo.toml", "Cargo.lock", "justfile",
              "LICENSE", "SECURITY.md", "deny.toml"}

PREFIXES = ("adapters/", "app/", "build/", "core/", "kit/", "roots/", "runtime/", "tools/", "docs/",
            "fuzz/", "third_party/", "supply-chain/", "faraday/")
FROZEN = "d89dde5de"
SKIP_CHARS = ("*", "<", "{", "…", "$")
failures = []


def fail(path, line, msg):
    failures.append(f"{path}:{line}: {msg}")


# Rule 4: no plan in a Reference.
PLAN = re.compile(
    r"implementing agent|for the agent|order of work|how (this|it) gets built"
    r"|building it|what changes from today|docs and (snapshots|tour)"
    r"|\bbatch(es)?\b|estimate|questions for the owner|open questions", re.I)
LOG_LINE = re.compile(
    r"(^|[.;:]\s+|\()\**Built( on)? \(?\d{4}-\d{2}-\d{2}"
    r"|specified, not built|implementing agent", re.I)


def check_log(f, kind):
    if kind != "Reference":
        return
    lines = open(f, encoding="utf-8").read().split("\n")
    fenced = False
    heads = []
    for n, l in enumerate(lines):
        if re.match(r"\s*(```|~~~)", l):
            fenced = not fenced
            continue
        if fenced:
            continue
        m = re.match(r"(#+)\s+(.*)", l)
        if m:
            heads.append((n, len(m.group(1)), m.group(2)))
        elif LOG_LINE.search(l):
            fail(f, n + 1, "a line of build log in a Reference; delete it "
                           "(git keeps it)")
    for n, _level, title in heads:
        if not PLAN.search(title):
            continue
        fail(f, n + 1, f"heading `{title}` is plan or build log in a "
                       "Reference; delete the section (git keeps it)")


# Rule 8: no work list in a Spec or Reference (F214).
WORK_WORD = re.compile(r"\bbatch(es)?\b", re.I)
WORK_HEAD = re.compile(r"\bbatch(es)?\b|order of work", re.I)
WORK_TABLE = re.compile(r"^\|\s*batch(es)?\s*\|", re.I)

def check_work_list(f, kind):
    if kind not in ("Spec", "Reference"):
        return
    lines = open(f, encoding="utf-8").read().split("\n")
    fenced = False
    heads = []
    for n, l in enumerate(lines):
        if re.match(r"\s*(```|~~~)", l):
            fenced = not fenced
        elif fenced:
            continue
        elif WORK_TABLE.match(l):
            fail(f, n + 1, "a table of batches; a Spec carries no work list "
                           "(F214): delete it (git keeps it)")
        elif l.startswith("**Open:**") and n < 12 and WORK_WORD.search(l):
            fail(f, n + 1, "an `**Open:**` line naming a batch; say in plain "
                           "words what is not built (F214)")
        else:
            m = re.match(r"(#+)\s+(.*)", l)
            if m:
                heads.append((n, len(m.group(1)), m.group(2)))
    if kind != "Spec":
        return
    for n, _level, title in heads:
        if not WORK_HEAD.search(title):
            continue
        fail(f, n + 1, f"heading `{title}` names work in a Spec (F214); say "
                       "it as design, or delete the section (git keeps it)")


# Rule 5: the decisions and their index. A decision numbered above F335 says what holds it (08 5.6).
LAYERS = ("domain", "port", "kit", "app", "runtime", "adapter", "root", "tool")


def lint_names():
    names = set()
    for f in files:
        m = re.match(r"tools/([\w-]+)\.(py|sh)$", f)
        if m:
            names.add(m.group(1))
    if "tools/README.md" in known:
        names |= set(re.findall(r"`([\w.-]+)`", open("tools/README.md", encoding="utf-8").read()))
    return names


def check_held_by(path, head):
    held = next((l[len("**Held by:**"):].strip() for l in head if l.startswith("**Held by:**")), None)
    if not held:
        fail(path, 1, "a decision above F335 has no `**Held by:**` line in its first 12 lines (08 5.6)")
        return
    for item in re.split(r",\s*(?![^()]*\))", held):
        item = item.strip().strip("`").strip()
        m = re.match(r"tests \((\w+)\)$", item)
        if item in ("compiler", "review", "none") or (m and m.group(1) in LAYERS):
            continue
        if item in lint_names():
            continue
        fail(path, 1, f"`**Held by:** {held}`: `{item}` is no lint, `compiler`, `tests (<layer>)`, `review` or `none`")


def check_decisions():
    index = "docs/DECISIONS.md"
    if index not in known:
        return
    rows = {}
    for n, l in enumerate(open(index, encoding="utf-8").read().split("\n"), 1):
        m = re.match(r"\| \[F(\d+)\]\(([^)]*)\) \|.*\| ([^|]+?) \| [^|]+ \|$", l)
        if not m:
            continue
        num, link, status = int(m.group(1)), m.group(2), m.group(3)
        if num in rows:
            fail(index, n, f"F{num} has two rows")
        rows[num] = (n, link, status)
        retired = status.startswith(("Replaced", "Superseded", "Withdrawn"))
        want = ("history/decisions/" if retired else "decisions/") + f"F{num}.md"
        if link != want:
            fail(index, n, f"F{num} links `{link}`; with status "
                           f"`{status}` its file is `docs/{want}`")
            continue
        path = "docs/" + link
        if path not in known:
            fail(index, n, f"`{path}` does not exist")
            continue
        head = open(path, encoding="utf-8").read().split("\n")[:12]
        st = next((l[len("**Status:** "):].strip() for l in head
                   if l.startswith("**Status:**")), None)
        if st != status:
            fail(path, 1, f"Status `{st}` is not the index's `{status}`")
        if num > 335:
            check_held_by(path, head)
    # A number may be missing: batches made in parallel take numbers in
    # one order and reach main in another. A decision deleted with its row
    # is caught by docs.no-silent-delete.
    for f in files:
        m = re.match(r"docs/(history/)?decisions/F(\d+)\.md$", f)
        if m and int(m.group(2)) not in rows:
            fail(f, 1, f"F{m.group(2)} has no row in docs/DECISIONS.md")


check_decisions()


# Rule 1: headers (08 4.1).
MIGRATION_DIRS = ("docs/plan/", "docs/migration/")
for f in files:
    if not f.endswith(".md"):
        continue
    covered = (
        f.startswith("docs/")
        and not f.startswith(("docs/history/", "docs/deps/") + MIGRATION_DIRS)
    )
    history = f.startswith("docs/history/")
    if not (covered or history):
        continue
    head = open(f, encoding="utf-8").read().split("\n")[:12]
    if history:
        if not any(l.startswith(("**Kind:** History", "**Kind:** Record")) for l in head):
            fail(f, 1, "no `**Kind:** History` or Record header in the first 12 lines")
        continue
    kinds = [l for l in head if l.startswith("**Kind:**")]
    if not kinds:
        fail(f, 1, "no `**Kind:**` in the first 12 lines")
    elif not re.match(r"\*\*Kind:\*\* (Reference|Spec|Record)\s*$", kinds[0]):
        fail(f, 1, "Kind is not Reference, Spec or Record")
    kind = kinds[0].split()[-1] if kinds else ""
    if kind == "Record":
        # The index (DECISIONS.md) is a Record with a status; each decision file has an area too.
        for key in (("Status", "Area") if f.startswith("docs/decisions/") else ("Status",)):
            if not any(l.startswith(f"**{key}:**") and len(l) > len(key) + 6 for l in head):
                fail(f, 1, f"no `**{key}:**` line in the first 12 lines of a Record")
    opens = [l for l in head if l.startswith("**Open:**")]
    if kind == "Spec" and not any(len(l) > 10 for l in opens):
        fail(f, 1, "a Spec with no `**Open:**` line; if nothing is open, "
                   "it is Reference and its plan goes to docs/history/")
    if kind in ("Reference", "Record") and opens:
        fail(f, 1, f"an `**Open:**` line in a {kind}; open work makes it a Spec")
    check_log(f, kind)
    check_work_list(f, kind)


# Rule 2: paths.
def main_tree():
    """The paths of main's frozen tree, or None when the commit is not in the clone."""
    r = subprocess.run(["git", "ls-tree", "-r", "--name-only", FROZEN], capture_output=True, text=True)
    if r.returncode:
        return None
    paths = set(r.stdout.split("\n"))
    return paths | {os.path.dirname(x) for x in paths} | {os.path.dirname(os.path.dirname(x)) for x in paths}


MAIN = "unread"
reported_frozen = False


def cites_main(f, kind=None):
    """A Spec, a Record, a Migration document or a section of docs/spec/ may cite main's tree (08 4.6)."""
    if f.startswith(("docs/spec/", "docs/plan/", "docs/migration/", "docs/decisions/")) or f == "docs/DECISIONS.md":
        return True
    head = open(f, encoding="utf-8").read().split("\n")[:12]
    return any(re.match(r"\*\*Kind:\*\* (Spec|Record)\s*$", l) for l in head)


# A decision is not edited once written (08 5.2), so a path it names that was renamed before it
# landed resolves through this table to the path that holds it now. One entry per path, with why.
RECORD_RENAMES = {
    # The specification's section 01 was drafted under this name; it landed as 01-layers.md and
    # F343, F344 and F345 cite the draft's name (its §4.3 is 01-layers.md's §4.3).
    "docs/spec/01-architecture.md": "docs/spec/01-layers.md",
}


def is_record(f):
    return f.startswith(("docs/decisions/", "docs/history/decisions/"))


def resolves(p, f=None):
    global MAIN, reported_frozen
    if p in known or p in dirs:
        return True
    if f is not None and is_record(f) and p in RECORD_RENAMES:
        return resolves(RECORD_RENAMES[p])
    if f is None or not cites_main(f):
        return False
    if MAIN == "unread":
        MAIN = main_tree()
    if MAIN is None:
        if not reported_frozen:
            reported_frozen = True
            print(f"lint-docs: note: main's frozen commit {FROZEN} is not in this clone, so the paths and recipes "
                  "documents cite of main are not checked here (08 4.6); a full clone checks them")
        return True
    return p in MAIN


def check_span(f, line, span):
    if any(c in span for c in SKIP_CHARS):
        return
    tok = span.split()
    if not tok:
        return
    p = tok[0]
    if p.startswith("local/") or "/local/" in p:
        return  # reported by the local/ check
    if not (p.startswith(PREFIXES)
            or re.sub(r"[:#].*$", "", p) in root_files | ROOT_NAMES):
        return
    p = re.sub(r"#.*$", "", p)
    p = re.sub(r"[.,;:)\]]+$", "", p)
    p = re.sub(r":~?\d+(?:-~?\d+)?(?:,~?\d+(?:-~?\d+)?)*$", "", p)
    p = re.sub(r"[.,;:)\]]+$", "", p)
    if p.startswith("out/") or p.endswith("/target"):
        return
    q = p.rstrip("/")
    if q and not resolves(q, f):
        fail(f, line, f"path `{p}` does not exist")


for f in files:
    if not f.endswith(".md") or f.startswith("docs/history/"):
        continue
    raw = open(f, encoding="utf-8").read().split("\n")
    fenced = False
    lines = []
    for l in raw:
        if re.match(r"\s*(```|~~~)", l):
            fenced = not fenced
            lines.append("")
        else:
            lines.append("" if fenced else l)
    text = "\n".join(lines)
    for m in re.finditer(r"`([^`\n]*(?:\n[^`\n]+)?)`", text):
        line = text.count("\n", 0, m.start()) + 1
        check_span(f, line, m.group(1))
    if f != "CLAUDE.md":
        for n, l in enumerate(lines, 1):
            if re.search(r"(?<![\w/.-])local/", l):
                fail(f, n, "cites local/, which is private")

# Rule 7: recipes named in docs exist. A decision or a Migration document, whose text names what
# `main` ran, may name a recipe of main's justfiles at the frozen commit instead (08 4.6).
def recipe_names(lines):
    names = set()
    for l in lines:
        m = re.match(r"@?([A-Za-z_][\w-]*)(?![\w-])", l)
        if (m and m.group(1) not in ("set", "import", "alias", "mod", "export")
                and not re.match(r"@?[\w-]+\s*(:=|=)", l)
                and re.search(r":(?!=)", l)):
            names.add(m.group(1))
        m = re.match(r"alias\s+([\w-]+)\s*:=", l)
        if m:
            names.add(m.group(1))
    return names


def recipes():
    names = set()
    for jf in ["justfile", "build/build.just"] + [
            f for f in files if f.endswith(".just")]:
        if os.path.exists(jf):
            names |= recipe_names(open(jf, encoding="utf-8"))
    return names


MAIN_RECIPES = None


def main_commit_present():
    """Whether main's frozen commit is in the clone (a shallow or snapshot clone lacks it: its recipes are not checked)."""
    return subprocess.run(["git", "cat-file", "-e", FROZEN + "^{commit}"], capture_output=True).returncode == 0


def main_recipes():
    """The recipes of main's justfile and its .just files at the frozen commit (empty when it is not in the clone)."""
    global MAIN_RECIPES
    if MAIN_RECIPES is None:
        MAIN_RECIPES = set()
        r = subprocess.run(["git", "ls-tree", "-r", "--name-only", FROZEN], capture_output=True, text=True)
        for jf in r.stdout.split("\n") if not r.returncode else []:
            if jf == "justfile" or jf.endswith(".just"):
                body = subprocess.run(["git", "show", f"{FROZEN}:{jf}"], capture_output=True, text=True).stdout
                MAIN_RECIPES |= recipe_names(body.split("\n"))
    return MAIN_RECIPES


JUST = re.compile(r"^(?:\$ )?just((?: (?:[A-Za-z_][\w-]*=\S*|-\S+))*) ([A-Za-z_][\w-]*)")
RECIPES = recipes()


def cites_main_recipes(f):
    return is_record(f) or f == "docs/DECISIONS.md" or f.startswith(MIGRATION_DIRS)


def check_just(f, n, text):
    m = JUST.match(text.strip())
    if m and m.group(2) not in RECIPES and not (
            cites_main_recipes(f) and (m.group(2) in main_recipes() or not main_commit_present())):
        fail(f, n, f"`just {m.group(2)}` is not a recipe of justfile or "
                   "build/build.just")


for f in files:
    if not f.endswith(".md") or f.startswith("docs/history/"):
        continue
    fenced = False
    for n, l in enumerate(open(f, encoding="utf-8").read().split("\n"), 1):
        if re.match(r"\s*(```|~~~)", l):
            fenced = not fenced
        elif fenced:
            check_just(f, n, l)
        else:
            for m in re.finditer(r"`([^`\n]+)`", l):
                check_just(f, n, m.group(1))

DOC_STEMS = {os.path.splitext(os.path.basename(f))[0] for f in files
             if f.startswith("docs/") and f.endswith(".md")}
DOC_STEMS = {s for s in DOC_STEMS if s.upper() == s and len(s) > 2}
NAMED = re.compile(
    r"\b(?:" + "|".join(sorted(map(re.escape, DOC_STEMS))) + r")\b"
    r"|\.md\b|\bBIP[- ]?\d+|\bRFC ?\d+|\bSLIP[- ]?\d+|\bFIPS\b|\bSEC ?\d")
CITE = re.compile(r"§ ?1[56]\b")
for f in files:
    if not f.endswith((".rs", ".toml", ".py", ".sh")):
        continue
    if f.startswith(("docs/history/", "tools/vectors/")):
        continue
    block = []
    for n, l in enumerate(open(f, encoding="utf-8").read().split("\n"), 1):
        t = l.strip()
        if t.startswith(("//", "#")):
            block.append(t)
        else:
            block = []
        if t.startswith(("//", "#")) and CITE.search(t):
            if not NAMED.search(CITE.sub("", " ".join(block))):
                fail(f, n, "a § 15 or § 16 citation names no document or "
                           "standard in its comment block")

for m in failures:
    print(m)
if failures:
    print(f"lint-docs: {len(failures)} failure(s)", file=sys.stderr)
    sys.exit(1)
