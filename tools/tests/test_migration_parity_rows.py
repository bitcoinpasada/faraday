"""Tests of `tools/migration.py parity` on a feature of several rows: the feature is asked for its
fixes only once every row of it is built, and a drop row does not hold it back. Fixture
repositories as in test_migration.py."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_migration import HEAD, MAIN, Base, mg  # noqa: E402

FIXES = ("| hash | feature | what | rule |\n|---|---|---|---|\n"
         "| `abc123456` | [Lock](features/lock.md) | broke | rule |\n")


class EveryRow(Base):
    def setup_repo(self, second, third=""):
        r = self.repo(MAIN, {"app/f/Cargo.toml": "", "app/f/lib.rs": "fn a() {}\n",
                             "app/g/Cargo.toml": "", "app/g/lib.rs": second})
        r.put({mg.FIXES: FIXES})
        r.mapping(HEAD.format("a/x.rs", "port") + 'next = ["app/f/lib.rs"]\nfeature = ["lock"]\n'
                  + HEAD.format("a/y.rs", "port") + 'next = ["app/g/lib.rs"]\nfeature = ["lock"]\n'
                  + third)
        return r

    def test_a_feature_with_one_row_still_a_skeleton_is_not_asked(self):
        """Invariant: A feature is asked for its fixes only when every row of it holds no `todo!()`.
        Regression: One built row of a feature makes it count as built, and its fixes are asked of a skeleton, as the first version of parity did.
        Owner: tool"""
        r = self.setup_repo("fn b() { todo!() }\n")
        code, out = self.run_cmd(mg.parity, r)
        self.assertEqual(code, 0, out)
        self.assertIn("0 features without todo!()", out)

    def test_a_feature_with_every_row_built_is_asked(self):
        """Invariant: A feature whose every row is built has each fix that nothing accounts for listed.
        Regression: The every-row rule asks too little, and a built feature's fixes go unlisted.
        Owner: tool"""
        r = self.setup_repo("fn b() {}\n")
        code, out = self.run_cmd(mg.parity, r)
        self.assertEqual(code, 1)
        self.assertIn("abc123456", out)

    def test_a_drop_row_does_not_hold_a_feature_back(self):
        """Invariant: A drop row naming a feature neither builds it nor keeps it from being built.
        Regression: A feature with a dropped file is never asked for its fixes.
        Owner: tool"""
        drop = HEAD.format("b/z.txt", "drop") + 'why = "gone"\nfeature = ["lock"]\n'
        r = self.setup_repo("fn b() {}\n", drop)
        code, out = self.run_cmd(mg.parity, r)
        self.assertEqual(code, 1)
        self.assertIn("abc123456", out)


if __name__ == "__main__":
    unittest.main()
