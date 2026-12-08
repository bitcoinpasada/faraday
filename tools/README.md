# Tools

Every script, helper program and tool crate in `tools/`. Stage is one of
build, test, test support, lint, ratchet, runner, measure, release,
generator, library, data, CI or dev aid. Recipes are in `justfile` and
`build/build.just`, which it imports. `just` runs `check`, `clippy`, `fmt`, `deny`, `vet`,
`test`, `test-i686` and `lint` (`docs/DEVELOPING.md`, "The check").
`just lint` holds the lints that pass on `next`, one command a line, and
ends with `just lint-tests`, the lints' own tests. `just lint-carried`
holds the lints ported from `main` that fail on `next`'s code or need what
is not there yet; each moves into `lint` when it passes. Before a release,
`just lint-release` runs the release rules. The tables below say which
recipe runs each tool, and the sections after them what each lint checks.

## Which folder

`tools/` is for the repository as a whole: the lints, the tool and
test-support crates (`layer = "tool"`, section 09 in `docs/spec/`), the
cross-check, the generators, the reference code, the vectors, and the
scripts that boot, test and stage the device's images. On `main` the
device and release scripts and the test kit were in a folder of their
own; on `next` they are here with the rest.

## Table

| Path | Stage | What uses it | What it does |
|---|---|---|---|
| `tools/clippy.py` | lint | `just clippy` | checks that the `clippy.toml` copies agree (each directory's file holds every set the directory needs, section 09 §1.4 in `docs/spec/`), then runs clippy with warnings as errors, failing too on a warning about a `clippy.toml` |
| `tools/clippy.toml` | data | clippy, `tools/clippy.py` | the tools' copy of the disallowed methods: the compute token's mints and the key boundary |
| `tools/lint-all.py` | runner | `just lint-all` | runs every command of `lint` (or of the recipe named, as `lint-carried`) side by side and to the end, and lists the ones that failed with the command to run each again; its list of commands is the one `impact.py` reads from the justfile |
| `tools/tests/` | test | `just lint-tests`, the last line of `just lint` | the lints' own tests, each rule refused on a fixture tree: `clippy`, `impact` (its rules), `lint-all`, `lint-keys-tests`, `lint-layers`, `lint-stubs`, `lint-test-headers` and `migration` |
| `tools/lint-layers.py` | lint | `just lint` | every crate declares its layer, and every edge and every path a layer names is one the layers allow (below) |
| `tools/lint-layers-k8.json`, `tools/lint-layers-k9.json`, `tools/lint-layers-v30.json` | ratchet | `tools/lint-layers.py` | the ceilings of rules K8, K9 (per crate) and V30: the pages and screens that still place, draw or route something themselves instead of through the template or component that owns it; a count that rises fails, and a count that falls is lowered in the same change |
| `tools/rustlex.py` | library | `lint-layers`, `lint-test-headers` | a small reader of Rust source: tokens with their line numbers, comments and the insides of strings gone, the items `#[cfg(test)]` guards dropped, `use` trees read into the paths they mean |
| `tools/lint-test-headers.py` | lint | `just lint` | every test opens with its Invariant, Regression and Owner, and the Owner is the crate's layer (below) |
| `tools/test-headers.copied` | data | `tools/lint-test-headers.py`; the impact pair `tests.copied-header` | the Rust files of the copied crates that hold a test and carry no header; a list that only falls (section 07 §4.1 in `docs/spec/`) |
| `tools/lint-leak-reveals.py` | lint | `just lint` | every `Reveal` and `Part` has an arm in the leak tests' `reveals.rs` that names a leak flow (below) |
| `tools/impact.py` | lint | `just lint` (`lint`); GitHub's lint job (`check --quiet`); `plan <paths>` for a task | the registry `tools/impact.toml`: what a change brings with it, and a pair left unmet in a range (below, `docs/IMPACT.md`) |
| `tools/impact.toml` | data | `tools/impact.py` | the consumers (the three apps) and the rules, each a pair or a refusal (section 6 of `docs/spec/08-conventions.md`) |
| `tools/lint-keys-tests.sh` | lint | `just lint` | no shipped binary carries a test feature, the public samples or the work kept out of the app (below) |
| `tools/lint-tokens.sh` | lint | `just lint` | design-token lint (below); `--write` lowers `tools/lint-tokens.counts` |
| `tools/lint-tokens.counts` | ratchet | `tools/lint-tokens.sh` | per file, the numbers still written in place, and the colours written in place; a count only falls |
| `tools/lint-themes.sh` | lint | `just lint` | the colour tables are what the vendored material-color-utilities makes (below) |
| `tools/themes/gen.mjs` | generator | `just themes`, `tools/lint-themes.sh` | writes the colour tables, the `schemes` module of `kit/faraday-tokens/src/palette.rs`, from the themes' seeds with the vendored material-color-utilities (`docs/THEMES.md` §10); Node 22 or later, offline |
| `tools/themes/resolve.mjs` | generator | `tools/themes/gen.mjs` | Node resolve hook: adds `.js` to the reference's relative imports that lack it |
| `tools/themes/reference.sha256` | data | `tools/lint-themes.sh` | SHA-256 of every vendored material-color-utilities file |
| `tools/lint-tree.sh` | lint | `just lint` | tree lint: the top level's entries, no leftovers, no file over 2 MiB, no image metadata (below) |
| `tools/image-metadata.py` | dev aid | `tools/lint-tree.sh`; by hand | lists (`--check`) or removes (`--strip`) the metadata of PNG, JPEG, WebP and SVG images |
| `tools/lint-fuzz-parsers.py` | lint | `just lint` | each fuzz crate's README target table against its Cargo.toml (below) |
| `tools/op-cost/` | measure | `tools/op-cost.py` | runs one named costly operation once on a fixed public test vector (`op-cost <name>`, `--list`); never runs on a device |
| `tools/op-cost.py` | lint | `just lint`; `--write` rewrites the counts | the instruction count of each named operation under valgrind's callgrind, held to `tools/op-cost.counts` (F238, below) |
| `tools/op-cost.counts` | ratchet | `tools/op-cost.py` | each named costly operation's instruction count; more than 25% over fails, raised only in a commit that says why |
| `tools/lint-secrets.sh` | lint | `just lint-carried` | secret-hygiene lint (below) |
| `tools/secret-names.txt` | data | `tools/lint-secrets.sh`, `costs-lint` | the names of the types that hold or wipe a secret, one list for both lints (`docs/SECRET-LEAKS.md` §6) |
| `tools/lint-standards.py` | lint | `just lint-carried` | `docs/STANDARDS.md` §0 held against `tools/lint-standards.toml`: cross-check coverage, work kept out of the app, every hold and caution with its decision, the named ways past, §8's disagreements and §0's shape (below) |
| `tools/lint-standards.toml` | data | `tools/lint-standards.py` | the cryptography the cross-check's stamp does not cover with its reasons, the work kept out of the app, every hold with its decision and case (F136), one entry per STANDARDS §8 disagreement |
| `tools/lint-strings.sh` | lint | `just lint-carried` | user-facing-strings lint (below) |
| `tools/lint-guide.py` | lint | `just lint-carried` | the guide's bold names are app strings, its links resolve, its keys are reached, its pages are short enough (below) |
| `tools/lint-guide.allow` | data | `tools/lint-guide.py` | the names the guide shows in bold that are not app strings (test values, glyphs, the public test keys' words), and the pages allowed over a length bound, each with its reason |
| `tools/lint-docs.py` | lint | `just lint` | documentation lint (below) |
| `tools/docs-index.py` | generator, lint | `python3 -I -B tools/docs-index.py write`; `check` and `--self-test` run in `tools/lint-docs.py` | the "Every document" list of `docs/README.md`, between `docs-index` marker lines, from each `docs/*.md` header's title, Kind, and Status or Open line |
| `tools/decisions-index.py` | generator, lint | `python3 -I -B tools/decisions-index.py write`; `check` and `--self-test` run in `tools/lint-docs.py` | the table of `docs/DECISIONS.md`, one row per decision file under `docs/decisions/` and `docs/history/decisions/`, from its title, date, Status and Area |
| `tools/costs-lint/` | lint | `just lint-carried` (`cargo run -q --locked -p costs-lint`) | who takes, mints and keeps the compute token, and which secret types derive or print (below) |
| `tools/costs-lint/` (`crypto-inventory`) | generator | `cargo run -q -p costs-lint --bin crypto-inventory`; `tools/lint-standards.py` (`--all`) | the cryptographic functions of the tree with their callees, tests and call sites, as JSON lines (`docs/CRYPTO-LEARN.md` §4) |
| `tools/lint-upstream.py` | lint | `just lint` | the upstream project is named only in LICENSE (F73, below) |
| `tools/lint-builds.py` | lint | `just lint-carried` | `build/builds.toml`, the list of builds, against the recipes, the image directories and what a release publishes (below) |
| `tools/lint-crosscheck.sh` | lint | `just lint-release` | before a release: no crypto action names code on `main`, no stub in a release, and the crypto has not changed since the last passing cross-check (below) |
| `tools/lint-stubs.py` | lint | `tools/lint-crosscheck.sh` | no crate a root depends on holds a `todo!()` (below) |
| `tools/touch-targets.counts` | ratchet | the tour root's `--ratchet` (`roots/faraday-snapshot`); no recipe runs it on `next` | the press targets under Material 3's floor, per size, screen and message kind; a count only falls, and a raise is a commit that says why (section 07 §5.2 in `docs/spec/`) |
| `tools/lint-crypto.counts` | ratchet | `docs/crypto/check.py` | the counts of `[[not_crypto]]` and `[[action.screens_not]]` entries in `docs/crypto/actions.toml`; they only fall, and raising one is the owner's decision |
| `tools/migration.py` | lint | `just lint-migration`; `done`, `diff` and `parity` by hand | the mapping of `main` onto `next`, `docs/migration/mapping.toml`: every file of `main` at its tag has a row (`check`), which rows are done, what changed in a file, and which fixes of `main` nothing accounts for (section 10 in `docs/spec/`) |
| `tools/vet-refresh.py` | lint | `just vet-refresh` | fetches the imported audit sets and prunes (online), keeps the exemptions the separate workspaces still need, then vets each workspace offline (F71) |
| `tools/crosscheck/` | test | `tools/crosscheck/run.sh` by hand; `facts.py check` in `just lint`; `judges.py harness` in `just lint-carried`; `stamp.py check` in `just lint-release` | the crypto cross-check (F79): Faraday's Rust against the vendored Python references over the published vectors and a seeded random corpus; a passing run writes `tools/crosscheck/stamp` ([README](crosscheck/README.md)). Its recipes are in `tools/crosscheck/crosscheck.just`, which the justfile does not import yet |
| `tools/reference/` | data | `tools/crosscheck/`, `tools/themes/gen.mjs` (`material-color-utilities`), and the comments and tests that cite it | vendored or quoted reference code and notes, each with a README |
| `tools/vectors/` | data | tests in `core/`, `app/` and `tools/` (see Vectors) | published and cross-implementation test vectors, one folder per spec |
| `tools/scripts/musig-regtest.sh`, `tools/scripts/tapmulti-regtest.sh` | generator | by hand, with `faraday-psbt`'s examples | Bitcoin Core regtest round trips behind the MuSig2 and taproot-multisig PSBT fixtures |
| `tools/scripts/signer-core.py` | generator | by hand | Bitcoin Core on regtest signing the committed PSBTs: the signer check's Core fixtures (`docs/SIGNER-CHECK.md` §9.1) |
| `tools/scripts/bump-core.py` | generator | by hand | Bitcoin Core's fee bump fixtures, an original payment and `psbtbumpfee`'s replacements (`docs/COMPARE.md` §6.1) |
| `tools/vault/open.py` | test, dev aid | `core/faraday-vault/tests/open_py.rs`; by hand | opens a Faraday vault with pykeepass, a published library, and prints what it holds (`docs/VAULT.md` §1.1) |
| `tools/faraday-testkit/` | test support | the application's, the roots' and the leak flows' tests | the test data over domain types: dummy testnet seeds, PSBTs, vaults and EFI files |
| `tools/testkit-sticks/` | test support | nothing yet | writes the test kit's sticks, one folder each; its one function is a stub on `next` |
| `tools/faraday-app-test/` | test support | every feature's, part's, owner's and composite's update tests, and the runtime's | the application's test support: a test view and compute token, and helpers that open an ask, a change and a job the way the runtime does |
| `tools/faraday-fixture-adapters/` | test support | the tour root, the products' and roots' journeys, the leak flows | fixture adapters: test kit sticks, fixed randomness, a scripted clock, input and devices, recorded print |
| `tools/faraday-leaks/` | test | `just test` | the leak flows: each runs its runtime inline and looks for a planted secret's forms in the blocks a flow left (`docs/SECRET-LEAKS.md`); its `tests/leaks/reveals.rs` is what `lint-leak-reveals` reads |
| `tools/faraday-leak-scan/` | test support | the leak flows, the runtime's and two adapters' leak tests | the leak allocator: lists the live blocks of the armed threads and reads freed ones; tests only |
| `tools/faraday-alloc-count/` | test support | the runtime's frame budgets, and `faraday-vault`'s and `faraday-qr`'s tests (`docs/SPEED.md` §7) | an allocator that counts each thread's allocations; tests only |
| `tools/fontbake/` | generator | nothing yet | bakes the fonts into the drawing crate; its program is a stub on `next` |
| `tools/binary-crate.py` | release | `just faraday-stick-bin` (through `build/device/run.sh`) | searches a finished binary for the work kept out of the app, the handwriting reader (F325): `absent` fails if a binary holds it; `present` is the positive control, on a build that calls the reader |
| `tools/stick-qemu.py` | dev aid | by hand; `tools/qemu-check.py`, `tools/disk-test.py` | boots the stick image in QEMU with OVMF the way a laptop does, the image a USB disk on xHCI (`docs/DEVELOPING.md`, "Trying the image") |
| `tools/qemu-check.py` | test | by hand (`docs/IMAGES.md`) | boots the stick image headless and photographs it at each stage, and checks that the app still answers |
| `tools/disk-test.py` | test | by hand | boots the dev stick image and checks the stick rule: what is mounted, who owns each partition, and how a stick is handed out and taken back |
| `tools/sb-ovmf-check.py` | test | by hand | Secure Boot end to end in OVMF with `faraday-sb`'s test keys: the signed image runs, an unsigned or altered one is refused |
| `tools/stage-release.sh` | release | by hand (`docs/STARTER.md` §1.3) | stages a release's files, every image `build/builds.toml` releases, `IMAGES` and `SHA256SUMS` under `out/release/VERSION/`, in two passes, the Starters in the second |
| `tools/fuzz-release.sh`, `tools/fuzz-corpus-export.sh`, `tools/fuzz-common.sh`, `tools/fuzz-join.py`, `tools/fuzz-plan.py` | release | nothing on `next` yet | the fuzz run before a release, the corpus export, the pinned nightly and each target's options, the join of a run's partitions, and the coverage map and later run (F210, F241). `next` has the fuzz crates' corpora under `fuzz/` and not the crates; the fuzz run is on `main` (below) |
| `tools/warm-compile.sh` | CI | no job on `next` | the compile of one check job's dependencies without its run, for a job that only warms the cache |

## Before a release

The checks that run before a release is staged. Each is its own command;
none is part of `just`, which stays fast.

1. `just` passes: the tests and the lints.
2. The cross-check's fresh run, `tools/crosscheck/run.sh --fresh`:
   Faraday's own Rust against the Python references with a new seed and
   ten times the random cases, over the areas listed in
   `tools/crosscheck/README.md` (what is open of it on `next` is in
   `docs/CROSSCHECK.md`). A disagreement it finds is kept in
   `out/crosscheck/found/` with its seed and inputs
   (`docs/decisions/F79.md`). A run that failed in areas whose fix is in
   their own files is made whole at its seed by
   `tools/crosscheck/run.sh --combine RECORD`, its record and report
   copied aside first: only those areas run again, and it refuses when
   anything the areas share changed (F239). A full run also writes
   `out/crosscheck-record.txt` (the tree it checked without the
   manifest, seed, scale, date, each area's cases and answers, each
   reference's SHA-256, Core's tarball, the result); staging puts it beside `SHA256SUMS` as
   `crosscheck-<version>.txt`, listed there so it is signed, and the
   release notes quote its summary: the seed, the scale, each area's
   answers and "every answer agreed". Then `just lint-release` passes:
   the release is what is cross-checked, the tip between releases is not
   (F197).
3. The fuzz run, and the corpora published after it, are on `main`
   (F210, F241). `next` has the fuzz crates' committed corpora and not
   the crates, so its fuzz scripts have nothing to run.
4. The images are built as a published release (F5), the stick's with
   `just release=1 faraday-stick-image`, and the release is staged
   (`tools/stage-release.sh`, `docs/STARTER.md` §1.3): the plain files and
   `IMAGES`, then the Starters, built against that `IMAGES`; and signed.

## The check's other parts

Beside `lint`, the default recipe runs `check`, `test` and `test-i686`
(`docs/DEVELOPING.md`) and these four:

- `clippy` (`tools/clippy.py`, with warnings as errors): clippy over the
  workspace, after the `clippy.toml` copies are checked.
- `deny` (`cargo deny check`): advisories, licences, duplicates and
  sources, against `deny.toml`.
- `vet` (`cargo vet --locked`): every dependency trusted by a named
  publisher, covered by an imported audit, or an exemption, against the
  committed `supply-chain/` and its `imports.lock`, offline (F71).
  `just vet-refresh` fetches the imports and prunes, online, when chosen,
  keeping what the separate workspaces need.
- `fmt` (`cargo fmt --all --check`): formatting.

## The lints `just lint` runs

- `lint-layers.py`: every crate declares its layer (`[package.metadata.faraday]`: `layer`, and `level` in the kit, `role` in the application), and every normal, build and dev edge between workspace crates is one section 01's table allows (`docs/spec/01-layers.md`); and the rules of sections 01 to 06 and 09 that name `lint-layers`: the domain's and the port's attributes, the crate-root `deny` of `unwrap`, `expect` and `panic`, the module rule of `present` and `draw`, the kit's levels and re-exports, the closed list of crates that allow `unsafe`, each root's resolved graph, and the K8, K9 and V30 ratchets. It reads `cargo metadata`, each crate's `[lints]` and its Rust source, and reports every refusal in one run with the crate, the edge or the file and line, and the rule's number.
- `lint-test-headers.py` (section 07 §3 and §4 in `docs/spec/`): every test's doc comment opens with its Invariant, Regression and Owner in that order; the Owner is one of the six names and the layer of the crate (for a tool crate, the layer it checks); no Invariant is named twice in the workspace; no Invariant or Regression is empty, and no Regression equals its Invariant; a file on `tools/test-headers.copied` has a test with no header and exists; no test names the tokens crate; and an `#[ignore]` gives a reason that names the recipe that runs it.
- `lint-leak-reveals.py`: every variant of `faraday_keys::Reveal`, and of the `Part` it carries, has an arm in `tools/faraday-leaks/tests/leaks/reveals.rs`, which names the flows that reach it; each name is a running `#[test]` of the leak tests or a flow label of `flows.rs`. An arm with no flow is only for a part the app never asks for in that place (`docs/SECRET-LEAKS.md` §4).
- `impact.py lint` (F149, F258, `docs/IMPACT.md`): the registry `tools/impact.toml` reads, its ids are unique, its consumers name what exists, each app's reads match its root's crates from `cargo metadata`, and every rule matches a path of the tree. After `just lint`, GitHub's lint job runs `impact.py check --quiet`: no pair or forbid rule is unmet by the commits of the range, waived only by an `Impact-skip: <rule>: <reason>` trailer. With no range the check reads the commits from the merge base of `next` and HEAD to the working tree; `FARADAY_IMPACT_RANGE` or `check <a>..<b>` gives one, and the job passes the pushed range. `plan <paths>` says what a change to some paths brings with it. Python 3.11 or later and git; no build.
- `lint-keys-tests.sh`: in the normal dependency graph of no binary Faraday ships, on any target, is faraday-keys' `master-for-tests`, the kernel's `testkit`, faraday-sb's `sign-any`, faraday-vault's `fuzzing`, faraday-crypto's `unchecked` or faraday-present's `test-support` feature on; the public samples reach only Faraday Demo and, through it, the Starter; and the handwriting reader is in no shipped graph and no `handwriting` feature is on in one (F325; `docs/COMPUTE.md` §3).
- `lint-tokens.sh` (`docs/DESIGN.md` §3): the numbers written in place in the kit's components and templates and in the app's `present`, page and screen files are counted in `tools/lint-tokens.counts`, and so are the colours written in place in the app: a count above the file's fails, and one below it fails until the file is lowered, so the ratchet only tightens. `tools/lint-tokens.sh --write` rewrites the file from the tree.
- `lint-themes.sh`: the vendored material-color-utilities matches `tools/themes/reference.sha256`, with no file beside them but its README, and `tools/themes/gen.mjs` run on it writes the `schemes` module of `kit/faraday-tokens/src/palette.rs` byte for byte; otherwise run `just themes`. Needs Node 22 or later (`docs/THEMES.md` §11.3).
- `lint-tree.sh`: the top level holds only the entries the script lists, each with what it is (a new one is added there and to README.md's "Repository layout"); no editor, merge or operating-system leftover is tracked anywhere (`*.orig`, `*.rej`, `*.bak`, `*.swp`, `*~`, `.DS_Store`, `*.log`, `*.tmp`, `*.before-*`, `*.old`); no file is over 2 MiB; no tracked png, jpg, jpeg, webp or svg carries metadata (`image-metadata.py --check`; `--strip` removes it).
- `lint-fuzz-parsers.py`: each fuzz crate's README has a row in its "The targets" table for every `[[bin]]` target of its Cargo.toml and no row for a target that is not there. A folder with no Cargo.toml has nothing to hold, which is all of `fuzz/` on `next`: it holds the corpora and not the crates.
- `op-cost.py` (called `lint-op-cost` in `CLAUDE.md`), its self-test first: builds `tools/op-cost` (`cargo build --locked --release -p op-cost`) and runs each operation it lists under `valgrind --tool=callgrind`, reading the "Collected" instruction count; fails an operation more than 25% over its count in `tools/op-cost.counts`, an operation with no count and a count with no operation; a fall says to lower it with `--write` and is not a failure. Needs valgrind (F238).
- `tools/crosscheck/facts.py check` (`facts.py`): every `area_*.py` class states `faraday`, `reference`, `reference_checked`, `vectors`, `corpus`, `differences` and `not_compared`, none empty, each path in `faraday` resolves, and `tools/crosscheck/README.md` between its marker lines is what the areas say; otherwise it names the area and the attribute, or says to run `facts.py write` (`docs/CRYPTO-LEARN.md` §10.1).
- `lint-docs.py` (section 08 §4.6 in `docs/spec/`): every document under `docs/` carries the header of its kind (section 08 §4.1), a Spec has an `**Open:**` line and a Reference or Record none, a Reference has no heading of plan or build log, a Spec or Reference has no work list; `docs/DECISIONS.md` has one row per decision as `tools/decisions-index.py` makes it, each in the folder its status names, and a decision above F335 has a `**Held by:**` line naming a lint by its name in this file, `compiler`, `tests (<layer>)`, `review` or `none`; every backticked repository path in a `.md` file resolves, in `next`'s tree, or for a Spec, a Record or a Migration document in `main`'s at `d89dde5de` (a Record's citation of a section of `docs/spec/` renamed since is read at its new name); every `just <recipe>` that starts a backticked span or a line of a fenced block names a recipe of `justfile`, `build/build.just` or an import, or, in a Record, `docs/DECISIONS.md` or a Migration document, a recipe of `main`'s justfiles at `d89dde5de`; the "Every document" list is what `tools/docs-index.py` makes; and nothing outside `CLAUDE.md` cites the private folder.
- `lint-upstream.py`, its self-test first: no tracked file but LICENSE holds the upstream project's name, read from LICENSE's copyright line, or the name without its last word, in any case and with `-` or `_` between its words; any occurrence fails; it prints paths and counts, never the name (F73).
- `just lint-tests`: the lints' own tests in `tools/tests/`.

## The lints `just lint-carried` runs

These are ported from `main` and do not pass on `next` yet: each fails
until the gaps it lists are fixed, and then moves into `lint`.
`python3 -I -B tools/lint-all.py lint-carried` runs them to the end.

- `lint-secrets.sh` (section 01 K-2 in `docs/spec/`): in every file under `src/` of the crates in `core/`, `app/`, `kit/` and `runtime/`, no printing or logging macros; in the files that hold a secret, among those crates and the disk, storage, scanner and grant adapters, no heap text (`String`, `to_string`, `format!` and their kin) and no method call that builds a `String` from other text, but for a line marked `// not text:`. A file holds a secret when it names a secret type (the names in `tools/secret-names.txt`, the key boundary's key types, the wiping text), less the files the script lists as unheld, plus the ones it lists as holding a secret by no name. The rule that a secret type derives no `Clone`, `PartialEq` or `Debug` is `costs-lint`'s.
- `lint-standards.py` (`docs/STANDARDS.md` §0), its self-test first, then seven checks over the crypto inventory (`crypto-inventory --all`, about 15 s) and `tools/lint-standards.toml`: cross-check coverage (a crate with a primitive dependency or a cryptographic function is covered by the stamp or listed with its reason); work kept out of the app (no shipped function reaches an `[[out_of_app]]` root, and no line matches an entry's `unnamed`); every hold (F136), every caution that still signs and every note named with its decision and case; the named ways past that are not a level; each STANDARDS §8 disagreement's text still in its files; and §0's summary and bold leads, which the website reads. An entry the tree no longer needs fails too.
- `lint-strings.sh`: no wording literal in screen code (developer messages, tokens handed to the system, identifiers, names, paths, formats, units and notation are allowed); every user-facing string is in the wording crate's `src/en/`, which is also checked for untidy strings and for strings no code uses. The guide and the self-test's check names are outside it.
- `lint-guide.py`, its `--self-test` first (`docs/guide/`): every bold name in the guide is an app string, a filled-in template or a line of `tools/lint-guide.allow`; every image and relative link resolves, an anchor to a heading; every `**Key:**` is written once and reached by the code, and every place the code reaches has a page; and a page's lead, a section and a choice stay within their lengths (`docs/GUIDE-IN-APP.md` §1.3 and §2).
- `costs-lint` (`cargo run -q --locked -p costs-lint`, `docs/COMPUTE.md` §8) over every crate's `src` under `core/`, `kit/`, `app/`, `runtime/`, `adapters/` and `roots/`: a function that counts work takes `&Compute`; no shipped crate constructs a `Compute` outside its tests but at the runtime's two mint sites; no `Compute` is stored except in `View.fill`; drawing reaches the token only through `View`'s accessors; and no `Clone`, `PartialEq` or `Debug` derive and no `Display` impl is on a type that holds a secret, and no `Debug` on a type named like one (`docs/SECRET-LEAKS.md` §6).
- `lint-builds.py`: `build/builds.toml` lists every build the repository makes and the ones planned; each id once, only the fields its header names, a built or untried entry's recipe a `just` recipe, its board and panel directories that exist, a planned entry's document that exists, and every directory under `build/image/boards` and `build/image/panels` named by an entry; its `[[hardware]]` entries, the download page's tiles, each offering a built or planned image; and a built image's release files, as `tools/stage-release.sh` publishes them.
- `tools/crosscheck/judges.py harness` (`judges.py`): the cross-check harness's own tests when every outside program the cross-check needs is present; otherwise a line naming what is missing.

## The lints `just lint-release` runs

`tools/lint-crosscheck.sh` (`lint-crosscheck`) runs three checks to the end
and reports every failure:

- `docs/crypto/check.py release`: no action of the crypto manifest still names code on `main` in an `[action.on_main]` table (MG10, section 10 §8 in `docs/spec/`).
- `lint-stubs.py` (section 08 §3.5 in `docs/spec/`): no crate a root's resolved graph reaches holds a `todo!()` outside its tests. While `next` is being ported this fails by design.
- `tools/crosscheck/stamp.py check`: the hash of the crypto sources, the cross-check, its references and the crypto crates' `Cargo.lock` entries matches `tools/crosscheck/stamp`, which a passing cross-check writes, and the stamp's Bitcoin Core is the release `tools/reference/core/release.pin` pins; otherwise it says the crypto changed since the last cross-check (F79). Before a release only (F197).

`just lint-migration` runs `migration.py check` (MG4): every file of `main`
at its tag falls under a row of `docs/migration/mapping.toml`. It is not in
`lint`: it fails until the mapping is whole.

## Vectors

Two places, split by origin and not by how many crates read them:

- `tools/vectors/<spec>/` holds vectors published by a spec or another
  implementation (BIP texts, RFC numbers, Bitcoin Core's PSBTs, Trezor's
  BIP-39 data) and fixtures a second implementation also reads (the
  vault and KDBX files that the Python readers open). Tests refer to them
  by path, from `core/`, `app/` and `tools/` alike (`tools/vectors/psbt/`
  is read by `faraday-bip`, `faraday-psbt` and `faraday-selftest`;
  `tools/vectors/bip39/` by `faraday-bip`, `faraday-keys` and
  `faraday-selftest`). Most folders have a README naming the source.
  `just psbt-fixtures` writes the PSBT fixtures that `faraday-psbt`'s
  examples make (`tools/vectors/psbt/README.md`); the tests check them
  byte for byte.
- A crate's own `tests/vectors/` holds fixtures only that crate reads,
  which no spec or other tool publishes: `faraday-qr` (QR and BBQr kits),
  `faraday-payload` (xz streams) and `faraday-sb`.
