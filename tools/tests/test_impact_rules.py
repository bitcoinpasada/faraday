"""Tests of the rules of tools/impact.toml that carry the security and design pairs: a change that
brings its trigger without its pair is unmet, and with the pair is met."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fixture import load  # noqa: E402

im = load("impact")
REG = im.load_registry()


def verdict(rule, *changes):
    """The state of one rule over the changes: unmet, met or None (not triggered)."""
    res, _ = im.evaluate(REG, list(changes), [])
    return next((s for s, r, _ in res if r["id"] == rule), None)


def ch(status, path, *lines):
    return im.Change(status, path, tuple(lines))


class Pairs(unittest.TestCase):
    def pair(self, rule, trigger, partners):
        self.assertEqual(verdict(rule, trigger), "unmet", f"{rule}: a change without its pair is not refused")
        self.assertEqual(verdict(rule, trigger, *[ch("M", p, "+x") for p in partners]), "met", rule)

    def test_security_scope(self):
        """Invariant: A line of SECURITY-MODEL's scope changed without CLAUDE.md is refused.
        Regression: The two statements of the security scope drift apart.
        Owner: tool"""
        self.pair("repo.security-scope", ch("M", "docs/SECURITY-MODEL.md", "+- a limit"), ["CLAUDE.md"])

    def test_kernel_patches(self):
        """Invariant: A kernel patch added without its entry in KERNEL-PATCHES.md is refused.
        Regression: A patch of Faraday's own ships with no stated reason or exit.
        Owner: tool"""
        self.pair("repo.kernel-patches", ch("A", "build/image/boards/pi3/linux-patches/0009-x.patch"), ["docs/KERNEL-PATCHES.md"])

    def test_forms_registry(self):
        """Invariant: A change to the key forms registry without KEY-FORMS.md is refused.
        Regression: A key form is added in code and the document that lists them goes stale.
        Owner: tool"""
        self.pair("keys.forms-registry", ch("M", "core/faraday-forms/src/lib.rs", "+x"), ["docs/KEY-FORMS.md"])

    def test_developing(self):
        """Invariant: A changed recipe without DEVELOPING.md is refused.
        Regression: A recipe or prerequisite changes and the build guide shows the old one.
        Owner: tool"""
        self.pair("repo.developing", ch("M", "justfile", "+check:"), ["docs/DEVELOPING.md"])

    def test_readme_index(self):
        """Invariant: A document added without its line in docs/README.md is refused.
        Regression: A document exists that the index does not name.
        Owner: tool"""
        self.pair("docs.readme-index", ch("A", "docs/NEW.md", "+**Kind:** Spec"), ["docs/README.md"])

    def test_design_rules(self):
        """Invariant: A new component, page, step flow or menu page template change is refused without its document.
        Regression: The design documents stop listing what the kit and the apps hold.
        Owner: tool"""
        self.pair("design.new-component", ch("A", "kit/faraday-atoms/src/new.rs"), ["docs/DESIGN.md"])
        self.assertIsNone(verdict("design.new-component", ch("A", "kit/faraday-atoms/src/lib.rs")))
        self.pair("design.new-screen", ch("M", "app/features/faraday-x/src/update.rs", "+impl Feature for Feat {"), ["docs/DESIGN.md"])
        self.pair("design.flow-row", ch("M", "app/features/faraday-x/src/update.rs", "+impl StepFlow for Flow {"), ["docs/FLOW-CONTAINER.md"])
        self.pair("design.menu-page", ch("M", "kit/faraday-templates/src/menu_page.rs", "+x"), ["docs/MENU-PAGE.md"])

    def test_new_reveal(self):
        """Invariant: A new Reveal variant is refused without a leak flow or a GAPS line, KEYS.md and AUDIT.md.
        Regression: A secret starts to leave the store with no leak flow and no named gap.
        Owner: tool"""
        t = ch("M", "core/faraday-keys/src/session.rs", "+    Fresh,")
        self.assertEqual(verdict("keys.new-reveal", t), "unmet")
        docs = [ch("M", "docs/KEYS.md", "+x"), ch("M", "docs/AUDIT.md", "+x")]
        self.assertEqual(verdict("keys.new-reveal", t, *docs), "unmet")
        for flow in ("tools/faraday-leaks/tests/leaks/reveals.rs", "tools/lint-leak-reveals.py"):
            self.assertEqual(verdict("keys.new-reveal", t, *docs, ch("M", flow, "+x")), "met", flow)

    def test_ratchets_raised(self):
        """Invariant: A raised count or K8/K9 ceiling is refused unless a decision names it.
        Regression: A ratchet is raised in a commit that records no decision.
        Owner: tool"""
        rule = "structure.ratchet-raised"
        cases = [
            ("tools/lint-tokens.counts", ["-app/a.rs 1", "+app/a.rs 2"], "app/a.rs"),
            ("tools/lint-crypto.counts", ["-not_crypto 6", "+not_crypto 7"], "not_crypto"),
            ("tools/lint-layers-k8.json", ['-{"a": 4, "b": 24}', '+{"a": 5, "b": 24}'], "a"),
            ("tools/lint-layers-k9.json", ['-  "b": {"faraday-create": 1}', '+  "b": {"faraday-create": 2}'], "faraday-create"),
        ]
        for path, lines, name in cases:
            t = ch("M", path, *lines)
            self.assertEqual(verdict(rule, t), "unmet", path)
            self.assertEqual(verdict(rule, t, ch("A", "docs/decisions/F999.md", f"+{name} raised")), "met", path)
        fall = ch("M", "tools/lint-layers-k9.json", '-  "b": {"faraday-create": 2}', '+  "b": {"faraday-create": 1}')
        self.assertIsNone(verdict(rule, fall))


if __name__ == "__main__":
    unittest.main()
