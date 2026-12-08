# Impact: what a change brings with it

**Kind:** Reference

A change to Faraday often needs a second change somewhere else: a kernel
patch needs its entry in `docs/KERNEL-PATCHES.md`, a new document needs its
line in `docs/README.md`, a change to the key forms registry needs
`docs/KEY-FORMS.md`. The registry, `tools/impact.toml`, lists these pairs,
the one refusal (a decision or a document is moved to `docs/history/`,
never deleted) and which apps are built from which paths. One script,
`tools/impact.py`, reads it at three moments: when a task is planned
(`plan`), when a change lands (`check`), and when a part of the suite that
reads this repository asks what a range of commits changed for it
(`check --consumer`). The mechanism is `main`'s, carried to `next`
unchanged (F149, narrowed by F258; `docs/spec/08-conventions.md` §6); the
rules and consumers are `next`'s own (§9).

The rules that bind a change are written where they come from
(`CLAUDE.md`, `docs/decisions/`, the documents). What no script can see,
whether a screen follows Material 3 or a cryptographic change was tested,
is a checklist in `.claude/agents/reviewer.md` and in the area documents
`CLAUDE.md` names (F258; rule IMP2 of `docs/spec/08-conventions.md` §6.1);
no trailer attests it.

## 1. The registry

### 1.1 Form and place

`tools/impact.toml`, TOML read with Python's `tomllib`. Two kinds of table:
`[[consumer]]`, a part of the suite that reads paths of this repository (an
app, the website); and `[[rule]]`, one rule. The rules are ordered by area,
the areas in §1.5's order. A rule enters the registry with the change that
brings the paths it names; `impact.py lint` fails on a rule whose paths
match nothing (§2.5), so the registry holds no rule ahead of its code.
Which lint holds what is in `tools/README.md`.

### 1.2 Schema

```toml
[[consumer]]
id = "app.starter"                  # suite part; "app.<name>" or "website.<name>"
name = "the Starter"
reads = ["roots/faraday-starter-shell/**", "build/builds.toml"]
act = "the Starter is built again"  # what to do when a path it reads changes
site_check = ""                     # website only: a command run in its tree
site_with = []                      # website only: its paths that show it done
blocking = false                    # false: listed, never refused

[[rule]]
id = "docs.readme-index"            # area.name, lower case, unique, never reused
title = "a document added, deleted or changed in Kind has its line in docs/README.md"
source = ["docs/README.md"]         # where it is written (public paths;
                                    # a section as "docs/X.md §n")
at = "change"                       # change (§1.4)
when = ["docs/*.md", "!docs/README.md"]
on = ["add", "modify", "delete"]    # add | modify | delete; default all three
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
consumers = []                      # optional: consumers the rule bears on
misses = ""                         # optional: what the rule does not catch;
                                    # `plan --long` prints it
status = "active"                   # active | planned (a planned rule is
                                    # listed by `check`, never enforced)
```

Fields not given take their defaults: `at = "change"`, `on` all three,
`kind = "pair"`, `status = "active"`, `blocking = false`, the lists and
strings empty. A rule with an empty `when` triggers on every changed path.
No rule of `next`'s registry is `planned` and none names `consumers`: a
rule enters with its paths, as §1.1 says, rather than waiting in the
registry.

### 1.3 Kinds

| Kind | Meaning | What check does |
|---|---|---|
| `pair` | when the rule triggers, a path in `with` (any one) and every path in `with_each` change in the same range, besides the path that triggered it | fails while unmet and not waived (§3) |
| `forbid` | a change matching `when` is refused, unless a path in `with` (captures filled) changes in the same range, which makes it a move | fails unless waived |

A rename in the range is read as its old path deleted and its new path
added, so moving a document from `docs/` to the same name under
`docs/history/` meets the refusal's `with` and passes, while a plain
delete is refused.

### 1.4 Moments

`change` rules are about what a range of commits, or the working tree,
contains: `check` enforces them. Every rule of `next`'s registry is a
`change` rule. The script also takes a rule of another moment (`at =
"release"`, or a moment of an extra file, §6): `plan --at <moment>` lists
it, and nothing enforces it.

### 1.5 Paths and areas

A pattern is a path from the repository's root. `*` matches within one
segment, a whole `**` segment any number of segments, `{name}` one
segment, captured: a capture in `when` may be used in `with` and
`with_each` (`docs/decisions/F{n}.md`), and a name repeated in one pattern
must match the same text. A pattern starting `!` excludes what it matches
from the list it is in; a list of exclusions alone matches nothing. The
script's own matcher does this; no library.

The areas, in the registry's order: repo, tree, docs, decisions,
standards, crypto, keys, compute, speed, structure, strings, design,
tokens, themes, guide, learn, deps, builds, fuzz, release, impact, tests.

## 2. The script

`tools/impact.py`, Python 3.11 or later, git and the standard library only,
run as `python3 -I -B tools/impact.py`. It reads git through `git` itself
(`diff --name-status -M -z`, `diff -U0 -M`, `log --format=%H%x1f%B`,
`ls-files`, `merge-base`) and reads each commit's trailers from its
message's last paragraph itself. It costs a few git calls and a read of the
registry, and builds nothing; only the comparison of the apps with the
workspace (§2.5) runs `cargo metadata`. Exit status: 0 nothing unmet, 1 a rule
unmet, 2 the registry does not read.

`impact.py --self-test` tests the matcher, the triggers, pairs, refusals,
waivers, the parsing of git's output, `plan`, `lint` and the consumers'
states on small fixtures. `tools/tests/test_impact_rules.py`, run by
`just lint-tests`, tests the registry's own security and design pairs:
each trigger without its pair is unmet, and with it is met.

### 2.1 `impact.py plan <path>…`

What a change to these paths brings with it, for a task's brief. Short
by design: at most one line a rule, grouped, and nothing for a group
that is empty. `--at <moment>` adds the rules of that moment; `--long`
adds each rule's title, source and what it misses.

```
impact: 2 paths, 4 rules
change with it:
  docs.readme-index    docs/README.md
  keys.forms-registry  docs/KEY-FORMS.md
  tests.copied-header  tools/test-headers.copied
forbidden: docs.no-silent-delete a decision or a docs/*.md document is moved to docs/history/, never deleted
read by: app.faraday, app.demo, app.starter
```

That is `plan docs/IMPACT.md core/faraday-forms/src/lib.rs`. A path may be
a directory (every tracked path under it) or a pattern (every tracked path
it matches); a path that matches nothing is taken as given, a file not
yet written. With no path it reads the working tree's changes against
`HEAD`. `plan` lists every rule whose `when` matches a path, without
reading `on`, `lines` or `rises`, so it may name a rule that `check` would
find not triggered.

### 2.2 `impact.py check [<range>]`

The landing check. With no range it compares `HEAD` with its merge base on
`next` (or `origin/next`), the branch a change lands on (rule IMP1 of
`docs/spec/08-conventions.md` §6.1); uncommitted and untracked changes are
added to it, so an agent running the check before its change is committed
sees the same answer. A range is `A..B`, `A...B` (from their merge base),
or one commit, compared with `HEAD` and the working tree.
`FARADAY_IMPACT_RANGE=<range>` gives the same range as the argument.
`--paths <path>…` checks a list given instead of git's, for a tree that git
does not track: a path that does not exist is deleted, a tracked one is
compared with `HEAD`, any other is added. `--repo <dir>` reads the range
from another repository than the script's; the registry read is still the
script's own.

`check` runs `lint` first (§2.5) and stops with exit 2 on a problem. Then,
for each `change` rule, it decides whether the rule triggers (a changed
path matches `when`, with `on`, `lines` and `rises` where given, captures
filled), then, for `pair` and `forbid`, whether it is met or waived.
Output, one line each, unmet first, then waived, met and planned:

```
impact: unmet docs.readme-index: docs/IMPACT.md added; change docs/README.md
impact: waived deps.page: "a version bump of an existing dependency" (a1b2c3d4)
impact: met repo.developing: paired in the range
impact: 3 rules triggered: 1 unmet, 1 waived, 1 met
```

A refusal left unmet reads `<path> deleted, which is refused`; a raised
ratchet whose decision does not name the raised key reads `change a file
matching docs/decisions/F{n}.md naming <key>`. A waiver naming no rule of
the registry prints a note and waives nothing. `--quiet` prints only
unmet rules and the count.

`--consumer <id>` narrows the answer to one part of the suite: `app` means
every `app.` consumer, `app.demo` one. It prints the consumers the range
affects (a changed path they read, or a triggered rule that names them)
with what to do, then the triggered rules that name them, then the count:

```
impact: consumer listed app.faraday: core/faraday-forms/src/lib.rs changed; the device app, the stick and the Pi images are built again
impact: consumer listed app.demo: core/faraday-forms/src/lib.rs changed; Faraday Demo is built again
impact: consumer listed app.starter: core/faraday-forms/src/lib.rs changed; the Starter is built again
impact: 3 consumers affected: 3 listed
```

A consumer with `blocking = false`, as every consumer of `next`'s registry
is, is listed and never fails the check. A blocking consumer is pending
until the website's side shows it done (§5); `--site <tree>` and
`--site-since <commit>` give that side, and go only with `--consumer`.
Exit 1 while a blocking consumer is pending, 0 otherwise.

### 2.5 `impact.py lint`

The registry checked against itself and the tree, run by `just lint` and
by `check` before anything else (exit 2; it prints `impact: lint:
<problem>` for each and the count of problems, or the count of consumers
and rules and `ok` when it is clean). It reads the extra files of §6 too:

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
- every workspace crate an app is built from is read by a pattern of
  that app's consumer's `reads` (§9.2; from `cargo metadata --offline`,
  following normal and build dependencies; where cargo cannot run it
  prints a note and skips this);
- every `source` path exists, with its section heading where one is
  given;
- every pattern without `*`, `{` or `!` names a path that exists, and
  every pattern of a `when` matches at least one tracked path, unless
  the rule's `on` is `add` alone.

## 3. The trailer

A commit waives a rule it does not need to meet with a trailer in its
message's last paragraph:

```
Impact-skip: deps.page: a version bump of an existing dependency, no new name
```

One trailer a rule, the reason in words a reviewer can check; a trailer
with no reason waives nothing, and a message that is only a subject has no
trailers. A waiver in any commit of the range covers the range; `check`
prints each waiver it used with its commit. A refusal is waived the same
way. Before a commit exists, `--message <file>` (or
`FARADAY_IMPACT_MESSAGE=<file>`, for a check run inside another command,
a path relative to the repository) reads the trailers from the message
being written, so the change and its waiver are checked together. A waiver
is the answer for one change, never a standing exception: a rule waived
again and again is a rule to change in the registry.

The `Material:` and `Reviewed:` trailers are gone (F258).

## 4. At landing

`just lint` runs `python3 -I -B tools/impact.py lint`, so a registry that
does not read, or names paths the tree does not hold, fails the check. The
landing check itself is a step of its own in GitHub Actions
(`.github/workflows/check.yml`, the lint job): after `just lint` it runs
`python3 -I -B tools/impact.py check --quiet`. On a pull request the job
first points a local `next` at the pull request's base branch, so the
default range is the pull request's commits; on a push it sets
`FARADAY_IMPACT_RANGE` to the pushed range, so a pair left unmet on a push
fails as it does on a pull request (F258), and a new branch, whose push
names no earlier commit, gets the default range. The job's checkout reads
the whole history, which the merge base and the trailers need.

Run by hand before a change lands (`python3 -I -B tools/impact.py
check`), it compares with the local `next`. A fresh clone on `next` has an empty range and passes. A tree without
`next`, or not a git checkout, says so and passes: the range is whoever
lands it to check.

What impact adds to the check is the pairs no lint holds, the refusal of
`forbid`, and the consumers a change affects.

## 5. The website

The website builds from a pinned Faraday commit. Its consumers are
`[[consumer]]` tables with `id` starting `website.`, each naming the
Faraday paths it reads, what to do when they change, a `site_check` run in
the website's tree where one exists, and the website's paths
(`site_with`) whose change shows the work done. `next`'s registry holds
none: the website reads `main`, and its consumers enter `next`'s registry,
re-pointed at `next`'s paths, with the change that points the website at
`next` (`docs/spec/08-conventions.md` §6.3).

The script's side of it is built. The website's check, run from its tree
on the range from the last published Faraday commit to the pin, is:

```
python3 -I -B tools/impact.py check <published>..<pin> --consumer website --repo <Faraday checkout> --site <its tree> --site-since <its commit at that publish>
```

For each affected consumer:

- a consumer with `blocking = false` is listed and never refuses;
- a blocking consumer is met when its `site_check` passes in the website's
  tree, or a website commit since `--site-since` changes a `site_with`
  path, and waived when a commit of the range or of the website carries
  `Impact-skip: <consumer id>: <reason>`;
- otherwise it is pending, and the check exits 1. Without `--site` a
  blocking consumer is pending, since nothing here can tell it is done.

The consumers and what they read are rules of the public registry (§9.2),
so the Faraday side changes them in the same commit as the paths they
read.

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
An amend naming no rule is a lint error. An extra file's rules keep no
area order, and their `source`, `when`, `with` and `with_each` are not
checked against the tree (`lint` skips an extra rule's paths), so its
patterns may name paths git does not track; `check --paths` reaches them.
The repository names no extra file and holds none. The script prints an
extra rule's id and its file's name only (`(a rule of <file>)`, `(a
consumer of <file>)`), never the file's other text, in what `check` writes
to a log.

## 9. The rules and the consumers

### 9.1 The rules

The pair rules and the one refusal of `tools/impact.toml`, with the paths
each fires on and what must change with it; read them for a task by
`impact.py plan <paths>`, and with their sources and what each misses by
`plan --long`.

| Rule | Fires on | Must change with it |
|---|---|---|
| `repo.security-scope` | a line starting `- ` added or removed in `docs/SECURITY-MODEL.md` | `CLAUDE.md`'s Security scope |
| `repo.kernel-patches` | a kernel patch of Faraday's own under `build/image/boards/` (each board's `linux-patches/`) | `docs/KERNEL-PATCHES.md` |
| `repo.developing` | a recipe line or a recipe's command line of `justfile` or `build/build.just` | `docs/DEVELOPING.md` |
| `docs.no-silent-delete` (refusal) | a decision, a document directly under `docs/` or a section of `docs/spec/` deleted | refused, unless the same name is added under `docs/history/` (a decision under `docs/history/decisions/`, a section of the specification under history/spec/ there) |
| `docs.readme-index` | a `**Kind:**` line added or removed in a document directly under `docs/` other than `docs/README.md` | `docs/README.md` |
| `keys.new-reveal` | a new reveal in `core/faraday-keys/src/session.rs` | `tools/faraday-leaks/tests/leaks/reveals.rs` or `tools/lint-leak-reveals.py`, and both `docs/KEYS.md` and `docs/AUDIT.md` |
| `keys.forms-registry` | `core/faraday-forms/src/lib.rs` | `docs/KEY-FORMS.md` |
| `structure.ratchet-raised` | a count or ceiling raised in `tools/touch-targets.counts`, `tools/lint-tokens.counts`, `tools/lint-crypto.counts`, `tools/lint-layers-k8.json` or `tools/lint-layers-k9.json` | a decision under `docs/decisions/` whose changed lines name each raised file, token or crate |
| `design.new-component` | a component file added to `kit/faraday-atoms/src/`, `kit/faraday-molecules/src/` or `kit/faraday-organisms/src/` (not its `lib.rs`) | `docs/DESIGN.md` §4 |
| `design.new-screen` | an `impl Feature for` or `pub enum Sheet` line added in a Rust file under `app/` | `docs/DESIGN.md` §5 |
| `design.flow-row` | an `impl StepFlow for` line added in a Rust file under `app/` | the table of `docs/FLOW-CONTAINER.md` §8 |
| `design.menu-page` | `kit/faraday-templates/src/menu_page.rs` | `docs/MENU-PAGE.md` |
| `deps.page` | a dependency line added to a `Cargo.toml` (not a path dependency, not a manifest key) | a page in `docs/deps/` |
| `builds.docs` | a `[[build]]` or `[[hardware]]` line added or removed in `build/builds.toml` | `docs/IMAGES.md` |
| `tests.copied-header` | a change to a test file that `tools/test-headers.copied` lists (the rule's `when` names each one) | `tools/test-headers.copied` (`docs/spec/07-tests.md` §4.1) |

### 9.2 The consumers

| Id | Built from | When a path it reads changes |
|---|---|---|
| `app.faraday` | the package `faraday-stick` (`roots/faraday-stick/`, the device app) | the device app, the stick and the Pi images are built again |
| `app.demo` | the package `faraday-demo` (`roots/faraday-demo/`) | Faraday Demo is built again |
| `app.starter` | the package `faraday-starter-shell` (`roots/faraday-starter-shell/`), and `build/builds.toml` | the Starter is built again |

None is blocking. Each consumer's `reads` names, one directory pattern a
crate, every workspace crate its root is built from: the adapters, the
application's composites, features, kernel, owners and parts, its product
crate (`app/products/faraday-device-product/`,
`app/products/faraday-demo-product/`,
`app/products/faraday-starter-product/`), the domain crates under `core/`,
the kit, the runtime and the root itself. The app consumers are for plan's
"read by" line and `check --consumer app`; which apps a commit touches is
`cargo tree -i <crate>`'s answer, and the patterns are its summary.
`impact.py lint` compares each app consumer with `cargo metadata
--offline`, from its root package, and fails on a workspace crate the app
is built from that no pattern of its consumer reads.

## 13. What this does not catch

- A pair met by a token change (the paired file touched, its text not
  brought up to date) passes; the waiver's reason is the only record of
  why a pair was skipped.
- A path pattern too wide triggers on changes the rule is not about; a
  waiver given often is the sign of one more.
- A rule's own gaps are its `misses` (a flow renamed shows as new, a
  version bump matches `deps.page`, a new menu page changes its own file
  and not the template's); `plan --long` prints them.
- What is a checklist (F258) is read by whoever changes or reviews the
  area; nothing records that it was.
