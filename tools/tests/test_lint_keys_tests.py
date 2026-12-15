"""Tests of tools/lint-keys-tests.sh: the lint runs over canned `cargo tree` output from a stub
`cargo` first on PATH, so a fixture graph where a shipped binary turns on a test feature is
refused and the clean graph passes, without cargo or a build."""

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

LINT = Path(__file__).resolve().parent.parent / "lint-keys-tests.sh"

# The stub answers `cargo pkgid` for every package, and `cargo tree -i PKG` with PKG alone (a tree
# that holds the package and no feature), or nothing for the packages a shipped binary must not
# reach; the package named in STUB_FEATURE_PKG answers with STUB_FEATURE turned on by
# faraday-demo, as `cargo tree -e features,normal -i` prints it.
STUB = r'''#!/usr/bin/env python3
import os, sys
args = sys.argv[1:]
if args[:1] == ["pkgid"]:
    sys.exit(0)
if args[:1] != ["tree"]:
    sys.exit("stub cargo: " + " ".join(args))
pkg = args[args.index("-i") + 1] if "-i" in args else args[args.index("-p") + 1]
if pkg in ("faraday-samples", "faraday-handwriting"):
    sys.exit(0)
print(f"{pkg} v0.0.0")
if pkg == os.environ.get("STUB_FEATURE_PKG"):
    print(f'├── {pkg} feature "{os.environ["STUB_FEATURE"]}"')
    print("│   └── faraday-demo v0.0.0")
'''


class Lint(unittest.TestCase):
    def run_lint(self, **env):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        cargo = Path(d.name) / "cargo"
        cargo.write_text(STUB)
        cargo.chmod(0o755)
        full = {**os.environ, **env, "PATH": f"{d.name}{os.pathsep}{os.environ['PATH']}"}
        return subprocess.run(["bash", str(LINT)], env=full, capture_output=True, text=True)

    def test_a_shipped_binary_with_present_s_test_support_is_refused(self):
        """Invariant: A shipped binary whose normal graph turns on faraday-present's test-support feature fails lint-keys-tests, and the graph without it passes.
        Regression: The container's test-only Continue reaches a shipped app through a normal dependency and no lint sees it.
        Owner: tool"""
        bad = self.run_lint(STUB_FEATURE_PKG="faraday-present", STUB_FEATURE="test-support")
        self.assertNotEqual(bad.returncode, 0, bad.stdout + bad.stderr)
        self.assertIn("enables faraday-present's test-support feature", bad.stdout)
        clean = self.run_lint()
        self.assertEqual(clean.returncode, 0, clean.stdout + clean.stderr)
        self.assertIn("lint-keys-tests: ok", clean.stdout)

    def test_a_shipped_binary_with_the_unpainted_switch_is_refused(self):
        """Invariant: A shipped binary whose normal graph turns on the test-support feature of faraday-draw or of faraday-runtime fails lint-keys-tests.
        Regression: The switch that leaves a test's frames unpainted reaches a shipped app, whose screen could then show nothing.
        Owner: tool"""
        for pkg in ("faraday-draw", "faraday-runtime"):
            bad = self.run_lint(STUB_FEATURE_PKG=pkg, STUB_FEATURE="test-support")
            self.assertNotEqual(bad.returncode, 0, bad.stdout + bad.stderr)
            self.assertIn(f"enables {pkg}'s test-support feature", bad.stdout)


if __name__ == "__main__":
    unittest.main()
