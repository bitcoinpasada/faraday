#!/usr/bin/env python3
"""Tests of `tools/lint-builds.py` on untried images: an image whose recipe is here but nobody has
built keeps its download tile and the boards it will start, as a planned one does, while a
tested tile still needs a built image.

    python3 -I -B -m unittest discover -s tools/tests -p test_lint_builds_untried.py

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

UNTRIED = """
[[build]]
id = "pi3-any"
label = "Raspberry Pi"
group = "image"
status = "untried"
board = "pi3"
panel = "any"
recipe = "faraday-pi-image"
hardware = "pi"
outputs = ["out/pi/faraday-pi3-any.img"]
release = ["faraday-pi-{version}.img.xz"]
starts = ["Pi 3B"]
"""


class UntriedImageTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        for d in ("build/image/boards/pi3", "build/image/panels/any", "docs"):
            (self.root / d).mkdir(parents=True)

    def tearDown(self):
        self.tmp.cleanup()

    def run_lint(self, hardware, builds, recipes="faraday-pi-image"):
        (self.root / "build" / "builds.toml").write_text(hardware + builds)
        summary = subprocess.CompletedProcess([], 0, stdout=recipes, stderr="")
        err = io.StringIO()
        with mock.patch.object(lint, "ROOT", self.root), \
                mock.patch.object(lint, "FILE", self.root / "build" / "builds.toml"), \
                mock.patch.object(lint.subprocess, "run", return_value=summary), \
                contextlib.redirect_stderr(err):
            code = lint.main()
        return code, err.getvalue()

    def test_an_untried_image_keeps_its_tile_and_what_it_starts(self):
        """Invariant: an untried image may be offered under its hardware and name the boards it
        starts, so its tile stays on the download page, reading Coming soon.
        Regression: an image moved from planned to untried once its recipe lands loses its tile,
        and the lint fails that tile for having no image.
        Owner: tools (tools/lint-builds.py)."""
        code, err = self.run_lint(HARDWARE, UNTRIED)
        self.assertEqual((code, err), (0, ""))

    def test_a_tested_tile_with_only_an_untried_image_fails(self):
        """Invariant: a tile is tested only where an image of it is built.
        Regression: letting untried images onto tiles lets a tile read Tested with nothing built.
        Owner: tools (tools/lint-builds.py)."""
        code, err = self.run_lint(HARDWARE.replace("tested = false", "tested = true"), UNTRIED)
        self.assertEqual(code, 1)
        self.assertIn("hardware pi: tested, but no image of it is built", err)


if __name__ == "__main__":
    unittest.main()
