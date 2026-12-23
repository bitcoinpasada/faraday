#!/usr/bin/env python3
"""Tests of `tools/lint-fuzz-parsers.py` on a fuzz folder with no crate: a folder that holds only its
corpus is a failure that names it, and a folder with a crate is held to its README's table as before.

    python3 -I -B -m unittest discover -s tools/tests -p test_lint_fuzz_parsers_crate.py

Standard library only; each test builds its own fixture tree.
"""
import contextlib
import importlib.util
import io
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("lint_fuzz_parsers", HERE.parent / "lint-fuzz-parsers.py")
lint = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lint)

CRATE = '[package]\nname = "f"\n\n[[bin]]\nname = "decode"\npath = "fuzz_targets/decode.rs"\n'
README = "# Fuzz\n\n## The targets\n\n| Target | Feeds |\n|---|---|\n| `decode` | the decoder |\n"
SWEEP = '#[test]\nfn hostile_decode() {\n    sweep("decode", &[b"x"], |b| drop(b.len()));\n}\n'


class NoCrateTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.saved = lint.ROOT
        lint.ROOT = self.root

    def tearDown(self):
        lint.ROOT = self.saved
        self.tmp.cleanup()

    def put(self, rel, text):
        p = self.root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text, encoding="utf-8")

    def run_main(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
            code = lint.main()
        return code, out.getvalue()

    def test_a_folder_with_only_its_corpus_fails_and_is_named(self):
        self.put("fuzz/corpus/decode/a", "x")
        self.put("fuzz/faraday/Cargo.toml", CRATE)
        self.put("fuzz/faraday/README.md", README)
        code, out = self.run_main()
        self.assertEqual(code, 1)
        self.assertIn("fuzz: no Cargo.toml", out)
        self.assertNotIn("fuzz/faraday:", out)

    def test_both_crates_whose_tables_match_pass(self):
        for d in ("fuzz", "fuzz/faraday"):
            self.put(f"{d}/Cargo.toml", CRATE)
            self.put(f"{d}/README.md", README)
        self.put("core/a/tests/it/main.rs", SWEEP)
        self.assertEqual(self.run_main()[0], 0)

    def test_a_crate_whose_table_lacks_a_target_still_fails(self):
        for d in ("fuzz", "fuzz/faraday"):
            self.put(f"{d}/Cargo.toml", CRATE)
            self.put(f"{d}/README.md", README.replace("| `decode` | the decoder |\n", ""))
        code, out = self.run_main()
        self.assertEqual(code, 1)
        self.assertIn("target `decode` is not in the table", out)


if __name__ == "__main__":
    unittest.main()
