# The check. Recipes for tests and the lints come with the code they check.
import 'build/build.just'

default: check clippy fmt deny vet test test-i686 lint

check:
    cargo check --workspace --all-targets --locked
    # Every fuzz target still builds against the code it feeds: the two fuzz crates are workspaces of their own, which nothing else compiles. On the workspace's toolchain, with no cargo-fuzz.
    cargo check --locked --bins --manifest-path fuzz/Cargo.toml
    cargo check --locked --bins --manifest-path fuzz/faraday/Cargo.toml

clippy:
    python3 -I -B tools/clippy.py --workspace --all-targets --locked -- -D warnings

fmt:
    cargo fmt --all --check

# Every test of the workspace, each run to its end (07 TS21). `just test count:2/3` runs the second of three nextest partitions.
test partition="":
    cargo nextest run --workspace --locked --no-fail-fast {{ if partition == "" { "" } else { "--partition " + partition } }}
    # The vendored QR reader is not a workspace member; its tests guard Faraday's patches against crafted frames.
    cargo nextest run --locked --no-fail-fast -p rqrr {{ if partition == "" { "" } else { "--partition " + partition } }}

# The tests of the parsers of untrusted input as a 32-bit program: the Pi is 32-bit, and a usize that wraps there is a crash or a wrong bound. Needs gcc-multilib.
test-i686:
    cargo nextest run --locked --no-fail-fast --target i686-unknown-linux-gnu -p faraday-sb -p faraday-fat -p faraday-files -p faraday-disk -p faraday-codec -p faraday-psbt -p faraday-bip -p rqrr

# Advisories, licences, duplicates and sources, against deny.toml.
deny:
    cargo deny check

# Every dependency trusted, audited or exempted, against the committed imports, offline.
vet:
    cargo vet --locked
    # The two fuzz crates are workspaces of their own, vetted against the same store (docs/deps/libfuzzer-sys.md).
    cargo vet --locked --manifest-path fuzz/Cargo.toml --store-path supply-chain
    cargo vet --locked --manifest-path fuzz/faraday/Cargo.toml --store-path supply-chain

# Every lint of `tools/`, each over the whole workspace, and the lints' own tests. One command per line.
lint:
    python3 -I -B tools/lint-layers.py
    python3 -I -B tools/lint-test-headers.py
    # Every reveal of a secret has a leak flow or a named gap (docs/SECRET-LEAKS.md §4, on `main`).
    python3 -I -B tools/lint-leak-reveals.py
    # The registry of what a change brings with it reads, and matches the tree (08 section 6).
    python3 -I -B tools/impact.py lint
    bash tools/lint-keys-tests.sh
    bash tools/lint-tokens.sh
    bash tools/lint-themes.sh
    bash tools/lint-tree.sh
    # Each fuzz crate's README table lists exactly its targets.
    python3 -I -B tools/lint-fuzz-parsers.py
    # The named costly operations, each run once under valgrind (F238); needs valgrind.
    python3 -I -B tools/op-cost.py
    # Each cross-check area's facts are stated, their paths resolve, and the README's table is what they say.
    python3 -I -B tools/crosscheck/facts.py check
    # The documents: kinds and headers, paths and recipes that resolve, the indexes as generated (08 section 4.6).
    python3 -I -B tools/lint-docs.py
    # No tracked file but LICENSE names the upstream project (F73).
    python3 -I -B tools/lint-upstream.py
    just lint-tests

# Make the colour tables in kit/faraday-tokens/src/palette.rs from the vendored material-color-utilities (docs/THEMES.md §10); needs Node 22 or later.
themes:
    node tools/themes/gen.mjs

# Write the PSBT fixtures of tools/vectors/psbt/ from faraday-psbt's examples (tools/vectors/psbt/README.md);
# the tests check them byte for byte.
psbt-fixtures:
    cargo run -p faraday-psbt --release --example warnings -- tools/vectors/psbt
    cargo run -p faraday-psbt --release --example wallet -- tools/vectors/psbt
    cargo run -p faraday-psbt --release --example musig -- tools/vectors/psbt
    cargo run -p faraday-psbt --release --example tapmulti -- tools/vectors/psbt
    cargo run -p faraday-psbt --release --locked --example signer -- tools/vectors/psbt

# The lints' own tests: each rule refused on a fixture tree.
lint-tests:
    python3 -I -B -m unittest discover -s tools/tests -p 'test_*.py'

# The mapping check (10 §4, MG4): every file of `main` at its tag has a row. Not in `lint` yet:
# it fails until the mapping is whole (the rows of the ported and rewritten crates are not written).
lint-migration:
    python3 -I -B tools/migration.py check

# The lints ported from `main` that fail on next's code or need what is not there yet: not in `lint` yet, each
# fails until the gaps it lists are fixed, and then moves into `lint`. One command per line.
lint-carried:
    bash tools/lint-secrets.sh
    python3 -I -B tools/lint-standards.py
    bash tools/lint-strings.sh
    python3 -I -B tools/lint-guide.py
    cargo run -q --locked -p costs-lint
    python3 -I -B tools/lint-builds.py
    python3 -I -B tools/crosscheck/judges.py harness

# Before a release, after the cross-check's fresh run (F197): the crypto has not changed since it ran.
lint-release:
    bash tools/lint-crosscheck.sh

# Every lint of `lint`, each to the end (tools/lint-all.py); `lint-all.py lint-carried` runs the carried ones.
lint-all:
    python3 -I -B tools/lint-all.py

# Fetch the audit sets supply-chain/config.toml imports, write them to imports.lock and drop the exemptions
# they now cover (F71); online, run when chosen (tools/vet-refresh.py).
vet-refresh:
    python3 tools/vet-refresh.py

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
    tools/fuzz-release.sh {{seconds}}

# Each target's kept corpus and seeds, minimized, into out/fuzz-corpus/<target>/, on the machine that ran fuzz-release (tools/fuzz-corpus-export.sh).
fuzz-corpus-export:
    tools/fuzz-corpus-export.sh

# A fuzz run split into partitions (FARADAY_FUZZ_PARTITION=M/N) joined: each PART a folder with one part's fuzz-release.txt and fuzz-corpus/, OUT the one record and corpus.
fuzz-join out +parts:
    python3 -I -B tools/fuzz-join.py {{out}} {{parts}}
