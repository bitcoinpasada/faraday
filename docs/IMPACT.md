# Impact: what a change brings with it

**Kind:** Reference

A change to Faraday often needs a second change somewhere else: a new
build needs its line in `docs/IMAGES.md`, a new document needs its line in
`docs/README.md`, a new dependency needs its page in `docs/deps/`. The
registry, `tools/impact.toml`, lists these pairs, the one refusal (a
decision or a document is moved to `docs/history/`, never deleted) and
the apps that read which paths. One script, `tools/impact.py`, reads it at
two moments: when a change is planned, and when it lands.

The rules that bind a change are written where they come from
(`CLAUDE.md`, `docs/decisions/`, the documents). What no script can see,
whether a screen follows Material 3 or a cryptographic change was tested,
is a checklist in `.claude/agents/reviewer.md` and in the area documents
`CLAUDE.md` names (F258); no trailer attests it. Why the registry is kept
on next, and how each of `main`'s rules was carried, is
`docs/spec/08-conventions.md` §6.

## 1. The registry

### 1.1 Form and place

`tools/impact.toml`, TOML read with Python's `tomllib`. Two kinds of
table: `[[consumer]]`, an app built from this repository; and `[[rule]]`,
one rule. The rules are ordered by area, the areas in §1.5's order. Which
lint holds what is in `tools/README.md`.

### 1.2 Schema

```toml
[[consumer]]
id = "app.demo"                     # "app.<name>" (or "website.<name>", §5)
name = "Faraday Demo"
reads = ["roots/faraday-demo/**"]   # the paths it is built from
act = "Faraday Demo is built again"
site_check = ""                     # website only (§5)
site_with = []                      # website only (§5)
blocking = false                    # website only (§5)

[[rule]]
id = "docs.readme-index"            # area.name, lower case, unique, never reused
title = "a document added, deleted or changed in Kind has its line in docs/README.md"
source = ["docs/README.md"]         # where it is written (a section as "docs/X.md §n")
at = "change"                       # the moment (§1.4)
when = ["docs/*.md", "!docs/README.md"]
on = ["add", "modify", "delete"]    # the default: all three
lines = '^[+-]\*\*Kind:\*\*'        # optional: an added or removed line of a
                                    # triggering file matches this regex
rises = false                       # optional: triggers only when a line's last
                                    # number is higher than before, or the line
                                    # is new (a ratchet count raised)
names_raised = false                # optional, with rises and a pair: a partner
                                    # in `with` counts only when its changed lines
                                    # name each raised key
kind = "pair"                       # pair | forbid (§1.3)
with = ["docs/README.md"]           # pair: at least one changed path matches
with_each = []                      # pair: every pattern here is matched
consumers = []                      # optional: consumer ids
misses = ""                         # optional: what the rule does not catch;
                                    # `plan --long` prints it
status = "active"                   # active | planned (a planned rule is
                                    # listed by `check`, never enforced)
```

Fields not given take their defaults: `at = "change"`, `on` all three,
`kind = "pair"`, `status = "active"`, the lists and strings empty.

### 1.3 Kinds

| Kind | Meaning | What check does |
|---|---|---|
| `pair` | when the rule triggers, a path in `with` (any one) and every path in `with_each` change in the same range | fails while unmet and not waived (§3) |
| `forbid` | a change matching `when` is refused, unless a path in `with` (captures filled) changes in the same range, which makes it a move | fails unless waived |

### 1.4 Moments

`change` rules are about what a range of commits, or the working tree,
contains: `check` enforces them. `release` rules are about the steps
before a release (`tools/README.md`, "Before a release"); `plan --at
release` lists them and nothing enforces them. next's registry has no
`release` rule. An extra rule file (§6) may use further moments of its
own; the script lists them by `--at` and never enforces them.

### 1.5 Paths and areas

A pattern is a path from the repository's root. `*` matches within one
segment, `**` any number of segments, `{name}` one segment, captured: a
capture in `when` may be used in `with` and `with_each`
(`docs/decisions/F{n}.md`). A pattern starting `!` excludes what it
matches from the list it is in. The script's own matcher does this; no
library.

The areas, in the registry's order: repo, tree, docs, decisions,
standards, crypto, keys, compute, speed, structure, strings, design,
tokens, themes, guide, learn, deps, builds, fuzz, release, impact, tests.

## 2. The script

`tools/impact.py`, the standard library only, Python 3.11 or later, run as
`python3 -I -B`. It reads git through `git` itself. Exit 0 when nothing is
unmet, 1 when a rule is, 2 when the registry does not read.
`--self-test` runs its own tests on a fixture.

### 2.1 `impact.py plan <path>…`

What a change to these paths brings with it, for a change being planned.
Short by design: at most one line a rule, grouped, and nothing for a group
that is empty. `--at release` adds the release rules; `--long` adds each
rule's title, source and what it misses.

```
$ python3 -I -B tools/impact.py plan docs/NEW.md core/faraday-forms/src/lib.rs
impact: 2 paths, 4 rules
change with it:
  docs.readme-index    docs/README.md
  keys.forms-registry  docs/KEY-FORMS.md
  tests.copied-header  tools/test-headers.copied
forbidden: docs.no-silent-delete a decision or a docs/*.md document is moved to docs/history/, never deleted
read by: app.faraday, app.demo, app.starter
```

A path may be a directory or a pattern. With no path it reads the
working tree's changes.

### 2.2 `impact.py check [<range>]`

The landing check. The range defaults to the merge base of `next` and
`HEAD` (or of `origin/next` where there is no local `next`), to `HEAD`;
uncommitted and untracked changes are added to it, so a check run before
the change is committed sees the same answer. After the cut-over the base
is `main` (`docs/spec/08-conventions.md` IMP1). A range is `A..B`, `A...B`
(from their merge base), or one commit (from it to `HEAD`); `FARADAY_IMPACT_RANGE=<range>` gives
the same range as the argument. `--paths <path>…` checks a list given
instead of git's, for a tree that git does not track.

For each `change` rule it decides whether the rule triggers (a changed
path matches `when`, with `on` and `lines` where given, captures
filled), then, for `pair` and `forbid`, whether it is met or waived.
Output, one line each, unmet first:

```
impact: unmet docs.readme-index: docs/IMPACT.md added; change docs/README.md
impact: waived deps.page: "a version bump of an existing dependency" (a1b2c3d4)
impact: met repo.developing: docs/DEVELOPING.md changed (e5f6a7b8)
impact: 3 rules triggered: 1 unmet, 1 waived, 1 met
```

`--quiet` prints only unmet rules and the count. `--consumer <id>`
narrows the answer to the consumers it names (§5).

### 2.5 `impact.py lint`

The registry checked against itself and the tree, run by `check` before
anything else (exit 2; it prints `impact: lint: <problem>` for each, or
the count of consumers and rules when it is clean). It reads the extra
files of §6 too:

- every table has only the fields of §1.2 with the types given there,
  an `id`, and no table other than `consumer`, `rule` and `amend`;
- ids lower case and unique across consumers and rules, and across the
  extra files with the public one; a consumer's id starts `app.` or
  `website.`;
- a rule's `kind` is `pair` or `forbid`, its `status` is `active` or
  `planned`, each `on` is `add`, `modify` or `delete`, `lines` is a
  regular expression, a `pair` names something in `with` or
  `with_each`, and `names_raised` goes with `rises`, a `pair` and `with`;
- the public rules' areas (the id's first part) are those of §1.5 and
  in its order;
- every `consumers` entry names a consumer;
- every workspace crate an app is built from is read by a pattern of that
  app's consumer (§9.2);
- every `source` path exists, with its section heading where one is
  given;
- every pattern without `*`, `{` or `!` names a path that exists, and
  every pattern of a `when` matches at least one tracked path, unless
  the rule's `on` is `add` alone. A rule enters the registry with the
  change that brings the paths it names.

## 3. The trailer

A commit waives a pair it does not need to meet with a trailer:

```
Impact-skip: docs.readme-index: the document is a page of docs/guide/, which `docs/GUIDE-IN-APP.md` describes
```

One trailer a rule, the reason in words a reviewer can check. A waiver
in any commit of the range covers the range; `check` prints each waiver
it used with its commit. Before a commit exists, `--message <file>`
(or `FARADAY_IMPACT_MESSAGE=<file>`, relative to the repository) reads
the trailers from the message being written, so the change and its
waiver are checked together. A waiver is the answer for one change,
never a standing exception: a rule waived again and again is a rule to
change in the registry.

## 4. At landing

`just lint` runs `python3 -I -B tools/impact.py lint`: the registry reads
and matches the tree. The pairs themselves are checked by
`python3 -I -B tools/impact.py check --quiet`, which GitHub Actions runs
after the lints on every push and pull request
(`.github/workflows/check.yml`): on a push it is given the pushed range,
so a pair left unmet there fails as it does on a pull request (F258). A
tree without `next`, or not a git checkout, says so and passes: the range
is whoever lands it to check.

What impact adds to the check is the pairs no lint holds, the refusal of
`forbid`, and the apps a change affects.

## 5. The website

The website builds from a pinned Faraday commit, and on `main` its parts
are consumers whose ids start `website.`, each naming the paths it reads,
a `site_check` run in the website's tree, the website's paths
(`site_with`) whose change shows the work done, and whether it is
`blocking`. The script keeps that side: `check --consumer website --site
<its tree> --site-since <its commit at the last publish>` lists the
consumers a range affects as pending, met, waived (`Impact-skip:
<consumer id>: <reason>` in a website commit) or listed, and exits 1
while a blocking one is pending.

next's registry has no `website.` consumer: they enter with the change
that points the website at next, each re-pointed at next's paths
(`docs/spec/08-conventions.md` §6.3). Until then the website reads `main`.

## 6. The extension point

The environment variable `FARADAY_IMPACT_EXTRA` holds a list of further
rule files, separated by `:`, read after `tools/impact.toml` in that
order, by `plan`, `check` and `lint`. An extra file has the same tables,
and one more:

```toml
[[amend]]
id = "repo.developing"   # a rule of the public registry
with = ["a-path-of-the-extra-file"]
consumers = []           # optional
misses = "what it does not catch"   # optional
```

`[[amend]]` adds to a public rule's `with` and `consumers` (a value
already there is not repeated) and appends its `misses` to the rule's;
it never removes, and never changes a rule's kind or its other fields.
An amend naming no rule is a lint error. An extra file's `source`,
`when`, `with` and `with_each` are not checked against the tree, and its
patterns may name paths git does not track; `check --paths` reaches them.
The repository names no extra file and holds none, and the script prints
an extra rule's id and its file's name only, never the file's other text.

## 9. The rules and the consumers

### 9.1 The rules

The pair rules and the one refusal, with the paths each fires on and what
must change with it, are in `tools/impact.toml`; read them by `impact.py
plan <paths>`. In short:

- `repo.security-scope`: a change to `docs/SECURITY-MODEL.md`'s list of
  what it does not defend against is made in `CLAUDE.md`'s Security scope
  too.
- `repo.kernel-patches`: a kernel patch of Faraday's own is in
  `docs/KERNEL-PATCHES.md`.
- `repo.developing`: a recipe line of `justfile` or `build/build.just` is
  in `docs/DEVELOPING.md`.
- `docs.no-silent-delete` (the refusal): a decision or a document of
  `docs/` or `docs/spec/` is moved to `docs/history/`, never deleted.
- `docs.readme-index`: a document added, deleted or changed in Kind has
  its line in `docs/README.md`.
- `keys.new-reveal`: a new reveal in `faraday-keys` is in `docs/KEYS.md`
  and `docs/AUDIT.md` and has its leak flow in
  `tools/faraday-leaks/tests/leaks/reveals.rs` or its gap in
  `tools/lint-leak-reveals.py`.
- `keys.forms-registry`: a change to the key forms registry is in
  `docs/KEY-FORMS.md`.
- `structure.ratchet-raised`: a raised count or ceiling (the touch
  targets, the tokens, the crypto counts, the layer lint's K8 and K9
  ceilings) has a decision that names it.
- `design.new-component`: a new component file in a kit crate is in
  `docs/DESIGN.md` §4.
- `design.new-screen`: a new page or Sheet is in `docs/DESIGN.md` §5.
- `design.flow-row`: a new step flow has its row in
  `docs/FLOW-CONTAINER.md` §8.
- `design.menu-page`: a change to the menu page template is in
  `docs/MENU-PAGE.md`.
- `deps.page`: a direct dependency added has its page in `docs/deps/`.
- `builds.docs`: a build added or changed in `build/builds.toml` is in
  `docs/IMAGES.md`.
- `tests.copied-header`: a change to a test file listed in
  `tools/test-headers.copied` changes the list
  (`docs/spec/07-tests.md` §4.1).

### 9.2 The consumers

| Id | Built from | When it changes |
|---|---|---|
| `app.faraday` | `roots/faraday-stick/` and every crate it reaches | the device app, the stick and the Pi images are built again |
| `app.demo` | `roots/faraday-demo/` and every crate it reaches | Faraday Demo is built again |
| `app.starter` | `roots/faraday-starter-shell/` and every crate it reaches | the Starter is built again |

The app consumers are for plan's "read by" line; each names the
directories of the crates its app is built from. `impact.py lint`
compares each with `cargo metadata --offline`, from the packages
`faraday-stick`, `faraday-demo` and `faraday-starter-shell`, and fails on
a workspace crate the app is built from that no pattern of its consumer
reads. Where cargo cannot run, it prints a note and skips the comparison.

## 13. What this does not catch

- A pair met by a token change (the paired file touched, its text not
  brought up to date) passes; the waiver's reason is the only record of
  why a pair was skipped.
- A path pattern too wide triggers on changes the rule is not about; a
  waiver given often is the sign of one more.
- What is a checklist (F258) is read by whoever changes or reviews the
  area; nothing records that it was.
- Each rule's own gaps are its `misses`, which `plan --long` prints.
