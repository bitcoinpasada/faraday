#!/usr/bin/env python3
"""Guide lint (docs/guide/).

Keeps the user guide checked against the app, so that a string renamed in
the app fails `just lint` until the guide follows.

1. Names. Every bold span in docs/guide/**/*.md (outside
   fenced code) is joined onto one line and split on " -> " and " . "
   (the arrow and the middle dot the app writes). Each part must be an
   en/ string, a filled-in en/ template (`{}` and `{name}` read as
   any text), or a line of tools/lint-guide.allow (test values and place
   names, each with its reason).
2. Links. Every image and every relative link resolves to a file, and a
   `#anchor` to a heading of that file (GitHub's anchors).
3. Keys (docs/GUIDE-IN-APP.md §1.3). The `**Key:**` lines of
   docs/guide/<place>.md: a key written twice fails, a key no place
   reaches fails where `guide_key` maps the place by step, tab or
   category (it returns a part key of it; the code's keys are read from
   `guide_key` in core/faraday-guide/src/guide.rs), and a place the code
   reaches that has no page fails. A
   section keyed as a reached part with a word more (`<part>-<word>`) is
   read after that part and counts as reached. A
   section of a place that shows its parts at once is found from the
   contents and its address, and needs no place to reach it.
   The `**Starter page:**` lines of docs/guide/starter-*.md name each page
   of the Starter (its `Page` and the feature `Page`s it carries) once; a
   page of `main`'s Starter not on `next` yet is a `starter-page:` line of
   tools/lint-guide.allow, with its reason.

4. Length (docs/GUIDE-IN-APP.md §2). A page's lead is at most two
   sentences, a section at most 150 words and a choice (a sentence that
   begins with a bold name) at most 40. A page or section over the bound
   is a line `length:<file>#<heading>` of tools/lint-guide.allow (the lead's
   heading is the page's title), with its reason.

The allow list holds one name per line (`re:<pattern>` matches a whole
name), then `  # reason`. Standard library only; no build. `--self-test` shows a renamed string
failing. Errors are `file:line: message`.
"""
import os
import re
import sys
import tempfile

STRINGS = "core/faraday-strings/src/en"
ALLOW = "tools/lint-guide.allow"
SEPARATORS = re.compile(r" → | · ")
LITERAL = re.compile(r'"((?:[^"\\]|\\.)*)"', re.S)


def unescape(s):
    s = re.sub(r"\\\n\s*", "", s)
    out, i = [], 0
    while i < len(s):
        c = s[i]
        if c != "\\":
            out.append(c)
            i += 1
            continue
        n = s[i + 1]
        if n == "u":
            j = s.index("}", i)
            out.append(chr(int(s[i + 3 : j], 16)))
            i = j + 1
        else:
            out.append({"n": "\n", "t": "\t", "r": "\r"}.get(n, n))
            i += 2
    return "".join(out)


def load_strings(root):
    """Literals and templates of every file of en/, comments left out."""
    text = ""
    folder = os.path.join(root, STRINGS)
    for name in sorted(os.listdir(folder)):
        if name.endswith(".rs"):
            with open(os.path.join(folder, name), encoding="utf-8") as f:
                text += f.read() + "\n"
    text = "\n".join(l for l in text.split("\n") if not l.lstrip().startswith("//"))
    exact, templates = set(), []
    for m in LITERAL.finditer(text):
        v = unescape(m.group(1))
        exact.add(v)
        for line in v.split("\n"):
            exact.add(line.strip())
        # A string the app joins from parts with " · " is named by a part.
        exact.update(SEPARATORS.split(v))
        if "{" in v:
            parts = re.split(r"\{\{|\}\}|\{[a-z_0-9:.]*\}", v)
            if len(parts) > 1 and any(p.strip() for p in parts):
                pat = ".+".join(re.escape(p) for p in parts)
                templates.append(re.compile("^" + pat + "$", re.S))
    return exact, templates


def load_allow(root):
    allowed = set()
    with open(os.path.join(root, ALLOW), encoding="utf-8") as f:
        for line in f:
            line = line.rstrip("\n")
            if not line.strip() or line.startswith("#"):
                continue
            allowed.add(line.split("  # ")[0].strip())
    return allowed


def allowed_match(part, allowed):
    """`re:` entries are patterns that must match the whole name."""
    return part in allowed or any(
        a.startswith("re:") and re.fullmatch(a[3:], part) for a in allowed
    )


def guide_files(root):
    files = []
    for d, _, names in os.walk(os.path.join(root, "docs/guide")):
        files += [os.path.join(d, n) for n in names if n.endswith(".md")]
    return sorted(f for f in files if os.path.exists(f))


def prose_lines(path):
    """(number, text) of the lines outside fenced code."""
    fenced = False
    with open(path, encoding="utf-8") as f:
        for n, line in enumerate(f, 1):
            if line.lstrip().startswith("```"):
                fenced = not fenced
                continue
            if not fenced:
                yield n, line.rstrip("\n")


def bold_spans(path):
    """(line, text) of each bold span; a span may wrap across lines of one
    paragraph. The line is the one the span starts on."""
    para, out = [], []

    def flush():
        text, starts = "", []
        for n, l in para:
            starts.append((len(text), n))
            text += l.strip() + " "
        for m in re.finditer(r"\*\*(.+?)\*\*", text):
            line = [n for off, n in starts if off <= m.start()][-1]
            out.append((line, m.group(1)))
        para.clear()

    for n, line in prose_lines(path):
        if not line.strip():
            flush()
            continue
        para.append((n, re.sub(r"`[^`]*`", "``", line)))
    flush()
    return out


def known(part, exact, templates, allowed):
    """Whether a name is an app string, a filled template, or allowed. A
    leading "· " (the join the app writes between two strings) and a
    trailing ":" (a label before its value) are not part of the name."""
    for p in (part, part.removeprefix("· "), part.removesuffix(":")):
        if p in exact or allowed_match(p, allowed) or any(t.match(p) for t in templates):
            return True
    if part.endswith(":"):
        return any(s.startswith(part) for s in exact)
    return False


def check_names(root, files, errors):
    exact, templates = load_strings(root)
    allowed = load_allow(root)
    count = 0
    for path in files:
        rel = os.path.relpath(path, root)
        for line, span in bold_spans(path):
            if re.match(r"^(Kind|Status|Open|Screen|Group|Starter page|Starter sheet|Key|Words):$", span):
                continue
            whole = " ".join(span.split())
            parts = [whole] + SEPARATORS.split(span) if SEPARATORS.search(span) else [whole]
            for i, part in enumerate(parts):
                part = " ".join(part.split())
                if not part:
                    continue
                if i == 0 and len(parts) > 1:
                    if known(whole, exact, templates, allowed):
                        count += 1
                        break
                    continue
                count += 1
                if known(part, exact, templates, allowed):
                    continue
                errors.append(f"{rel}:{line}: bold name not in {STRINGS} or {ALLOW}: **{part}**")
    return count


def slug(heading):
    h = re.sub(r"`|\*|_", "", heading.strip().lower())
    h = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", h)
    h = re.sub(r"[^\w\- ]", "", h)
    return h.replace(" ", "-")


def anchors(path, cache={}):
    if path not in cache:
        seen, out = {}, set()
        for _, line in prose_lines(path):
            m = re.match(r"^#{1,6}\s+(.*?)\s*#*$", line)
            if m:
                s = slug(m.group(1))
                k = seen.get(s, 0)
                seen[s] = k + 1
                out.add(s if k == 0 else f"{s}-{k}")
        cache[path] = out
    return cache[path]


def check_links(root, files, errors):
    for path in files:
        rel = os.path.relpath(path, root)
        for n, line in prose_lines(path):
            line = re.sub(r"`[^`]*`", "``", line)
            for m in re.finditer(r"!?\[[^\]]*\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)", line):
                target = m.group(1)
                if re.match(r"^[a-z][a-z0-9+.-]*:", target):
                    continue
                file_part, _, frag = target.partition("#")
                dest = path if not file_part else os.path.normpath(
                    os.path.join(os.path.dirname(path), file_part)
                )
                if not os.path.exists(dest):
                    errors.append(f"{rel}:{n}: link does not resolve: {target}")
                elif frag and dest.endswith(".md") and frag not in anchors(dest):
                    errors.append(f"{rel}:{n}: no heading for anchor: {target}")


KEYS_SRC = "core/faraday-guide/src/guide.rs"
KEY_LITERAL = re.compile(r'"([a-z][a-z0-9-]*(?:\.[a-z0-9-]+)?)"')


def code_keys(root):
    """The keys `guide_key` works out, read from its source."""
    src = os.path.join(root, KEYS_SRC)
    if not os.path.exists(src):
        return None
    with open(src, encoding="utf-8") as f:
        text = f.read()
    start = text.find("pub fn guide_key")
    if start < 0:
        return None
    end = text.find("pub enum GuideAim", start)
    body = re.sub(r"#\[cfg[^\n]*\]", "", text[start:end])  # a feature name is no key
    return KEY_LITERAL.findall(body)


def page_keys(root):
    """{key: [file:line, ...]} written in the pages docs/guide/<place>.md
    (the `**Key:**` lines), and the places that have a page."""
    folder = os.path.join(root, "docs/guide")
    keys, paged = {}, set()
    for n in sorted(os.listdir(folder)):
        path = os.path.join(folder, n)
        if not n.endswith(".md") or not os.path.isfile(path) or n == "README.md":
            continue
        paged.add(n[:-3])
        for num, line in prose_lines(path):
            m = re.match(r"^\*\*Key:\*\*\s*(\S+)\s*$", line)
            if m:
                keys.setdefault(m.group(1), []).append(f"docs/guide/{n}:{num}")
    return keys, paged


def sub_part(key, reached):
    """A section that follows a part reached and carries its key with a
    word more (`vault-contents.gpg-keys-term` after `vault-contents.gpg-keys`)
    is read in that part's place: the guide opens at the part and the
    section is next on the page."""
    return any(key.startswith(k + "-") for k in reached if "." in k)


def check_keys(root, errors):
    """docs/GUIDE-IN-APP.md §1.3: a key is written once, every key written
    is one a place reaches, and every place the app reaches has a page."""
    reached = code_keys(root)
    if reached is None:
        return
    written, paged = page_keys(root)
    by_part = {k.split(".")[0] for k in reached if "." in k}
    for key, places in written.items():
        if len(places) > 1:
            errors.append(f"{places[1]}: key `{key}` is written twice: {', '.join(places)}")
        elif key not in reached and key.split(".")[0] in by_part and not sub_part(key, reached):
            errors.append(f"{places[0]}: key `{key}` is reached by no place (guide_key in {KEYS_SRC})")
    places = {k.split(".")[0] for k in reached}
    for place in sorted(places):
        if place not in paged:
            errors.append(f"{KEYS_SRC}: place `{place}` has no page in docs/guide/")


PART_KEY = re.compile(r'"([a-z][a-z0-9-]*\.[a-z0-9-]+)"')


def check_part_keys(root, errors):
    """Every section a flow's `fn guide_part` names is a `**Key:**` of docs/guide/. A key the
    guide does not hold is no failure at run time (the guide opens the place's lead section
    instead), so a misspelt one is only found here."""
    written, _ = page_keys(root)
    for folder, _, names in os.walk(os.path.join(root, "app")):
        for name in sorted(names):
            if not name.endswith(".rs"):
                continue
            path = os.path.join(folder, name)
            with open(path, encoding="utf-8") as f:
                text = f.read()
            for m in re.finditer(r"fn guide_part\(", text):
                start = text.find("{", m.end())
                depth, i = 0, start
                while i < len(text):
                    depth += {"{": 1, "}": -1}.get(text[i], 0)
                    i += 1
                    if depth == 0:
                        break
                line = text.count("\n", 0, m.start()) + 1
                for key in PART_KEY.findall(text[start:i]):
                    if key not in written:
                        rel = os.path.relpath(path, root)
                        errors.append(f"{rel}:{line}: guide_part names `{key}`, which no page of docs/guide/ has")


def enum_variants(path):
    """[(variant, inner crate or None)] of `pub enum Page` in `path`, or None."""
    if not os.path.exists(path):
        return None
    with open(path, encoding="utf-8") as f:
        text = f.read()
    m = re.search(r"pub enum Page \{(.*?)\n\}", text, re.S)
    if not m:
        return None
    body = re.sub(r"//[^\n]*", "", m.group(1))
    out = []
    for v, rest in re.findall(r"^\s{4}([A-Z]\w*)\s*([,{(][^\n]*)", body, re.M):
        inner = re.match(r"\(\s*(\w+)::Page\s*\)", rest)
        out.append((v, inner.group(1) if inner else None))
    return out


def crate_lib(root, lib_name):
    """The `src/lib.rs` of the app crate whose package is `lib_name` (`faraday_make_stick`)."""
    package = lib_name.replace("_", "-")
    for d, _, names in os.walk(os.path.join(root, "app")):
        if "Cargo.toml" in names and os.path.basename(d) == package:
            return os.path.join(d, "src", "lib.rs")
    return None


def starter_variants(root):
    """The Starter's pages, or None without the source: the variants of its `Page` enum and,
    where a variant carries a feature's own `Page` (`Make(faraday_make_stick::Page)`), that
    enum's variants too."""
    top = enum_variants(os.path.join(root, "app/composites/faraday-starter/src/lib.rs"))
    if top is None:
        return None
    pages = []
    for v, inner in top:
        pages.append(v)
        lib = crate_lib(root, inner) if inner else None
        pages += [w for w, _ in (enum_variants(lib) or [])] if lib else []
    return list(dict.fromkeys(pages))


# Starter pages with no guide page of their own: the guide itself; About,
# which holds the version, the build's facts and the self-test
# (docs/GUIDE-IN-APP.md §5.4); Transfer, the app's own Transfer
# (faraday-transfer), whose page is docs/guide/transfer.md; and Demo, the
# lock scope's own page, Faraday Demo, whose pages are the app's.
STARTER_NO_PAGE = {"Guide", "About", "Transfer", "Demo"}
# A line `starter-page:<Name>  # reason` of tools/lint-guide.allow: a page of
# `main`'s Starter that a starter-*.md page names and that is not on `next`
# yet (docs/STARTER.md's Open line). Once the page is a variant, the line fails.
MAIN_PAGE = "starter-page:"


def check_starter_pages(root, errors):
    """The `**Starter page:**` lines of docs/guide/starter-*.md name every
    variant of the Starter's `Page` once, except STARTER_NO_PAGE, and nothing
    else."""
    variants = starter_variants(root)
    if variants is None:
        return
    on_main = {a[len(MAIN_PAGE):] for a in load_allow(root) if a.startswith(MAIN_PAGE)}
    for v in sorted(on_main & set(variants)):
        errors.append(f"{ALLOW}: `{MAIN_PAGE}{v}` is a page of the Starter now: remove the line")
    folder = os.path.join(root, "docs/guide")
    named = {}
    for n in sorted(os.listdir(folder)):
        if not (n.startswith("starter-") and n.endswith(".md")):
            continue
        for num, line in prose_lines(os.path.join(folder, n)):
            m = re.match(r"^\*\*Starter page:\*\*\s*(.*)$", line)
            if m:
                for v in re.findall(r"`([^`]+)`", m.group(1)):
                    named.setdefault(v, []).append(f"docs/guide/{n}:{num}")
    for v in variants:
        where = named.get(v, [])
        if v in STARTER_NO_PAGE:
            if where:
                errors.append(f"Starter page `{v}` has no guide page, but {where[0]} names it")
            continue
        if not where:
            errors.append(f"Starter page `{v}` is named by no docs/guide/starter-*.md page")
        elif len(where) > 1:
            errors.append(f"Starter page `{v}` is named more than once: {', '.join(where)}")
    for v, where in sorted(named.items()):
        if v not in variants and v not in on_main:
            errors.append(f"{where[0]}: `{v}` is no variant of the Starter's Page")


LEAD_SENTENCES = 2
SECTION_WORDS = 150
CHOICE_WORDS = 40
HEADER_LINE = re.compile(r"^\*\*[A-Za-z ]+:\*\*")


def sections(path):
    """[(line, heading, [paragraph, ...])] of a page: the lead (under the
    title) and each `##` section, header lines left out."""
    out, para = [], []

    def flush():
        if para and out:
            text = " ".join(l.strip() for _, l in para)
            if not HEADER_LINE.match(text):
                out[-1][2].append(text)
        para.clear()

    for n, line in prose_lines(path):
        if line.startswith("#"):
            flush()
            out.append((n, line.lstrip("#").strip(), []))
        elif not line.strip():
            flush()
        else:
            para.append((n, line))
    flush()
    return out


def sentences(text):
    return [s for s in re.split(r"(?<=[.!?])\s+(?=[A-Z*`])", text.strip()) if s]


def words(text):
    return len(re.sub(r"[*`]", "", text).split())


def length_problems(path):
    """[(line, heading, message)] where a page breaks the bounds."""
    found = []
    for i, (n, heading, paras) in enumerate(sections(path)):
        if i == 0:
            count = sum(len(sentences(p)) for p in paras)
            if count > LEAD_SENTENCES:
                found.append((n, heading, f"the lead is {count} sentences, at most {LEAD_SENTENCES}"))
            continue
        total = sum(words(p) for p in paras)
        if total > SECTION_WORDS:
            found.append((n, heading, f"the section is {total} words, at most {SECTION_WORDS}"))
        for p in paras:
            for s in sentences(p):
                if s.startswith("**") and words(s) > CHOICE_WORDS:
                    found.append((n, heading, f"a choice is {words(s)} words, at most {CHOICE_WORDS}: {s[:40]}"))
    return found


def check_lengths(root, files, errors):
    allowed = load_allow(root)
    for path in files:
        rel = os.path.relpath(path, root)
        for n, heading, msg in length_problems(path):
            if f"length:{rel}#{heading}" not in allowed:
                errors.append(f"{rel}:{n}: {msg} (section {heading!r})")


def check_words(root, files, errors):
    """docs/GUIDE-IN-APP.md §3.1: a page's `**Words:**` line names only
    words the glossary defines, each once, and the glossary has no list."""
    defined = set()
    glossary = os.path.join(root, "docs/guide/glossary.md")
    if os.path.exists(glossary):
        for _, line in prose_lines(glossary):
            m = re.match(r"^\*\*Key:\*\*\s*glossary\.(\S+)\s*$", line)
            if m:
                defined.add(m.group(1))
    for path in files:
        rel = os.path.relpath(path, root)
        for n, line in prose_lines(path):
            m = re.match(r"^\*\*Words:\*\*\s*(.*?)\s*$", line)
            if not m:
                continue
            if rel == "docs/guide/glossary.md":
                errors.append(f"{rel}:{n}: the glossary has no Words line")
            names = [w.strip() for w in m.group(1).split(",")]
            for w in names:
                if w not in defined:
                    errors.append(f"{rel}:{n}: word `{w}` is not defined in docs/guide/glossary.md")
            if len(set(names)) != len(names):
                errors.append(f"{rel}:{n}: a word is named twice")


def run(root):
    errors = []
    files = guide_files(root)
    count = check_names(root, files, errors)
    check_links(root, files, errors)
    check_lengths(root, files, errors)
    check_words(root, files, errors)
    check_keys(root, errors)
    check_part_keys(root, errors)
    check_starter_pages(root, errors)
    return count, errors


def self_test():
    with tempfile.TemporaryDirectory() as root:

        def put(rel, text):
            p = os.path.join(root, rel)
            os.makedirs(os.path.dirname(p), exist_ok=True)
            with open(p, "w", encoding="utf-8") as f:
                f.write(text)

        put(ALLOW, "# test values\nPlace 1  # place name\n")
        put("docs/guide/g.md", "# G\n\nPress **Wallets**, then **Make a new wallet** and **Key 2 · Place 1**.\n")
        put("docs/guide/a.md", "# A\n\n![x](p.png)\n\n[up](g.md#g)\n")
        put("docs/guide/p.png", "")
        en = 'strings! {\n    a: "Wallets",\n    b: "Make a new wallet",\n    c: "Key {}",\n}\n'
        put(STRINGS + "/a.rs", en)
        _, errors = run(root)
        assert not errors, errors
        put(STRINGS + "/a.rs", en.replace("Make a new wallet", "Make a wallet"))
        _, errors = run(root)
        assert len(errors) == 1 and "Make a new wallet" in errors[0] and errors[0].startswith("docs/guide/g.md:3:"), errors
        put(STRINGS + "/a.rs", en)
        put("docs/guide/a.md", "# A\n\n![x](gone.png)\n\n[up](g.md#nope)\n")
        _, errors = run(root)
        assert len(errors) == 2, errors
        put("docs/guide/a.md", "# A\n")
        words41 = " ".join(["w"] * 40)
        put("docs/guide/a.md", f"# A\n\nOne. Two. Three.\n\n## S\n\n**Wallets** {words41}.\n")
        _, errors = run(root)
        assert len(errors) == 2 and "lead" in errors[0] and "choice" in errors[1], errors
        put(ALLOW, "length:docs/guide/a.md#A\nlength:docs/guide/a.md#S\n")
        _, errors = run(root)
        assert not errors, errors
        put("docs/guide/a.md", "# A\n\n## S\n\n" + " ".join(["w"] * 151) + "\n")
        put(ALLOW, "")
        _, errors = run(root)
        assert len(errors) == 1 and "section is 151" in errors[0], errors
        put("docs/guide/glossary.md", "# W\n\n**Key:** glossary\n\n## Seed\n\n**Key:** glossary.seed\n\nWords.\n")
        put("docs/guide/a.md", "# A\n\n**Words:** seed\n")
        _, errors = run(root)
        assert not errors, errors
        put("docs/guide/a.md", "# A\n\n**Words:** seed, vault\n")
        _, errors = run(root)
        assert len(errors) == 1 and "`vault`" in errors[0], errors
        put("docs/guide/a.md", "# A\n\n**Key:** a\n\n## S\n\n**Key:** a.s\n")
        part = 'impl X {\n    fn guide_part(&self, s: u8) -> Option<&\'static str> {\n        Some("%s")\n    }\n}\n'
        put("app/f/src/lib.rs", part % "a.s")
        _, errors = run(root)
        assert not errors, errors
        put("app/f/src/lib.rs", part % "a.t")
        _, errors = run(root)
        assert len(errors) == 1 and "`a.t`" in errors[0], errors
        os.remove(os.path.join(root, "app/f/src/lib.rs"))
        put("docs/guide/a.md", "# A\n")
    print("lint-guide self-test: ok")


def main():
    if "--self-test" in sys.argv:
        self_test()
        return 0
    root = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
    count, errors = run(root)
    for e in errors:
        print(e)
    if errors:
        print(f"lint-guide: {len(errors)} problem(s) in {count} bold names")
        return 1
    print(f"lint-guide: {count} bold names checked, ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
