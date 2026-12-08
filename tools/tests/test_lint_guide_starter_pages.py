#!/usr/bin/env python3
"""Tests of `tools/lint-guide.py`'s Starter pages (docs/GUIDE-IN-APP.md): the pages are the
variants of the Starter's `Page` and of the feature `Page`s it carries, and a page of `main`'s
Starter that is not on `next` yet passes only as a `starter-page:` line of the allow list.

    python3 -I -B -m unittest discover -s tools/tests -p test_lint_guide_starter_pages.py

Standard library only; each test builds its own fixture tree.
"""
import importlib.util
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("lint_guide", HERE.parents[1] / "tools" / "lint-guide.py")
lint = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lint)

STARTER = """pub enum Page {
    /// Home.
    Home,
    /// Make.
    Make(faraday_make_stick::Page),
    /// The guide.
    Guide,
}
"""

MAKE = """pub enum Page {
    /// Which stick.
    Disks,
}
"""


class StarterPagesTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.put("app/composites/faraday-starter/src/lib.rs", STARTER)
        self.put("app/features/faraday-make-stick/Cargo.toml", "")
        self.put("app/features/faraday-make-stick/src/lib.rs", MAKE)
        self.put("docs/guide/starter-home.md", "# Home\n\n**Starter page:** `Home`\n")

    def tearDown(self):
        self.tmp.cleanup()

    def put(self, rel, text):
        p = self.root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)

    def problems(self, make_line, allow=""):
        self.put("docs/guide/starter-make.md", f"# Make\n\n**Starter page:** {make_line}\n")
        self.put("tools/lint-guide.allow", allow)
        errors = []
        lint.check_starter_pages(str(self.root), errors)
        return errors

    def test_a_features_page_the_starter_carries_is_a_starter_page(self):
        """Invariant: a variant that carries a feature's `Page` counts, and so do that enum's pages.
        Regression: on next the Starter's pages live in the features it carries, so their guide
        pages read as naming no page.
        Owner: tools (tools/lint-guide.py)."""
        self.assertEqual(self.problems("`Make`, `Disks`"), [])
        self.assertEqual(len(self.problems("`Make`")), 1)

    def test_a_page_still_on_main_passes_only_as_an_allow_line_that_goes_stale(self):
        """Invariant: a page of main's Starter not on next passes as a `starter-page:` line, and
        that line fails once the page is a variant.
        Regression: the guide's pages of main's Starter fail on next, or an allow line outlives
        the page's port.
        Owner: tools (tools/lint-guide.py)."""
        self.assertEqual(len(self.problems("`Make`, `Disks`, `Writing`")), 1)
        allow = "starter-page:Writing  # main's\n"
        self.assertEqual(self.problems("`Make`, `Disks`, `Writing`", allow), [])
        e = self.problems("`Make`, `Disks`", allow + "starter-page:Disks  # main's\n")
        self.assertTrue(any("starter-page:Disks` is a page of the Starter now" in x for x in e), e)


if __name__ == "__main__":
    unittest.main()
