#!/usr/bin/env python3
"""Every reason a secret leaves the store has a leak flow (docs/SECRET-LEAKS.md §4).

`faraday_keys::Reveal` (and the `Part` it carries) is the closed list of
reveals. `tools/faraday-leaks/tests/leaks/reveals.rs` matches on it with no
wildcard arm (the compiler holds that every variant has an arm) and names
the flows of each arm. This reads the enums and the arms and fails on:

- a variant of `Reveal` or `Part` with no arm in the file;
- an arm with no flow, unless it is in a part function (`vault_entry`,
  `outbox_file`, `backup_stick`: a part the app never asks for there);
- an empty arm of a part function for a `Reveal::X(Part::Y)` that appears in
  the sources outside faraday-keys (the app does ask it; the empty list says it never does);
- a flow name that is no running `#[test]` function of tests/leaks/ (one
  with `#[ignore]` is none) and no flow label of flows.rs.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KEYS = ROOT / "core/faraday-keys/src/session.rs"
# Reveals the app asks that have no leak flow, with why none can end clean:
# (function, part). The lint says what is left here, and fails when one of
# these gets a flow, so the entry is removed.
GAPS = {
    ("flows", "SeedQr"): "no flow yet: Back up's copy item asks it for the SeedQR drawn beside the words (faraday-backup copy.rs); a flow needs a wallet made by presses and walked to its checklist's copy item in the leaks harness",
    ("flows", "CopyByHand"): "no flow yet: Back up's copy item asks it for Show the seed (faraday-backup copy.rs); a flow needs a wallet made by presses and walked to its checklist's copy item in the leaks harness",
    ("flows", "KefCode"): "nothing on next asks it: no crate outside faraday-keys builds Reveal::KefCode (the backup checklist's KefCode is an item's kind, no reveal)",
    ("vault_entry", "ScanKey"): "no flow yet: Silent payments asks it of a vault's scan key record, and no test vault holds one; a vault fixture with one and the Silent payments route are needed",
    ("outbox_file", "Words"): "no flow yet: a vault key's words written to a file let out to the Outbox; the Outbox is carried over a lock by design and the fixtures keep a written file's bytes on the scanned thread, so a flow needs the scan to tell the fixtures' blocks from the app's",
    ("outbox_file", "KeyFile"): "no flow yet: a vault's key file let out to the Outbox; as Words, the carried Outbox and the fixtures' own copy need the scan to tell the fixtures' blocks from the app's",
    ("outbox_file", "Revocation"): "no flow yet: a GPG key's kept revocation certificate exported to the Outbox (Export the kept revocation); as Words, the carried Outbox and the fixtures' own copy need the scan to tell the fixtures' blocks from the app's",
    ("outbox_file", "ScanKey"): "no flow yet: Silent payments lets the scan key and the sp() descriptor out to the Outbox as files; as Words, the carried Outbox and the fixtures' own copy need the scan to tell the fixtures' blocks from the app's",
    ("outbox_file", "NodeKey"): "no flow yet: Lightning node key lets the node key out to the Outbox as a file; as Words, the carried Outbox and the fixtures' own copy need the scan to tell the fixtures' blocks from the app's",
    ("backup_stick", "Words"): "no flow yet: the words of a vault key saved to a stick; a fixture stick (a folder of the kit) keeps the written file's bytes on the scanned thread, so a flow needs the scan to tell the fixtures' blocks from the app's",
}
LEAKS = ROOT / "tools/faraday-leaks/tests/leaks"


def variants(src: str, name: str) -> list[str]:
    m = re.search(r"pub enum %s \{(.*?)\n\}" % name, src, re.S)
    if not m:
        sys.exit(f"lint-leak-reveals: no enum {name} in {KEYS}")
    body = re.sub(r"///.*", "", m.group(1))
    return re.findall(r"^\s{4}([A-Z]\w*)", body, re.M)


def arms(src: str, fn: str) -> dict[str, list[str]]:
    """The arms of fn: the names of the variants matched, and the strings."""
    m = re.search(r"\nfn %s\(.*?\n\}\n" % fn, src, re.S)
    if not m:
        sys.exit(f"lint-leak-reveals: no fn {fn} in reveals.rs")
    out: dict[str, list[str]] = {}
    pending: list[str] = []
    for arm in re.split(r"(?<=[,}])\n(?=\s{8}\S)", m.group(0)):
        names = re.findall(r"(?:Reveal|Part)::(\w+)", arm.split("=>")[0])
        if "=>" not in arm:
            continue
        flows = re.findall(r'"([^"]+)"', arm.split("=>", 1)[1])
        for n in names:
            out[n] = flows
    return out


def asked(fn: str, part: str) -> str | None:
    """The first file outside faraday-keys in any crate that builds Reveal::<kind>(Part::<part>)."""
    kind = {"vault_entry": "VaultEntry", "outbox_file": "OutboxFile", "backup_stick": "BackupStick"}[fn]
    pat = re.compile(r"Reveal::%s\(\s*(?:faraday_keys::)?Part::%s\s*,?\s*\)" % (kind, part))
    for top in ("core", "app", "kit", "runtime", "adapters", "roots"):
        for f in sorted((ROOT / top).rglob("*.rs")):
            if "src" not in f.parts:
                continue
            # faraday-keys lists the reveals it allows; it asks none.
            if "faraday-keys" not in f.parts and pat.search(f.read_text()):
                return str(f.relative_to(ROOT))
    return None


def main() -> int:
    for need in (KEYS, LEAKS / "reveals.rs", LEAKS / "flows.rs"):
        if not need.is_file():
            print(f"lint-leak-reveals: {need.relative_to(ROOT)} is missing (docs/SECRET-LEAKS.md §4: every reveal has a leak flow)")
            return 1
    keys = KEYS.read_text()
    reveals = (LEAKS / "reveals.rs").read_text()
    tests = set()
    labels = set()
    for f in LEAKS.glob("*.rs"):
        t = f.read_text()
        for attrs, name in re.findall(r"#\[test\]\s*\n((?:#\[[^\n]*\]\s*\n)*)(?:pub )?fn (\w+)", t):
            if "#[ignore" not in attrs:
                tests.add(name)
    labels |= set(re.findall(r'(?:typed|typed_in_make|kept)\(\s*"([^"]+)"', (LEAKS / "flows.rs").read_text()))
    bad = []
    checks = [
        ("flows", variants(keys, "Reveal"), True),
        ("vault_entry", variants(keys, "Part"), False),
        ("outbox_file", variants(keys, "Part"), False),
        ("backup_stick", variants(keys, "Part"), False),
    ]
    for fn, want, needs_flow in checks:
        got = arms(reveals, fn)
        for v in want:
            if v not in got:
                bad.append(f"{fn}: no arm for {v}")
            elif (fn, v) in GAPS:
                if got[v]:
                    bad.append(f"{fn}: {v} has a flow now; remove it from GAPS")
            elif not needs_flow and not got[v] and (w := asked(fn, v)):
                bad.append(f"{fn}: {v} is empty but {w} reveals it")
            elif needs_flow and not got[v] and v not in ("VaultEntry", "OutboxFile", "BackupStick"):
                bad.append(f"{fn}: {v} names no flow")
        for v, names in got.items():
            for n in names:
                if n not in tests and n not in labels:
                    bad.append(f"{fn}: {v} names {n!r}, no leak test or flow label")
    if bad:
        print("lint-leak-reveals: a reveal with no leak flow (docs/SECRET-LEAKS.md §4):")
        for b in bad:
            print("  " + b)
        return 1
    if GAPS:
        print("lint-leak-reveals: every reveal reaches a leak flow but these, which have none:")
        for (fn, part), why in sorted(GAPS.items()):
            print(f"  {fn} {part}: {why}")
    else:
        print("lint-leak-reveals: every reveal reaches a leak flow")
    return 0


if __name__ == "__main__":
    sys.exit(main())
