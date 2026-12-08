#!/usr/bin/env python3
"""Tests of `tools/lint-all.py --recipes`, which the justfile's default runs: every part runs to its end
though an earlier one fails, the parts run one after another in the order given and never side by side,
and the exit code is 1 exactly when one failed (07 TS21).

    python3 -I -B -m unittest discover -s tools/tests -p test_lint_all_recipes.py

Standard library only; the parts are stand-ins, nothing runs just or cargo.
"""
import contextlib
import importlib.util
import io
import sys
import threading
import time
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("lint_all", HERE.parent / "lint-all.py")
lint_all = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lint_all)


class RecipesTests(unittest.TestCase):
    def test_each_part_is_its_recipe_run_by_just(self):
        self.assertEqual(lint_all.parts(["check", "lint-all"]), ["just check", "just lint-all"])

    def test_every_part_runs_in_order_though_an_earlier_one_fails(self):
        cmds = lint_all.parts(["check", "clippy", "test", "lint-all"])
        seen, active, worst = [], [0], [0]
        lock = threading.Lock()

        def runner(c):
            with lock:
                active[0] += 1
                worst[0] = max(worst[0], active[0])
                seen.append(c)
            time.sleep(0.02)
            with lock:
                active[0] -= 1
            return c, 1 if c == "just check" else 0, [f"output of {c}"]

        results = lint_all.run_all(cmds, runner, 1)
        self.assertEqual(seen, cmds)
        self.assertEqual(worst[0], 1)
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.assertEqual(lint_all.report(cmds, results), 1)
        self.assertIn("--- FAIL: just check", out.getvalue())
        self.assertIn("1 failed", out.getvalue())

    def test_no_recipe_named_is_refused(self):
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            self.assertEqual(lint_all.main(["--recipes"]), 2)

    def test_the_default_runs_every_part_of_the_check(self):
        text = (HERE.parent.parent / "justfile").read_text()
        line = next(l for l in text.splitlines() if "tools/lint-all.py --recipes" in l and not l.lstrip().startswith("#"))
        named = line.split("--recipes", 1)[1].split()
        for part in ["check", "clippy", "fmt", "deny", "vet", "test", "test-doc", "test-i686", "lint-all"]:
            self.assertIn(part, named)


if __name__ == "__main__":
    unittest.main()
