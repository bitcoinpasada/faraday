# The check. Recipes for tests and the lints come with the code they check.
import 'build/build.just'
# The crypto cross-check's recipes (docs/CROSSCHECK.md §10).
import 'tools/crosscheck/crosscheck.just'

# The whole check, every part run to its end whatever fails before it (07 TS21): each part as `just <part>`, one
# after another, then the output of each that failed and the command to run it again (tools/lint-all.py --recipes).
# tools/skips.py lists at the end every test the run skipped (07 §9.2), as it does for each recipe of tests.
default:
    python3 -I -B tools/skips.py python3 -I -B tools/lint-all.py --recipes check clippy fmt deny vet test test-doc test-i686 lint-all

# Every crate checked, every target, on past a crate that fails.
check:
    cargo check --workspace --all-targets --locked --keep-going
    # Every fuzz target still builds against the code it feeds: the two fuzz crates are workspaces of their own, which nothing else compiles. On the workspace's toolchain, with no cargo-fuzz.
    cargo check --locked --bins --manifest-path fuzz/Cargo.toml
    cargo check --locked --bins --manifest-path fuzz/faraday/Cargo.toml

# Clippy over the workspace, every target, then over the stick's app alone: the workspace builds faraday-stick
# with the features the other roots turn on in the crates it shares with them (cargo unifies a crate's features
# across one build), and the stick's app is built without them.
clippy:
    python3 -I -B tools/clippy.py --workspace --all-targets --locked --keep-going -- -D warnings
    python3 -I -B tools/clippy.py -p faraday-stick --locked --keep-going -- -D warnings

fmt:
    cargo fmt --all --check

# Every test of the workspace, each run to its end (07 TS21). `just test count:2/3` runs the second of three nextest partitions.
test partition="":
    python3 -I -B tools/skips.py cargo nextest run --workspace --locked --no-fail-fast {{ if partition == "" { "" } else { "--partition " + partition } }}
    # The vendored QR reader is not a workspace member; its tests guard Faraday's patches against crafted frames.
    cargo nextest run --locked --no-fail-fast -p rqrr {{ if partition == "" { "" } else { "--partition " + partition } }}

# The tests run on every change: every test but the slow walks through screens the quick profile of
# .config/nextest.toml names. Of the whole workspace, or of the crates named (`just test-quick -p faraday-spend`).
test-quick *crates="--workspace":
    python3 -I -B tools/skips.py cargo nextest run --profile quick --locked --no-fail-fast {{crates}}

# The tests that assert a wall-clock limit, alone and one at a time: outside the check, since on a loaded machine they fail with
# no regression (07 §1.4, rewrite category W2). Each moves into its crate's judgement.
test-wall-clock:
    python3 -I -B tools/skips.py cargo nextest run --profile wall-clock --workspace --locked --no-fail-fast

# The hostile-input sweeps alone, every case of each (07 §7.4): the run before a release, beside the fuzz run.
# Every push runs a fraction of them among the tests.
test-hostile:
    FARADAY_HOSTILE_DIVISOR=1 python3 -I -B tools/skips.py cargo nextest run --profile hostile --workspace --locked --no-fail-fast --no-tests pass -E 'test(/(^|::)hostile_/)'

# The doc tests: the examples in the crates' documentation (faraday-bip's vectors among them), and the
# `compile_fail` blocks that hold what the compiler refuses (faraday-crypto's `Compute` copied, sent or made from
# nothing; a flow's Forward, a menu page or a session pane built outside its owner). nextest runs no doc tests.
test-doc:
    cargo test --workspace --locked --doc --no-fail-fast

# The tests of the parsers of untrusted input as a 32-bit program: the Pi is 32-bit, and a usize that wraps there is a crash or a wrong bound. Needs gcc-multilib.
test-i686:
    python3 -I -B tools/skips.py cargo nextest run --locked --no-fail-fast --target i686-unknown-linux-gnu -p faraday-sb -p faraday-fat -p faraday-files -p faraday-disk -p faraday-codec -p faraday-psbt -p faraday-bip -p rqrr

# Advisories, licences, duplicates and sources, against deny.toml.
deny:
    cargo deny check

# Every dependency trusted, audited or exempted, against the committed imports, offline.
vet:
    cargo vet --locked
    # The keepass-rs cross-check program is a workspace of its own, vetted against the same store (docs/deps/keepass.md).
    cargo vet --locked --manifest-path tools/crosscheck/keepass-rs/Cargo.toml --store-path supply-chain
    # The two fuzz crates are workspaces of their own, vetted against the same store (docs/deps/libfuzzer-sys.md).
    cargo vet --locked --manifest-path fuzz/Cargo.toml --store-path supply-chain
    cargo vet --locked --manifest-path fuzz/faraday/Cargo.toml --store-path supply-chain

# The backup model for `seconds`: Back up, its flow, the vaults and the session driven through
# drawn orders of steps, each rule broken printed with its seed. BACKUP_MODEL_TRACE=<seed> prints
# one run, BACKUP_MODEL_FEWEST=1 the fewest steps that break each rule.
backup-model seconds="60" threads=num_cpus():
    BACKUP_MODEL_SECS={{seconds}} BACKUP_MODEL_THREADS={{threads}} cargo nextest run --locked -p faraday-backup-model --run-ignored only --no-capture -E 'test(=long)'

# The test kit's sticks (10 §6) under `out`, one folder each (`out/test/` is the test stick), on testnet unless
# `network` names another; an unknown name is refused.
testkit-sticks out="out/testkit" network="testnet":
    cargo run -q --locked -p faraday-testkit-sticks -- --network {{network}} {{out}}

# Every lint of `tools/`, each over the whole workspace, and the lints' own tests. One command per line.
lint:
    python3 -I -B tools/lint-layers.py
    # No layer above the domain holds a secret outside a faraday-keys or wiping type, and the dev reports'
    # writers read none of the app's state (docs/spec/01-layers.md §8); the heap text of rule 3 is held at a count
    # for each crate (tools/lint-secrets.json), which only falls.
    bash tools/lint-secrets.sh
    # No wording outside faraday-strings' en/, and its unused strings held at a count for each file.
    bash tools/lint-strings.sh
    # Costly work takes `&Compute`, and only the runtime mints one (the mints of two adapters held at a count,
    # tools/costs-lint.json); no secret type derives Clone, PartialEq or Debug (docs/COMPUTE.md §8).
    cargo run -q --locked -p costs-lint
    python3 -I -B tools/lint-test-headers.py
    # Each fuzz crate's README table lists exactly its targets, and each target's parser has a mutation sweep or is on
    # tools/fuzz-sweeps.missing, which only falls.
    python3 -I -B tools/lint-fuzz-parsers.py
    just lint-touch-targets
    # Every reveal of a secret has a leak flow or a named gap (docs/SECRET-LEAKS.md §4, on `main`).
    python3 -I -B tools/lint-leak-reveals.py --self-test
    python3 -I -B tools/lint-leak-reveals.py
    # The registry of what a change brings with it reads, and matches the tree (08 section 6).
    python3 -I -B tools/impact.py lint
    bash tools/lint-keys-tests.sh
    bash tools/lint-tokens.sh
    bash tools/lint-themes.sh
    bash tools/lint-tree.sh
    # The named costly operations, each run once under valgrind (F238); needs valgrind.
    python3 -I -B tools/op-cost.py
    # Each cross-check area's facts are stated, their paths resolve, and the README's table is what they say.
    python3 -I -B tools/crosscheck/facts.py check
    # The cross-check harness's own tests, when every outside tool is present (a machine without one says so and skips).
    python3 -I -B tools/crosscheck/judges.py harness
    # The guide lint's self-test, on its own fixture tree (no tree of next's read).
    python3 -I -B tools/lint-guide.py --self-test
    python3 -I -B docs/crypto/check.py --self-test
    # The user guide against the app: its bold names are en/ strings, its links resolve, its keys and the Starter's
    # pages are the code's, and its pages keep their lengths (docs/GUIDE-IN-APP.md).
    python3 -I -B tools/lint-guide.py
    # STANDARDS §0 against the tree and the crypto inventory: coverage, what stays out of the app, the holds, cautions
    # and ways past, each listed with its decision (tools/lint-standards.toml).
    python3 -I -B tools/lint-standards.py
    # build/builds.toml against the recipes, the board and panel directories and what a release publishes.
    python3 -I -B tools/lint-builds.py
    # Every STANDARDS row names a check (verified.py, after its self-test), every cryptographic function is an
    # action's (check.py), and the documents the crypto manifest makes are what it makes (gen.py): over next's tree.
    python3 -I -B docs/crypto/verified.py check
    python3 -I -B docs/crypto/check.py check
    python3 -I -B docs/crypto/gen.py check
    # The documents: kinds and headers, paths and recipes that resolve, the indexes as generated (08 section 4.6).
    python3 -I -B tools/lint-docs.py
    # No tracked file but LICENSE names the upstream project (F73).
    python3 -I -B tools/lint-upstream.py
    just lint-tests

# Renders one tour of one product at one size (07 §5.1; 09 §9): `just tour 480x640 spend`, or `just product=demo tour 480x640`; no TOUR runs the default tour. The pictures go to out/tours/<product>/<SIZE>/<tour>/. The size's dpi is the ratchet's (07 §5.2): 240x320, 480x640, 1024x600 and 1280x800.
product := "device"
tour size tour_name="":
    cargo run -q --locked -p faraday-snapshot -- --product {{product}} --size {{size}} --dpi {{ if size == "240x320" { "143" } else if size == "480x640" { "286" } else if size == "1024x600" { "170" } else if size == "1280x800" { "160" } else { error("the sizes are 240x320, 480x640, 1024x600 and 1280x800") } }} --out out/tours/{{product}}/{{size}} {{ if tour_name == "" { "" } else { "--tour " + tour_name } }}

# Every tour of every product at each of the four sizes, for a change to the kit's templates. A product whose model cannot be built over the fixtures yet is named and skipped.
tours:
    for p in device demo starter; do for s in 240x320 480x640 1024x600 1280x800; do just product=$p tour $s || echo "tours: $p at $s did not run"; done; done

# The touch-target walk (07 §5.2): every tour at the four sizes, no pictures, the counts under Material 3's floor held to tools/touch-targets.counts, which only falls.
lint-touch-targets:
    cargo run -q --locked -p faraday-snapshot -- --ratchet tools/touch-targets.counts

# Make the colour tables in kit/faraday-tokens/src/palette.rs from the vendored material-color-utilities (docs/THEMES.md §10); needs Node 22 or later.
themes:
    node tools/themes/gen.mjs

# The lints' own tests: each rule refused on a fixture tree.
lint-tests:
    python3 -I -B -m unittest discover -s tools/tests -p 'test_*.py'

# The mapping check (10 §4, MG4): every file of `main` at its tag has a row. Not in `lint` yet:
# it fails until the mapping is whole (the rows of the ported and rewritten crates are not written).
lint-migration:
    python3 -I -B tools/migration.py check

# The parity list (10 §5.3, MG8): each fix of `main` in a feature whose every row is built that no test's Regression line
# and no entry of docs/migration/parity.toml accounts for. A report until the cut-over: it fails while any is left.
lint-parity:
    python3 -I -B tools/migration.py parity

# The lints ported from `main` that fail on next's code or need what is not there yet: not in `lint` yet, each
# fails until the gaps it lists are fixed, and then moves into `lint`. One command per line. None is left.
lint-carried:

# Before a release, after the cross-check's fresh run (F197): the crypto has not changed since it ran.
lint-release:
    bash tools/lint-crosscheck.sh

# Every lint of `lint`, each to the end (tools/lint-all.py).
lint-all:
    python3 -I -B tools/lint-all.py

# Every lint of `lint-carried`, each to the end, side by side as `lint-all` runs `lint`'s (main's `lint-repo-all`): the
# list of what still fails in one run.
lint-carried-all:
    python3 -I -B tools/lint-all.py lint-carried

# Fetch the audit sets supply-chain/config.toml imports, write them to imports.lock and drop the exemptions
# they now cover (F71); online, run when chosen (tools/vet-refresh.py).
vet-refresh:
    python3 tools/vet-refresh.py

# The generators. Each rewrites files committed in the tree from their sources; run one when its source changes,
# then the check, whose tests hold what it wrote. None runs in the check.

# Regenerate the embedded BIP-39 wordlists from the BIP repository and the SLIP-39 list from the SLIPs repository
# (online), into core/faraday-bip/src/wordlists/ (tools/wordlists/README.md).
wordlists:
    python3 -I -B tools/wordlists/gen.py
    python3 -I -B tools/wordlists/gen-slip39.py
    cargo fmt --all

# Regenerate the embedded EFF diceware wordlists from the lists committed under tools/vectors/eff/ (offline), into
# core/faraday-bip/src/diceware/.
diceware:
    python3 -I -B tools/diceware/gen.py
    cargo fmt --all

# Re-bake the glyph outlines from the fonts in tools/fonts/ into kit/faraday-draw/assets/ and
# kit/faraday-draw/src/fonts_generated.rs (tools/fontbake/README.md). Offline but for the mono and CJK faces,
# which the baker downloads once into tools/fonts/ and checks against pinned digests.
fonts:
    cargo run -q --locked --release -p faraday-fontbake
    cargo fmt --all

# Rewrite the one PSBT per policy warning, the registered-wallet policy and transaction, the MuSig2 and taproot
# multisig spends and the signer check's PSBTs in tools/vectors/psbt/ (offline).
psbt-fixtures:
    cargo run -q --locked --release -p faraday-psbt --example warnings -- tools/vectors/psbt
    cargo run -q --locked --release -p faraday-psbt --example wallet -- tools/vectors/psbt
    cargo run -q --locked --release -p faraday-psbt --example musig -- tools/vectors/psbt
    cargo run -q --locked --release -p faraday-psbt --example tapmulti -- tools/vectors/psbt
    cargo run -q --locked --release -p faraday-psbt --example signer -- tools/vectors/psbt

# The fuzz targets of `fuzz/` (the shared crates) and `fuzz/faraday/` (the application's readers), one per untrusted-input parser (fuzz/README.md). A run needs cargo-fuzz and the dated nightly that fuzz/rust-toolchain.toml pins, both at user level. Each fuzz crate is its own workspace with its own committed Cargo.lock; cargo-fuzz has no --locked, so `fuzz` checks the lock with `cargo metadata --locked` first.
fuzz_seconds := "60"
fuzz_nightly := `sed -n 's/^channel *= *"\(.*\)"$/\1/p' fuzz/rust-toolchain.toml`

# The targets of both fuzz crates.
fuzz-list:
    cargo +{{fuzz_nightly}} fuzz list --fuzz-dir fuzz
    cargo +{{fuzz_nightly}} fuzz list --fuzz-dir fuzz/faraday

# Run one target of either fuzz crate for SECONDS (fuzz_seconds by default), with its dictionary (DIR/dict/TARGET.dict) when there is one.
fuzz TARGET seconds=fuzz_seconds:
    #!/usr/bin/env bash
    set -euo pipefail
    for dir in fuzz fuzz/faraday; do
        listing="$(cargo +{{fuzz_nightly}} fuzz list --fuzz-dir "$dir" 2>/dev/null)"
        if grep -qx '{{TARGET}}' <<<"$listing"; then
            cargo +{{fuzz_nightly}} metadata --locked --format-version 1 --manifest-path "$dir/Cargo.toml" >/dev/null
            dict=()
            [ -f "$dir/dict/{{TARGET}}.dict" ] && dict=("-dict=$dir/dict/{{TARGET}}.dict")
            exec cargo +{{fuzz_nightly}} fuzz run --fuzz-dir "$dir" '{{TARGET}}' -- -max_total_time={{seconds}} "${dict[@]}"
        fi
    done
    echo "just fuzz: no target named {{TARGET}} (just fuzz-list)" >&2
    exit 1

# The fuzz run before a release: every target of both crates for SECONDS each (600), as many at once as there are cores, each keeping its corpus between runs; any crash fails it. It writes out/fuzz-release.txt (tools/fuzz-release.sh).
fuzz-release seconds="600":
    just test-hostile
    tools/fuzz-release.sh {{seconds}}

# Each target's kept corpus and seeds, minimized, into out/fuzz-corpus/<target>/, on the machine that ran fuzz-release (tools/fuzz-corpus-export.sh).
fuzz-corpus-export:
    tools/fuzz-corpus-export.sh

# A fuzz run split into partitions (FARADAY_FUZZ_PARTITION=M/N) joined: each PART a folder with one part's fuzz-release.txt and fuzz-corpus/, OUT the one record and corpus.
fuzz-join out +parts:
    python3 -I -B tools/fuzz-join.py {{out}} {{parts}}
