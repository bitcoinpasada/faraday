"""Tests of the sweep rule of `tools/lint-fuzz-parsers.py`: every fuzz target's parser has a mutation
sweep or is on the list that only falls, on fixture trees.

    python3 -I -B -m unittest discover -s tools/tests -p test_lint_fuzz_sweeps.py

Standard library only.
"""
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fixture import load  # noqa: E402

lint = load("lint-fuzz-parsers")

CRATE = '[package]\nname = "f"\n\n[[bin]]\nname = "decode"\npath = "fuzz_targets/decode.rs"\n'
NONE = '[package]\nname = "f"\n'


def test_file(name="hostile_decode", target="decode"):
    return f'#[test]\nfn {name}() {{\n    faraday_test_support::sweep("{target}", &[b"x"], |b| drop(b.len()));\n}}\n'


class Sweeps(unittest.TestCase):
    def fails(self, sweep=None, listed=()):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for rel, text in (("fuzz/Cargo.toml", CRATE), ("fuzz/faraday/Cargo.toml", NONE),
                              ("tools/fuzz-sweeps.missing", "".join(f"{n}\n" for n in listed)),
                              ("core/a/tests/it/main.rs", sweep or "")):
                (root / rel).parent.mkdir(parents=True, exist_ok=True)
                (root / rel).write_text(text)
            saved, lint.ROOT = lint.ROOT, root
            try:
                return lint.sweep_failures()
            finally:
                lint.ROOT = saved

    def test_a_target_has_its_sweep_or_is_listed(self):
        """Invariant: A fuzz target whose parser has no sweep fails unless it is listed, and a listed target that has one fails.
        Regression: A parser is added with its fuzz target and no sweep, or the list keeps a name after its sweep is written.
        Owner: tool"""
        self.assertIn("has no sweep", "".join(self.fails()))
        self.assertEqual(self.fails(listed=["decode"]), [])
        self.assertEqual(self.fails(sweep=test_file()), [])
        self.assertIn("taken off the list", "".join(self.fails(sweep=test_file(), listed=["decode"])))

    def test_a_name_that_is_no_target_fails(self):
        """Invariant: A sweep and a listed line each name a fuzz target.
        Regression: A sweep's name is mistyped, so it holds no parser and the list still excuses the real one.
        Owner: tool"""
        self.assertIn("names no fuzz target", "".join(self.fails(sweep=test_file(target="decod"), listed=["decode"])))
        self.assertIn("is no fuzz target", "".join(self.fails(sweep=test_file(), listed=["gone"])))

    def test_a_sweep_is_in_a_test_named_hostile(self):
        """Invariant: A test that sweeps a parser has a name that starts `hostile_`.
        Regression: A sweep in a test of another name is left out of the full run before a release.
        Owner: tool"""
        self.assertIn("does not start `hostile_`", "".join(self.fails(sweep=test_file(name="decode_survives"))))


if __name__ == "__main__":
    unittest.main()
