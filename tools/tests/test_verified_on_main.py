#!/usr/bin/env python3
"""Tests of `docs/crypto/verified.py` on a row whose code is on `main` (docs/spec/10-migration.md §8):
the tests of its actions' `[action.on_main]` tables are its check, and a row with neither a check on
`next` nor a test on `main` still fails.

    python3 -I -B -m unittest discover -s tools/tests -p test_verified_on_main.py

Standard library only; each test builds its own fixture tree.
"""
import importlib.util
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("verified", HERE.parents[1] / "docs" / "crypto" / "verified.py")
verified = importlib.util.module_from_spec(spec)
spec.loader.exec_module(verified)


def manifest(on_main):
    action = {"id": "a1", "row": "r1", "checked": {"tests": []}}
    if on_main is not None:
        action["on_main"] = on_main
    return {"row": [{"id": "r1"}], "action": [action]}


class OnMainTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        (self.root / "tools" / "crosscheck").mkdir(parents=True)

    def tearDown(self):
        self.tmp.cleanup()

    def row_problems(self, data):
        return [p for p in verified.problems(self.root, data, []) if p.startswith("row r1")]

    def test_a_row_whose_code_is_on_main_is_checked_by_its_tests_there(self):
        """Invariant: a row whose every action is still on `main` passes on the tests its
        `on_main` tables name, which MG10 holds at the tag.
        Regression: verified.py reads only `checked.tests` and fails every unported row, so it
        cannot sit in `just lint` while code waits to be ported.
        Owner: tools (docs/crypto/verified.py)."""
        data = manifest({"functions": ["faraday/x/src/a.rs::f"], "tests": ["faraday/x/tests/a.rs::t"]})
        self.assertEqual(self.row_problems(data), [])

    def test_a_row_with_no_check_on_next_or_on_main_still_fails(self):
        """Invariant: a row that names no check anywhere is a failure.
        Regression: the `on_main` reading lets a row through on an empty or absent table.
        Owner: tools (docs/crypto/verified.py)."""
        self.assertEqual(len(self.row_problems(manifest({"functions": ["faraday/x/src/a.rs::f"]}))), 1)
        self.assertEqual(len(self.row_problems(manifest(None))), 1)


if __name__ == "__main__":
    unittest.main()
