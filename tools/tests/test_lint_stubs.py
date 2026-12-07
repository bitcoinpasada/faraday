"""Tests of tools/lint-stubs.py: a `todo!()` in a crate a root reaches is refused; one a release
never ships is not."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fixture import Crate, Workspace, load  # noqa: E402

ls = load("lint-stubs")


def dom(name, body="", **kw):
    return Crate(name, "domain", files={"src/lib.rs": body}, **kw)


def root(name, deps=(), build=()):
    return Crate(name, "root", deps=deps, build=build)


class Base(unittest.TestCase):
    def hits(self, crates):
        ws = Workspace(crates)
        self.addCleanup(ws.close)
        _, hits = ls.run(ws.meta, ws.root)
        return hits


class Stubs(Base):
    def test_a_stub_a_root_reaches_is_refused(self):
        """Invariant: A `todo!()` in any crate a root reaches over normal or build edges is refused.
        Regression: A feature ships with a stub body because the release check reads only the roots.
        Owner: tool"""
        stub = "pub fn f() { todo!() }\n"
        hits = self.hits([dom("a", stub), dom("b", "pub fn g() {}\n", deps=["a"]), root("r", deps=["b"])])
        self.assertEqual([(h[0].endswith("a/src/lib.rs"), h[2]) for h in hits], [(True, ["r"])])
        hits = self.hits([dom("a", stub), root("r", build=["a"])])
        self.assertEqual(len(hits), 1)

    def test_what_ships_in_nothing_is_let_through(self):
        """Invariant: A stub in a comment, a string, a `#[cfg(test)]` item or a crate no root reaches is not refused.
        Regression: The check refuses a test helper's stub or a word in a comment, and a release is held for nothing.
        Owner: tool"""
        body = (
            "// todo!() in a comment\n"
            'pub const S: &str = "todo!()";\n'
            "#[cfg(test)]\nmod tests { fn t() { todo!() } }\n"
        )
        self.assertEqual(self.hits([dom("a", body), root("r", deps=["a"])]), [])
        self.assertEqual(self.hits([dom("a", "pub fn f() { todo!() }\n"), root("r")]), [])


if __name__ == "__main__":
    unittest.main()
