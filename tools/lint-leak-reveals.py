#!/usr/bin/env python3
"""Every reason a secret leaves the store has a leak flow (docs/SECRET-LEAKS.md §4).

`faraday_keys::Reveal` (and the `Part` it carries) is the closed list of
reveals. `tools/faraday-leaks/tests/leaks/reveals.rs` matches on it with no
wildcard arm (the compiler holds that every variant has an arm) and names
the flows of each arm. This reads the enums and the arms and fails on:

- a variant of `Reveal` or `Part` with no arm in the file;
- an arm with no flow, unless it is in a part function (`vault_entry`,
  `outbox_file`, `backup_stick`: a part the app never asks for there);
- an empty arm of a part function for a `Reveal::X(Part::Y)` that appears in
  the sources outside faraday-keys (the app does ask it; the empty list says it never does);
- a flow name that is no running `#[test]` function of tests/leaks/ (one
  with `#[ignore]` is none) and no flow label of flows.rs;
- a reveal that ignores its reason: a function in any file of faraday-keys
  that takes a `Reveal` and names it `_…` or never reads it (docs/KEYS.md
  §2: a reason gives only its own text, so each reveal checks the reason
  it is asked for, or hands it to one that does);
- a reveal's text turned into a `Text`, or reaching `Memo::get` (docs/spec/04-presentation.md K12
  and V14), in the source of every app, kit, runtime, adapter and root crate (see below).

`--self-test` plants each case in a tree of its own, and `operations.rs` and `session.rs` of
faraday-keys must each hold a function that takes a `Reveal`.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KEYS = ROOT / "core/faraday-keys/src/session.rs"
# Reveals the app asks that have no leak flow, with why none can end clean:
# (function, part). The lint says what is left here, and fails when one of
# these gets a flow, so the entry is removed.
GAPS = {
    ("flows", "SeedQr"): "no flow yet: Back up's copy item asks it at Show the SeedQR (faraday-backup copy.rs); a flow needs a wallet made by presses and walked to its checklist's copy item in the leaks harness",
    ("flows", "CopyByHand"): "no flow yet: Back up's copy item asks it for Show the seed (faraday-backup copy.rs); a flow needs a wallet made by presses and walked to its checklist's copy item in the leaks harness",
    ("flows", "KefCode"): "nothing on next asks it: no crate outside faraday-keys builds Reveal::KefCode (the backup checklist's KefCode is an item's kind, no reveal)",
    ("vault_entry", "ScanKey"): "no flow yet: Silent payments asks it of a vault's scan key record, and no test vault holds one; a vault fixture with one and the Silent payments route are needed",
    ("outbox_file", "Words"): "no flow yet: a vault key's words written to a file let out to the Outbox; the Outbox is carried over a lock by design and the fixtures keep a written file's bytes on the scanned thread, so a flow needs the scan to tell the fixtures' blocks from the app's",
    ("outbox_file", "SeedQr"): "no flow yet: Back up's seeds' files let a seed's SeedQR picture out to the Outbox beside its words (faraday-backup seed_files.rs); as Words, the carried Outbox and the fixtures' own copy need the scan to tell the fixtures' blocks from the app's",
    ("outbox_file", "KeyFile"): "no flow yet: a vault's key file let out to the Outbox; as Words, the carried Outbox and the fixtures' own copy need the scan to tell the fixtures' blocks from the app's",
    ("outbox_file", "Revocation"): "no flow yet: a GPG key's kept revocation certificate exported to the Outbox (Export the kept revocation); as Words, the carried Outbox and the fixtures' own copy need the scan to tell the fixtures' blocks from the app's",
    ("outbox_file", "ScanKey"): "no flow yet: Silent payments lets the scan key and the sp() descriptor out to the Outbox as files; as Words, the carried Outbox and the fixtures' own copy need the scan to tell the fixtures' blocks from the app's",
    ("outbox_file", "NodeKey"): "no flow yet: Lightning node key lets the node key out to the Outbox as a file; as Words, the carried Outbox and the fixtures' own copy need the scan to tell the fixtures' blocks from the app's",
    ("backup_stick", "Words"): "no flow yet: the words of a vault key saved to a stick; a fixture stick (a folder of the kit) keeps the written file's bytes on the scanned thread, so a flow needs the scan to tell the fixtures' blocks from the app's",
    ("backup_stick", "Passphrase"): "no flow yet: Back up lets a seed's passphrase out to the stick the plan keeps it on, under its own hold (faraday-backup plain_files.rs); as Words, the fixtures' own copy needs the scan to tell the fixtures' blocks from the app's",
    ("backup_stick", "SeedQr"): "no flow yet: Back up lets a seed's SeedQR picture out to the stick the plan keeps it on, under its own hold (faraday-backup plain_files.rs); as Words, the fixtures' own copy needs the scan to tell the fixtures' blocks from the app's",
    ("backup_stick", "Codex32"): "no flow yet: Back up lets a key's codex32 string out to the stick the plan keeps it on, as text or as its Codex32QR, under its own hold (faraday-backup plain_files.rs); as Words, the fixtures' own copy needs the scan to tell the fixtures' blocks from the app's",
}
LEAKS = ROOT / "tools/faraday-leaks/tests/leaks"
KEYS_SRC = ROOT / "core/faraday-keys/src"


def plain(src: str) -> str:
    """src with comments, strings and char literals blanked, so braces count."""
    pat = re.compile(r'//[^\n]*|/\*.*?\*/|r#*"(?:.|\n)*?"#*|b?"(?:\\.|[^"\\])*"|b?\'(?:\\.|[^\\\'])\'', re.S)
    return pat.sub(lambda m: re.sub(r"[^\n]", " ", m.group(0)), src)


def ignored_reasons(path: Path, root: Path = ROOT) -> list[str]:
    """The functions of path that take a `Reveal` and do not read it."""
    src = plain(path.read_text())
    rel = path.relative_to(root)
    out = []
    for m in re.finditer(r"\bfn\s+(\w+)\s*(?:<[^>{]*>)?\s*\(", src):
        depth, j = 1, m.end()
        while depth and j < len(src):
            depth += {"(": 1, ")": -1}.get(src[j], 0)
            j += 1
        params = src[m.end() : j - 1]
        names = re.findall(r"(?:^|,)\s*(?:mut\s+)?(\w+)\s*:\s*&?\s*(?:crate::(?:session::)?)?Reveal\b", params)
        if not names:
            continue
        line = src.count("\n", 0, m.start()) + 1
        open_ = re.compile(r"[{;]").search(src, j)
        if not open_ or open_.group(0) == ";":
            continue
        depth, k = 1, open_.end()
        while depth and k < len(src):
            depth += {"{": 1, "}": -1}.get(src[k], 0)
            k += 1
        body = src[open_.end() : k - 1]
        for n in names:
            used = re.search(r"\b%s\b" % re.escape(n), body)
            if n.startswith("_") or not used or re.search(r"let\s+_\s*=\s*%s\s*;" % re.escape(n), body):
                out.append(f"{rel}:{line}: {m.group(1)} takes its reason `{n}` and does not check it")
    return out


def variants(src: str, name: str) -> list[str]:
    m = re.search(r"pub enum %s \{(.*?)\n\}" % name, src, re.S)
    if not m:
        sys.exit(f"lint-leak-reveals: no enum {name} in {KEYS}")
    body = re.sub(r"///.*", "", m.group(1))
    return re.findall(r"^\s{4}([A-Z]\w*)", body, re.M)


def arms(src: str, fn: str) -> dict[str, list[str]]:
    """The arms of fn: the names of the variants matched, and the strings."""
    m = re.search(r"\nfn %s\(.*?\n\}\n" % fn, src, re.S)
    if not m:
        sys.exit(f"lint-leak-reveals: no fn {fn} in reveals.rs")
    out: dict[str, list[str]] = {}
    pending: list[str] = []
    for arm in re.split(r"(?<=[,}])\n(?=\s{8}\S)", m.group(0)):
        names = re.findall(r"(?:Reveal|Part)::(\w+)", arm.split("=>")[0])
        if "=>" not in arm:
            continue
        flows = re.findall(r'"([^"]+)"', arm.split("=>", 1)[1])
        for n in names:
            out[n] = flows
    return out


def asked(fn: str, part: str) -> str | None:
    """The first file outside faraday-keys in any crate that builds Reveal::<kind>(Part::<part>)."""
    kind = {"vault_entry": "VaultEntry", "outbox_file": "OutboxFile", "backup_stick": "BackupStick"}[fn]
    pat = re.compile(r"Reveal::%s\(\s*(?:faraday_keys::)?Part::%s\s*,?\s*\)" % (kind, part))
    for top in ("core", "app", "kit", "runtime", "adapters", "roots"):
        for f in sorted((ROOT / top).rglob("*.rs")):
            if "src" not in f.parts:
                continue
            # faraday-keys lists the reveals it allows; it asks none.
            if "faraday-keys" not in f.parts and pat.search(f.read_text()):
                return str(f.relative_to(ROOT))
    return None


# ---- a reveal's text and the two places it may not go (spec 04 K12 and V14) ----------------------
#
# A reveal's text is on the screen only as a `Shown::secret` (which marks the frame secret and is
# wiped) and is kept nowhere. Two ways to lose that, read here in the source of every app, kit,
# runtime, adapter and root crate outside tests, one function body at a time:
#
# - K12: the text turned into a `Text` (`Text::of(&*words)`, `text!`, `format!`, `Shown::made`,
#   `.to_string()`), which is drawn as plain text and so unmarked;
# - V14: the text, or a value made from it, passed to `Memo::get`, which keeps it past the frame.
#
# What counts as a reveal's text is a name bound from a call of a faraday-keys function that takes a
# `Reveal` and is given one (`Reveal::X` or a name bound to one), from a binding or a parameter
# typed `SecretText`, `Revealed` or `Held`, and, a step on, a name bound from an expression that
# reads one of those (`let t = &*words;`) unless it only asks the length or whether it is there.
# This follows names inside one function: a text carried through a field, a message or a closure's
# capture is not followed, and a memo reached through another name than `memo` is not seen.

TOPS = ("app", "kit", "runtime", "adapters", "roots")
KEYWORDS = {"mut", "ref", "let", "if", "else", "match", "in", "as", "box", "self", "crate", "super", "true", "false"}
# A call that turns what it is given into a `Text` or a `String`.
TEXT_SINKS = re.compile(
    r"\b(?:(?:Text)\s*::\s*(?:of|from|fill|joined|replaced|formatted|from_str|from_char|from_utf8_lossy)"
    r"|Shown\s*::\s*(?:made|plain)|String\s*::\s*from|(?:format|text)!)\s*[(\[{]"
)

def memo_sinks(params: str, body: str) -> re.Pattern:
    """A call of `get` on the memo: `memo`, `…memo()` or a name the function bound it to."""
    names = {"memo"} | set(re.findall(r"(\w+)\s*:\s*&\s*(?:\w+::)*Memo\b", params))
    for pattern, expr in statements(body):
        if re.search(r"\bmemo\s*\(\s*\)\s*$|\bmemo\b\s*$", expr.strip()):
            names |= set(names_of(pattern))
    return re.compile(r"\b(?:%s)\s*(?:\(\s*\))?\s*\.\s*get\s*\(|\bMemo\s*::\s*get\s*\(" % "|".join(map(re.escape, sorted(names))))


NOT_TEXT = re.compile(r"\.\s*(?:is_empty|len|is_some|is_none|count)\s*\(|[=!]=")


def blank_tests(src: str) -> str:
    """src with every `#[cfg(test)]` and `#[test]` item blanked (comments and strings already blank)."""
    out = src
    for m in list(re.finditer(r"#\[\s*(?:cfg\(\s*test\s*\)|test)\s*\]", src)):
        j = m.end()
        stop = re.compile(r"[{;]").search(src, j)
        if not stop:
            continue
        end = stop.end()
        if stop.group(0) == "{":
            depth = 1
            while depth and end < len(src):
                depth += {"{": 1, "}": -1}.get(src[end], 0)
                end += 1
        out = out[: m.start()] + re.sub(r"[^\n]", " ", out[m.start() : end]) + out[end:]
    return out


def balanced(src: str, i: int) -> int:
    """The index just past the bracket that closes the one at src[i - 1]."""
    depth = 1
    while depth and i < len(src):
        depth += {"(": 1, "[": 1, "{": 1, ")": -1, "]": -1, "}": -1}.get(src[i], 0)
        i += 1
    return i


def functions(src: str):
    """(name, line of the body's start, params, body) of every fn that has a body."""
    for m in re.finditer(r"\bfn\s+(\w+)\s*(?:<[^>{]*>)?\s*\(", src):
        j = balanced(src, m.end())
        open_ = re.compile(r"[{;]").search(src, j)
        if not open_ or open_.group(0) == ";":
            continue
        k = balanced(src, open_.end())
        yield m.group(1), src.count("\n", 0, open_.end()) + 1, src[m.end() : j - 1], src[open_.end() : k - 1]


def statements(body: str):
    """(pattern, expression) of each `let`, `if let` and `while let` in body."""
    for m in re.finditer(r"\blet\b", body):
        i, depth = m.end(), 0
        eq = None
        while i < len(body):
            c = body[i]
            if c in "([{":
                depth += 1
            elif c in ")]}":
                if depth == 0:
                    break
                depth -= 1
            elif depth == 0 and c == ";":
                break
            elif depth == 0 and c == "=" and eq is None and body[i + 1 : i + 2] not in ("=", ">") and body[i - 1] not in "=!<>":
                eq = i
            elif depth == 0 and c == "{" and eq is not None:
                break
            i += 1
        if eq is not None:
            yield body[m.end() : eq], body[eq + 1 : i]


def names_of(pattern: str) -> list[str]:
    """The names a `let` pattern binds, without its type."""
    depth, cut = 0, len(pattern)
    for i, c in enumerate(pattern):
        depth += {"(": 1, "[": 1, "<": 1, ")": -1, "]": -1, ">": -1}.get(c, 0)
        if c == ":" and depth == 0 and pattern[i + 1 : i + 2] != ":" and pattern[i - 1 : i] != ":":
            cut = i
            break
    return [n for n in re.findall(r"\b([a-z_]\w*)\b(?!\s*(?:\(|::|!))", pattern[:cut]) if n not in KEYWORDS and n != "_"]


def typed_kind(pattern: str) -> str | None:
    """"reveal" for a pattern or parameter typed `Revealed` or `Held`, "secret" for `SecretText`."""
    parts = re.split(r"(?<!:):(?!:)", pattern, maxsplit=1)
    if len(parts) < 2:
        return None
    t = parts[1]
    return "reveal" if re.search(r"\b(?:Revealed|Held)\b", t) else "secret" if re.search(r"\bSecretText\b", t) else None


def mentions(text: str, names) -> bool:
    return any(re.search(r"(?<![\w.])%s\b" % re.escape(n), text) for n in names)


# What may follow a reveal's call and leave its value as it is.
AS_IS = re.compile(r"\s*(?:\?|\.\s*(?:unwrap|expect|release|unwrap_or_default|ok|as_deref|as_ref)\s*\(\s*\))*\s*\}?\s*")


def asked_whole(calls, expr: str, reasons: set[str]) -> bool:
    """Whether expr is a call of a reveal function given a reason, its value taken as it is (a call
    mapped, counted or tested on the way is no longer the text, and is not followed)."""
    if calls is None:
        return False
    for m in calls.finditer(expr):
        end = balanced(expr, m.end())
        args = expr[m.end() : end - 1]
        if (re.search(r"\b(?:Reveal|Part)\s*::\s*\w+", args) or mentions(args, reasons)) and AS_IS.fullmatch(expr[end:]):
            return True
    return False


def reveal_text_names(params: str, body: str, reveal_fns: set[str]) -> dict[str, str]:
    """The names in a function that hold a reveal's text ("reveal") or a typed secret ("secret")."""
    reasons = set(re.findall(r"(?:^|,)\s*(?:mut\s+)?(\w+)\s*:\s*&?\s*(?:crate::)?(?:faraday_keys::)?Reveal\b", params))
    taint: dict[str, str] = {}
    for p in re.split(r",(?![^<(\[]*[>)\]])", params):
        if kind := typed_kind(p):
            taint[re.split(r"(?<!:):(?!:)", p, maxsplit=1)[0].replace("mut", "").strip()] = kind
    stmts = list(statements(body))
    for pattern, expr in stmts:
        if re.fullmatch(r"\s*&?\s*(?:crate::)?(?:faraday_keys::)?Reveal\s*::\s*\w+\s*", expr):
            reasons |= set(names_of(pattern))
    calls = re.compile(r"\b(%s)\s*\(" % "|".join(sorted(reveal_fns))) if reveal_fns else None
    for _ in range(4):
        before = dict(taint)
        for pattern, expr in stmts:
            kind = typed_kind(pattern)
            if asked_whole(calls, expr, reasons):
                kind = "reveal"
            elif re.search(r"\bSecretText\s*::\s*(?:of|new|default)\b", expr):
                kind = kind or "secret"
            elif kind is None and taint and mentions(expr, taint) and not NOT_TEXT.search(expr):
                kinds = {taint[n] for n in taint if mentions(expr, [n])}
                kind = "reveal" if "reveal" in kinds else "secret"
            if kind:
                for n in names_of(pattern):
                    taint[n] = "reveal" if taint.get(n) == "reveal" or kind == "reveal" else "secret"
        if taint == before:
            break
    return taint


def counted_out(args: str, taint) -> str:
    """args without the lengths and counts of the tainted names: a number says nothing of the text."""
    for n in taint:
        args = re.sub(r"(?<![\w.])%s\b(?:\s*\.\s*\w+\s*\([^()]*\))*?\s*\.\s*(?:len|count|is_empty)\s*\(\s*\)" % re.escape(n), " ", args)
    return args


def text_leaks(src: str, rel: str, reveal_fns: set[str]) -> list[str]:
    """Every place in src (a crate's source) where a reveal's text becomes a `Text` or a typed secret
    or a reveal's text reaches `Memo::get`."""
    src = blank_tests(plain(src))
    out = set()
    for name, line, params, body in functions(src):
        taint = reveal_text_names(params, body, reveal_fns)
        if not taint:
            continue
        for sinks, what, kinds in (
            (TEXT_SINKS, "is made a Text (04 K12)", ("reveal",)),
            (memo_sinks(params, body), "reaches Memo::get (04 V14)", ("reveal", "secret")),
        ):
            for m in sinks.finditer(body):
                args = counted_out(body[m.end() : balanced(body, m.end())], taint)
                hit = [n for n in sorted(taint) if taint[n] in kinds and mentions(args, [n])]
                if hit:
                    at = line + body.count("\n", 0, m.start())
                    out.add(f"{rel}:{at}: in {name}, the text of {'a reveal' if taint[hit[0]] == 'reveal' else 'a SecretText'} (`{hit[0]}`) {what}")
        for n in sorted(n for n in taint if taint[n] == "reveal"):
            for m in re.finditer(r"(?<![\w.])%s\b(?:\s*\.\s*\w+\s*\([^()]*\))*\s*\.\s*(?:to_string|to_owned|to_text)\s*\(" % re.escape(n), body):
                out.add(f"{rel}:{line + body.count(chr(10), 0, m.start())}: in {name}, the text of a reveal (`{n}`) is made a Text (04 K12)")
    return sorted(out)


def reveal_functions(keys_src: Path) -> set[str]:
    """The names of the functions of faraday-keys that take a `Reveal` or a `Part`."""
    names = set()
    for f in sorted(keys_src.rglob("*.rs")):
        src = plain(f.read_text())
        for name, _, params, _ in functions(src):
            if re.search(r"\b(?:Reveal|Part)\b", params):
                names.add(name)
        for m in re.finditer(r"\bfn\s+(\w+)\s*(?:<[^>{]*>)?\s*\(", src):
            if re.search(r"\b(?:Reveal|Part)\b", src[m.end() : balanced(src, m.end()) - 1]):
                names.add(m.group(1))
    return names


def consumer_files(root: Path):
    for top in TOPS:
        for f in sorted((root / top).rglob("*.rs")):
            parts = f.relative_to(root).parts
            if "src" not in parts or "faraday-keys" in parts or "tests" in parts or f.name.startswith("tests"):
                continue
            yield f


def tree_findings(root: Path) -> tuple[list[str], list[str], list[str]]:
    """(reasons ignored, reveal text leaks, what is empty) of the tree at root: the reveals of faraday-keys
    (every file of it, `session.rs` and `operations.rs` named, which must each take a `Reveal`), and the
    source of every app, kit, runtime, adapter and root crate."""
    keys_src = root / "core/faraday-keys/src"
    empty = []
    reveal_files = [f for f in sorted(keys_src.rglob("*.rs")) if re.search(r"\w+\s*:\s*&?\s*Reveal\b", f.read_text())]
    for named in ("session.rs", "operations.rs"):
        if keys_src / named not in reveal_files:
            empty.append(f"no reveal found in core/faraday-keys/src/{named}")
    ignored = [b for f in reveal_files for b in ignored_reasons(f, root)]
    fns = reveal_functions(keys_src)
    leaks = [h for f in consumer_files(root) for h in text_leaks(f.read_text(), str(f.relative_to(root)), fns)]
    return ignored, leaks, empty


SESSION_RS = """
impl Keys {
    pub fn reveal(&self, i: usize, why: Reveal) -> Revealed<'_> {
        if why == Reveal::Words { Revealed::lent("") } else { Revealed::empty() }
    }
}
"""
OPERATIONS_RS = """
impl Keys {
    pub fn master_xprv(&self, c: &Compute, i: usize, why: Reveal) -> Option<Held<Text>> {
        if why != Reveal::ExtendedPrivateKey { return None; }
        None
    }
}
"""
# One function of an app crate that asks for a reveal and then does `{use}` with it.
APP_FN = """
fn present(keys: &Keys, show: &Show<'_>, place: usize, typed: &SecretText) -> Vec<Item> {{
    let words = keys.reveal(place, Reveal::Words);
    {use}
}}
"""


def self_test() -> int:
    """Plants each case in a tree of its own and fails when the lint does not say it, or says it of the clean one."""
    import shutil
    import tempfile

    failed = []
    made = []

    def tree(app: str = "", ops: str = OPERATIONS_RS, session: str = SESSION_RS):
        root = Path(tempfile.mkdtemp())
        made.append(root)
        for rel, text in (
            ("core/faraday-keys/src/session.rs", session),
            ("core/faraday-keys/src/operations.rs", ops),
            ("app/features/faraday-x/src/present.rs", app),
        ):
            (root / rel).parent.mkdir(parents=True, exist_ok=True)
            (root / rel).write_text(text)
        return tree_findings(root)

    def expect(what: str, got: list[str], want: str | None):
        if want is None and got:
            failed.append(f"{what}: wrongly refused: {got}")
        elif want is not None and not any(want in g for g in got):
            failed.append(f"{what}: not refused ({want!r}); got {got}")

    def app(use: str):
        return tree(APP_FN.format(use=use))

    # What is allowed: the reveal's text drawn secret, copied into a wiping type, counted; a test's own copy.
    for use in (
        "vec![Item::Secret(Shown::secret(&words))]",
        "vec![Item::Typed(SecretText::of(&words))]",
        "vec![Item::Count(Shown::made(Text::num(words.chars().count() as u64)))]",
        "let n = words.len(); vec![Item::Count(Shown::made(Text::num(n as u64)))]",
        "vec![Item::Typed(Shown::made(Text::of(typed.as_str())))]",
        "let m = show.memo(); m.get(SLOT, place, place, fill); vec![]",
        "let list = keys.reveal(place, Reveal::Words).map(|m| m.language()); vec![Item::Plain(Text::of(list))]",
    ):
        expect(f"clean {use}", app(use)[1], None)
    expect("a copy in a test", tree("#[cfg(test)]\nmod tests {" + APP_FN.format(use="Text::of(&words)") + "}")[1], None)
    expect("a test function", tree("#[test]" + APP_FN.format(use="Text::of(&words)"))[1], None)

    # K12: a reveal's text made a Text.
    for use in (
        "vec![Item::Plain(Text::of(&words))]",
        "vec![Item::Plain(Shown::made(Text::of(&*words)))]",
        "vec![Item::Plain(Shown::plain(&Text::of(&words)))]",
        "let t = &*words; vec![Item::Plain(Text::of(t))]",
        "let t: &str = &words; let u = t; vec![Item::Plain(Text::of(u))]",
        'vec![Item::Plain(Text::fill("{}", &[&words]))]',
        'vec![Item::Plain(faraday_text::text!("{}", words))]',
        'let s = format!("{}", words); vec![]',
        "let own = words.to_string(); vec![]",
        "let own = words.trim().to_owned(); vec![]",
    ):
        expect(f"K12 {use}", app(use)[1], "is made a Text (04 K12)")
    # K12 through a reveal given a reason held in a name, and through a closure.
    expect(
        "K12 by a held reason",
        tree(
            "fn f(keys: &Keys, place: usize) -> Text {\n    let why = Reveal::Words;\n"
            "    let w = keys.reveal(place, why);\n    Text::of(&w)\n}\n"
        )[1],
        "is made a Text (04 K12)",
    )
    expect(
        "K12 by a reason given in",
        tree("fn f(keys: &Keys, place: usize, why: Reveal) -> Text {\n    let w = keys.reveal(place, why);\n    Text::of(&w)\n}\n")[1],
        "is made a Text (04 K12)",
    )
    # V14: a reveal's text, or a typed secret, reaching the memo.
    for use in (
        "show.memo().get(SLOT, place, &*words, fill); vec![]",
        "show.memo().get(SLOT, words.as_str(), 0, fill); vec![]",
        "let m = show.memo(); m.get(SLOT, place, words.to_owned(), fill); vec![]",
        "show.memo().get(SLOT, place, typed.as_str(), fill); vec![]",
        "let t = typed.as_str(); show.memo().get(SLOT, place, t, fill); vec![]",
    ):
        expect(f"V14 {use}", app(use)[1], "reaches Memo::get (04 V14)")

    # `Reveal` taken and never read: in `operations.rs` as in `session.rs`.
    ignores = OPERATIONS_RS.replace("if why != Reveal::ExtendedPrivateKey { return None; }", "let _ = why;")
    expect("a reason ignored in operations.rs", tree(ops=ignores)[0], "operations.rs")
    expect("a reason ignored under `_`", tree(ops=OPERATIONS_RS.replace("why: Reveal", "_why: Reveal"))[0], "operations.rs")
    expect("a reason ignored by reference", tree(ops=ignores.replace("why: Reveal", "why: &Reveal"))[0], "operations.rs")
    expect("a reason read", tree()[0], None)
    # A faraday-keys with no reveal in operations.rs reads nothing: the lint says so.
    expect("operations.rs without a reveal", tree(ops="impl Keys {}")[2], "operations.rs")
    expect("operations.rs with one", tree()[2], None)

    for d in made:
        shutil.rmtree(d, ignore_errors=True)
    for f in failed:
        print("lint-leak-reveals self-test: " + f)
    if not failed:
        print("lint-leak-reveals self-test: ok")
    return 1 if failed else 0


def main() -> int:
    if "--self-test" in sys.argv:
        return self_test()
    for need in (KEYS, LEAKS / "reveals.rs", LEAKS / "flows.rs"):
        if not need.is_file():
            print(f"lint-leak-reveals: {need.relative_to(ROOT)} is missing (docs/SECRET-LEAKS.md §4: every reveal has a leak flow)")
            return 1
    keys = KEYS.read_text()
    reveals = (LEAKS / "reveals.rs").read_text()
    tests = set()
    labels = set()
    for f in LEAKS.glob("*.rs"):
        t = f.read_text()
        for attrs, name in re.findall(r"#\[test\]\s*\n((?:#\[[^\n]*\]\s*\n)*)(?:pub )?fn (\w+)", t):
            if "#[ignore" not in attrs:
                tests.add(name)
    labels |= set(re.findall(r'(?:typed|typed_in_make|kept)\(\s*"([^"]+)"', (LEAKS / "flows.rs").read_text()))
    bad = []
    checks = [
        ("flows", variants(keys, "Reveal"), True),
        ("vault_entry", variants(keys, "Part"), False),
        ("outbox_file", variants(keys, "Part"), False),
        ("backup_stick", variants(keys, "Part"), False),
    ]
    for fn, want, needs_flow in checks:
        got = arms(reveals, fn)
        for v in want:
            if v not in got:
                bad.append(f"{fn}: no arm for {v}")
            elif (fn, v) in GAPS:
                if got[v]:
                    bad.append(f"{fn}: {v} has a flow now; remove it from GAPS")
            elif not needs_flow and not got[v] and (w := asked(fn, v)):
                bad.append(f"{fn}: {v} is empty but {w} reveals it")
            elif needs_flow and not got[v] and v not in ("VaultEntry", "OutboxFile", "BackupStick"):
                bad.append(f"{fn}: {v} names no flow")
        for v, names in got.items():
            for n in names:
                if n not in tests and n not in labels:
                    bad.append(f"{fn}: {v} names {n!r}, no leak test or flow label")
    ignored, leaks, empty = tree_findings(ROOT)
    for e in empty:
        print(f"lint-leak-reveals: {e}; the reveal scan reads nothing")
    if empty:
        return 1
    if bad:
        print("lint-leak-reveals: a reveal with no leak flow (docs/SECRET-LEAKS.md §4):")
        for b in bad:
            print("  " + b)
    if ignored:
        print("lint-leak-reveals: a reveal that ignores its reason (docs/KEYS.md §2):")
        for b in ignored:
            print("  " + b)
    if leaks:
        print("lint-leak-reveals: a reveal's text where it may not go (docs/spec/04-presentation.md K12, V14):")
        for b in leaks:
            print("  " + b)
    if bad or ignored or leaks:
        return 1
    if GAPS:
        print("lint-leak-reveals: every reveal reaches a leak flow but these, which have none:")
        for (fn, part), why in sorted(GAPS.items()):
            print(f"  {fn} {part}: {why}")
    else:
        print("lint-leak-reveals: every reveal reaches a leak flow")
    return 0


if __name__ == "__main__":
    sys.exit(main())
