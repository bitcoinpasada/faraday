#!/usr/bin/env python3
"""Cuts a cargo target folder down to what cargo reuses (the check's build cache).

  prune_build.py TARGET

Test and final binaries are the bulk of a target folder and are linked again in
seconds; the compiled libraries and cargo's fingerprints are what saves the
time. Removes linked programs (executables in a deps folder), incremental data,
examples and nextest archives.
"""
import os
import shutil
import sys
from pathlib import Path

target = Path(sys.argv[1])
for profile in target.iterdir():
    if not profile.is_dir():
        if profile.name.endswith(".tar.zst"):
            profile.unlink()
        continue
    for name in ("incremental", "examples"):
        shutil.rmtree(profile / name, ignore_errors=True)
    deps = profile / "deps"
    if deps.is_dir():
        for f in deps.iterdir():
            if f.is_file() and os.access(f, os.X_OK) and f.suffix not in (".so", ".d", ".rlib", ".rmeta"):
                f.unlink()
shutil.rmtree(target / "nextest", ignore_errors=True)
