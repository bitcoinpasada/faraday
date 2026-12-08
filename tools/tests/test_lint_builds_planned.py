#!/usr/bin/env python3
"""Tests of `tools/lint-builds.py` on planned images: a board or panel directory a planned image
names is its plan's, not an orphan, and a planned image may name the boards it will start, while a
built image's rules stay as they were.

    python3 -I -B -m unittest discover -s tools/tests -p test_lint_builds_planned.py

Standard library only; each test builds its own fixture tree, and `just --summary` is answered
by the test.
"""
import contextlib
import importlib.util
import io
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("lint_builds", HERE.parents[1] / "tools" / "lint-builds.py")
lint = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lint)

HARDWARE = """
[[hardware]]
id = "pi"
label = "A Raspberry Pi"
fits = "Pi 3"
tested = false
"""

PLANNED = """
[[build]]
id = "pi3-any"
label = "Raspberry Pi"
group = "image"
status = "planned"
spec = "docs/IMAGES.md"
board = "pi3"
panel = "any"
recipe = "faraday-pi-image"
hardware = "pi"
outputs = ["out/pi/faraday-pi3-any.img"]
release = ["faraday-pi-{version}.img.xz"]
starts = ["Pi 3B"]
"""


class PlannedImageTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        for d in ("build/image/boards/pi3", "build/image/panels/any", "docs"):
            (self.root / d).mkdir(parents=True)
        (self.root / "docs" / "IMAGES.md").write_text("")

    def tearDown(self):
        self.tmp.cleanup()

    def run_lint(self, builds, recipes=""):
        (self.root / "build" / "builds.toml").write_text(HARDWARE + builds)
        summary = subprocess.CompletedProcess([], 0, stdout=recipes, stderr="")
        err = io.StringIO()
        with mock.patch.object(lint, "ROOT", self.root), \
                mock.patch.object(lint, "FILE", self.root / "build" / "builds.toml"), \
                mock.patch.object(lint.subprocess, "run", return_value=summary), \
                contextlib.redirect_stderr(err):
            code = lint.main()
        return code, err.getvalue()

    def test_a_planned_image_owns_its_board_and_panel_and_may_name_what_it_starts(self):
        """Invariant: the board and panel a planned image names are no orphans, and its `starts`
        is allowed.
        Regression: an image whose recipe is not ported yet cannot be marked planned without the
        lint calling its directories orphans and its `starts` misplaced.
        Owner: tools (tools/lint-builds.py)."""
        code, err = self.run_lint(PLANNED)
        self.assertEqual((code, err), (0, ""))

    def test_a_planned_image_naming_a_missing_directory_fails(self):
        """Invariant: a planned image's board or panel is a directory that exists.
        Regression: a typo in a planned image's board passes because only built entries are read.
        Owner: tools (tools/lint-builds.py)."""
        code, err = self.run_lint(PLANNED.replace('board = "pi3"', 'board = "pi9"'))
        self.assertEqual(code, 1)
        self.assertIn("board 'pi9' is not a directory under build/image/boards", err)
        self.assertIn("build/image/boards/pi3: no entry", err)

    def test_starts_on_an_app_still_fails(self):
        """Invariant: `starts` is for an image a release publishes, built or planned, and nothing else.
        Regression: allowing it on planned images lets it onto any entry.
        Owner: tools (tools/lint-builds.py)."""
        app = """
[[build]]
id = "demo"
label = "Demo"
group = "app"
status = "planned"
spec = "docs/IMAGES.md"
starts = ["a PC"]
"""
        code, err = self.run_lint(PLANNED + app)
        self.assertEqual(code, 1)
        self.assertIn("demo: starts is for an image a release publishes", err)


if __name__ == "__main__":
    unittest.main()
