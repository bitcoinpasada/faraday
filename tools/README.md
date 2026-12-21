# Tools

Every script, helper program, data file and ratchet in `tools/`, and the
crypto manifest's three scripts in `docs/crypto/`. Stage is one of build,
test, lint, release, generator, data, ratchet, runner or dev aid. The
recipes are in `justfile`, which imports `build/build.just` and
`tools/crosscheck/crosscheck.just`.

`just` runs the whole check, each part to its end: `check`, `clippy`,
`fmt`, `deny`, `vet`, `test`, `test-doc`, `test-i686` and `lint-all`
(`tools/lint-all.py --recipes`). `just lint` runs the lints that pass on
next. `just lint-carried` runs the lints ported from `main` that still fail
on next; each moves into `lint` when it passes, and none is left.

## Which folder

- `tools/` holds everything here: the lints and their tests, the
  generators, the release and fuzz scripts, the QEMU checks, the test
  support crates, and the vectors, fonts, wordlists and reference code.
  next has no second tools folder.
- `docs/crypto/` holds the crypto manifest, `docs/crypto/actions.toml`, and
  the scripts that check it and write from it.

## Table

| Path | Stage | What uses it | What it does |
|---|---|---|---|
| `tools/lint-all.py` | runner | `just`, `just lint-all`, `just lint-carried-all` | runs every command of `lint` (or of the recipe named) side by side and to the end, then lists the ones that failed and how to run each again; `--recipes` runs whole recipes one after another the same way (07 TS21) |
| `tools/clippy.py` | lint | `just clippy` | checks that the `clippy.toml` copies agree (`docs/spec/09-manifest.md` §1.4), then runs clippy with the arguments given; also fails on a warning that points into a `clippy.toml` |
| `tools/clippy.toml` | data | clippy, for the crates under `tools/`; `tools/clippy.py` | the disallowed methods of the tools directory: the compute token's mint and the key boundary's calls, each with its reason |
| `tools/lint-layers.py` | lint | `just lint` | every crate declares its layer, and every edge and every path a layer names is one the layers allow (`docs/spec/01-layers.md`), with the K8, K9 and V30 ratchets (below) |
| `tools/lint-layers-k8.json` | ratchet | `tools/lint-layers.py` | each K8 rule's ceiling: step flows on the flow template, menu pages on the menu-page template, panes placed by the pane container; a count only falls |
| `tools/lint-layers-k9.json` | ratchet | `tools/lint-layers.py` | the K9 component rules' ceilings, per rule and crate, with notes; a count above its ceiling fails, one below it fails until the ceiling is lowered |
| `tools/lint-layers-allow.json` | ratchet | `tools/lint-layers.py` | the ALLOW count per crate: features and step flows that do not yet say in `allow` which presses Practice and a busy wait refuse (`docs/spec/03-application.md` A26, A32); a count only falls |
| `tools/lint-layers-v30.json` | ratchet | `tools/lint-layers.py` | the V30 count: pages that still route keys outside the one route from the root, held to fall to zero |
| `tools/rustlex.py` | lint | `tools/lint-layers.py`, `tools/lint-test-headers.py` | a small reader of Rust source: tokens with line numbers, `#[cfg(test)]` items dropped, `use` trees read; not a parser |
| `tools/lint-test-headers.py` | lint | `just lint` | every test opens with its Invariant, Regression and Owner, the Owner is the crate's layer, no invariant is named twice, a crate's tests are one binary, a test is skipped through the helper and a binary fixture is small (`docs/spec/07-tests.md` §3, §4) |
| `tools/test-binaries.unmoved` | ratchet | `tools/lint-test-headers.py` | the crates whose integration tests are not yet one binary (07 §2.6); a list that only falls |
| `tools/test-skips.unmoved` | ratchet | `tools/lint-test-headers.py` | the files that still skip a test by hand (07 §9.2); a list that only falls |
| `tools/fixtures.large` | ratchet | `tools/lint-test-headers.py` | the binary fixtures over 100 KiB (07 §2.7); a list that only falls |
| `tools/skips.py` | runner | `just`, `just test`, `just test-quick`, `just test-i686`, `just test-hostile` | runs a command of tests and lists at its end every test that skipped (07 §9.2) |
| `tools/faraday-test-support/` | test | the crates whose tests sweep a parser or skip | the hostile-input sweep and the skip helper (07 §7.4, §9.2); a crate with no dependencies |
| `tools/test-headers.copied` | ratchet | `tools/lint-test-headers.py` | the copied crates' test files that carry no header yet (07 §4.1); a list that only falls |
| `tools/touch-targets.counts` | ratchet | `just lint-touch-targets` (`faraday-snapshot --ratchet`) | press targets under Material 3's floor per size, screen and message kind (07 §5.2); a count that rises fails, and a raise is a commit that says why |
| `tools/lint-leak-reveals.py` | lint | `just lint` | every variant of `faraday_keys::Reveal` and its `Part` has an arm in the leak tests' `reveals.rs` that names a leak flow, and every flow named is a running test or a flow label; no function of faraday-keys ignores its `Reveal`; no reveal's text becomes a `Text` or reaches `Memo::get` in an app, kit, runtime, adapter or root crate; `--self-test` plants each case |
| `tools/impact.py` | lint | `just lint` (`lint`); the check workflow (`check --quiet`); `plan <paths>` by hand | the registry `tools/impact.toml`: what a change brings with it; `check` fails on a rule unmet in the range (`docs/spec/08-conventions.md` §6, F149, F258) |
| `tools/impact.toml` | data | `tools/impact.py` | the registry: the consumers (the apps) and the `pair` and `forbid` rules |
| `tools/lint-keys-tests.sh` | lint | `just lint` | no shipped binary turns on a test or build-switch feature that reaches a key or work kept out (faraday-keys' `master-for-tests`, faraday-crypto's `unchecked`, faraday-sb's `sign-any` and the others the script lists), and only Faraday Demo, and the Starter through it, reaches the public samples |
| `tools/binary-crate.py` | build | `just faraday-stick-bin` (`build/device/run.sh`) | searches the built binaries for the handwriting reader's weights: `absent` fails if one holds it, `present` is the positive control (F325 point 3) |
| `tools/lint-tokens.sh` | lint | `just lint` | design-token lint (below); `--write` lowers `tools/lint-tokens.counts` |
| `tools/lint-tokens.counts` | ratchet | `tools/lint-tokens.sh` | per file, the numbers still written in place in the kit's components and the app's present, page and screen files, and the colours written in place; a count only falls |
| `tools/lint-themes.sh` | lint | `just lint` | the vendored material-color-utilities matches its digests, and `tools/themes/gen.mjs` run on it writes the palette's tables byte for byte; needs Node 22 or later |
| `tools/lint-tree.sh` | lint | `just lint` | tree lint: the top level's entries, no leftovers, no file over 2 MiB, no image metadata (below) |
| `tools/image-metadata.py` | dev aid | `tools/lint-tree.sh` (`--check`); by hand (`--strip`) | lists or removes the metadata of PNG, JPEG, WebP and SVG images |
| `tools/op-cost/` | test | `tools/op-cost.py` | runs one named costly operation once on a fixed public test vector (`op-cost <name>`, `--list`); never runs on a device |
| `tools/op-cost.py` | lint | `just lint`; `--write` by hand | each operation's instruction count under valgrind's callgrind, held to `tools/op-cost.counts` (F238); needs valgrind |
| `tools/op-cost.counts` | ratchet | `tools/op-cost.py` | each operation's instruction count; more than 25% over fails, and a count is raised only in a commit that says why |
| `tools/lint-guide.py` | lint | `just lint` (`--self-test`); `just lint` (the check) | guide lint: every bold name in `docs/guide/` is an app string, every link resolves, every key and place has its page, and pages keep their length bounds |
| `tools/lint-guide.allow` | data | `tools/lint-guide.py` | the bold names the guide shows that are not app strings, and the pages over a length bound, each with its reason |
| `tools/lint-secrets.sh` | lint | `just lint` | secret-hygiene lint (below) |
| `tools/lint-secrets.json` | ratchet | `tools/lint-secrets.sh` | rule 3's heap text held at a count for each crate that still has some; a count above it fails, one below it fails until the line is lowered |
| `tools/secret-names.txt` | data | `tools/lint-secrets.sh`, `tools/costs-lint/` | the names of the types that hold or wipe a secret, one list for both lints |
| `tools/lint-strings.sh` | lint | `just lint` | user-facing-strings lint (below) |
| `tools/strings-unused.counts` | ratchet | `tools/lint-strings.sh` | the strings of each strings file no code reads yet; a count above it fails, one below it fails until the line is lowered |
| `tools/lint-standards.py` | lint | `just lint` | `docs/STANDARDS.md` §0 held against `tools/lint-standards.toml`: cross-check coverage, work kept out of the app, every hold with its decision, §8's disagreements (below) |
| `tools/lint-standards.toml` | data | `tools/lint-standards.py` | the cryptography the stamp does not cover with its reasons, the work kept out of the app, every hold with its decision (F136), one entry per STANDARDS §8 disagreement |
| `tools/lint-docs.py` | lint | `just lint` | documentation lint (below) |
| `tools/docs-index.py` | generator, lint | `python3 -I -B tools/docs-index.py write` by hand; `tools/lint-docs.py` (`--self-test`, `check`) | the "Every document" list of `docs/README.md`, between its `docs-index` marker lines, from each document's header |
| `tools/decisions-index.py` | generator, lint | `python3 -I -B tools/decisions-index.py write` by hand; `tools/lint-docs.py` (`--self-test`, `check`) | the table of `docs/DECISIONS.md`, one row per decision file, from its title, date, Status and Area |
| `tools/costs-lint/` | lint | `just lint` (`cargo run -q --locked -p costs-lint`) | who takes, mints and keeps the compute token, and which secret types derive or print (below) |
| `tools/costs-lint/` (`crypto-inventory`) | generator | `docs/crypto/check.py`, `tools/lint-standards.py` | the second binary of the package: the cryptographic functions of the tree with their callees, tests and call sites, as JSON lines (`docs/CRYPTO-LEARN.md` §4) |
| `tools/costs-lint.json` | ratchet | `tools/costs-lint/` | the compute tokens minted in a shipped crate outside the sites `docs/COMPUTE.md` §3 lists, held at a count for each crate (none are held now); above it fails, below it fails until the line is lowered |
| `tools/lint-upstream.py` | lint | `just lint` | the project Faraday was forked from is named only in LICENSE; prints paths and counts, never the name (F73) |
| `tools/lint-builds.py` | lint | `just lint` | `build/builds.toml`, the list of builds and hardware, against the recipes, the board and panel directories and what a release publishes (below) |
| `tools/lint-fuzz-parsers.py` | lint | `just lint` | each fuzz crate's README target table against its Cargo.toml, and each target's parser has its mutation sweep (07 §7.4) |
| `tools/fuzz-sweeps.missing` | ratchet | `tools/lint-fuzz-parsers.py` | the fuzz targets whose parsers have no sweep yet; a list that only falls |
| `tools/migration.py` | lint | `just lint-migration` (`check`), `just lint-parity` (`parity`); `done` and `diff` by hand | the mapping of `main` onto next, `docs/migration/mapping.toml`, read at the tag `history/main-2026-11` (`docs/spec/10-migration.md`) |
| `tools/lint-stubs.py` | lint | `tools/lint-crosscheck.sh` (`just lint-release`) | no crate a root reaches holds a `todo!()` (08 §3.5) |
| `tools/lint-crosscheck.sh` | release | `just lint-release` | before a release: no crypto action names code on `main` (MG10), no stub (`lint-stubs.py`), and the crypto has not changed since the last passing cross-check (`stamp.py check`, F197) |
| `tools/lint-crypto.counts` | ratchet | `docs/crypto/check.py` (`check`) | the counts of the manifest's `[[not_crypto]]`, `screens_not` and `written_here` entries; each only falls, and raising one is the owner's decision |
| `tools/tests/` | test | `just lint-tests` (`just lint`) | the lints' own tests, each rule refused on a fixture tree: `clippy.py`, the impact rules, `lint-all.py` and its `--recipes`, `lint-fuzz-parsers.py` and its sweeps, `lint-test-headers.py`, `skips.py`, `lint-keys-tests.sh`, `lint-layers.py`, `lint-stubs.py`, `lint-test-headers.py` and `migration.py`; `fixture.py` makes the fixture workspaces |
| `tools/vet-refresh.py` | dev aid | `just vet-refresh` | fetches the imported audit sets and prunes (online), keeps the exemptions the fuzz and keepass-rs workspaces still need, then vets offline (F71) |
| `tools/warm-compile.sh` | dev aid | nothing on next | compiles one check job's dependencies without running them; its job names are those of `main`'s check workflow, and next's workflow has no warm job |
| `tools/fuzz-release.sh` | release | by hand | the fuzz run before a release: every target of `fuzz/` and `fuzz/faraday/`, each for SECONDS (600 by default), in parallel, corpus kept in a store between runs; writes `out/fuzz-release.txt`, and a full run ends with the coverage map |
| `tools/fuzz-corpus-export.sh` | release | by hand, after `tools/fuzz-release.sh` | each target's kept corpus and seeds minimized with `cargo fuzz cmin` into `out/fuzz-corpus/<target>/`, for the repository that publishes the corpora |
| `tools/fuzz-common.sh` | release | the two scripts above, `tools/fuzz-plan.py` | sourced: the pinned nightly, each target's libFuzzer options and dictionary, the corpus store, the targets of the partitions `FARADAY_FUZZ_PARTITION` names |
| `tools/fuzz-join.py` | release | `python3 -I -B tools/fuzz-join.py OUT PART...`; `--later OUT EARLIER LATER` | joins the parts of a run split into partitions into one record and one corpus; with `--later`, joins two runs of one release (F241) |
| `tools/fuzz-plan.py` | release | `tools/fuzz-release.sh` (`map`); `plan EARLIER` by hand | the coverage map of a full run, and the targets a later run must run again after the changes since the earlier run's commit (F241) |
| `tools/stage-release.sh` | release | `tools/stage-release.sh VERSION` by hand; `tools/lint-builds.py` reads it | stages a release's files under `out/release/VERSION/`: every image `build/builds.toml` releases, `IMAGES`, the cross-check record and `SHA256SUMS`; a second pass with `--starter` or `--starter-windows` adds a Starter; `--table FILE` reads another builds table, for a test's own |
| `tools/stick-qemu.py` | test, dev aid | by hand (`docs/IMAGES.md`); `tools/qemu-check.py`, `tools/disk-test.py` | boots the stick image in QEMU with OVMF the way a laptop does, the image a USB disk on xHCI |
| `tools/qemu-check.py` | test | by hand (`docs/IMAGES.md`) | boots the stick image headless and photographs each stage; fails when the screen freezes or a kernel line reaches the serial port |
| `tools/disk-test.py` | test | by hand (`docs/DEVELOPING.md`) | boots the dev stick image and checks the stick rule: mounts, ownership and the sticks handed out |
| `tools/sb-ovmf-check.py` | test | `just crosscheck` (a full run, beside the areas) | Secure Boot end to end in OVMF with `faraday-sb`'s test keys: the signed image runs, the unsigned and altered ones are refused |
| `tools/crosscheck/` | test | `just crosscheck`, `just crosscheck-status`, `just crosscheck-test`, `just crosscheck-identity` | the crypto cross-check (F79): Faraday's Rust against the vendored Python references over the published vectors and a seeded random corpus; a passing run writes `tools/crosscheck/stamp` (`tools/crosscheck/README.md`) |
| `tools/crosscheck/facts.py` | lint | `just lint` (`check`); `write` by hand | every cross-check area states its facts, the paths it names resolve, and the README's tables are what the areas say |
| `tools/crosscheck/judges.py` | test | `just lint-carried` (`harness`); `tools/crosscheck/run.sh` | the outside programs `just crosscheck` needs: `check` names each missing one, `harness` runs the harness's own tests when all are present |
| `tools/crosscheck/stamp.py` | release | `tools/lint-crosscheck.sh` (`check`) | the cross-check's stamp: one hash over the crypto sources, the cross-check, its references and the crypto crates' lock entries |
| `tools/crosscheck/keepass-rs/` | test | `tools/crosscheck/keepass_rs.py` (the vault area); `just vet` | a program over keepass-rs, the Rust KeePass library, that judges the vault's file format both ways (F193); a workspace of its own, vetted against the same store |
| `tools/faraday-app-test/` | test | the application crates' tests | the application's test support (09 §8; 07 §2.2): `TestView`, `test_compute`, `Seen` and the helpers an update test needs |
| `tools/faraday-testkit/` | test | the application crates' tests; `tools/testkit-sticks/` | the test data: test wallets, seeds, PSBTs, vault and EFI image, over domain types only, on testnet unless asked |
| `tools/faraday-fixture-adapters/` | test | `faraday-snapshot` (the tours); the products' and roots' tests | fixture adapters: sticks read from the test kit, fixed randomness, scripted clock, input and devices, recorded print |
| `tools/testkit-sticks/` | test | `just testkit-sticks` | writes the test kit's sticks, one folder each, on the network asked |
| `tools/faraday-leak-scan/` | test | the leak tests (`tools/faraday-leaks/`); faraday-runtime's, faraday-storage's and faraday-stick-adapter's tests | the leak allocator: lists the live blocks of the armed threads and reads freed ones only inside `drop_checked` (07 §6); tests only |
| `tools/faraday-leaks/` | test | `just test` | the leak flows, each run with `Workers::Inline`, and `reveals.rs`, which `tools/lint-leak-reveals.py` reads (`docs/SECRET-LEAKS.md`) |
| `tools/faraday-alloc-count/` | test | faraday-runtime's, faraday-vault's and faraday-qr's tests | an allocator that counts each thread's allocations, for the frame budgets (`docs/SPEED.md`) and the memory a hostile input makes a reader hold; tests only |
| `tools/fontbake/` | generator | `just fonts` | turns `tools/fonts/` into glyph outlines for `faraday-draw` (`tools/fontbake/README.md`) |
| `tools/fonts/` | data | `tools/fontbake/` | vendored font files and their licences (`tools/fonts/README.md`) |
| `tools/wordlists/` | generator | `just wordlists` (needs network) | `gen.py` and `gen-slip39.py` write the BIP-39 and SLIP-39 wordlist modules in `core/faraday-bip/src/wordlists/` |
| `tools/diceware/gen.py` | generator | `just diceware` | writes the EFF diceware modules in `core/faraday-bip/src/diceware/` from `tools/vectors/eff/` (offline) |
| `tools/themes/gen.mjs` | generator | `just themes`, `tools/lint-themes.sh` | writes the colour tables in `kit/faraday-tokens/src/palette.rs` from the themes' seeds with the vendored material-color-utilities (`docs/THEMES.md` §10); Node 22 or later, offline |
| `tools/themes/resolve.mjs` | generator | `tools/themes/gen.mjs` | Node resolve hook: adds `.js` to the reference's relative imports that lack it |
| `tools/themes/reference.sha256` | data | `tools/lint-themes.sh` | SHA-256 of every vendored material-color-utilities file |
| `tools/scripts/bump-core.py` | generator | by hand | Bitcoin Core on regtest writes the fee-bump fixtures: an original payment, its transaction and two `psbtbumpfee` replacements |
| `tools/scripts/signer-core.py` | generator | `python3 -I -B tools/scripts/signer-core.py <directory>` by hand; its files are inputs of `core/faraday-psbt/examples/signer.rs` | Bitcoin Core on regtest signs the signer check's Core fixtures |
| `tools/scripts/musig-regtest.sh`, `tools/scripts/tapmulti-regtest.sh` | generator | by hand; `just psbt-fixtures` writes the rest | the Bitcoin Core regtest round trips behind the MuSig2 and taproot-multisig PSBT fixtures |
| `tools/vault/open.py` | test, dev aid | `core/faraday-vault/tests/it/open_py.rs`; by hand | opens a Faraday vault with pykeepass, a published library, and prints what it holds |
| `tools/vectors/` | data | tests in `core/` and `app/`; `tools/crosscheck/` | published and cross-implementation test vectors, one folder per spec, most with a README naming the source |
| `tools/vectors/core-wallet/gen.py` | generator | by hand | makes Bitcoin Core descriptor wallets on regtest with the pinned `bitcoind` and writes each one's records and what Core lists for it into `tools/vectors/core-wallet/` (F229) |
| `tools/vectors/multisig-check/gen.py` | generator | by hand | the first receive address of multisig wallets of each kind the Check a multisig setup flow reads, from Core on testnet4 with no network, into `tools/vectors/multisig-check/vectors.json` |
| `tools/vectors/psbt/extract.py` | generator | by hand | extracts the BIP-174 vectors from the BIP text into `bip174.txt` |
| `tools/reference/` | data | `tools/crosscheck/`, `tools/themes/gen.mjs` (`material-color-utilities`), and the comments and tests that cite it | vendored or quoted reference code and notes, each with a README |
| `docs/crypto/check.py` | lint | `just lint` (`--self-test`, `check`); `tools/lint-crosscheck.sh` (`release`) | the manifest `docs/crypto/actions.toml` against the inventory and the tree: coverage, schema, what its entries name, and the ratchet `tools/lint-crypto.counts`; `release` refuses an action that still names code on `main` (MG10) |
| `docs/crypto/verified.py` | lint | `just lint` (`--self-test`, `check`) | every STANDARDS row of the manifest names a check, and every cross-check area and vectors folder is a row's |
| `docs/crypto/gen.py` | generator, lint | `python3 -I -B docs/crypto/gen.py write` by hand; `just lint` (`check`) | the generated places of `docs/STANDARDS.md` and `docs/AUDIT.md`, between `crypto-manifest` marker lines, from `docs/crypto/actions.toml`; `check` regenerates in memory and fails on any difference |

## Before a release

The checks that run before a release is staged. None is part of `just`.

1. `just` passes: the tests and the lints.
2. `just crosscheck --fresh`: Faraday's own Rust against the Python
   references with a new seed and ten times the random cases, over the
   areas listed in `tools/crosscheck/README.md`. A full run also runs the
   judged tests and the Secure Boot check in OVMF (`tools/sb-ovmf-check.py`),
   and writes `out/crosscheck-record.txt`, which staging puts beside
   `SHA256SUMS`. A run that failed in areas whose fix is in their own files
   is made whole by `just crosscheck --combine RECORD` at its seed (F239).
3. `just lint-release` passes. It runs `tools/lint-crosscheck.sh`: no
   crypto action names code on `main` (MG10), no crate a root reaches holds
   a `todo!()` (`lint-stubs.py`), and the crypto has not changed since the
   cross-check's run (F197). `lint-stubs.py` fails while a ported feature
   still holds a `todo!()` body.
4. `just test-hostile`: every case of every parser's mutation sweep (07
   §7.4). `just fuzz-release` runs it before the fuzz run, and GitHub's fuzz
   workflow runs it as a job.
5. The fuzz run: `tools/fuzz-release.sh`, then
   `tools/fuzz-corpus-export.sh`, and
   `python3 -I -B tools/fuzz-join.py OUT PART...` for a run split into
   partitions. `fuzz/` and `fuzz/faraday/` hold the fuzz crates and their
   corpora; the fuzz documentation is `fuzz/README.md`.
6. The release is staged: `tools/stage-release.sh VERSION` for the plain
   files and `IMAGES`, then a second pass with `--starter FILE` (and
   `--starter-windows FILE`) for the Starters built against that `IMAGES`;
   and signed.

## The lints

### What `just lint` runs

In order, one command a line:

- `lint-layers.py`: every crate declares its layer; every edge and every path a layer names is one the layers allow (`docs/spec/01-layers.md` §1 to §11); the ratchets K8 and V30 and the per-crate K9 component rules hold their counts in `tools/lint-layers-k8.json`, `tools/lint-layers-v30.json` and `tools/lint-layers-k9.json`. Every refusal names the crate, edge or line and the rule.
- `lint-secrets.sh`: no printing or logging macros in the `src/` of `core/`, `app/`, `kit/` and `runtime/`; no heap text and no call that builds a `String` from other text in the files that hold a secret, which the script works out from the names in `tools/secret-names.txt`, less its `UNHELD` list, plus its `NAMELESS` list; the heap text still in the files of some crates is held at a count for each crate in `tools/lint-secrets.json`, which only falls.
- `lint-strings.sh`: no wording literal in screen code; every user-facing string is in `core/faraday-strings/src/en/`, which is also checked for untidy strings; the strings no code reads are held at a count for each strings file in `tools/strings-unused.counts`, which only falls.
- `cargo run -q --locked -p costs-lint`: a function that counts work takes `&Compute`; `Compute` is minted only at the sites `docs/COMPUTE.md` §3 lists (the runtime's two, and the thread of an adapter or a helper process that draws nothing); no `Compute` is stored but in `View`; drawing reaches the token only through `View`'s accessors (`docs/COMPUTE.md` §8); no `Clone`, `PartialEq` or `Debug` derive and no `Display` impl on a type that holds a secret (`docs/SECRET-LEAKS.md` §6); a token minted anywhere else would be held at a count for each crate in `tools/costs-lint.json`, which only falls and holds none now.
- `lint-test-headers.py`: the eleven checks of `docs/spec/07-tests.md` §4: each test's Invariant, Regression and Owner lines, the Owner the crate's layer, no invariant named twice, the copied list `tools/test-headers.copied`, no test naming the tokens crate, every `#[ignore]` naming the recipe that runs it or what fails and where, one integration test binary a crate, a skip through the one helper, and a small binary fixture.
- `lint-fuzz-parsers.py`: each fuzz crate's README table lists exactly its `[[bin]]` targets, and each target's parser has a mutation sweep or is on `tools/fuzz-sweeps.missing`.
- `just lint-touch-targets`: every tour at the four sizes, no pictures, the targets under Material 3's floor held to `tools/touch-targets.counts`, which only falls (07 §5.2).
- `lint-leak-reveals.py`: every `Reveal` and `Part` variant has an arm in `tools/faraday-leaks/tests/leaks/reveals.rs` that names its leak flows, and every flow named runs, no function of faraday-keys ignores its reason, and no reveal's text becomes a `Text` or reaches `Memo::get` (`docs/SECRET-LEAKS.md` §4); `--self-test` plants each case and runs in `just lint`.
- `impact.py lint`: the registry `tools/impact.toml` reads, its paths match the tree, and each app consumer's reads match its root's crates (08 §6).
- `lint-keys-tests.sh`: no shipped binary turns on a feature for tests or a build switch that reaches a key or work kept out of the app, and only Faraday Demo, and the Starter through it, reaches the public samples.
- `lint-tokens.sh`: the numbers and colours still written in place in the kit's components and the app's present, page and screen files, counted per file in `tools/lint-tokens.counts`; a count above the file fails, and one below it fails until lowered (`docs/DESIGN.md` §3).
- `lint-themes.sh`: the vendored material-color-utilities matches `tools/themes/reference.sha256` with no file added, and `tools/themes/gen.mjs` writes `kit/faraday-tokens/src/palette.rs`'s tables byte for byte; otherwise "run `just themes`". Needs Node 22 or later.
- `lint-tree.sh`: the top level holds only the entries the script lists; no editor, merge or operating-system leftover is tracked; no file is over 2 MiB; no tracked image carries metadata (`image-metadata.py --check`).
- `op-cost.py`, its self-test first: builds `tools/op-cost/` and runs each operation under valgrind's callgrind; fails an operation more than 25% over its count in `tools/op-cost.counts`, an operation with no count and a count with no operation (F238). Needs valgrind.
- `tools/crosscheck/facts.py check`: every `area_*.py` class states its facts, none empty, each path it names resolves, and `tools/crosscheck/README.md` between its marker lines is what the areas say (`docs/CRYPTO-LEARN.md` §10.1).
- `tools/crosscheck/judges.py harness`: the cross-check harness's own tests, when every outside program the cross-check needs is present.
- `lint-guide.py --self-test`: the guide lint on its own fixture tree.
- `docs/crypto/verified.py --self-test`: the manifest's row check on its own fixture.
- `docs/crypto/check.py --self-test`: the manifest's checker on a small fixture manifest and inventory.
- `lint-standards.py`, its self-test first: `docs/STANDARDS.md` §0 over the crypto inventory and `tools/lint-standards.toml`: cross-check coverage, work kept out of the app, every hold with its decision (F136) and §8's disagreements; an entry the tree no longer needs fails too.
- `lint-guide.py`: every bold name in `docs/guide/` is an app string or on `tools/lint-guide.allow`, every link and anchor resolves, every place has its page and no key is written twice, and pages keep their length bounds.
- `lint-docs.py`: each document's header (Kind, Status as `docs/spec/08-conventions.md` §4.1 gives it); every backticked repository path resolves; no plan or build log in a Reference; `docs/DECISIONS.md` and the decisions agree, and a decision above F335 names what holds it; every recipe a backticked `just` span names exists; no work list in a Spec or Reference; the documents index; citations in comments. It runs `docs-index.py` and `decisions-index.py` (`--self-test`, `check`) first.
- `lint-upstream.py`, its self-test first: no tracked file but LICENSE names the upstream project (F73).
- `lint-builds.py`: `build/builds.toml` against the tree: each id once, only known fields, a built entry's recipe a `just` recipe, its board and panel directories present, the `[[hardware]]` entries whole, and what a release publishes of each image.
- `docs/crypto/verified.py check`: every STANDARDS row of the manifest names a cross-check area, a vectors folder or a test file that exists, and every `area_*.py` and `tools/vectors/` folder is some row's.
- `docs/crypto/check.py check`: the manifest against the crypto inventory and next's tree: coverage, schema, what each entry names, the checked places and `tools/lint-crypto.counts`.
- `docs/crypto/gen.py check`: the generated places of the manifest are what it makes.
- `just lint-tests`: the lints' own tests in `tools/tests/`.

Clippy, rustfmt, `cargo deny` and `cargo vet` are recipes of their own in `just`: `just clippy` (through `tools/clippy.py`), `just fmt`, `just deny` and `just vet`.

### What `just lint-carried` runs

These are lints ported from `main` that fail on next's tree; each moves into `lint` when it passes, and `just lint-carried-all` runs them all to the end. None is left.

### The migration's reports

- `just lint-migration` (`tools/migration.py check`, MG4): every file of `main` at its tag has a row in `docs/migration/mapping.toml`. It fails until the mapping is whole.
- `just lint-parity` (`tools/migration.py parity`, MG8): each fix of `main` in a feature whose every row is built, that no test's Regression line and no entry of `docs/migration/parity.toml` accounts for. A report: it fails while any is left.

### Before a release only

- `just lint-release` (`lint-crosscheck.sh`): `docs/crypto/check.py release` (MG10), `lint-stubs.py` (08 §3.5) and `tools/crosscheck/stamp.py check` (F79, F197), each run to the end.
