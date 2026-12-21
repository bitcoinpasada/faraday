"""Tests of `tools/skips.py`: a run lists what its tests skipped.

    python3 -I -B -m unittest discover -s tools/tests -p test_skips.py

Standard library only.
"""
import os
import subprocess
import sys
import unittest
from pathlib import Path

SKIPS = Path(__file__).resolve().parent.parent / "skips.py"
# What a test's `skip` does: a line appended to the file named.
SKIP = "import os; open(os.environ['FARADAY_SKIPS_FILE'], 'a').write('a_test: no tool\\n')"


def run(*argv):
    env = {k: v for k, v in os.environ.items() if k != "FARADAY_SKIPS_FILE"}
    return subprocess.run([sys.executable, "-I", "-B", str(SKIPS), *argv], capture_output=True, text=True, env=env)


class Skips(unittest.TestCase):
    def test_a_failed_run_still_lists_its_skips_and_fails(self):
        """Invariant: A run of tests lists what it skipped at its end, and ends as its command did.
        Regression: A failing command ends the run before the list, or the list's success hides the failure.
        Owner: tool"""
        out = run(sys.executable, "-c", SKIP + "; raise SystemExit(3)")
        self.assertEqual(out.returncode, 3)
        self.assertIn("1 skipped:\n  a_test: no tool", out.stdout)

    def test_a_run_inside_a_run_leaves_the_list_to_the_outer_one(self):
        """Invariant: A run inside another lists nothing of its own: the outer run lists every skip once.
        Regression: The whole check's inner recipes each keep their own list, and the check's runner shows none of a passing part's output.
        Owner: tool"""
        out = run(sys.executable, "-I", "-B", str(SKIPS), sys.executable, "-c", SKIP)
        self.assertEqual(out.stdout.count("a_test: no tool"), 1)


if __name__ == "__main__":
    unittest.main()
