#!/usr/bin/env bash
# The crypto has not changed since the last passing cross-check (F79,
# docs/CROSSCHECK.md §10.2): the hash of the crypto sources, the
# cross-check and the crypto crates' Cargo.lock entries must match
# `tools/crosscheck/stamp`, which `just crosscheck` writes when every
# answer agrees. Fails with "crypto changed since the last cross-check:
# run `just crosscheck`", and fails as well when the stamp's Bitcoin Core
# (its version and tarball SHA-256) is not the release
# `tools/reference/core/release.pin` pins.
#
# Run before a release, from the repository root; `just lint-release` does.
# Between releases the tip is not kept cross-checked (F197).
#
# It runs next's two release rules first: a crypto manifest that still names
# code on `main` in an `[action.on_main]` table is refused (MG10,
# docs/spec/10-migration.md §8), and so is a `todo!()` in any crate a root's
# resolved graph reaches (`tools/lint-stubs.py`, docs/spec/08-conventions.md
# §3.5). All three run to the end and every failure is reported; it exits 1
# if any failed.
set -uo pipefail
cd "$(dirname "$0")/.."
status=0
python3 -I -B docs/crypto/check.py release || status=1
python3 -I -B tools/lint-stubs.py || status=1
python3 -I -B tools/crosscheck/stamp.py check || status=1
exit "$status"
