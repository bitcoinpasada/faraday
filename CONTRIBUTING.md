# Contributing to Faraday

Reviews, reports and changes are welcome. Faraday holds keys, so every
change is held to the same rules, whoever makes it. This file summarises
`CLAUDE.md` and changes with it; where they differ, `CLAUDE.md` is the
rule.

## Reporting

- **A security problem**: privately, as `SECURITY.md` says. Never in a
  public issue.
- **A bug, a screen that is unclear, a flow that leads nowhere**: an
  [issue](https://github.com/bitcoinpasada/faraday/issues), with what you
  did, what you saw and what you expected. For a machine that does not
  boot or work, attach the dev image's boot report (`docs/IMAGES.md`
  §10.6).
- **An audit**: `docs/AUDIT-SUBMISSIONS.md`.
- **A reproduced build**: an issue with the commit, the sums you got and
  whether they match the release's `SHA256SUMS` (`docs/IMAGES.md` §4).

## Sending a change

1. Read `CLAUDE.md`: the rules every change follows, for people and
   agents alike. `docs/README.md` says which document answers which
   question; read only the section you need. The layers, what each may
   depend on and what holds each rule are `docs/spec/01-layers.md`.
2. Build and check as `docs/DEVELOPING.md` says. While working, run the
   tests of the module you touched and the one lint script for the files
   you changed; `python3 -I -B tools/impact.py plan <paths>` lists what
   the change must bring with it. Before sending, run `just`, the full
   check, once: it runs every part to its end and lists what failed. A
   change that fails it is not ready. GitHub Actions runs it again on
   the pull request.
3. Keep one change to one thing, with its tests and the documents it
   changes. A test is added for a plausible regression (a security rule,
   a refusal, a rule that crosses features, or a bug that happened), in
   the layer that owns the rule, and opens with its Invariant,
   Regression and Owner (`docs/spec/07-tests.md`). A cryptographic change
   is checked against published vectors and an implementation Faraday
   did not write (a second implementation written by Faraday's own
   authors is not one; an action of Faraday's own specification carries
   the label "own specification, not yet reviewed outside Faraday" until
   an outside review, F160, F177), and the cross-check areas of its code
   pass (`just crosscheck --area NAME`). The full cross-check and its
   stamp are a release's (F197).
4. Write the commit message's subject as what is now true for a person
   using Faraday, or of the repository, in plain words with no type
   prefix; the body says why, then the test that holds it. A commit that
   needs no partner a pair of `tools/impact.toml` asks for says why in an
   `Impact-skip: <rule>: <reason>` trailer (`docs/IMPACT.md` §3).

What `just` holds, among the rest: clippy with warnings as errors and
formatting; every dependency vetted (`cargo vet`, a page in
`docs/deps/`); every crate's layer and every edge between crates
(`lint-layers`); every test's header; the design system's numbers and
colours named, not written in place; nothing at the top level that
`tools/lint-tree.sh` does not list. Some lints carried from `main` do not
pass on this tree yet and run apart, in `just lint-carried`: among them
the user-facing strings (every one in `core/faraday-strings/src/en/`),
the secrets lint and the documents lint. `tools/README.md` lists every
lint and what runs it.

## Design

Faraday and Faraday Starter follow Material 3, drawn with Faraday's
own look (`docs/DESIGN.md`, `docs/LAYOUT.md`, `docs/THEMES.md`). A new
or changed screen is built from the UI kit's components (`docs/DESIGN.md`
§4), the type scale, 4 dp spacing, 48 dp touch targets and the colour
roles; where Faraday departs from Material, a decision in
`docs/DECISIONS.md` says so. A screen change's commit has a line
`Checked against Material 3: <the Material pages>`.
