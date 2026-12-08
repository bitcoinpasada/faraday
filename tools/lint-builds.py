#!/usr/bin/env python3
"""build/builds.toml, the list of what this repository builds, against
the tree: every id unique, every field one the file's header names, a
built or untried entry's recipe a `just` recipe and its board and panel
directories that exist, a planned entry's document one that exists (and
the board and panel directories a planned image names), and every
directory under build/image/boards and build/image/panels named by an
entry; and the [[hardware]] entries the download page's tiles come from:
every id unique, every field known, a built or planned image offered under
one of them, and an untried one if it names one (its tile reads Coming soon
until one is built), no two images of one hardware alike, every hardware
with an image, and tested only where an image is built; and what
a release publishes of each image (tools/stage-release.sh): a
built image's release files are its .img.xz and at most a boot program,
each named once in the file with {version} in it, and it names the boards
it starts (an untried or planned image may name them already). Run by `just lint`; standard library only."""
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FILE = ROOT / "build/builds.toml"
FIELDS = {"id", "label", "group", "status", "board", "panel", "recipe", "vars", "args", "env",
          "needs", "dev", "outputs", "release", "spec", "hardware", "option", "starts"}
GROUPS = {"app", "image", "starter"}
HW_FIELDS = {"id", "label", "fits", "soon", "tested"}


def main():
    errors = []
    try:
        data = tomllib.loads(FILE.read_text())
        builds, hardware = data["build"], data["hardware"]
    except (OSError, KeyError, tomllib.TOMLDecodeError) as e:
        print(f"lint-builds: cannot read {FILE.relative_to(ROOT)}: {e}", file=sys.stderr)
        return 1
    recipes = set(subprocess.run(["just", "--summary"], cwd=ROOT, capture_output=True, text=True,
                                 check=True).stdout.split())
    boards = {d.name for d in (ROOT / "build/image/boards").iterdir() if d.is_dir()}
    panels = {d.name for d in (ROOT / "build/image/panels").iterdir() if d.is_dir()}
    seen, named_boards, named_panels = set(), set(), set()
    for b in builds:
        bid = b.get("id", "?")
        say = lambda m: errors.append(f"{bid}: {m}")  # noqa: E731
        if bid in seen:
            say("the id is used twice")
        seen.add(bid)
        for k in sorted(set(b) - FIELDS):
            say(f"unknown field {k}")
        for k in ("id", "label", "group", "status"):
            if k not in b:
                say(f"no {k}")
        if b.get("group") not in GROUPS:
            say(f"group is {b.get('group')!r}, not one of {sorted(GROUPS)}")
        if b.get("status") in ("built", "untried"):
            if b.get("recipe") not in recipes:
                say(f"recipe {b.get('recipe')!r} is not a just recipe")
            if not b.get("outputs"):
                say("a built entry names its outputs")
            if b.get("group") == "image":
                if b.get("board") not in boards:
                    say(f"board {b.get('board')!r} is not a directory under build/image/boards")
                if b.get("panel") not in panels:
                    say(f"panel {b.get('panel')!r} is not a directory under build/image/panels")
                named_boards.add(b.get("board"))
                named_panels.add(b.get("panel"))
        elif b.get("status") == "planned":
            if not b.get("spec") or not (ROOT / b["spec"]).is_file():
                say(f"a planned entry names the document that plans it (spec), got {b.get('spec')!r}")
            if b.get("group") == "image":
                # The directories a planned image's plan builds from are its, not orphans.
                for k, dirs, named in (("board", boards, named_boards), ("panel", panels, named_panels)):
                    if k in b:
                        if b[k] not in dirs:
                            say(f"{k} {b[k]!r} is not a directory under build/image/{k}s")
                        named.add(b[k])
        else:
            say(f"status is {b.get('status')!r}, not built, untried or planned")
    errors += check_hardware(builds, hardware)
    errors += check_release(builds)
    for d in sorted(boards - named_boards):
        errors.append(f"build/image/boards/{d}: no entry in build/builds.toml builds it or plans to")
    for d in sorted(panels - named_panels):
        errors.append(f"build/image/panels/{d}: no entry in build/builds.toml builds it or plans to")
    for e in errors:
        print(f"lint-builds: {e}", file=sys.stderr)
    return 1 if errors else 0


def check_hardware(builds, hardware):
    """The tiles' entries and the images offered under them."""
    errors, ids = [], set()
    for h in hardware:
        hid = h.get("id", "?")
        if hid in ids:
            errors.append(f"hardware {hid}: the id is used twice")
        ids.add(hid)
        for k in sorted(set(h) - HW_FIELDS):
            errors.append(f"hardware {hid}: unknown field {k}")
        for k in ("id", "label", "fits", "tested"):
            if k not in h:
                errors.append(f"hardware {hid}: no {k}")
    offered, built = {}, set()
    for b in builds:
        bid = b.get("id", "?")
        if b.get("group") != "image":
            for k in ("hardware", "option"):
                if k in b:
                    errors.append(f"{bid}: {k} is for an image")
            continue
        if b.get("status") == "untried" and "hardware" not in b:
            # An untried image need not be offered yet; one that is offered is held as the others.
            continue
        tile = b.get("hardware")
        if tile not in ids:
            errors.append(f"{bid}: hardware {tile!r} is not a [[hardware]] id")
        key = (tile, b.get("option"))
        if key in offered:
            errors.append(f"{bid}: offered as {offered[key]} is, under the same hardware and option")
        offered[key] = bid
        if b.get("status") == "built":
            built.add(tile)
    for h in hardware:
        hid = h.get("id", "?")
        if not any(k[0] == hid for k in offered):
            errors.append(f"hardware {hid}: no image is offered under it")
        if h.get("tested") and hid not in built:
            errors.append(f"hardware {hid}: tested, but no image of it is built")
    return errors


def check_release(builds):
    """Each release file named once; an image's, as stage-release.sh reads them."""
    errors, named = [], {}
    for b in builds:
        bid = b.get("id", "?")
        release = b.get("release", [])
        for name in release:
            if "{version}" not in name:
                errors.append(f"{bid}: release file {name!r} has no {{version}}")
            if name in named:
                errors.append(f"{bid}: release file {name!r} is {named[name]}'s too")
            named[name] = bid
        image = b.get("group") == "image" and b.get("status") == "built" and release
        if not image:
            planned = b.get("group") == "image" and b.get("status") in ("untried", "planned") and release
            if "starts" in b and not planned:
                errors.append(f"{bid}: starts is for an image a release publishes, built, untried or planned")
            continue
        if not release[0].endswith(".img.xz") or any(n.endswith(".img.xz") for n in release[1:]):
            errors.append(f"{bid}: an image's release files are its .img.xz first, and one only")
        if len(release) > 2 or any(not n.endswith(".EFI") for n in release[1:]):
            errors.append(f"{bid}: after its .img.xz, an image releases at most its boot program (.EFI)")
        starts = b.get("starts")
        if not isinstance(starts, list) or not starts or not all(isinstance(x, str) and x for x in starts):
            errors.append(f"{bid}: a released image names the boards it starts (starts)")
        if not str((b.get("outputs") or [""])[0]).startswith("out/"):
            errors.append(f"{bid}: a released image's first output is under out/")
    return errors


if __name__ == "__main__":
    sys.exit(main())
