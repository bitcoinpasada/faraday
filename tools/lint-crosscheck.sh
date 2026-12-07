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
# Between releases the tip is not kept cross-checked (F197). It first
# refuses a crypto manifest that still names code on `main` in an
# `[action.on_main]` table (MG10, docs/spec/10-migration.md §8).
set -euo pipefail
cd "$(dirname "$0")/.."
python3 -I -B docs/crypto/check.py release
exec python3 -I -B tools/crosscheck/stamp.py check
