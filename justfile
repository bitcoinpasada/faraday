# The check. Recipes for tests and the lints come with the code they check.
import 'build/build.just'

default: check clippy fmt deny vet test test-i686 lint

check:
    cargo check --workspace --all-targets --locked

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

# Every lint of `tools/`, each over the whole workspace, and the lints' own tests. One command per line.
lint:
    python3 -I -B tools/lint-layers.py
    python3 -I -B tools/lint-test-headers.py
    just lint-touch-targets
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

# The lints ported from `main` that fail on next's code or need what is not there yet: not in `lint` yet, each
# fails until the gaps it lists are fixed, and then moves into `lint`. One command per line.
lint-carried:
    bash tools/lint-secrets.sh
    python3 -I -B tools/lint-standards.py
    bash tools/lint-strings.sh
    python3 -I -B tools/lint-guide.py
    python3 -I -B tools/lint-docs.py
    cargo run -q --locked -p costs-lint
    python3 -I -B tools/lint-upstream.py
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
