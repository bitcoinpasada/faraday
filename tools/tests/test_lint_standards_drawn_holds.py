#!/usr/bin/env python3
"""Tests of `tools/lint-standards.py`'s reading of the holds the app draws (docs/STANDARDS.md
§0, F136): on `next` no one function lists the app's holds, so the lint finds each
`Block::Hold(HoldModel { … })` and the press its `offered` names, and the presses its helpers
are called with.

    python3 -I -B -m unittest discover -s tools/tests -p test_lint_standards_drawn_holds.py

Standard library only; each test builds its own fixture tree.
"""
import importlib.util
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("lint_standards", HERE.parents[1] / "tools" / "lint-standards.py")
lint = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lint)

HOLD = """
fn page() {
    blocks.push(Block::Hold(HoldModel {
        label: Shown::plain(EN.hold),
        id: HOLD,
        offered: offer::<Press, Page>(state, &Msg::Press(Press::DeleteHold), Press::DeleteHold, view),
    }));
}
"""

HELPER = """
fn hold<'s>(press: Press) -> Block<'s, Press> {
    Block::Hold(HoldModel {
        label: Shown::plain(EN.hold),
        id: HOLD,
        offered: offer::<Press, Page>(state, &Msg::Press(press.clone()), press, view),
    })
}
fn page() {
    blocks.push(hold(Press::Sign));
    blocks.push(state.hold(Press::NotAHold));
}
"""


class DrawnHoldsTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        (self.root / "docs" / "decisions").mkdir(parents=True)
        (self.root / "docs" / "decisions" / "F1.md").write_text("")

    def tearDown(self):
        self.tmp.cleanup()

    def put(self, rel, text):
        p = self.root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)

    def problems(self, holds, helpers=()):
        src = {"where": "app", "blocks": "app", "helpers": list(helpers)}
        return lint.check_holds(self.root, {"hold_source": [src], "hold": holds})

    def test_a_drawn_hold_must_be_listed_and_a_listed_one_must_be_drawn(self):
        """Invariant: every hold block the app draws, by its crate and press, is a [[hold]], and a
        [[hold]] the app no longer draws fails.
        Regression: the app's holds are read from main's `is_hold`, which next does not have, so
        a new hold on next goes unlisted.
        Owner: tools (tools/lint-standards.py)."""
        self.put("app/features/faraday-x/src/present.rs", HOLD)
        listed = [{"where": "app", "hold": "faraday-x Press::DeleteHold", "decision": "F1", "case": "c"}]
        self.assertEqual(self.problems(listed), [])
        e = self.problems([])
        self.assertTrue(any("faraday-x Press::DeleteHold is a hold" in x for x in e), e)
        e = self.problems(listed + [{"where": "app", "hold": "faraday-x Press::Gone", "decision": "F1",
                                     "case": "c"}])
        self.assertTrue(any("Press::Gone is no longer" in x for x in e), e)

    def test_a_hold_whose_press_is_passed_in_is_read_from_its_helpers_calls(self):
        """Invariant: a hold block that names no press is made by a listed helper, and each call
        of that helper gives a hold; a method of the same name is no call of it.
        Regression: a helper's holds go unread, or a hold block with no press passes unseen.
        Owner: tools (tools/lint-standards.py)."""
        self.put("app/features/faraday-y/src/present.rs", HELPER)
        e = self.problems([])
        self.assertTrue(any("names no press" in x for x in e), e)
        helpers = [{"file": "app/features/faraday-y/src/present.rs", "name": "hold"}]
        listed = [{"where": "app", "hold": "faraday-y Press::Sign", "decision": "F1", "case": "c"}]
        self.assertEqual(self.problems(listed, helpers), [])

    def test_test_files_are_not_read(self):
        """Invariant: a hold block in a test file is no hold of the app.
        Regression: a fixture's hold in tests.rs must be listed as if the app drew it.
        Owner: tools (tools/lint-standards.py)."""
        self.put("app/features/faraday-z/src/tests.rs", HOLD)
        self.put("app/features/faraday-z/src/screen_tests.rs", HOLD)
        self.assertEqual(self.problems([]), [])


if __name__ == "__main__":
    unittest.main()
